use crate::core::config::{CliState, detect_lan_ip, effective_server_config_path};
use crate::core::license::read_active_license_credentials;
use anyhow::{Context, Result, anyhow};
use instant_acme::{
    Account, AccountCredentials, ChallengeType, Identifier, LetsEncrypt, NewAccount, NewOrder,
    OrderStatus,
};
use orbis_infra::config::{ServerConfig, TlsConfig, persist_server_config};
use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

const ACME_ACCOUNT_FILE: &str = "acme-account.json";

#[derive(Debug, Clone)]
pub struct TlsSummary {
    pub enabled: bool,
    pub domain: Option<String>,
    pub cert_path: PathBuf,
    pub key_path: PathBuf,
    pub fingerprint: Option<String>,
}

#[derive(Debug, Serialize)]
struct RegisterLanDnsBody<'a> {
    license_id: &'a str,
    installation_id: &'a str,
    lan_ip: &'a str,
    port: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    custom_domain: Option<&'a str>,
    device_public_key: String,
    timestamp: i64,
    device_signature: String,
}

#[derive(Debug, Deserialize)]
struct RegisterLanDnsResponse {
    fqdn: String,
    #[allow(dead_code)]
    base_domain: String,
    #[allow(dead_code)]
    slug: String,
    #[allow(dead_code)]
    lan_ip: String,
    custom_domain: bool,
}

#[derive(Debug, Serialize)]
struct AcmeChallengeBody<'a> {
    license_id: &'a str,
    installation_id: &'a str,
    fqdn: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    txt_value: Option<&'a str>,
    device_public_key: String,
    timestamp: i64,
    device_signature: String,
}

pub fn certs_dir() -> PathBuf {
    CliState::state_dir().join("certs")
}

fn write_file_secure(path: &Path, content: &str, private: bool) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create directory {}", parent.display()))?;
    }
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(if private { 0o600 } else { 0o644 });
    }
    let mut file = options
        .open(path)
        .with_context(|| format!("Failed to open {} for writing", path.display()))?;
    file.write_all(content.as_bytes())
        .with_context(|| format!("Failed to write {}", path.display()))?;
    Ok(())
}

pub fn sha256_fingerprint_pem(pem_str: &str) -> String {
    let digest = Sha256::digest(pem_str.as_bytes());
    format!("sha256:{}", hex::encode(digest))
}

fn load_server_config(path: &Path) -> Option<ServerConfig> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn empty_server_config() -> ServerConfig {
    serde_json::from_str("{}").expect("ServerConfig deserializes from empty JSON")
}

fn load_or_create_acme_account_path() -> PathBuf {
    certs_dir().join(ACME_ACCOUNT_FILE)
}

async fn load_or_create_acme_account(staging: bool) -> Result<Account> {
    let account_path = load_or_create_acme_account_path();
    if account_path.exists()
        && let Ok(raw) = fs::read_to_string(&account_path)
        && let Ok(creds) = serde_json::from_str::<AccountCredentials>(&raw)
        && let Ok(account) = Account::from_credentials(creds).await
    {
        return Ok(account);
    }

    let directory_url = if staging {
        LetsEncrypt::Staging.url()
    } else {
        LetsEncrypt::Production.url()
    };

    let (account, creds) = Account::create(
        &NewAccount {
            contact: &[],
            terms_of_service_agreed: true,
            only_return_existing: false,
        },
        directory_url,
        None,
    )
    .await
    .map_err(|e| anyhow!("Failed to create ACME (Let's Encrypt) account: {e}"))?;

    let serialized = serde_json::to_string_pretty(&creds)?;
    write_file_secure(&account_path, &serialized, true)?;
    Ok(account)
}

