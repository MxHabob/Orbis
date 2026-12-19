use anyhow::{Result, anyhow};
use std::process::Command;

use crate::core::config::{
    CliState, DeployTarget, find_server_binary, get_app_executable_paths, native_license_dir,
};
use crate::core::{docker, r2};
use crate::ui::{output, prompts};

pub async fn execute() -> Result<()> {
    let state = CliState::load()
        .ok_or_else(|| anyhow!("Orbis is not configured yet. Run `orbis init` first."))?;
    start_api_only(&state).await?;
    if state.web_enabled {
        start_web_ui(&state, false).await?;
    }
    Ok(())
}

pub async fn start_web_ui(state: &CliState, recreate: bool) -> Result<()> {
    if !docker::is_docker_available() && !docker::ensure_docker_ready_interactive().await? {
        return Err(anyhow!(
            "Docker is required to run the Orbis Web UI container."
        ));
    }

    if !docker::image_exists(&state.web_image) {
        output::print_step(&format!(
            "Pulling Orbis Web UI image '{}'...",
            state.web_image
        ));
        docker::pull_image(&state.web_image)?;
    }

    output::print_step(&format!(
        "Starting Orbis Web UI container '{}'...",
        state.web_container_name
    ));
    docker::start_or_recreate_web(
        &state.web_container_name,
        &state.web_image,
        &state.docker_network,
        &state.bind_host,
        state.web_port,
        &state.web_api_upstream(),
        recreate,
    )?;
    wait_for_http_ok(&format!("{}/index.html", state.web_base_url())).await?;
    output::print_success(&format!(
        "Orbis Web UI is running at {}",
        state.web_base_url()
    ));
    Ok(())
}

pub async fn start_api_only(state: &CliState) -> Result<()> {
    match state.target {
        DeployTarget::Docker => {
            if !docker::is_docker_available() && !docker::ensure_docker_ready_interactive().await? {
                return Err(anyhow!(
                    "Docker is required to start the Orbis API container."
                ));
            }
            output::print_step(&format!(
                "Starting Docker container '{}'...",
                state.container_name
            ));
            docker::start_or_recreate_api(
                &state.container_name,
                &state.api_image,
                &state.docker_network,
                &state.bind_host,
                state.api_port,
                false,
            )?;
            wait_for_health(&state.api_base_url()).await?;
            let scheme = if crate::core::tls::resolve_cli_tls_config().is_some() {
                "https"
            } else {
                "http"
            };
            output::print_success(&format!(
                "Orbis API is running at {scheme}://127.0.0.1:{}",
                state.api_port
            ));
        }
        DeployTarget::Native => {
            if is_native_service_installed() {
                output::print_step("Starting native Orbis API service...");
                control_native_service("start")?;
                wait_for_health(&state.api_base_url()).await?;
                output::print_success(&format!(
                    "Orbis API service is running at {}",
                    state.api_base_url()
                ));
                return Ok(());
            }

            let bin = match find_server_binary() {
                Some(b) => b,
                None => {
                    output::print_warning("`orbis-server` binary was not found on this machine.");
                    let choice = prompts::prompt_select(
                        "How would you like to provide the Orbis API?",
                        vec![
                            "1. Download Orbis API from Orbis R2 Releases",
                            "2. Switch to Docker Container (installs/starts Docker if needed)",
                            "3. Cancel",
                        ],
                    )?;

                    if choice.starts_with("1.") {
                        match r2::download_and_install_server_binary().await? {
                            Some(installed) => installed,
                            None => {
                                output::print_warning(
                                    "No native `orbis-server` binary is published for this OS in the latest release.",
                                );
                                let use_docker = prompts::prompt_confirm(
                                    "Switch to Docker deployment (ghcr.io/mxhabob/orbis-api) instead?",
                                    true,
                                )?;
                                if !use_docker {
                                    return Ok(());
                                }
                                return switch_to_docker_and_start(state).await;
                            }
                        }
                    } else if choice.starts_with("2.") {
                        return switch_to_docker_and_start(state).await;
                    } else {
                        return Ok(());
                    }
                }
            };
            let cfg_path = crate::core::config::effective_server_config_path();
            let lic_dir = native_license_dir();
            std::fs::create_dir_all(&lic_dir)?;

            output::print_step(&format!(
                "Starting native API server ({})...",
                bin.display()
            ));
            let mut cmd = Command::new(bin);
            cmd.env("BIND_HOST", &state.bind_host)
                .env("PORT", state.api_port.to_string())
                .env("ORBIS_ENV", "production")
                .env("APP_ENV", "production")
                .env("ORBIS_SERVER_CONFIG_FILE", cfg_path)
                .env("ORBIS_LICENSE_DATA_DIR", lic_dir);
            if let Some(domain) = &state.tls_domain {
                cmd.env("ORBIS_PUBLIC_HOST", domain);
            }
            if state.live_enabled
                && !state.live_api_key.is_empty()
                && !state.live_api_secret.is_empty()
            {
                cmd.env("LIVEKIT_URL", state.livekit_client_url())
                    .env("LIVEKIT_API_KEY", &state.live_api_key)
                    .env("LIVEKIT_API_SECRET", &state.live_api_secret);
            }
            let child = cmd
                .spawn()
                .map_err(|e| anyhow!("Failed to spawn orbis-server: {e}"))?;

            wait_for_health(&state.api_base_url()).await?;
            output::print_success(&format!(
                "Orbis API is running at {} (PID: {})",
                state.api_base_url(),
                child.id()
            ));
        }
    }
    Ok(())
}

