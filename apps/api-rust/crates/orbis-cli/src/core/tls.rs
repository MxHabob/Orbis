use crate::core::config::{CliState, DeployTarget, effective_server_config_path};
use anyhow::{Context, Result};
use orbis_infra::config::{ServerConfig, TlsConfig, persist_server_config};
use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, IsCa,
    KeyPair, KeyUsagePurpose, SanType,
};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct LocalTlsSummary {
    pub enabled: bool,
    pub ca_cert_path: PathBuf,
    pub cert_path: PathBuf,
    pub key_path: PathBuf,
    pub fingerprint: Option<String>,
    pub sans: Vec<String>,
}

pub fn certs_dir() -> PathBuf {
    crate::core::config::CliState::state_dir().join("certs")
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

pub fn sha256_fingerprint(der: &[u8]) -> String {
    let digest = Sha256::digest(der);
    format!("sha256:{}", hex::encode(digest))
}

fn build_san_list(
    extra_ips: &[String],
    extra_hosts: &[String],
) -> Result<(Vec<SanType>, Vec<String>)> {
    let mut labels = BTreeSet::new();
    labels.insert("localhost".to_string());
    labels.insert("127.0.0.1".to_string());
    labels.insert("orbis.local".to_string());

    if let Some(lan_ip) = crate::core::config::detect_lan_ip() {
        labels.insert(lan_ip);
    }
    for ip in extra_ips {
        let trimmed = ip.trim();
        if !trimmed.is_empty() {
            trimmed
                .parse::<IpAddr>()
                .with_context(|| format!("Invalid IP address for TLS SAN: {trimmed}"))?;
            labels.insert(trimmed.to_string());
        }
    }
    for host in extra_hosts {
        let trimmed = host.trim();
        if !trimmed.is_empty() {
            labels.insert(trimmed.to_string());
        }
    }

    let mut sans = Vec::with_capacity(labels.len());
    let mut display = Vec::with_capacity(labels.len());
    for entry in labels {
        if let Ok(ip) = entry.parse::<IpAddr>() {
            sans.push(SanType::IpAddress(ip));
        } else {
            let dns = entry
                .clone()
                .try_into()
                .with_context(|| format!("Invalid DNS name for TLS SAN: {entry}"))?;
            sans.push(SanType::DnsName(dns));
        }
        display.push(entry);
    }
    Ok((sans, display))
}

fn load_or_create_ca(
    ca_cert_path: &Path,
    ca_key_path: &Path,
    renew_ca: bool,
) -> Result<(rcgen::Certificate, KeyPair)> {
    let mut ca_params = CertificateParams::default();
    let mut dn = DistinguishedName::new();
    dn.push(DnType::OrganizationName, "Orbis Local School");
    dn.push(DnType::CommonName, "Orbis Local Root CA");
    ca_params.distinguished_name = dn;
    ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    ca_params.key_usages = vec![
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::CrlSign,
        KeyUsagePurpose::DigitalSignature,
    ];

    if !renew_ca && ca_cert_path.exists() && ca_key_path.exists() {
        let ca_key_pem = fs::read_to_string(ca_key_path)
            .with_context(|| format!("Failed to read CA key at {}", ca_key_path.display()))?;
        let ca_key = KeyPair::from_pem(&ca_key_pem)
            .context("Failed to parse existing Orbis Local CA private key")?;
        let ca_cert = ca_params
            .self_signed(&ca_key)
            .context("Failed to reconstruct Orbis Local CA certificate")?;
        return Ok((ca_cert, ca_key));
    }

    let ca_key = KeyPair::generate().context("Failed to generate Orbis Local CA key pair")?;
    let ca_cert = ca_params
        .self_signed(&ca_key)
        .context("Failed to self-sign Orbis Local CA certificate")?;

    write_file_secure(ca_cert_path, &ca_cert.pem(), false)?;
    write_file_secure(ca_key_path, &ca_key.serialize_pem(), true)?;
    Ok((ca_cert, ca_key))
}

pub fn generate_local_tls_files(
    dir: &Path,
    extra_ips: &[String],
    extra_hosts: &[String],
    renew_ca: bool,
) -> Result<LocalTlsSummary> {
    let ca_cert_path = dir.join("ca.crt");
    let ca_key_path = dir.join("ca.key");
    let cert_path = dir.join("server.crt");
    let key_path = dir.join("server.key");

    let (ca_cert, ca_key) = load_or_create_ca(&ca_cert_path, &ca_key_path, renew_ca)?;
    let (sans, san_labels) = build_san_list(extra_ips, extra_hosts)?;

    let mut srv_params = CertificateParams::default();
    let mut dn = DistinguishedName::new();
    dn.push(DnType::OrganizationName, "Orbis Local School");
    dn.push(DnType::CommonName, "Orbis Local API Server");
    srv_params.distinguished_name = dn;
    srv_params.subject_alt_names = sans;
    srv_params.key_usages = vec![
        KeyUsagePurpose::DigitalSignature,
        KeyUsagePurpose::KeyEncipherment,
    ];
    srv_params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];

    let srv_key = KeyPair::generate().context("Failed to generate server TLS key pair")?;
    let srv_cert = srv_params
        .signed_by(&srv_key, &ca_cert, &ca_key)
        .context("Failed to sign Orbis Local server TLS certificate")?;

    let fingerprint = sha256_fingerprint(srv_cert.der());
    let full_chain_pem = format!("{}\n{}", srv_cert.pem(), ca_cert.pem());

    write_file_secure(&cert_path, &full_chain_pem, false)?;
    write_file_secure(&key_path, &srv_key.serialize_pem(), true)?;

    Ok(LocalTlsSummary {
        enabled: true,
        ca_cert_path,
        cert_path,
        key_path,
        fingerprint: Some(fingerprint),
        sans: san_labels,
    })
}