async fn mulverse_register_lan_dns(
    http: &reqwest::Client,
    mulverse_url: &str,
    license_id: &str,
    installation_id: &str,
    lan_ip: &str,
    port: u16,
    custom_domain: Option<&str>,
) -> Result<RegisterLanDnsResponse> {
    let url = format!(
        "{}/api/v1/public/orbis/lan-dns/register",
        mulverse_url.trim_end_matches('/')
    );
    let (device_public_key, timestamp, device_signature) =
        orbis_infra::adapters::trial_device_identity::sign_lan_dns_pop(
            &CliState::state_dir(),
            "register",
            license_id,
            installation_id,
            lan_ip,
        )
        .map_err(|e| anyhow!("Failed to sign LAN DNS request: {e}"))?;
    let resp = http
        .post(&url)
        .json(&RegisterLanDnsBody {
            license_id,
            installation_id,
            lan_ip,
            port,
            custom_domain,
            device_public_key,
            timestamp,
            device_signature,
        })
        .send()
        .await
        .with_context(|| format!("Failed to reach Mulverse Platform at {url}"))?;

    let status = resp.status();
    if !status.is_success() {
        let err_text = resp.text().await.unwrap_or_default();
        return Err(anyhow!(
            "Mulverse LAN DNS registration failed ({status}): {err_text}"
        ));
    }

    resp.json::<RegisterLanDnsResponse>()
        .await
        .context("Invalid JSON response from Mulverse LAN DNS register endpoint")
}

async fn mulverse_upsert_acme_txt(
    http: &reqwest::Client,
    mulverse_url: &str,
    license_id: &str,
    installation_id: &str,
    fqdn: &str,
    txt_value: &str,
) -> Result<()> {
    let url = format!(
        "{}/api/v1/public/orbis/lan-dns/acme-challenge",
        mulverse_url.trim_end_matches('/')
    );
    let (device_public_key, timestamp, device_signature) =
        orbis_infra::adapters::trial_device_identity::sign_lan_dns_pop(
            &CliState::state_dir(),
            "upsert-acme",
            license_id,
            installation_id,
            fqdn,
        )
        .map_err(|e| anyhow!("Failed to sign ACME challenge request: {e}"))?;
    let resp = http
        .post(&url)
        .json(&AcmeChallengeBody {
            license_id,
            installation_id,
            fqdn,
            txt_value: Some(txt_value),
            device_public_key,
            timestamp,
            device_signature,
        })
        .send()
        .await
        .with_context(|| format!("Failed to set ACME TXT record at {url}"))?;

    let status = resp.status();
    if !status.is_success() {
        let err_text = resp.text().await.unwrap_or_default();
        return Err(anyhow!(
            "Mulverse ACME TXT challenge setup failed ({status}): {err_text}"
        ));
    }
    Ok(())
}

async fn mulverse_delete_acme_txt(
    http: &reqwest::Client,
    mulverse_url: &str,
    license_id: &str,
    installation_id: &str,
    fqdn: &str,
) {
    let url = format!(
        "{}/api/v1/public/orbis/lan-dns/acme-challenge",
        mulverse_url.trim_end_matches('/')
    );
    let Ok((device_public_key, timestamp, device_signature)) =
        orbis_infra::adapters::trial_device_identity::sign_lan_dns_pop(
            &CliState::state_dir(),
            "delete-acme",
            license_id,
            installation_id,
            fqdn,
        )
    else {
        return;
    };
    let _ = http
        .delete(&url)
        .json(&AcmeChallengeBody {
            license_id,
            installation_id,
            fqdn,
            txt_value: None,
            device_public_key,
            timestamp,
            device_signature,
        })
        .send()
        .await;
}