async fn switch_to_docker_and_start(state: &CliState) -> Result<()> {
    if !docker::is_docker_available() && !docker::ensure_docker_ready_interactive().await? {
        return Err(anyhow!("Docker setup cancelled."));
    }

    let mut next_state = state.clone();
    next_state.target = DeployTarget::Docker;
    if next_state.api_image.trim().is_empty() {
        next_state.api_image = crate::core::config::DEFAULT_API_IMAGE.to_string();
    }
    next_state.save()?;

    let cfg_path = crate::core::config::effective_server_config_path();
    let _ = crate::core::config::ensure_server_config_file(
        &cfg_path,
        &next_state.container_database_url(),
    )?;
    docker::write_file_to_volume(
        docker::CONFIG_VOLUME,
        "/etc/orbis",
        &cfg_path,
        "server.json",
        &next_state.api_image,
    )?;

    output::print_step(&format!(
        "Starting Docker container '{}'...",
        next_state.container_name
    ));
    docker::start_or_recreate_api(
        &next_state.container_name,
        &next_state.api_image,
        &next_state.docker_network,
        &next_state.bind_host,
        next_state.api_port,
        false,
    )?;
    wait_for_health(&next_state.api_base_url()).await?;
    let scheme = if crate::core::tls::resolve_cli_tls_config().is_some() {
        "https"
    } else {
        "http"
    };
    output::print_success(&format!(
        "Orbis API is running at {scheme}://127.0.0.1:{}",
        next_state.api_port
    ));
    Ok(())
}

pub async fn stop() -> Result<()> {
    let state = CliState::load()
        .ok_or_else(|| anyhow!("Orbis is not configured yet. Run `orbis init` first."))?;
    match state.target {
        DeployTarget::Docker => {
            docker::stop_api(&state.container_name)?;
            output::print_success("Stopped Orbis API container.");
        }
        DeployTarget::Native => {
            if is_native_service_installed() {
                control_native_service("stop")?;
                output::print_success("Stopped native Orbis API service.");
            } else {
                output::print_info(
                    "No OS service registered; stop the `orbis-server` process directly.",
                );
            }
        }
    }
    if (state.web_enabled || docker::container_exists(&state.web_container_name))
        && docker::is_docker_available()
    {
        docker::stop_web(&state.web_container_name)?;
        output::print_success("Stopped Orbis Web UI container.");
    }
    Ok(())
}

