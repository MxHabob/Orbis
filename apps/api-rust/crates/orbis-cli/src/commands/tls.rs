use crate::core::config::CliState;
use crate::core::tls::{TlsSummary, disable_tls, provision_letsencrypt_tls, tls_status};
use crate::ui::output;
use anyhow::Result;
use clap::Subcommand;
use inquire::Select;

#[derive(Subcommand, Clone)]
pub enum TlsCommand {
    /// Provision a trusted Let's Encrypt HTTPS certificate for this institution's LAN domain
    Init {
        /// LAN IPv4 address to bind the institution domain A-record to
        #[arg(long)]
        ip: Option<String>,
        /// Optional custom domain if the institution owns its own domain
        #[arg(long)]
        custom_domain: Option<String>,
        /// Use Let's Encrypt staging environment (for testing)
        #[arg(long)]
        staging: bool,
    },
    /// Renew the Let's Encrypt certificate and update the LAN IP A-record
    Renew {
        #[arg(long)]
        ip: Option<String>,
        #[arg(long)]
        custom_domain: Option<String>,
        #[arg(long)]
        staging: bool,
    },
    /// Show current HTTPS (Let's Encrypt) status, domain, and certificate paths
    Status,
    /// Disable HTTPS on the API server
    Disable,
}

fn print_summary(summary: &TlsSummary) {
    let port = CliState::load().map(|s| s.api_port).unwrap_or(3000);

    println!();
    if summary.enabled {
        output::print_success("Trusted HTTPS (Let's Encrypt TLS) is enabled.");
    } else {
        output::print_warning("HTTPS (TLS) is currently disabled.");
    }
    if let Some(domain) = &summary.domain {
        println!("  HTTPS URL      : https://{domain}:{port}");
    }
    println!("  Certificate    : {}", summary.cert_path.display());
    println!("  Private Key    : {}", summary.key_path.display());
    if let Some(fp) = &summary.fingerprint {
        println!("  Fingerprint    : {fp}");
    }
    println!();
}

pub async fn execute(action: Option<TlsCommand>) -> Result<()> {
    let cmd = match action {
        Some(c) => c,
        None => {
            let options = vec![
                "Enable / Provision Let's Encrypt HTTPS (Zero-Touch Mobile & Desktop)",
                "Renew Certificate (or update LAN IP)",
                "Show TLS Status",
                "Disable HTTPS",
            ];
            let choice = Select::new("HTTPS (Let's Encrypt TLS) Management:", options).prompt()?;
            if choice.starts_with("Enable") {
                TlsCommand::Init {
                    ip: None,
                    custom_domain: None,
                    staging: false,
                }
            } else if choice.starts_with("Renew") {
                TlsCommand::Renew {
                    ip: None,
                    custom_domain: None,
                    staging: false,
                }
            } else if choice.starts_with("Show") {
                TlsCommand::Status
            } else {
                TlsCommand::Disable
            }
        }
    };

    match cmd {
        TlsCommand::Init {
            ip,
            custom_domain,
            staging,
        }
        | TlsCommand::Renew {
            ip,
            custom_domain,
            staging,
        } => {
            let summary =
                provision_letsencrypt_tls(ip.as_deref(), custom_domain.as_deref(), staging).await?;
            print_summary(&summary);
            if let Err(err) = crate::commands::start::restart().await {
                output::print_info(&format!(
                    "Restart `orbis` server (`orbis restart`) to serve trusted HTTPS ({err})."
                ));
            }
        }
        TlsCommand::Status => {
            let summary = tls_status();
            print_summary(&summary);
        }
        TlsCommand::Disable => {
            disable_tls()?;
            output::print_success("HTTPS disabled.");
            if let Err(err) = crate::commands::start::restart().await {
                output::print_info(&format!("Restart the server to serve plain HTTP ({err})."));
            }
        }
    }

    Ok(())
}