/// Provision or renew a Let's Encrypt certificate via ACME DNS-01 coordinated through Mulverse Platform.
pub async fn provision_letsencrypt_tls(
    lan_ip_override: Option<&str>,
    custom_domain: Option<&str>,
    staging: bool,
) -> Result<TlsSummary> {
    let mut cli_state = CliState::load().unwrap_or_default();
    let lan_ip = lan_ip_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(detect_lan_ip)
        .ok_or_else(|| anyhow!("Could not detect a LAN IPv4 address; pass --ip <LAN_IP>"))?;

    let (license_id, installation_id, mulverse_url) =
        read_active_license_credentials(&cli_state).await?;

    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()?;

    let reg = mulverse_register_lan_dns(
        &http,
        &mulverse_url,
        &license_id,
        &installation_id,
        &lan_ip,
        cli_state.api_port,
        custom_domain,
    )
    .await?;

    if reg.custom_domain {
        return Err(anyhow!(
            "Institution uses a custom domain ({}). Configure TLS via your reverse proxy or standard DNS-01 for that domain.",
            reg.fqdn
        ));
    }

    let fqdn = reg.fqdn;
    let account = load_or_create_acme_account(staging).await?;
    let mut order = account
        .new_order(&NewOrder {
            identifiers: &[Identifier::Dns(fqdn.clone())],
        })
        .await
        .map_err(|e| anyhow!("Failed to create ACME order for {fqdn}: {e}"))?;

    let authorizations = order
        .authorizations()
        .await
        .map_err(|e| anyhow!("Failed to fetch ACME authorizations: {e}"))?;

    let mut challenge_urls = Vec::new();
    for authz in &authorizations {
        if matches!(authz.status, instant_acme::AuthorizationStatus::Valid) {
            continue;
        }
        let challenge = authz
            .challenges
            .iter()
            .find(|c| c.r#type == ChallengeType::Dns01)
            .ok_or_else(|| anyhow!("ACME server did not offer a DNS-01 challenge for {fqdn}"))?;
        let dns_value = order.key_authorization(challenge).dns_value();

        mulverse_upsert_acme_txt(
            &http,
            &mulverse_url,
            &license_id,
            &installation_id,
            &fqdn,
            &dns_value,
        )
        .await?;

        challenge_urls.push(challenge.url.clone());
    }

    let result: Result<(String, String)> = async {
        if !challenge_urls.is_empty() {
            tokio::time::sleep(Duration::from_secs(6)).await;
            for url in &challenge_urls {
                order
                    .set_challenge_ready(url)
                    .await
                    .map_err(|e| anyhow!("Failed to notify ACME challenge ready: {e}"))?;
            }
        }

        let mut ready = false;
        for attempt in 0..24 {
            let state = order
                .refresh()
                .await
                .map_err(|e| anyhow!("Failed to refresh ACME order status: {e}"))?;
            match state.status {
                OrderStatus::Ready | OrderStatus::Valid => {
                    ready = true;
                    break;
                }
                OrderStatus::Invalid => {
                    return Err(anyhow!(
                        "Let's Encrypt DNS-01 validation failed for {fqdn}. Check DNS propagation and try again."
                    ));
                }
                OrderStatus::Pending | OrderStatus::Processing => {
                    let wait_secs = if attempt < 6 { 3 } else { 5 };
                    tokio::time::sleep(Duration::from_secs(wait_secs)).await;
                }
            }
        }
        if !ready {
            return Err(anyhow!(
                "Timed out waiting for Let's Encrypt DNS-01 validation for {fqdn}"
            ));
        }

        let mut params = CertificateParams::new(vec![fqdn.clone()])?;
        let mut dn = DistinguishedName::new();
        dn.push(DnType::CommonName, fqdn.clone());
        params.distinguished_name = dn;
        let key_pair = KeyPair::generate()?;
        let csr = params.serialize_request(&key_pair)?;

        order
            .finalize(csr.der())
            .await
            .map_err(|e| anyhow!("Failed to finalize ACME CSR for {fqdn}: {e}"))?;

        let mut cert_pem = None;
        for _ in 0..20 {
            if let Some(pem) = order
                .certificate()
                .await
                .map_err(|e| anyhow!("Failed to download Let's Encrypt certificate: {e}"))?
            {
                cert_pem = Some(pem);
                break;
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }

        let cert_pem = cert_pem
            .ok_or_else(|| anyhow!("Timed out downloading certificate from Let's Encrypt"))?;
        Ok((cert_pem, key_pair.serialize_pem()))
    }
    .await;

    // Always clean up temporary _acme-challenge TXT record
    mulverse_delete_acme_txt(&http, &mulverse_url, &license_id, &installation_id, &fqdn).await;

    let (cert_pem, key_pem) = result?;

    let dir = certs_dir();
    let cert_path = dir.join("server.crt");
    let key_path = dir.join("server.key");
    write_file_secure(&cert_path, &cert_pem, false)?;
    write_file_secure(&key_path, &key_pem, true)?;

    let fingerprint = sha256_fingerprint_pem(&cert_pem);

    let srv_cfg_path = effective_server_config_path();
    let mut cfg = load_server_config(&srv_cfg_path).unwrap_or_else(empty_server_config);
    cfg.tls_enabled = Some(true);
    cfg.tls_cert_path = Some(cert_path.to_string_lossy().to_string());
    cfg.tls_key_path = Some(key_path.to_string_lossy().to_string());
    cfg.tls_fingerprint = Some(fingerprint.clone());
    persist_server_config(&srv_cfg_path, &cfg)
        .map_err(|e| anyhow!("Failed to update server TLS config: {e}"))?;

    cli_state.tls_domain = Some(fqdn.clone());
    let _ = cli_state.save();

    Ok(TlsSummary {
        enabled: true,
        domain: Some(fqdn),
        cert_path,
        key_path,
        fingerprint: Some(fingerprint),
    })
}

pub fn disable_tls() -> Result<()> {
    let srv_cfg_path = effective_server_config_path();
    let mut cfg = load_server_config(&srv_cfg_path).unwrap_or_else(empty_server_config);
    cfg.tls_enabled = Some(false);
    persist_server_config(&srv_cfg_path, &cfg)
        .map_err(|e| anyhow!("Failed to disable TLS in server config: {e}"))?;
    Ok(())
}

pub fn resolve_cli_tls_config() -> Option<TlsConfig> {
    let srv_cfg_path = effective_server_config_path();
    let cfg = load_server_config(&srv_cfg_path)?;
    if cfg.tls_enabled != Some(true) {
        return None;
    }
    let dir = certs_dir();
    let cert_path = cfg
        .tls_cert_path
        .map(PathBuf::from)
        .unwrap_or_else(|| dir.join("server.crt"));
    let key_path = cfg
        .tls_key_path
        .map(PathBuf::from)
        .unwrap_or_else(|| dir.join("server.key"));
    if !cert_path.exists() || !key_path.exists() {
        return None;
    }
    Some(TlsConfig {
        cert_path,
        key_path,
        fingerprint: cfg.tls_fingerprint,
    })
}

pub fn tls_status() -> TlsSummary {
    let dir = certs_dir();
    let srv_cfg_path = effective_server_config_path();
    let cfg = load_server_config(&srv_cfg_path);
    let cli_state = CliState::load();
    let cert_path = cfg
        .as_ref()
        .and_then(|c| c.tls_cert_path.as_ref())
        .map(PathBuf::from)
        .unwrap_or_else(|| dir.join("server.crt"));
    let key_path = cfg
        .as_ref()
        .and_then(|c| c.tls_key_path.as_ref())
        .map(PathBuf::from)
        .unwrap_or_else(|| dir.join("server.key"));
    let enabled = cfg.as_ref().and_then(|c| c.tls_enabled) == Some(true)
        && cert_path.exists()
        && key_path.exists();

    TlsSummary {
        enabled,
        domain: cli_state.and_then(|s| s.tls_domain),
        cert_path,
        key_path,
        fingerprint: cfg.and_then(|c| c.tls_fingerprint),
    }
}