pub async fn restart() -> Result<()> {
    let state = CliState::load()
        .ok_or_else(|| anyhow!("Orbis is not configured yet. Run `orbis init` first."))?;
    match state.target {
        DeployTarget::Docker => {
            docker::start_or_recreate_api(
                &state.container_name,
                &state.api_image,
                &state.docker_network,
                &state.bind_host,
                state.api_port,
                false,
            )?;
            wait_for_health(&state.api_base_url()).await?;
            output::print_success("Restarted Orbis API container.");
        }
        DeployTarget::Native => {
            if is_native_service_installed() {
                control_native_service("restart")?;
                wait_for_health(&state.api_base_url()).await?;
                output::print_success("Restarted native Orbis API service.");
            } else {
                output::print_info(
                    "No OS service registered; restart the `orbis-server` process directly.",
                );
            }
        }
    }
    if state.web_enabled && docker::is_docker_available() {
        docker::restart_web(&state.web_container_name)?;
        wait_for_http_ok(&format!("{}/index.html", state.web_base_url())).await?;
        output::print_success("Restarted Orbis Web UI container.");
    }
    Ok(())
}

pub async fn logs(lines: u32) -> Result<()> {
    let state = CliState::load()
        .ok_or_else(|| anyhow!("Orbis is not configured yet. Run `orbis init` first."))?;
    match state.target {
        DeployTarget::Docker => docker::tail_logs(&state.container_name, lines),
        DeployTarget::Native => {
            #[cfg(target_os = "linux")]
            if is_native_service_installed() {
                Command::new("journalctl")
                    .args(["-u", "orbis-api.service", "-n", &lines.to_string(), "-f"])
                    .status()?;
                return Ok(());
            }
            #[cfg(target_os = "windows")]
            if let Ok(pd) = std::env::var("PROGRAMDATA") {
                let logs_dir = std::path::PathBuf::from(pd).join("Orbis").join("logs");
                output::print_info(&format!(
                    "Windows service logs directory: {}",
                    logs_dir.display()
                ));
                return Ok(());
            }
            output::print_info("Native logs are emitted to stdout/stderr of `orbis-server`.");
            Ok(())
        }
    }
}

