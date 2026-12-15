use crate::core::config::{CliState, detect_lan_ip};
use crate::core::tls::{
    LocalTlsSummary, disable_local_tls, init_or_renew_local_tls, local_tls_status,
};
use crate::ui::output;
use anyhow::Result;
use clap::Subcommand;
use inquire::Select;

#[derive(Subcommand, Clone)]
pub enum TlsCommand {
    /// Generate a school-local Root CA & HTTPS server certificate (offline-safe)
    Init {
        /// Additional LAN IPv4/IPv6 addresses to embed as certificate SANs
        #[arg(long)]
        ip: Vec<String>,
        /// Additional DNS hostnames to embed as certificate SANs
        #[arg(long)]
        host: Vec<String>,
    },
    /// Renew the server certificate (optionally rotating the Root CA as well)
    Renew {
        #[arg(long)]
        ip: Vec<String>,
        #[arg(long)]
        host: Vec<String>,
        #[arg(long)]
        renew_ca: bool,
    },
    /// Show current Local HTTPS status, certificate paths, and SHA-256 fingerprint
    Status,
    /// Disable native Local HTTPS on the API server
    Disable,
}

fn print_summary(summary: &LocalTlsSummary) {
    let port = CliState::load().map(|s| s.api_port).unwrap_or(3000);
    let lan_ip = detect_lan_ip().unwrap_or_else(|| "127.0.0.1".to_string());

    println!();
    if summary.enabled {
        output::print_success("Local HTTPS (TLS) is enabled.");
    } else {
        output::print_warning("Local HTTPS (TLS) is currently disabled.");
    }
    println!("  LAN HTTPS URL  : https://{lan_ip}:{port}");
    println!("  Certificate    : {}", summary.cert_path.display());
    println!("  Private Key    : {}", summary.key_path.display());
    println!("  Local Root CA  : {}", summary.ca_cert_path.display());
    if let Some(fp) = &summary.fingerprint {
        println!("  Fingerprint    : {fp}");
    }
    if !summary.sans.is_empty() {
        println!("  Allowed SANs   : {}", summary.sans.join(", "));
    }
    println!();
}

pub async fn execute(action: Option<TlsCommand>) -> Result<()> {
    let cmd = match action {
        Some(c) => c,
        None => {
            let options = vec![
                "Enable / Initialize Local HTTPS (Offline School LAN)",
                "Renew Server Certificate (e.g. after LAN IP change)",
                "Show TLS Status & Fingerprint",
                "Disable Local HTTPS",
            ];
            let choice = Select::new("Local HTTPS (TLS) Management:", options).prompt()?;
            if choice.starts_with("Enable") {
                TlsCommand::Init {
                    ip: Vec::new(),
                    host: Vec::new(),
                }
            } else if choice.starts_with("Renew") {
                TlsCommand::Renew {
                    ip: Vec::new(),
                    host: Vec::new(),
                    renew_ca: false,
                }
            } else if choice.starts_with("Show") {
                TlsCommand::Status
            } else {
                TlsCommand::Disable
            }
        }
    };

    match cmd {
        TlsCommand::Init { ip, host } => {
            let summary = init_or_renew_local_tls(&ip, &host, false)?;
            print_summary(&summary);
            output::print_info("Restart `orbis` server (`orbis restart`) to serve HTTPS.");
        }
        TlsCommand::Renew { ip, host, renew_ca } => {
            let summary = init_or_renew_local_tls(&ip, &host, renew_ca)?;
            print_summary(&summary);
            output::print_info(
                "Restart `orbis` server (`orbis restart`) to apply the renewed certificate.",
            );
        }
        TlsCommand::Status => {
            let summary = local_tls_status();
            print_summary(&summary);
        }
        TlsCommand::Disable => {
            disable_local_tls()?;
            output::print_success("Local HTTPS disabled. Restart the server to serve plain HTTP.");
        }
    }

    Ok(())
}
