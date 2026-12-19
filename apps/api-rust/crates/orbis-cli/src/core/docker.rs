use anyhow::{Context, Result, anyhow};
use std::path::Path;
use std::process::{Command, Stdio};

pub const CONFIG_VOLUME: &str = "orbis_server_config";
pub const LICENSE_VOLUME: &str = "orbis_license_data";
pub const POSTGRES_VOLUME: &str = "orbis_postgres_data";

pub fn is_docker_installed() -> bool {
    Command::new("docker")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn is_docker_available() -> bool {
    Command::new("docker")
        .args(["info", "--format", "{{.ServerVersion}}"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Ensures Docker is installed and its daemon is running, prompting the user
/// step-by-step to install or start Docker when missing or stopped.
pub async fn ensure_docker_ready_interactive() -> Result<bool> {
    use crate::ui::{output, prompts};

    if is_docker_available() {
        return Ok(true);
    }

    if !is_docker_installed() {
        output::print_warning("Docker is not installed on this machine.");
        let install =
            prompts::prompt_confirm("Would you like Orbis CLI to install Docker now?", true)?;
        if !install {
            return Ok(false);
        }

        #[cfg(target_os = "windows")]
        {
            let has_winget = Command::new("winget")
                .arg("--version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);

            if has_winget {
                output::print_step("Installing Docker Desktop via winget...");
                let status = Command::new("winget")
                    .args([
                        "install",
                        "-e",
                        "--id",
                        "Docker.DockerDesktop",
                        "--accept-package-agreements",
                        "--accept-source-agreements",
                    ])
                    .status()
                    .context("Failed to launch winget")?;
                if !status.success() {
                    return Err(anyhow!(
                        "Docker Desktop installation did not complete. Ensure Windows 10/11 64-bit with WSL 2 is enabled (https://docs.docker.com/desktop/install/windows-install/)."
                    ));
                }
            } else {
                let arch = if cfg!(target_arch = "aarch64") {
                    "arm64"
                } else {
                    "amd64"
                };
                let installer_url = format!(
                    "https://desktop.docker.com/win/main/{arch}/Docker%20Desktop%20Installer.exe"
                );
                let installer_path = std::env::temp_dir().join("DockerDesktopInstaller.exe");
                output::print_step(
                    "winget not found — downloading official Docker Desktop installer...",
                );
                let client = reqwest::Client::builder()
                    .timeout(std::time::Duration::from_secs(300))
                    .build()?;
                let bytes = client
                    .get(&installer_url)
                    .send()
                    .await
                    .and_then(|r| r.error_for_status())
                    .context("Failed to download Docker Desktop Installer. Install manually from https://docs.docker.com/desktop/install/windows-install/ (requires Windows 10/11 64-bit + WSL 2).")?
                    .bytes()
                    .await?;
                std::fs::write(&installer_path, &bytes)
                    .context("Failed to save Docker Desktop Installer")?;

                output::print_step("Launching Docker Desktop Installer...");
                let status = Command::new(&installer_path)
                    .arg("install")
                    .status()
                    .context("Failed to launch Docker Desktop Installer")?;
                if !status.success() {
                    return Err(anyhow!(
                        "Docker Desktop installation did not complete. Ensure WSL 2 is enabled (`wsl --install`) and see https://docs.docker.com/desktop/install/windows-install/."
                    ));
                }
            }
            output::print_success("Docker Desktop installed.");
        }

        #[cfg(target_os = "linux")]
        {
            output::print_step("Installing Docker Engine via get.docker.com...");
            let status = Command::new("sh")
                .args(["-c", "curl -fsSL https://get.docker.com | sh"])
                .status()
                .context("Failed to run Docker install script")?;
            if !status.success() {
                return Err(anyhow!(
                    "Docker installation failed. Install Docker Engine manually and re-run `orbis`."
                ));
            }
            output::print_success("Docker Engine installed.");
        }

        #[cfg(target_os = "macos")]
        {
            output::print_step("Installing Docker Desktop via Homebrew...");
            let status = Command::new("brew")
                .args(["install", "--cask", "docker"])
                .status()
                .context("Failed to run `brew install --cask docker`")?;
            if !status.success() {
                return Err(anyhow!("Docker Desktop installation failed."));
            }
        }
    }

    if !is_docker_available() {
        let diag = Command::new("docker")
            .args(["info", "--format", "{{.ServerVersion}}"])
            .output();
        if let Ok(out) = diag {
            let err = String::from_utf8_lossy(&out.stderr).to_ascii_lowercase();
            if err.contains("permission denied") {
                return Err(anyhow!(
                    "Docker daemon is running, but your user lacks permission to access the Docker socket.\nRun: sudo usermod -aG docker $USER && newgrp docker (or run Orbis CLI with sudo)."
                ));
            }
        }
        output::print_warning("Docker is installed, but the Docker daemon is not running.");
        let start_now =
            prompts::prompt_confirm("Start Docker now and wait until it is ready?", true)?;
        if !start_now {
            return Ok(false);
        }

        #[cfg(target_os = "windows")]
        {
            let mut started = false;
            let mut candidates = Vec::new();
            if let Ok(pf) = std::env::var("ProgramFiles") {
                candidates.push(
                    std::path::PathBuf::from(pf)
                        .join("Docker")
                        .join("Docker")
                        .join("Docker Desktop.exe"),
                );
            }
            if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
                candidates.push(
                    std::path::PathBuf::from(local_app_data)
                        .join("Docker")
                        .join("Docker")
                        .join("Docker Desktop.exe"),
                );
            }
            for exe in candidates {
                if exe.exists() {
                    let _ = Command::new(&exe).spawn();
                    started = true;
                    break;
                }
            }
            if !started {
                output::print_info("Please launch Docker Desktop from the Start Menu.");
            }
        }

        #[cfg(target_os = "linux")]
        {
            let _ = Command::new("systemctl").args(["start", "docker"]).status();
        }

        #[cfg(target_os = "macos")]
        {
            let _ = Command::new("open").args(["-a", "Docker"]).status();
        }

        output::print_progress_pending("Waiting for Docker daemon to become ready (up to 60s)...");
        for _ in 0..30 {
            std::thread::sleep(std::time::Duration::from_secs(2));
            if is_docker_available() {
                output::print_progress_ok("Docker daemon is ready");
                return Ok(true);
            }
        }

        return Err(anyhow!(
            "Docker daemon did not become ready in time. Please finish starting Docker and try again."
        ));
    }

    Ok(true)
}

fn run_docker(args: &[&str]) -> Result<String> {
    let out = Command::new("docker")
        .args(args)
        .output()
        .with_context(|| format!("Failed to execute `docker {}`", args.join(" ")))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        return Err(anyhow!(
            "docker {} failed: {}{}",
            args.first().copied().unwrap_or_default(),
            stderr.trim(),
            if stdout.trim().is_empty() {
                ""
            } else {
                stdout.trim()
            }
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn ensure_volume(name: &str) -> Result<()> {
    run_docker(&["volume", "create", name])?;
    Ok(())
}

pub fn ensure_network(name: &str) -> Result<()> {
    let exists = Command::new("docker")
        .args(["network", "inspect", name])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !exists {
        run_docker(&["network", "create", name])?;
    }
    Ok(())
}

pub fn container_exists(name: &str) -> bool {
    Command::new("docker")
        .args(["container", "inspect", name])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn container_running(name: &str) -> bool {
    run_docker(&["inspect", "-f", "{{.State.Running}}", name])
        .map(|s| s == "true")
        .unwrap_or(false)
}

/// Ensures a managed PostgreSQL container is running and ready to accept connections.
pub fn ensure_postgres_container(
    container: &str,
    network: &str,
    image: &str,
    user: &str,
    password: &str,
    db_name: &str,
    port: u16,
) -> Result<()> {
    ensure_volume(POSTGRES_VOLUME)?;
    ensure_network(network)?;

    if !container_exists(container) {
        let port_map = format!("127.0.0.1:{port}:5432");
        let vol_map = format!("{POSTGRES_VOLUME}:/var/lib/postgresql/data");
        let env_user = format!("POSTGRES_USER={user}");
        let env_pass = format!("POSTGRES_PASSWORD={password}");
        let env_db = format!("POSTGRES_DB={db_name}");
        run_docker(&[
            "run",
            "-d",
            "--name",
            container,
            "--network",
            network,
            "--restart",
            "unless-stopped",
            "-p",
            &port_map,
            "-v",
            &vol_map,
            "-e",
            &env_user,
            "-e",
            &env_pass,
            "-e",
            &env_db,
            image,
        ])?;
    } else if !container_running(container) {
        run_docker(&["start", container])?;
    }

    // Wait briefly until pg_isready succeeds
    for _ in 0..20 {
        let ready = Command::new("docker")
            .args(["exec", container, "pg_isready", "-U", user, "-d", db_name])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ready {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }

    Err(anyhow!(
        "PostgreSQL container '{container}' did not become ready in time"
    ))
}

/// Writes a host file into a Docker volume at `mount_dir/filename` with `10001:10001` ownership
/// in a single container invocation (no temporary containers).
pub fn write_file_to_volume(
    volume: &str,
    mount_dir: &str,
    local_file: &Path,
    filename: &str,
    image: &str,
) -> Result<()> {
    ensure_image(image)?;
    ensure_volume(volume)?;
    let bytes = std::fs::read(local_file)
        .with_context(|| format!("Failed to read {}", local_file.display()))?;
    let vol_map = format!("{volume}:{mount_dir}");
    let target_file = format!("{mount_dir}/{filename}");
    let mode_cmd = if filename.ends_with(".key")
        || filename.starts_with('.')
        || filename == "license_snapshot.json"
    {
        format!(" && chmod 600 '{target_file}'")
    } else {
        String::new()
    };
    let script = format!(
        "mkdir -p \"$(dirname '{target_file}')\" && chown 10001:10001 \"$(dirname '{target_file}')\" && cat > '{target_file}' && chown 10001:10001 '{target_file}'{mode_cmd}"
    );

    let mut child = Command::new("docker")
        .args([
            "run",
            "--rm",
            "-i",
            "--user",
            "0",
            "--entrypoint",
            "sh",
            "-v",
            &vol_map,
            image,
            "-c",
            &script,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .context("Failed to spawn docker run for volume write")?;

    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        stdin.write_all(&bytes)?;
    }

    let out = child.wait_with_output()?;
    if !out.status.success() {
        return Err(anyhow!(
            "Failed writing {target_file} to volume {volume}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

/// Reads a file from a Docker volume into a host path in a single container invocation;
/// returns `Ok(false)` if the file does not exist.
pub fn copy_file_from_volume(
    volume: &str,
    mount_dir: &str,
    filename: &str,
    dest_file: &Path,
    image: &str,
) -> Result<bool> {
    let vol_map = format!("{volume}:{mount_dir}");
    let src_file = format!("{mount_dir}/{filename}");
    let script = format!("[ -f '{src_file}' ] && cat '{src_file}'");

    let out = Command::new("docker")
        .args([
            "run",
            "--rm",
            "--user",
            "0",
            "--entrypoint",
            "sh",
            "-v",
            &vol_map,
            image,
            "-c",
            &script,
        ])
        .output()
        .context("Failed to run docker for volume read")?;

    if !out.status.success() {
        return Ok(false);
    }
    std::fs::write(dest_file, &out.stdout)?;
    Ok(true)
}

pub fn run_migrations(image: &str, network: &str) -> Result<()> {
    ensure_network(network)?;
    let cfg_vol = format!("{CONFIG_VOLUME}:/etc/orbis");
    let lic_vol = format!("{LICENSE_VOLUME}:/var/lib/orbis/license");

    let status = Command::new("docker")
        .args([
            "run",
            "--rm",
            "--network",
            network,
            "-v",
            &cfg_vol,
            "-v",
            &lic_vol,
            "-e",
            "ORBIS_SERVER_CONFIG_FILE=/etc/orbis/server.json",
            "-e",
            "ORBIS_LICENSE_DATA_DIR=/var/lib/orbis/license",
            image,
            "migrate",
        ])
        .status()
        .context("Failed to run docker migrate")?;

    if !status.success() {
        return Err(anyhow!("Database migration failed inside Docker"));
    }
    Ok(())
}

fn container_runtime_matches(
    container: &str,
    tls: Option<&orbis_infra::config::TlsConfig>,
    live_cfg: Option<(&str, &str)>,
    expect_host_network: bool,
) -> bool {
    let Ok(out) = Command::new("docker")
        .args([
            "inspect",
            "-f",
            "{{.HostConfig.NetworkMode}}|{{range .Config.Env}}{{println .}}{{end}}",
            container,
        ])
        .output()
    else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let full_str = String::from_utf8_lossy(&out.stdout);
    let mut parts = full_str.splitn(2, '|');
    let network_mode = parts.next().unwrap_or("").trim();
    if expect_host_network && network_mode != "host" {
        return false;
    }
    let env_str = parts.next().unwrap_or("");
    let has_tls_true = env_str.lines().any(|l| l == "TLS_ENABLED=true");
    let tls_ok = match tls {
        Some(cfg) => {
            if !has_tls_true {
                false
            } else if let Some(fp) = &cfg.fingerprint {
                let expected = format!("TLS_FINGERPRINT={fp}");
                env_str.lines().any(|l| l == expected)
            } else {
                true
            }
        }
        None => !has_tls_true,
    };
    if !tls_ok {
        return false;
    }
    match live_cfg {
        Some((url, key)) => {
            env_str.lines().any(|l| l == format!("LIVEKIT_URL={url}"))
                && env_str
                    .lines()
                    .any(|l| l == format!("LIVEKIT_API_KEY={key}"))
        }
        None => !env_str.lines().any(|l| l.starts_with("LIVEKIT_URL=")),
    }
}

pub fn start_or_recreate_api(
    container: &str,
    image: &str,
    network: &str,
    bind_host: &str,
    port: u16,
    recreate: bool,
) -> Result<()> {
    ensure_image(image)?;
    ensure_volume(CONFIG_VOLUME)?;
    ensure_volume(LICENSE_VOLUME)?;
    ensure_network(network)?;

    let tls = crate::core::tls::resolve_cli_tls_config();
    let live_cfg = crate::core::config::CliState::load().and_then(|s| {
        if s.live_enabled && !s.live_api_key.is_empty() && !s.live_api_secret.is_empty() {
            Some((s.livekit_client_url(), s.live_api_key, s.live_api_secret))
        } else {
            None
        }
    });
    let use_host_network = cfg!(target_os = "linux") && bind_host == "0.0.0.0";
    let live_ref = live_cfg.as_ref().map(|(u, k, _)| (u.as_str(), k.as_str()));
    let should_recreate = recreate
        || (container_exists(container)
            && !container_runtime_matches(container, tls.as_ref(), live_ref, use_host_network));

    if should_recreate && container_exists(container) {
        let _ = run_docker(&["rm", "-f", container]);
    }

    if !container_exists(container) {
        let cfg_vol = format!("{CONFIG_VOLUME}:/etc/orbis");
        let lic_vol = format!("{LICENSE_VOLUME}:/var/lib/orbis/license");
        let container_port = if use_host_network { port } else { 3000 };

        let mut args = vec![
            "run".to_string(),
            "-d".to_string(),
            "--name".to_string(),
            container.to_string(),
            "--network".to_string(),
            if use_host_network {
                "host".to_string()
            } else {
                network.to_string()
            },
            "--restart".to_string(),
            "unless-stopped".to_string(),
            "--add-host".to_string(),
            "host.docker.internal:host-gateway".to_string(),
        ];

        if use_host_network {
            args.extend([
                "--add-host".to_string(),
                "orbis-postgres:127.0.0.1".to_string(),
                "--add-host".to_string(),
                "orbis-livekit:127.0.0.1".to_string(),
            ]);
        } else {
            args.extend(["-p".to_string(), format!("{bind_host}:{port}:3000")]);
        }

        args.extend([
            "-v".to_string(),
            cfg_vol,
            "-v".to_string(),
            lic_vol,
            "-e".to_string(),
            "BIND_HOST=0.0.0.0".to_string(),
            "-e".to_string(),
            format!("PORT={container_port}"),
            "-e".to_string(),
            "ORBIS_ENV=production".to_string(),
            "-e".to_string(),
            "APP_ENV=production".to_string(),
            "-e".to_string(),
            "ORBIS_SERVER_CONFIG_FILE=/etc/orbis/server.json".to_string(),
            "-e".to_string(),
            "ORBIS_LICENSE_DATA_DIR=/var/lib/orbis/license".to_string(),
        ]);

        if let Some(domain) = crate::core::config::CliState::load().and_then(|s| s.tls_domain) {
            args.extend(["-e".to_string(), format!("ORBIS_PUBLIC_HOST={domain}")]);
        }

        if let Some(tls_cfg) = tls {
            write_file_to_volume(
                CONFIG_VOLUME,
                "/etc/orbis",
                &tls_cfg.cert_path,
                "certs/server.crt",
                image,
            )?;
            write_file_to_volume(
                CONFIG_VOLUME,
                "/etc/orbis",
                &tls_cfg.key_path,
                "certs/server.key",
                image,
            )?;
            args.extend([
                "-e".to_string(),
                "TLS_ENABLED=true".to_string(),
                "-e".to_string(),
                "TLS_CERT_PATH=/etc/orbis/certs/server.crt".to_string(),
                "-e".to_string(),
                "TLS_KEY_PATH=/etc/orbis/certs/server.key".to_string(),
            ]);
            if let Some(fp) = tls_cfg.fingerprint {
                args.extend(["-e".to_string(), format!("TLS_FINGERPRINT={fp}")]);
            }
        } else {
            args.extend(["-e".to_string(), "TLS_ENABLED=false".to_string()]);
        }

        if let Some((lk_url, lk_key, lk_secret)) = live_cfg {
            args.extend([
                "-e".to_string(),
                format!("LIVEKIT_URL={lk_url}"),
                "-e".to_string(),
                format!("LIVEKIT_API_KEY={lk_key}"),
                "-e".to_string(),
                format!("LIVEKIT_API_SECRET={lk_secret}"),
            ]);
        }

        args.push(image.to_string());
        let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
        run_docker(&arg_refs)?;
    } else if !container_running(container) {
        run_docker(&["start", container])?;
    } else {
        run_docker(&["restart", container])?;
    }
    Ok(())
}

pub fn stop_api(container: &str) -> Result<()> {
    if container_running(container) {
        run_docker(&["stop", container])?;
    }
    Ok(())
}

pub fn restart_api(container: &str) -> Result<()> {
    if container_exists(container) {
        run_docker(&["restart", container])?;
    }
    Ok(())
}

pub fn tail_logs(container: &str, lines: u32) -> Result<()> {
    let n = lines.to_string();
    Command::new("docker")
        .args(["logs", "--tail", &n, "-f", container])
        .status()
        .context("Failed to stream docker logs")?;
    Ok(())
}

pub fn pull_image(image: &str) -> Result<()> {
    let status = Command::new("docker")
        .args(["pull", image])
        .status()
        .context("Failed to pull docker image")?;
    if !status.success() {
        return Err(anyhow!("Failed to pull image {image}"));
    }
    Ok(())
}

pub fn image_exists(image: &str) -> bool {
    Command::new("docker")
        .args(["image", "inspect", image])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Ensures `image` is available locally, streaming `docker pull` progress if missing.
pub fn ensure_image(image: &str) -> Result<()> {
    if !image_exists(image) {
        pull_image(image)?;
    }
    Ok(())
}

pub fn start_or_recreate_web(
    container: &str,
    image: &str,
    network: &str,
    bind_host: &str,
    port: u16,
    api_upstream: &str,
    recreate: bool,
) -> Result<()> {
    ensure_network(network)?;

    if recreate && container_exists(container) {
        let _ = run_docker(&["rm", "-f", container]);
    }

    if !container_exists(container) {
        let port_map = format!("{bind_host}:{port}:80");
        let upstream_env = format!("ORBIS_API_UPSTREAM={api_upstream}");
        run_docker(&[
            "run",
            "-d",
            "--name",
            container,
            "--network",
            network,
            "--restart",
            "unless-stopped",
            "--add-host",
            "host.docker.internal:host-gateway",
            "-p",
            &port_map,
            "-e",
            &upstream_env,
            image,
        ])?;
    } else if !container_running(container) {
        run_docker(&["start", container])?;
    } else {
        run_docker(&["restart", container])?;
    }
    Ok(())
}

pub fn stop_web(container: &str) -> Result<()> {
    if container_running(container) {
        run_docker(&["stop", container])?;
    }
    Ok(())
}

pub fn restart_web(container: &str) -> Result<()> {
    if container_exists(container) {
        run_docker(&["restart", container])?;
    }
    Ok(())
}

pub fn start_livekit(
    container: &str,
    image: &str,
    port: u16,
    api_key: &str,
    api_secret: &str,
) -> Result<()> {
    if container_running(container) {
        return Ok(());
    }
    if container_exists(container) {
        run_docker(&["rm", "-f", container])?;
    }
    let keys_env = format!("LIVEKIT_KEYS={api_key}: {api_secret}");
    if cfg!(target_os = "linux") {
        // Host networking allows LiveKit SFU to advertise the host's real LAN IP
        // and bind WebRTC UDP/ICE ports directly without Docker NAT/bridge drops.
        run_docker(&[
            "run",
            "-d",
            "--name",
            container,
            "--restart",
            "unless-stopped",
            "--network",
            "host",
            "-e",
            &keys_env,
            image,
            "--dev",
            "--bind",
            "0.0.0.0",
        ])?;
    } else {
        let port_map = format!("{port}:7880");
        run_docker(&[
            "run",
            "-d",
            "--name",
            container,
            "--restart",
            "unless-stopped",
            "-p",
            &port_map,
            "-p",
            "7881:7881/tcp",
            "-p",
            "7882:7882/udp",
            "-e",
            &keys_env,
            image,
        ])?;
    }
    Ok(())
}

pub fn stop_livekit(container: &str) -> Result<()> {
    stop_web(container)
}

pub fn restart_livekit(container: &str) -> Result<()> {
    restart_web(container)
}