fn is_native_service_installed() -> bool {
    #[cfg(target_os = "windows")]
    {
        return Command::new("sc.exe")
            .args(["query", "OrbisApi"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
    }
    #[cfg(target_os = "linux")]
    {
        let user_ok = Command::new("systemctl")
            .args(["--user", "cat", "orbis-api.service"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if user_ok {
            return true;
        }
        return Command::new("systemctl")
            .args(["cat", "orbis-api.service"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
    }
    #[allow(unreachable_code)]
    false
}

fn control_native_service(action: &str) -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        let cmd = match action {
            "start" => "Start-Service -Name OrbisApi",
            "stop" => "Stop-Service -Name OrbisApi",
            "restart" => "Restart-Service -Name OrbisApi",
            _ => return Err(anyhow!("Unsupported service action: {action}")),
        };
        let status = Command::new("powershell")
            .args(["-NoProfile", "-Command", cmd])
            .status()?;
        if !status.success() {
            return Err(anyhow!(
                "Failed to {action} Windows service OrbisApi (run as Administrator)."
            ));
        }
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    {
        let user_has = Command::new("systemctl")
            .args(["--user", "cat", "orbis-api.service"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if user_has {
            let status = Command::new("systemctl")
                .args(["--user", action, "orbis-api.service"])
                .status()?;
            if !status.success() {
                return Err(anyhow!(
                    "Failed to {action} user service orbis-api.service."
                ));
            }
            return Ok(());
        }
        let status = Command::new("systemctl")
            .args([action, "orbis-api.service"])
            .status()?;
        if !status.success() {
            return Err(anyhow!(
                "Failed to {action} orbis-api.service (run with sudo)."
            ));
        }
        return Ok(());
    }
    #[allow(unreachable_code)]
    Err(anyhow!(
        "Native service control is supported on Windows and Linux only."
    ))
}

pub async fn upgrade(new_image: Option<String>) -> Result<()> {
    let mut state = CliState::load()
        .ok_or_else(|| anyhow!("Orbis is not configured yet. Run `orbis init` first."))?;
    if state.target != DeployTarget::Docker {
        return Err(anyhow!(
            "`orbis upgrade` is currently supported for Docker targets."
        ));
    }

    if let Some(img) = new_image {
        state.api_image = img;
        state.save()?;
    }

    output::print_step(&format!("Pulling {}...", state.api_image));
    docker::pull_image(&state.api_image)?;

    output::print_step("Stopping API and running migrations...");
    docker::stop_api(&state.container_name)?;
    docker::run_migrations(&state.api_image, &state.docker_network)?;

    output::print_step("Recreating API container...");
    docker::start_or_recreate_api(
        &state.container_name,
        &state.api_image,
        &state.docker_network,
        &state.bind_host,
        state.api_port,
        true,
    )?;
    wait_for_health(&state.api_base_url()).await?;
    output::print_success("Orbis API upgraded and healthy.");

    if state.web_enabled {
        output::print_step(&format!("Upgrading Web UI ({})...", state.web_image));
        docker::pull_image(&state.web_image)?;
        docker::start_or_recreate_web(
            &state.web_container_name,
            &state.web_image,
            &state.docker_network,
            &state.bind_host,
            state.web_port,
            &state.web_api_upstream(),
            true,
        )?;
        wait_for_http_ok(&format!("{}/index.html", state.web_base_url())).await?;
        output::print_success("Orbis Web UI upgraded and healthy.");
    }
    Ok(())
}

pub async fn upgrade_interactive() -> Result<()> {
    let state = CliState::load()
        .ok_or_else(|| anyhow!("Orbis is not configured yet. Run `orbis init` first."))?;
    let entered = inquire::Text::new("Orbis API Docker Image (tag or full image):")
        .with_default(&state.api_image)
        .prompt()?;
    let trimmed = entered.trim();
    let target = if trimmed.is_empty() {
        None
    } else if !trimmed.contains('/') && !trimmed.contains(':') {
        let tag = trimmed.strip_prefix('v').unwrap_or(trimmed);
        Some(format!("ghcr.io/mxhabob/orbis-api:{tag}"))
    } else {
        Some(trimmed.to_string())
    };
    upgrade(target).await
}

pub fn launch_desktop() -> Result<()> {
    let found = get_app_executable_paths().into_iter().find(|p| p.exists());
    match found {
        Some(path) => {
            let child = Command::new(&path)
                .spawn()
                .map_err(|e| anyhow!("Failed to launch {}: {e}", path.display()))?;
            output::print_success(&format!("Desktop app launched (PID: {})", child.id()));
            Ok(())
        }
        None => Err(anyhow!("Could not find Orbis Desktop executable.")),
    }
}

async fn wait_for_health(base_url: &str) -> Result<()> {
    let tls_enabled = crate::core::tls::resolve_cli_tls_config().is_some();
    let effective_base = if tls_enabled && base_url.starts_with("http://") {
        base_url.replacen("http://", "https://", 1)
    } else {
        base_url.to_string()
    };
    let url = format!("{effective_base}/api/v1/health");
    let client = if tls_enabled {
        reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(2))
            .danger_accept_invalid_certs(true)
            .build()
            .unwrap_or_else(|_| crate::core::config::http_client().clone())
    } else {
        crate::core::config::http_client().clone()
    };

    output::print_progress_pending(&format!("Waiting for API health at {url}..."));
    for _ in 0..20 {
        if let Ok(resp) = client.get(&url).send().await
            && resp.status().is_success()
        {
            output::print_progress_ok("API health check passed");
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }

    output::print_warning("API did not respond to /api/v1/health within 10s — check `orbis logs`.");
    Ok(())
}

/// Installs an auto-start OS service for Native mode (Linux `systemd --user`).
pub fn install_native_autostart(state: &CliState) -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        let bin = find_server_binary().ok_or_else(|| {
            anyhow!("Could not locate `orbis-server` binary. Build or install it first.")
        })?;
        let cfg_path = crate::core::config::effective_server_config_path();
        let lic_dir = native_license_dir();
        std::fs::create_dir_all(&lic_dir)?;

        let home =
            std::env::var("HOME").map_err(|_| anyhow!("HOME environment variable not set"))?;
        let unit_dir = std::path::PathBuf::from(&home)
            .join(".config")
            .join("systemd")
            .join("user");
        std::fs::create_dir_all(&unit_dir)?;
        let unit_path = unit_dir.join("orbis-api.service");

        let unit_content = format!(
            "[Unit]\nDescription=Orbis Educational Platform API Server\nAfter=network-online.target\nWants=network-online.target\n\n[Service]\nType=simple\nExecStart={}\nEnvironment=BIND_HOST={}\nEnvironment=PORT={}\nEnvironment=ORBIS_ENV=production\nEnvironment=APP_ENV=production\nEnvironment=ORBIS_SERVER_CONFIG_FILE={}\nEnvironment=ORBIS_LICENSE_DATA_DIR={}\nRestart=always\nRestartSec=3\n\n[Install]\nWantedBy=default.target\n",
            bin.display(),
            state.bind_host,
            state.api_port,
            cfg_path.display(),
            lic_dir.display(),
        );
        std::fs::write(&unit_path, unit_content)?;

        let reload_ok = Command::new("systemctl")
            .args(["--user", "daemon-reload"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        let enable_ok = Command::new("systemctl")
            .args(["--user", "enable", "--now", "orbis-api.service"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);

        if reload_ok && enable_ok {
            output::print_progress_ok(&format!(
                "Installed & enabled auto-start service: {}",
                unit_path.display()
            ));
            output::print_info(
                "Tip: To run even before user login on a headless Linux server, run: sudo loginctl enable-linger $USER",
            );
            return Ok(());
        }
        return Err(anyhow!(
            "Wrote {} but `systemctl --user enable --now` failed. Enable it manually.",
            unit_path.display()
        ));
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = state;
        output::print_info(
            "Native auto-start installation via CLI is currently automated on Linux (systemd --user). On Docker, `--restart unless-stopped` already handles auto-start on boot.",
        );
        Ok(())
    }
}

/// Prints API endpoints, LAN/Mobile URLs, and Internet exposure instructions.
pub fn print_api_guide(state: &CliState) {
    let tls = crate::core::tls::resolve_cli_tls_config();
    let api_scheme = if tls.is_some() { "https" } else { "http" };
    let local_url = format!("{api_scheme}://127.0.0.1:{}", state.api_port);
    let lan_ip = crate::core::config::detect_lan_ip();
    let domain_url = if tls.is_some() {
        state
            .tls_domain
            .as_ref()
            .map(|domain| format!("https://{domain}:{}", state.api_port))
    } else {
        None
    };
    let lan_url = if let Some(ref url) = domain_url {
        url.clone()
    } else if state.bind_host == "0.0.0.0" {
        lan_ip
            .as_ref()
            .map(|ip| format!("{api_scheme}://{ip}:{}", state.api_port))
            .unwrap_or_else(|| format!("{api_scheme}://<YOUR-LAN-IP>:{}", state.api_port))
    } else {
        "Disabled (bound to 127.0.0.1 only)".to_string()
    };

    let web_local_url = if state.web_enabled {
        state.web_base_url()
    } else {
        "Disabled (run `orbis web enable` to enable)".to_string()
    };
    let web_lan_url = if state.web_enabled && state.bind_host == "0.0.0.0" {
        lan_ip
            .as_ref()
            .map(|ip| format!("http://{ip}:{}", state.web_port))
            .unwrap_or_else(|| format!("http://<YOUR-LAN-IP>:{}", state.web_port))
    } else if state.web_enabled {
        "Disabled (bound to 127.0.0.1 only)".to_string()
    } else {
        "Disabled".to_string()
    };

    output::print_summary_box(
        "ORBIS API & WEB ENDPOINTS",
        &[
            ("Local API URL (This PC)", &local_url),
            ("LAN / Wi-Fi API URL", &lan_url),
            ("Web UI Local URL", &web_local_url),
            ("Web UI LAN URL (Browser)", &web_lan_url),
            ("Bind Host", &state.bind_host),
            ("Health Check", &format!("{local_url}/api/v1/health")),
            ("API Docs (Swagger UI)", &format!("{local_url}/swagger-ui")),
            ("Auth Login", &format!("{local_url}/api/v1/auth/login")),
            (
                "Bootstrap Status",
                &format!("{local_url}/api/v1/bootstrap/status"),
            ),
        ],
    );

    println!();
    if state.bind_host == "0.0.0.0" {
        if state.web_enabled {
            output::print_info(&format!(
                "Browser (Same Wi-Fi/LAN): Open `{web_lan_url}` from any computer or tablet on the network."
            ));
        }
        output::print_info(&format!(
            "Mobile (Same Wi-Fi/LAN): Enter `{lan_url}` in the Orbis Mobile app server settings."
        ));
        output::print_info(&format!(
            "Internet Access (Mobile outside Wi-Fi): Expose port {} through an HTTPS reverse proxy (Caddy/Nginx with a domain) or a secure tunnel (Cloudflare Tunnel: `cloudflared tunnel --url http://127.0.0.1:{}` or Tailscale), then enter the `https://...` URL in Orbis Mobile.",
            state.api_port, state.api_port
        ));
    } else {
        output::print_info(
            "API is bound to 127.0.0.1 (local-only). To connect Orbis Mobile, Web browsers, or other PCs, re-run `orbis init` and choose `0.0.0.0 (LAN / Internet)`.",
        );
    }
}

async fn wait_for_http_ok(url: &str) -> Result<()> {
    let client = crate::core::config::http_client();
    for _ in 0..30 {
        if let Ok(resp) = client.get(url).send().await
            && resp.status().is_success()
        {
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    Err(anyhow!("Timed out waiting for Orbis Web UI at {url}"))
}

#[derive(clap::Subcommand, Clone)]
pub enum WebCommand {
    /// Enable Web UI on Docker and start it now
    Enable {
        #[arg(long)]
        port: Option<u16>,
        #[arg(long)]
        image: Option<String>,
    },
    /// Stop and disable Web UI container
    Disable,
    /// Start the Web UI Docker container
    Start,
    /// Stop the Web UI Docker container
    Stop,
    /// Restart the Web UI Docker container
    Restart,
    /// Pull latest Web UI image and recreate container
    Upgrade {
        #[arg(long)]
        image: Option<String>,
    },
    /// Show Web UI status and LAN URLs
    Status,
}

pub async fn web(action: Option<WebCommand>) -> Result<()> {
    let mut state = CliState::load()
        .ok_or_else(|| anyhow!("Orbis is not configured yet. Run `orbis init` first."))?;

    let cmd = match action {
        Some(c) => c,
        None => {
            let choice = prompts::prompt_select(
                "Orbis Web UI (Docker):",
                vec![
                    "1. Enable & Start Web UI (Production Caddy + Zstd + Reverse Proxy)",
                    "2. Upgrade Web UI Image (Pull & Recreate)",
                    "3. Restart Web UI Container",
                    "4. Stop & Disable Web UI",
                    "5. Show Web UI Status & URLs",
                ],
            )?;
            if choice.starts_with("1.") {
                let port_str =
                    prompts::prompt_text_with_default("Web UI Port:", &state.web_port.to_string())?;
                let port = port_str.parse::<u16>().ok();
                WebCommand::Enable { port, image: None }
            } else if choice.starts_with("2.") {
                WebCommand::Upgrade { image: None }
            } else if choice.starts_with("3.") {
                WebCommand::Restart
            } else if choice.starts_with("4.") {
                WebCommand::Disable
            } else {
                WebCommand::Status
            }
        }
    };

    match cmd {
        WebCommand::Enable { port, image } => {
            if let Some(p) = port {
                state.web_port = p;
            }
            if let Some(img) = image {
                state.web_image = img;
            }
            state.web_enabled = true;
            state.save()?;
            start_web_ui(&state, true).await?;
            print_api_guide(&state);
        }
        WebCommand::Disable => {
            if docker::is_docker_available() {
                docker::stop_web(&state.web_container_name)?;
            }
            state.web_enabled = false;
            state.save()?;
            output::print_success("Orbis Web UI disabled.");
        }
        WebCommand::Start => {
            start_web_ui(&state, false).await?;
        }
        WebCommand::Stop => {
            if docker::is_docker_available() {
                docker::stop_web(&state.web_container_name)?;
                output::print_success("Stopped Orbis Web UI container.");
            }
        }
        WebCommand::Restart => {
            if docker::is_docker_available() {
                docker::restart_web(&state.web_container_name)?;
                wait_for_http_ok(&format!("{}/index.html", state.web_base_url())).await?;
                output::print_success("Restarted Orbis Web UI container.");
            }
        }
        WebCommand::Upgrade { image } => {
            if !docker::is_docker_available() && !docker::ensure_docker_ready_interactive().await? {
                return Err(anyhow!("Docker is required to upgrade the Web UI image."));
            }
            if let Some(img) = image {
                state.web_image = img;
            }
            state.web_enabled = true;
            state.save()?;
            output::print_step(&format!("Pulling Web UI image '{}'...", state.web_image));
            docker::pull_image(&state.web_image)?;
            start_web_ui(&state, true).await?;
        }
        WebCommand::Status => {
            let running = docker::is_docker_available()
                && docker::container_running(&state.web_container_name);
            output::print_info(&format!(
                "Web UI Enabled: {} | Container '{}' running: {}",
                state.web_enabled, state.web_container_name, running
            ));
            print_api_guide(&state);
        }
    }
    Ok(())
}

#[derive(clap::Subcommand, Clone)]
pub enum LiveCommand {
    /// Enable LiveKit SFU Sidecar on Docker and start it now
    Enable {
        #[arg(long)]
        port: Option<u16>,
        #[arg(long)]
        image: Option<String>,
    },
    /// Stop and disable LiveKit SFU container
    Disable,
    /// Start the LiveKit SFU Docker container
    Start,
    /// Stop the LiveKit SFU Docker container
    Stop,
    /// Restart the LiveKit SFU Docker container
    Restart,
    /// Show LiveKit SFU status and env keys
    Status,
}

pub async fn live(action: Option<LiveCommand>) -> Result<()> {
    let mut state = CliState::load()
        .ok_or_else(|| anyhow!("Orbis is not configured yet. Run `orbis init` first."))?;

    let cmd = match action {
        Some(c) => c,
        None => {
            let choice = prompts::prompt_select(
                "Orbis LiveKit SFU (Docker):",
                vec![
                    "1. Enable & Start LiveKit SFU Sidecar",
                    "2. Restart LiveKit Container",
                    "3. Stop & Disable LiveKit SFU",
                    "4. Show LiveKit Status & Keys",
                ],
            )?;
            if choice.starts_with("1.") {
                let port_str = prompts::prompt_text_with_default(
                    "LiveKit Port:",
                    &state.live_port.to_string(),
                )?;
                let port = port_str.parse::<u16>().ok();
                LiveCommand::Enable { port, image: None }
            } else if choice.starts_with("2.") {
                LiveCommand::Restart
            } else if choice.starts_with("3.") {
                LiveCommand::Disable
            } else {
                LiveCommand::Status
            }
        }
    };

    match cmd {
        LiveCommand::Enable { port, image } => {
            if !docker::is_docker_available() && !docker::ensure_docker_ready_interactive().await? {
                return Err(anyhow!("Docker is required to run LiveKit SFU."));
            }
            if let Some(p) = port {
                state.live_port = p;
            }
            if let Some(img) = image {
                state.live_image = img;
            }
            if state.live_api_key.is_empty() {
                state.live_api_key =
                    format!("orbis_{}", &orbis_infra::config::generate_secret()[..12]);
            }
            if state.live_api_secret.is_empty() {
                state.live_api_secret = orbis_infra::config::generate_secret();
            }
            state.live_enabled = true;
            state.save()?;
            output::print_step(&format!(
                "Starting LiveKit SFU '{}'...",
                state.live_container_name
            ));
            docker::start_livekit(
                &state.live_container_name,
                &state.live_image,
                state.live_port,
                &state.live_api_key,
                &state.live_api_secret,
            )?;
            output::print_success(&format!(
                "LiveKit SFU running at {} (key: {})",
                state.livekit_client_url(),
                state.live_api_key
            ));
            if state.target == DeployTarget::Docker
                && docker::container_exists(&state.container_name)
            {
                output::print_step("Syncing LiveKit configuration to Orbis API container...");
                docker::start_or_recreate_api(
                    &state.container_name,
                    &state.api_image,
                    &state.docker_network,
                    &state.bind_host,
                    state.api_port,
                    false,
                )?;
                wait_for_health(&state.api_base_url()).await?;
                output::print_success("Orbis API is now connected to LiveKit SFU.");
            }
        }
        LiveCommand::Disable => {
            if docker::is_docker_available() {
                docker::stop_livekit(&state.live_container_name)?;
            }
            state.live_enabled = false;
            state.save()?;
            output::print_success("Orbis LiveKit SFU disabled.");
        }
        LiveCommand::Start => {
            if !docker::is_docker_available() {
                return Err(anyhow!("Docker is not available."));
            }
            if state.live_api_key.is_empty() {
                state.live_api_key =
                    format!("orbis_{}", &orbis_infra::config::generate_secret()[..12]);
            }
            if state.live_api_secret.is_empty() {
                state.live_api_secret = orbis_infra::config::generate_secret();
            }
            state.live_enabled = true;
            state.save()?;
            docker::start_livekit(
                &state.live_container_name,
                &state.live_image,
                state.live_port,
                &state.live_api_key,
                &state.live_api_secret,
            )?;
            output::print_success("Started Orbis LiveKit SFU container.");
        }
        LiveCommand::Stop => {
            if docker::is_docker_available() {
                docker::stop_livekit(&state.live_container_name)?;
                output::print_success("Stopped Orbis LiveKit SFU container.");
            }
        }
        LiveCommand::Restart => {
            if docker::is_docker_available() {
                docker::restart_livekit(&state.live_container_name)?;
                output::print_success("Restarted Orbis LiveKit SFU container.");
            }
        }
        LiveCommand::Status => {
            let running = docker::is_docker_available()
                && docker::container_running(&state.live_container_name);
            output::print_info(&format!(
                "LiveKit Enabled: {} | Container '{}' running: {} | Port: {}",
                state.live_enabled, state.live_container_name, running, state.live_port
            ));
        }
    }
    Ok(())
}
