use anyhow::Result;
use clap::{Parser, Subcommand};

pub mod commands;
pub mod core;
pub mod ui;

#[derive(Parser)]
#[command(name = "orbis")]
#[command(
    about = "Orbis Management CLI",
    long_about = "Unified CLI for deploying, licensing, and managing the Orbis Educational System."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand, Clone)]
pub enum Commands {
    /// Guided setup for Docker or Native host, database, migrations, and license
    Init,
    /// Start the Orbis API server
    Start,
    /// Stop the Orbis API server
    Stop,
    /// Restart the Orbis API server
    Restart,
    /// Stream API server logs
    Logs {
        #[arg(short, long, default_value_t = 100)]
        lines: u32,
    },
    /// Pull latest API image, run migrations, and restart container
    Upgrade {
        #[arg(long)]
        image: Option<String>,
    },
    /// Manage Orbis license (status, import, activate, refresh, deactivate)
    License {
        #[command(subcommand)]
        action: Option<commands::license::LicenseCommand>,
    },
    /// Manage Orbis Web UI on Docker (enable, disable, start, stop, restart, upgrade, status)
    Web {
        #[command(subcommand)]
        action: Option<commands::start::WebCommand>,
    },
    /// Manage Self-Hosted LiveKit SFU Sidecar on Docker (enable, disable, start, stop, restart, status)
    Live {
        #[command(subcommand)]
        action: Option<commands::start::LiveCommand>,
    },
    /// Provision and manage trusted Let's Encrypt HTTPS (TLS) certificates
    Tls {
        #[command(subcommand)]
        action: Option<commands::tls::TlsCommand>,
    },
    /// Show API URLs, endpoints, LAN/Mobile connection guide, and Desktop link status
    Info,
    /// Run comprehensive diagnostics on API, database, and license
    Doctor,
    /// List modular Orbis components and entitlement identifiers
    Modules,
    /// Backup the configured database (PostgreSQL or SQLite)
    Backup,
    /// Restore the configured database from a backup file
    Restore { file: std::path::PathBuf },
    /// Update Orbis CLI itself to the latest release from R2
    SelfUpdate,
    /// Reset an administrator password (requires physical/SSH access to the server)
    ResetPassword {
        /// Email of the admin account to reset (interactive selection if omitted)
        #[arg(long)]
        email: Option<String>,
        /// Generate a random secure password instead of prompting interactively
        #[arg(long)]
        generate: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
enum MenuChoice {
    Init,
    Start,
    Stop,
    Restart,
    Logs,
    Info,
    Upgrade,
    License,
    Doctor,
    Backup,
    Restore,
    Web,
    Live,
    Tls,
    LaunchDesktop,
    ResetPassword,
    Modules,
    SelfUpdate,
    Exit,
}

struct MenuItem {
    label: String,
    choice: MenuChoice,
}

async fn handle_command(command: &Commands) -> Result<()> {
    match command {
        Commands::Init => commands::init::execute().await,
        Commands::Start => commands::start::execute().await,
        Commands::Stop => commands::start::stop().await,
        Commands::Restart => commands::start::restart().await,
        Commands::Logs { lines } => commands::start::logs(*lines).await,
        Commands::Info => {
            let state = core::config::CliState::load().ok_or_else(|| {
                anyhow::anyhow!("Orbis is not configured yet. Run `orbis init` first.")
            })?;
            commands::start::print_api_guide(&state);
            Ok(())
        }
        Commands::Upgrade { image } => commands::start::upgrade(image.clone()).await,
        Commands::License { action } => commands::license::execute(action.clone()).await,
        Commands::Web { action } => commands::start::web(action.clone()).await,
        Commands::Live { action } => commands::start::live(action.clone()).await,
        Commands::Tls { action } => commands::tls::execute(action.clone()).await,
        Commands::Doctor => commands::doctor::execute().await,
        Commands::Modules => {
            print_modules_registry();
            Ok(())
        }
        Commands::Backup => commands::backup::execute().await,
        Commands::Restore { file } => commands::backup::restore(file).await,
        Commands::SelfUpdate => core::r2::self_update_cli().await,
        Commands::ResetPassword { email, generate } => {
            commands::reset_password::execute(email.clone(), *generate).await
        }
    }
}

fn build_menu(
    has_state: bool,
    status: &core::database::SystemStatus,
    available_update: Option<&str>,
) -> Vec<MenuItem> {
    let mut items = Vec::new();
    let mut idx = 1u32;
    let mut push = |label: &str, choice: MenuChoice| {
        items.push(MenuItem {
            label: format!("{}. {}", idx, label),
            choice,
        });
        idx += 1;
    };

    if has_state {
        push("Start API Server", MenuChoice::Start);
        push("Stop API Server", MenuChoice::Stop);
        push("Restart API Server", MenuChoice::Restart);
        push("Stream API Logs", MenuChoice::Logs);
        push("API Endpoints & Mobile Guide", MenuChoice::Info);
        push("Upgrade API & Web UI (Docker)", MenuChoice::Upgrade);
        push("Manage License", MenuChoice::License);
        push("Run Diagnostics (Doctor)", MenuChoice::Doctor);
        push("Backup Database", MenuChoice::Backup);
        push("Restore Database", MenuChoice::Restore);
        push("Manage Web UI (Docker)", MenuChoice::Web);
        push("Manage LiveKit SFU (Docker)", MenuChoice::Live);
        push("Trusted HTTPS / TLS (Let's Encrypt)", MenuChoice::Tls);
        push("Launch Desktop App", MenuChoice::LaunchDesktop);
        if status.has_admin {
            push("Reset Admin Password", MenuChoice::ResetPassword);
        }
        push("List Modules & Entitlements", MenuChoice::Modules);
        push("Reconfigure Environment (Init)", MenuChoice::Init);
    } else {
        push("Initialize Environment (Setup Wizard)", MenuChoice::Init);
        push("Run Diagnostics (Doctor)", MenuChoice::Doctor);
    }

    if let Some(ver) = available_update {
        push(
            &format!("Update Orbis CLI (v{ver} available)"),
            MenuChoice::SelfUpdate,
        );
    }
    push("Exit Console", MenuChoice::Exit);
    items
}

#[tokio::main]
async fn main() -> Result<()> {
    core::r2::cleanup_stale_old_binary();
    ui::output::init_terminal();
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();

    if let Some(ref command) = cli.command {
        if let Err(e) = handle_command(command).await {
            ui::output::print_error(&format!("Error: {e:#}"));
            std::process::exit(1);
        }
        return Ok(());
    }

    let available_update = core::r2::check_cli_update().await;

    loop {
        let has_state = core::config::CliState::load().is_some();
        let status = core::database::get_full_status().await;
        ui::output::print_banner(
            status.db_exists,
            status.is_setup_complete(),
            available_update.as_deref(),
        );

        let menu = build_menu(has_state, &status, available_update.as_deref());
        let labels: Vec<&str> = menu.iter().map(|m| m.label.as_str()).collect();
        let Ok(selection) = ui::prompts::prompt_select("Select an action:", labels) else {
            break;
        };
        let selection = selection.to_string();

        let Some(item) = menu.into_iter().find(|m| m.label == selection) else {
            break;
        };

        let res = match item.choice {
            MenuChoice::Init => commands::init::execute().await,
            MenuChoice::Start => commands::start::execute().await,
            MenuChoice::Stop => commands::start::stop().await,
            MenuChoice::Restart => commands::start::restart().await,
            MenuChoice::Logs => commands::start::logs(100).await,
            MenuChoice::Info => {
                if let Some(state) = core::config::CliState::load() {
                    commands::start::print_api_guide(&state);
                }
                Ok(())
            }
            MenuChoice::Upgrade => commands::start::upgrade_interactive().await,
            MenuChoice::License => commands::license::execute(None).await,
            MenuChoice::Doctor => commands::doctor::execute().await,
            MenuChoice::Backup => commands::backup::execute().await,
            MenuChoice::Restore => {
                let path = ui::prompts::prompt_text("Path to backup file:")?;
                commands::backup::restore(&std::path::PathBuf::from(path.trim())).await
            }
            MenuChoice::Web => commands::start::web(None).await,
            MenuChoice::Live => commands::start::live(None).await,
            MenuChoice::Tls => commands::tls::execute(None).await,
            MenuChoice::LaunchDesktop => commands::start::launch_desktop(),
            MenuChoice::ResetPassword => commands::reset_password::execute(None, false).await,
            MenuChoice::Modules => {
                print_modules_registry();
                Ok(())
            }
            MenuChoice::SelfUpdate => core::r2::self_update_cli().await,
            MenuChoice::Exit => break,
        };

        if let Err(e) = res {
            ui::output::print_error(&format!("Action failed: {e:#}"));
        }

        println!();
        let _ = inquire::Text::new("Press Enter to continue...").prompt();
    }

    Ok(())
}

fn print_modules_registry() {
    let mut registry = orbis_entitlements::ModuleRegistry::new();
    registry.register(orbis_entitlements::ModuleDescriptor {
        id: orbis_entitlements::ModuleId::Autopilot,
        display_name: "Orbis Autopilot",
        route_prefix: "/api/v1/autopilot",
        mandatory: false,
    });
    registry.register(orbis_entitlements::ModuleDescriptor {
        id: orbis_entitlements::ModuleId::Learning,
        display_name: "Orbis Learning",
        route_prefix: "/api/v1/learning",
        mandatory: false,
    });
    registry.register(orbis_entitlements::ModuleDescriptor {
        id: orbis_entitlements::ModuleId::Live,
        display_name: "Orbis Live",
        route_prefix: "/api/v1/live",
        mandatory: false,
    });
    println!("Orbis Modular Architecture Registry:");
    for m in registry.list() {
        let kind = if m.mandatory {
            "Core (Mandatory)"
        } else {
            "Optional"
        };
        println!(
            "  - {:<12} {:<18} {} [{}]",
            m.id.as_str(),
            kind,
            m.display_name,
            m.route_prefix
        );
    }
}
