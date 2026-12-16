use anyhow::{Result, anyhow};
use colored::*;
use std::path::PathBuf;

use crate::core::config::{
    CliState, DEFAULT_API_IMAGE, DEFAULT_API_PORT, DEFAULT_POSTGRES_IMAGE, DEFAULT_WEB_IMAGE,
    DEFAULT_WEB_PORT, DbProvider, DeployTarget, default_sqlite_url, discover_existing_sqlite_dbs,
    ensure_server_config_file, find_server_binary, sqlite_url_for_path,
};
use crate::core::{database, docker, license, r2};
use crate::ui::{output, prompts};

const TOTAL_PHASES: u8 = 5;

pub async fn execute() -> Result<()> {
    println!(
        "\n  Welcome to the {}. Let's configure your Orbis environment.\n",
        "Orbis Setup Wizard"
            .truecolor(
                output::COLOR_PURPLE.0,
                output::COLOR_PURPLE.1,
                output::COLOR_PURPLE.2
            )
            .bold()
    );

    let mut state = CliState::load().unwrap_or_default();

    // ── Phase 1: Deployment Target ────────────────────────────────────
    output::print_phase_header(1, TOTAL_PHASES, "Deployment Target");

    let docker_ok = docker::is_docker_available();
    let target_options = if docker_ok {
        vec![
            "1. Docker Container (Recommended for Server / Production)",
            "2. Native Host (Local Binary)",
        ]
    } else {
        output::print_warning("Docker daemon not detected.");
        vec![
            "1. Docker Container (Will install / start Docker if needed)",
            "2. Native Host (Downloads `orbis-server` binary if available)",
        ]
    };

    let target_choice = prompts::prompt_select("Select deployment target:", target_options)?;
    state.target = if target_choice.starts_with("1.") {
        if !docker::is_docker_available() && !docker::ensure_docker_ready_interactive().await? {
            return Err(anyhow!(
                "Docker is required for Docker deployment. Re-run `orbis init` to choose Native Host or install Docker."
            ));
        }
        DeployTarget::Docker
    } else {
        if find_server_binary().is_none() {
            output::print_warning("`orbis-server` binary was not found locally.");
            if prompts::prompt_confirm("Download `orbis-server` from Orbis R2 Releases now?", true)?
            {
                if r2::download_and_install_server_binary().await?.is_none() {
                    output::print_warning(
                        "No native `orbis-server` binary is published for this OS in the latest release.",
                    );
                    if prompts::prompt_confirm(
                        "Switch to Docker deployment instead (will install/start Docker if needed)?",
                        true,
                    )? {
                        if !docker::ensure_docker_ready_interactive().await? {
                            return Err(anyhow!("Docker setup cancelled."));
                        }
                        DeployTarget::Docker
                    } else {
                        DeployTarget::Native
                    }
                } else {
                    DeployTarget::Native
                }
            } else {
                DeployTarget::Native
            }
        } else {
            DeployTarget::Native
        }
    };

    let port_str = prompts::prompt_text_with_default("API Port:", &state.api_port.to_string())?;
    state.api_port = port_str.parse::<u16>().unwrap_or(DEFAULT_API_PORT);

    let net_choice = prompts::prompt_select(
        "Who should be able to connect to the Orbis API?",
        vec![
            "2. Network / LAN & Mobile / Internet (0.0.0.0 — Recommended for Desktop + Mobile)",
            "1. Local machine only (127.0.0.1)",
        ],
    )?;
    state.bind_host = if net_choice.starts_with("2.") {
        "0.0.0.0".to_string()
    } else {
        "127.0.0.1".to_string()
    };

    if state.target == DeployTarget::Docker {
        let default_img = if state.api_image.is_empty() {
            DEFAULT_API_IMAGE
        } else {
            &state.api_image
        };
        state.api_image =
            prompts::prompt_text_with_default("Orbis API Docker Image:", default_img)?;
    }

    let enable_web = prompts::prompt_confirm(
        "Enable Orbis Web UI on Docker (access from any browser on this PC or LAN)?",
        state.web_enabled || state.bind_host == "0.0.0.0",
    )?;
    state.web_enabled = enable_web;
    if enable_web {
        let web_port_str =
            prompts::prompt_text_with_default("Web UI Port:", &state.web_port.to_string())?;
        state.web_port = web_port_str.parse::<u16>().unwrap_or(DEFAULT_WEB_PORT);
        let default_web_img = if state.web_image.is_empty() {
            DEFAULT_WEB_IMAGE
        } else {
            &state.web_image
        };
        state.web_image =
            prompts::prompt_text_with_default("Orbis Web UI Docker Image:", default_web_img)?;
    }

    // ── Phase 2: Database Selection ───────────────────────────────────
    output::print_phase_header(2, TOTAL_PHASES, "Database Provider");

    let db_options = match state.target {
        DeployTarget::Docker => vec![
            "1. Managed PostgreSQL (Auto-create Docker container)",
            "2. External PostgreSQL (Existing server / host PostgreSQL)",
            "3. SQLite (Local file — single-node only)",
        ],
        DeployTarget::Native => vec![
            "2. External PostgreSQL (Existing server / host PostgreSQL)",
            "3. SQLite (Recommended for local standalone host)",
            "1. Managed PostgreSQL (Create Docker container)",
        ],
    };

    let db_choice = prompts::prompt_select("Select database engine:", db_options)?;

    if db_choice.starts_with("1.") {
        if !docker::is_docker_available() && !docker::ensure_docker_ready_interactive().await? {
            return Err(anyhow!("Docker is required for Managed PostgreSQL."));
        }
        state.db_provider = DbProvider::DockerPostgres;
        let pg_db = prompts::prompt_text_with_default("PostgreSQL Database Name:", "orbis")?;
        let pg_user = prompts::prompt_text_with_default("PostgreSQL Username:", "orbis")?;
        let pg_pass = prompts::prompt_text_with_default("PostgreSQL Password:", "orbis_pass_123")?;
        let pg_port_str = prompts::prompt_text_with_default("PostgreSQL Host Port:", "5432")?;
        let pg_port = pg_port_str.parse::<u16>().unwrap_or(5432);

        output::print_progress_pending("Starting managed PostgreSQL container...");
        docker::ensure_postgres_container(
            &state.postgres_container,
            &state.docker_network,
            DEFAULT_POSTGRES_IMAGE,
            &pg_user,
            &pg_pass,
            &pg_db,
            pg_port,
        )?;
        state.database_url = format!("postgres://{pg_user}:{pg_pass}@127.0.0.1:{pg_port}/{pg_db}");
        output::print_progress_ok("Managed PostgreSQL container is ready");
    } else if db_choice.starts_with("2.") {
        state.db_provider = DbProvider::ExternalPostgres;
        loop {
            let url = prompts::prompt_text_with_default(
                "PostgreSQL Connection String:",
                if state.database_url.starts_with("postgres") {
                    &state.database_url
                } else {
                    "postgres://orbis:orbis_pass_123@localhost:5432/orbis"
                },
            )?;
            output::print_progress_pending("Testing database connectivity...");
            let test_url = url
                .replace("host.docker.internal", "127.0.0.1")
                .trim()
                .to_string();
            match database::test_connection(&test_url).await {
                Ok(()) => {
                    state.database_url = url.trim().to_string();
                    output::print_progress_ok("PostgreSQL connection verified");
                    break;
                }
                Err(e) => {
                    output::print_error(&format!("Connection failed: {e}"));
                    if !prompts::prompt_confirm("Retry with another connection string?", true)? {
                        return Err(e);
                    }
                }
            }
        }
    } else {
        state.db_provider = DbProvider::Sqlite;
        if state.target == DeployTarget::Docker {
            output::print_warning(
                "SQLite is not shared across containers; PostgreSQL is recommended for Docker.",
            );
        }
        let discovered = discover_existing_sqlite_dbs();
        if discovered.is_empty() {
            state.database_url = default_sqlite_url();
        } else {
            let mut options: Vec<String> = discovered
                .iter()
                .map(|p| format!("Use existing DB: {}", p.display()))
                .collect();
            let create_opt = format!(
                "Use default CLI DB: {}",
                CliState::state_dir().join("orbis.db").display()
            );
            let custom_opt = "Specify a custom SQLite .db file path...".to_string();
            options.push(create_opt.clone());
            options.push(custom_opt.clone());

            let option_refs: Vec<&str> = options.iter().map(String::as_str).collect();
            let choice = prompts::prompt_select("Select SQLite database file:", option_refs)?;
            if choice == custom_opt.as_str() {
                let raw = prompts::prompt_text_with_default(
                    "SQLite file path:",
                    &CliState::state_dir().join("orbis.db").display().to_string(),
                )?;
                state.database_url = sqlite_url_for_path(&PathBuf::from(raw.trim()));
            } else if choice == create_opt.as_str() {
                state.database_url = default_sqlite_url();
            } else if let Some(idx) = discovered
                .iter()
                .position(|p| format!("Use existing DB: {}", p.display()) == choice)
            {
                state.database_url = sqlite_url_for_path(&discovered[idx]);
            } else {
                state.database_url = default_sqlite_url();
            }
        }
        output::print_progress_ok(&format!("SQLite configured: {}", state.database_url));
    }

    // ── Phase 3: Server Config & Schema Migrations ────────────────────
    output::print_phase_header(3, TOTAL_PHASES, "Server Config & Migrations");

    match state.target {
        DeployTarget::Docker => {
            if !docker::image_exists(&state.api_image) {
                output::print_progress_pending(&format!(
                    "Pulling Orbis API image ({})...",
                    state.api_image
                ));
                docker::pull_image(&state.api_image)?;
                output::print_progress_ok("Orbis API image ready");
            }

            let staging_cfg = CliState::state_dir().join("server.json");
            let container_db_url = state.container_database_url();
            ensure_server_config_file(&staging_cfg, &container_db_url)?;

            output::print_progress_pending("Writing server.json to Docker config volume...");
            docker::write_file_to_volume(
                docker::CONFIG_VOLUME,
                "/etc/orbis",
                &staging_cfg,
                "server.json",
                &state.api_image,
            )?;
            output::print_progress_ok("server.json persisted with 10001:10001 permissions");

            output::print_progress_pending("Running database migrations inside Docker...");
            docker::run_migrations(&state.api_image, &state.docker_network)?;
            output::print_progress_ok("Database schema is up to date");
        }
        DeployTarget::Native => {
            let cfg_path = crate::core::config::effective_server_config_path();
            ensure_server_config_file(&cfg_path, &state.database_url)?;
            output::print_progress_ok(&format!("Saved server config at {}", cfg_path.display()));

            output::print_progress_pending("Running database migrations...");
            database::run_migrations(&state.host_database_url()).await?;
            output::print_progress_ok("Database schema is up to date");
        }
    }

    state.save()?;

    // ── Phase 4: License Provisioning ─────────────────────────────────
    output::print_phase_header(4, TOTAL_PHASES, "License Provisioning");

    let current_lic = license::get_status(&state).await.ok();
    if let Some(ref dto) = current_lic
        && dto.is_operational
    {
        output::print_progress_ok(&format!(
            "Active license detected ({} — {:?})",
            dto.plan_name.as_deref().unwrap_or("Licensed"),
            dto.state
        ));
    } else {
        let mut lic_options = vec![
            "1. Import existing license_snapshot.json",
            "2. Activate with Product Key",
            "3. Skip for now (configure later via `orbis license`)",
        ];
        if let Some(detected) = detect_desktop_license_snapshot() {
            output::print_info(&format!(
                "Found Desktop license snapshot: {}",
                detected.display()
            ));
            lic_options.insert(0, "0. Import detected Desktop license_snapshot.json");
        }

        let lic_choice =
            prompts::prompt_select("How would you like to configure the license?", lic_options)?;
        if lic_choice.starts_with("0.") {
            if let Some(detected) = detect_desktop_license_snapshot() {
                let dto = license::import_snapshot_file(&state, &detected).await?;
                output::print_progress_ok(&format!("License imported (state: {:?})", dto.state));
            }
        } else if lic_choice.starts_with("1.") {
            let path_str = prompts::prompt_text("Path to license_snapshot.json:")?;
            let path = PathBuf::from(path_str.trim().trim_matches('"'));
            let dto = license::import_snapshot_file(&state, &path).await?;
            output::print_progress_ok(&format!("License imported (state: {:?})", dto.state));
        } else if lic_choice.starts_with("2.") {
            let key = prompts::prompt_text("Enter Product Key:")?;
            let org_id_str = prompts::prompt_text_with_default(
                "Organization UUID (leave blank for nil/pending):",
                &uuid::Uuid::nil().to_string(),
            )?;
            let org_id =
                uuid::Uuid::parse_str(org_id_str.trim()).unwrap_or_else(|_| uuid::Uuid::nil());
            let dto = license::activate_key(&state, key.trim(), org_id, None).await?;
            output::print_progress_ok(&format!("License activated (state: {:?})", dto.state));
        } else {
            output::print_info("Skipped license setup. Run `orbis license` anytime to configure.");
        }
    }

    // ── Phase 5: Start API, Auto-Start, Desktop Link & Summary ────────
    output::print_phase_header(5, TOTAL_PHASES, "Start & Verify API");

    if state.target == DeployTarget::Native {
        let enable_autostart = prompts::prompt_confirm(
            "Enable automatic API startup when this computer boots?",
            true,
        )?;
        if enable_autostart {
            if let Err(err) = crate::commands::start::install_native_autostart(&state) {
                output::print_warning(&format!("Could not install auto-start service: {err}"));
                crate::commands::start::start_api_only(&state).await?;
            } else {
                crate::commands::start::start_api_only(&state).await?;
            }
        } else {
            crate::commands::start::start_api_only(&state).await?;
        }
    } else {
        output::print_info(
            "Docker containers are configured with `--restart unless-stopped` for automatic startup on boot.",
        );
        crate::commands::start::start_api_only(&state).await?;
    }

    if state.web_enabled {
        if let Err(err) = crate::commands::start::start_web_ui(&state, false).await {
            output::print_warning(&format!("Could not start Orbis Web UI container: {err}"));
            output::print_info(
                "You can retry or build it later via `orbis web enable` or `orbis web build`.",
            );
        }
    }

    let link_desktop = prompts::prompt_confirm(
        "Automatically link Orbis Desktop on this machine to this API?",
        true,
    )?;
    if link_desktop {
        match crate::core::config::link_desktop_to_api(&state.api_base_url()) {
            Ok(paths) => {
                for p in paths {
                    output::print_progress_ok(&format!(
                        "Linked Orbis Desktop config: {}",
                        p.display()
                    ));
                }
            }
            Err(err) => output::print_warning(&format!("Could not link Orbis Desktop: {err}")),
        }
    }

    crate::commands::start::print_api_guide(&state);

    Ok(())
}

fn detect_desktop_license_snapshot() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    if let Ok(appdata) = std::env::var("APPDATA") {
        for folder in ["com.mulverse.orbis.dev", "com.mulverse.orbis"] {
            let candidate = PathBuf::from(&appdata)
                .join(folder)
                .join("license_snapshot.json");
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    None
}