fn update_server_tls_config(
    enabled: bool,
    cert_path: Option<&Path>,
    key_path: Option<&Path>,
    fingerprint: Option<&str>,
) -> Result<()> {
    let cfg_path = effective_server_config_path();
    let state = CliState::load();
    let mut cfg: ServerConfig = if cfg_path.exists() {
        let raw = match fs::read_to_string(&cfg_path) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                if let Some(ref s) = state
                    && s.target == DeployTarget::Docker
                    && crate::core::docker::is_docker_available()
                {
                    let tmp = CliState::state_dir().join(".server-vol-read.tmp");
                    let ok = crate::core::docker::copy_file_from_volume(
                        crate::core::docker::CONFIG_VOLUME,
                        "/etc/orbis",
                        "server.json",
                        &tmp,
                        &s.api_image,
                    )?;
                    if ok {
                        let content = fs::read_to_string(&tmp)?;
                        let _ = fs::remove_file(&tmp);
                        content
                    } else {
                        return Err(anyhow::Error::new(e))
                            .with_context(|| format!("Failed to read {}", cfg_path.display()));
                    }
                } else {
                    return Err(anyhow::Error::new(e))
                        .with_context(|| format!("Failed to read {}", cfg_path.display()));
                }
            }
            Err(e) => {
                return Err(anyhow::Error::new(e))
                    .with_context(|| format!("Failed to read {}", cfg_path.display()));
            }
        };
        serde_json::from_str(&raw).context("Invalid server.json configuration")?
    } else {
        ServerConfig {
            database_url: state
                .as_ref()
                .map(|s| {
                    if s.target == DeployTarget::Docker {
                        s.container_database_url()
                    } else {
                        s.database_url.clone()
                    }
                })
                .unwrap_or_default(),
            jwt_secret: None,
            mfa_encryption_key: None,
            tls_enabled: None,
            tls_cert_path: None,
            tls_key_path: None,
            tls_fingerprint: None,
        }
    };

    cfg.tls_enabled = Some(enabled);
    if let Some(cert) = cert_path {
        cfg.tls_cert_path = Some(cert.to_string_lossy().into_owned());
    }
    if let Some(key) = key_path {
        cfg.tls_key_path = Some(key.to_string_lossy().into_owned());
    }
    if let Some(fp) = fingerprint {
        cfg.tls_fingerprint = Some(fp.to_string());
    }
    persist_server_config(&cfg_path, &cfg).map_err(anyhow::Error::msg)?;

    if let Some(s) = state
        && s.target == DeployTarget::Docker
        && crate::core::docker::is_docker_available()
    {
        let _ = crate::core::docker::write_file_to_volume(
            crate::core::docker::CONFIG_VOLUME,
            "/etc/orbis",
            &cfg_path,
            "server.json",
            &s.api_image,
        );
    }

    Ok(())
}

pub fn install_ca_trust_best_effort(ca_cert_path: &Path) -> Vec<String> {
    let mut notes = Vec::new();
    #[cfg(target_os = "linux")]
    {
        if let Ok(home) = std::env::var("HOME") {
            let nssdb = PathBuf::from(home).join(".pki").join("nssdb");
            if nssdb.exists() {
                let db_arg = format!("sql:{}", nssdb.display());
                if let Ok(st) = std::process::Command::new("certutil")
                    .args([
                        "-d",
                        &db_arg,
                        "-A",
                        "-t",
                        "C,,",
                        "-n",
                        "Orbis Local Root CA",
                        "-i",
                    ])
                    .arg(ca_cert_path)
                    .status()
                    && st.success()
                {
                    notes.push(
                        "Trusted Orbis Local Root CA in browser NSS store (~/.pki/nssdb)."
                            .to_string(),
                    );
                }
            }
        }
        let sys_ca_dir = Path::new("/usr/local/share/ca-certificates");
        if sys_ca_dir.exists()
            && fs::copy(ca_cert_path, sys_ca_dir.join("orbis-local-ca.crt")).is_ok()
            && std::process::Command::new("update-ca-certificates")
                .status()
                .is_ok_and(|s| s.success())
        {
            notes.push(
                "Trusted Orbis Local Root CA in system store (/usr/local/share/ca-certificates)."
                    .to_string(),
            );
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(st) = std::process::Command::new("certutil")
            .args(["-addstore", "-user", "Root"])
            .arg(ca_cert_path)
            .status()
            && st.success()
        {
            notes
                .push("Trusted Orbis Local Root CA in Windows CurrentUser Root store.".to_string());
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            let keychain = PathBuf::from(home).join("Library/Keychains/login.keychain-db");
            if let Ok(st) = std::process::Command::new("security")
                .args(["add-trusted-cert", "-d", "-r", "trustRoot", "-k"])
                .arg(&keychain)
                .arg(ca_cert_path)
                .status()
                && st.success()
            {
                notes.push("Trusted Orbis Local Root CA in macOS login keychain.".to_string());
            }
        }
    }
    notes
}

pub fn init_or_renew_local_tls(
    extra_ips: &[String],
    extra_hosts: &[String],
    renew_ca: bool,
) -> Result<LocalTlsSummary> {
    let dir = certs_dir();
    let summary = generate_local_tls_files(&dir, extra_ips, extra_hosts, renew_ca)?;
    update_server_tls_config(
        true,
        Some(&summary.cert_path),
        Some(&summary.key_path),
        summary.fingerprint.as_deref(),
    )?;
    for note in install_ca_trust_best_effort(&summary.ca_cert_path) {
        crate::ui::output::print_success(&note);
    }
    Ok(summary)
}

pub fn disable_local_tls() -> Result<()> {
    update_server_tls_config(false, None, None, None)
}

/// Resolve TLS configuration from env/`/etc/orbis/server.json` or the CLI's effective `server.json`.
pub fn resolve_cli_tls_config() -> Option<TlsConfig> {
    if let Some(cfg) = orbis_infra::config::resolve_tls_config() {
        return Some(cfg);
    }
    let cfg_path = effective_server_config_path();
    let raw = fs::read_to_string(cfg_path).ok()?;
    let cfg: ServerConfig = serde_json::from_str(&raw).ok()?;
    if cfg.tls_enabled != Some(true) {
        return None;
    }
    let cert_path = PathBuf::from(cfg.tls_cert_path?);
    let key_path = PathBuf::from(cfg.tls_key_path?);
    if !cert_path.exists() || !key_path.exists() {
        return None;
    }
    Some(TlsConfig {
        cert_path,
        key_path,
        fingerprint: cfg.tls_fingerprint,
    })
}

pub fn local_tls_status() -> LocalTlsSummary {
    let dir = certs_dir();
    let resolved = resolve_cli_tls_config();
    LocalTlsSummary {
        enabled: resolved.is_some(),
        ca_cert_path: dir.join("ca.crt"),
        cert_path: resolved
            .as_ref()
            .map(|c| c.cert_path.clone())
            .unwrap_or_else(|| dir.join("server.crt")),
        key_path: resolved
            .as_ref()
            .map(|c| c.key_path.clone())
            .unwrap_or_else(|| dir.join("server.key")),
        fingerprint: resolved.and_then(|c| c.fingerprint),
        sans: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::generate_local_tls_files;

    #[test]
    fn generates_local_ca_server_cert_and_fingerprint() {
        let dir = std::env::temp_dir().join(format!("orbis-tls-test-{}", uuid::Uuid::new_v4()));
        let summary = generate_local_tls_files(
            &dir,
            &["192.168.10.50".to_string()],
            &["school.local".to_string()],
            true,
        )
        .unwrap();

        assert!(summary.ca_cert_path.exists());
        assert!(summary.cert_path.exists());
        assert!(summary.key_path.exists());
        let fp = summary.fingerprint.unwrap();
        assert!(fp.starts_with("sha256:"));
        assert_eq!(fp.len(), 7 + 64);
        assert!(summary.sans.contains(&"192.168.10.50".to_string()));
        assert!(summary.sans.contains(&"school.local".to_string()));
        assert!(summary.sans.contains(&"orbis.local".to_string()));

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
