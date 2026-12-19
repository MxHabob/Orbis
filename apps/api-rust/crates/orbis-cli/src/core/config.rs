use anyhow::{Context, Result};
use orbis_infra::config::{ServerConfig, generate_secret, persist_server_config};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

pub fn http_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(2))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

pub const DEFAULT_API_IMAGE: &str =
    concat!("ghcr.io/mxhabob/orbis-api:", env!("CARGO_PKG_VERSION"));
pub const DEFAULT_WEB_IMAGE: &str = "ghcr.io/mxhabob/orbis-web:latest";
pub const DEFAULT_POSTGRES_IMAGE: &str = "postgres:17-alpine";
pub const DEFAULT_API_PORT: u16 = 3000;
pub const DEFAULT_WEB_PORT: u16 = 4173;
pub const DEFAULT_LIVEKIT_IMAGE: &str = "livekit/livekit-server:v1.14";
pub const DEFAULT_LIVEKIT_PORT: u16 = 7880;

/// Supported deployment targets (extensible for future platforms).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeployTarget {
    Docker,
    Native,
}

impl DeployTarget {
    pub fn label(self) -> &'static str {
        match self {
            Self::Docker => "Docker Container",
            Self::Native => "Native Host (Windows / Local Binary)",
        }
    }
}

/// Supported database engines (extensible for future providers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DbProvider {
    DockerPostgres,
    ExternalPostgres,
    Sqlite,
}

impl DbProvider {
    pub fn label(self) -> &'static str {
        match self {
            Self::DockerPostgres => "Managed PostgreSQL (Docker)",
            Self::ExternalPostgres => "External PostgreSQL",
            Self::Sqlite => "SQLite (Local File)",
        }
    }
}

/// Persistent CLI deployment profile so commands (`start`, `license`, `doctor`, `backup`)
/// know which target and database the user chose without re-asking every time.
fn default_bind_host() -> String {
    "127.0.0.1".to_string()
}

fn default_web_port() -> u16 {
    DEFAULT_WEB_PORT
}

fn default_web_image() -> String {
    DEFAULT_WEB_IMAGE.to_string()
}

fn default_web_container_name() -> String {
    "orbis-web".to_string()
}

fn default_live_port() -> u16 {
    DEFAULT_LIVEKIT_PORT
}

fn default_live_image() -> String {
    DEFAULT_LIVEKIT_IMAGE.to_string()
}

fn default_live_container_name() -> String {
    "orbis-livekit".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CliState {
    pub target: DeployTarget,
    pub db_provider: DbProvider,
    pub database_url: String,
    pub api_port: u16,
    #[serde(default = "default_bind_host")]
    pub bind_host: String,
    pub api_image: String,
    pub container_name: String,
    pub postgres_container: String,
    pub docker_network: String,
    #[serde(default)]
    pub web_enabled: bool,
    #[serde(default = "default_web_port")]
    pub web_port: u16,
    #[serde(default = "default_web_image")]
    pub web_image: String,
    #[serde(default = "default_web_container_name")]
    pub web_container_name: String,
    #[serde(default)]
    pub live_enabled: bool,
    #[serde(default = "default_live_port")]
    pub live_port: u16,
    #[serde(default = "default_live_image")]
    pub live_image: String,
    #[serde(default = "default_live_container_name")]
    pub live_container_name: String,
    #[serde(default)]
    pub live_api_key: String,
    #[serde(default)]
    pub live_api_secret: String,
    #[serde(default)]
    pub tls_domain: Option<String>,
}

impl Default for CliState {
    fn default() -> Self {
        Self {
            target: DeployTarget::Docker,
            db_provider: DbProvider::DockerPostgres,
            database_url: String::new(),
            api_port: DEFAULT_API_PORT,
            bind_host: default_bind_host(),
            api_image: DEFAULT_API_IMAGE.to_string(),
            container_name: "orbis-api".to_string(),
            postgres_container: "orbis-postgres".to_string(),
            docker_network: "orbis-net".to_string(),
            web_enabled: false,
            web_port: DEFAULT_WEB_PORT,
            web_image: DEFAULT_WEB_IMAGE.to_string(),
            web_container_name: default_web_container_name(),
            live_enabled: false,
            live_port: DEFAULT_LIVEKIT_PORT,
            live_image: DEFAULT_LIVEKIT_IMAGE.to_string(),
            live_container_name: default_live_container_name(),
            live_api_key: String::new(),
            live_api_secret: String::new(),
            tls_domain: None,
        }
    }
}

impl CliState {
    pub fn state_dir() -> PathBuf {
        if let Ok(dir) = std::env::var("ORBIS_CLI_DIR")
            && !dir.trim().is_empty()
        {
            return PathBuf::from(dir);
        }
        #[cfg(target_os = "windows")]
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("Orbis").join("cli");
        }
        #[cfg(not(target_os = "windows"))]
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(".config").join("orbis");
        }
        PathBuf::from(".orbis-cli")
    }

    pub fn state_file() -> PathBuf {
        Self::state_dir().join("cli_state.json")
    }

    pub fn bin_dir() -> PathBuf {
        Self::state_dir().join("bin")
    }

    pub fn load() -> Option<Self> {
        let path = Self::state_file();
        let data = fs::read_to_string(path).ok()?;
        serde_json::from_str(&data).ok()
    }

    pub fn save(&self) -> Result<()> {
        let dir = Self::state_dir();
        fs::create_dir_all(&dir)?;
        let path = Self::state_file();
        let json = serde_json::to_string_pretty(self)?;
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        use std::io::Write;
        let mut file = options
            .open(&path)
            .with_context(|| format!("Failed to open {}", path.display()))?;
        file.write_all(json.as_bytes())
            .with_context(|| format!("Failed to save {}", path.display()))?;
        Ok(())
    }

    /// Host-reachable database URL for running `Migrator::up` / `doctor` from the CLI.
    pub fn host_database_url(&self) -> String {
        if self.target == DeployTarget::Docker {
            self.database_url
                .replace("host.docker.internal", "127.0.0.1")
                .replace(&format!("@{}:", self.postgres_container), "@127.0.0.1:")
        } else {
            self.database_url.clone()
        }
    }

    /// Container-reachable database URL written into `server.json`.
    pub fn container_database_url(&self) -> String {
        if self.target != DeployTarget::Docker {
            return self.database_url.clone();
        }
        if self.db_provider == DbProvider::DockerPostgres {
            return rewrite_pg_host(&self.database_url, &self.postgres_container);
        }
        rewrite_localhost_to_docker_host(&self.database_url)
    }

    pub fn api_base_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.api_port)
    }

    pub fn web_base_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.web_port)
    }

    pub fn web_api_upstream(&self) -> String {
        match self.target {
            DeployTarget::Docker => format!("{}:3000", self.container_name),
            DeployTarget::Native => format!("host.docker.internal:{}", self.api_port),
        }
    }

    pub fn livekit_client_url(&self) -> String {
        let host = if self.bind_host == "0.0.0.0" {
            detect_lan_ip().unwrap_or_else(|| "127.0.0.1".to_string())
        } else {
            "127.0.0.1".to_string()
        };
        format!("ws://{host}:{}", self.live_port)
    }
}

/// Ensures `server.json` exists with non-empty `jwt_secret` and `mfa_encryption_key`.
pub fn ensure_server_config_file(path: &Path, database_url: &str) -> Result<ServerConfig> {
    let existing: Option<ServerConfig> = fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok());

    let jwt_secret = existing
        .as_ref()
        .and_then(|c| c.jwt_secret.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(generate_secret);

    let mfa_encryption_key = existing
        .as_ref()
        .and_then(|c| c.mfa_encryption_key.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(generate_secret);

    let cfg = ServerConfig {
        database_url: database_url.to_string(),
        jwt_secret: Some(jwt_secret),
        mfa_encryption_key: Some(mfa_encryption_key),
        tls_enabled: existing.as_ref().and_then(|c| c.tls_enabled),
        tls_cert_path: existing.as_ref().and_then(|c| c.tls_cert_path.clone()),
        tls_key_path: existing.as_ref().and_then(|c| c.tls_key_path.clone()),
        tls_fingerprint: existing.as_ref().and_then(|c| c.tls_fingerprint.clone()),
    };
    persist_server_config(path, &cfg).map_err(anyhow::Error::msg)?;
    Ok(cfg)
}

pub fn rewrite_localhost_to_docker_host(url: &str) -> String {
    url.replace("@localhost:", "@host.docker.internal:")
        .replace("@localhost/", "@host.docker.internal/")
        .replace("@127.0.0.1:", "@host.docker.internal:")
        .replace("@127.0.0.1/", "@host.docker.internal/")
}

pub fn rewrite_pg_host(url: &str, new_host: &str) -> String {
    if let Some(at_idx) = url.find('@') {
        let prefix = &url[..=at_idx];
        let rest = &url[at_idx + 1..];
        if let Some(end_idx) = rest.find([':', '/']) {
            return format!("{prefix}{new_host}{}", &rest[end_idx..]);
        }
    }
    url.to_string()
}

pub fn sqlite_url_for_path(path: &Path) -> String {
    format!(
        "sqlite://{}?mode=rwc",
        path.to_string_lossy().replace('\\', "/")
    )
}

pub fn default_sqlite_url() -> String {
    let path = CliState::state_dir().join("orbis.db");
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    sqlite_url_for_path(&path)
}

/// Discovers existing non-empty SQLite Orbis databases across CLI and Desktop directories.
pub fn discover_existing_sqlite_dbs() -> Vec<PathBuf> {
    let mut candidates = vec![CliState::state_dir().join("orbis.db")];

    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            let base = PathBuf::from(appdata);
            candidates.push(base.join("com.orbis.desktop").join("orbis.db"));
            candidates.push(base.join("Orbis").join("orbis.db"));
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let base = PathBuf::from(local);
            candidates.push(base.join("com.orbis.desktop").join("orbis.db"));
            candidates.push(base.join("Orbis").join("orbis.db"));
        }
    }

    #[cfg(not(target_os = "windows"))]
    if let Ok(home) = std::env::var("HOME") {
        let home_dir = PathBuf::from(home);
        candidates.push(
            home_dir
                .join(".local")
                .join("share")
                .join("com.orbis.desktop")
                .join("orbis.db"),
        );
        candidates.push(
            home_dir
                .join(".local")
                .join("share")
                .join("Orbis")
                .join("orbis.db"),
        );
        candidates.push(
            home_dir
                .join("Library")
                .join("Application Support")
                .join("com.orbis.desktop")
                .join("orbis.db"),
        );
    }

    if let Ok(url) = orbis_infra::config::resolve_database_url()
        && url.starts_with("sqlite://")
    {
        let raw = url
            .trim_start_matches("sqlite://")
            .split('?')
            .next()
            .unwrap_or("");
        if !raw.is_empty() {
            candidates.push(PathBuf::from(raw));
        }
    }

    let mut seen = std::collections::HashSet::new();
    candidates
        .into_iter()
        .filter(|p| p.is_file() && fs::metadata(p).map(|m| m.len() > 0).unwrap_or(false))
        .filter(|p| {
            let key = fs::canonicalize(p).unwrap_or_else(|_| p.clone());
            seen.insert(key)
        })
        .collect()
}

/// Human-readable summary of the active database target (without leaking credentials).
pub fn describe_active_database() -> String {
    let url = if let Some(state) = CliState::load() {
        state.host_database_url()
    } else if let Ok(env_url) = std::env::var("DATABASE_URL")
        && !env_url.trim().is_empty()
    {
        env_url
    } else if let Some(found) = discover_existing_sqlite_dbs().into_iter().next() {
        sqlite_url_for_path(&found)
    } else {
        return "not configured".to_string();
    };

    if url.starts_with("sqlite:") {
        let path = url
            .trim_start_matches("sqlite://")
            .trim_start_matches("sqlite:")
            .split('?')
            .next()
            .unwrap_or("orbis.db");
        return format!("SQLite: {path}");
    }
    if url.starts_with("postgres") {
        let host_part = url.split('@').nth(1).unwrap_or("postgres");
        return format!("PostgreSQL: {host_part}");
    }
    "configured".to_string()
}

pub fn native_license_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("ORBIS_LICENSE_DATA_DIR")
        && !dir.trim().is_empty()
    {
        return PathBuf::from(dir);
    }
    #[cfg(target_os = "windows")]
    if let Ok(program_data) = std::env::var("PROGRAMDATA")
        && !program_data.trim().is_empty()
    {
        return PathBuf::from(program_data).join("Orbis").join("license");
    }
    #[cfg(target_os = "linux")]
    {
        return PathBuf::from("/var/lib/orbis/license");
    }
    #[allow(unreachable_code)]
    CliState::state_dir().join("license")
}

pub fn find_server_binary() -> Option<PathBuf> {
    let bin = if cfg!(windows) {
        "orbis-server.exe"
    } else {
        "orbis-server"
    };
    let mut candidates = Vec::new();

    candidates.push(CliState::bin_dir().join(bin));
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join(bin));
    }

    #[cfg(target_os = "windows")]
    if let Ok(pf) = std::env::var("ProgramFiles") {
        candidates.push(PathBuf::from(pf).join("Orbis").join("API").join(bin));
    }
    #[cfg(target_os = "linux")]
    candidates.push(PathBuf::from("/opt/orbis/bin").join(bin));

    candidates.extend([
        PathBuf::from(bin),
        PathBuf::from("apps/api-rust/target/release").join(bin),
        PathBuf::from("apps/api-rust/target/debug").join(bin),
        PathBuf::from("../api-rust/target/release").join(bin),
        PathBuf::from("../api-rust/target/debug").join(bin),
    ]);
    candidates.into_iter().find(|p| p.exists())
}

pub fn get_app_executable_paths() -> Vec<PathBuf> {
    let app_name = if cfg!(windows) {
        "Orbis-Svelte.exe"
    } else {
        "Orbis-Svelte"
    };
    let product_name = if cfg!(windows) { "Orbis.exe" } else { "Orbis" };
    let mut paths = vec![PathBuf::from(app_name), PathBuf::from(product_name)];

    #[cfg(target_os = "windows")]
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let base = Path::new(&local_app_data);
        paths.push(base.join("Programs").join("Orbis").join(product_name));
        paths.push(base.join("Orbis").join(product_name));
    }

    paths.extend([
        PathBuf::from("apps/desktop/src-tauri/target/release").join(app_name),
        PathBuf::from("apps/desktop/src-tauri/target/debug").join(app_name),
    ]);
    paths
}

pub fn detect_lan_ip() -> Option<String> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    let addr = socket.local_addr().ok()?;
    let ip = addr.ip();
    if ip.is_loopback() || ip.is_unspecified() {
        None
    } else {
        Some(ip.to_string())
    }
}

pub fn desktop_data_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let app_ids = ["com.mulverse.orbis", "com.mulverse.orbis.dev"];

    #[cfg(target_os = "linux")]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            for id in app_ids {
                dirs.push(PathBuf::from(&xdg).join(id));
            }
        } else if let Ok(home) = std::env::var("HOME") {
            let base = PathBuf::from(home).join(".local").join("share");
            for id in app_ids {
                dirs.push(base.join(id));
            }
        }
    }
    #[cfg(target_os = "windows")]
    if let Ok(appdata) = std::env::var("APPDATA") {
        let base = PathBuf::from(appdata);
        for id in app_ids {
            dirs.push(base.join(id));
        }
    }
    #[cfg(target_os = "macos")]
    if let Ok(home) = std::env::var("HOME") {
        let base = PathBuf::from(home)
            .join("Library")
            .join("Application Support");
        for id in app_ids {
            dirs.push(base.join(id));
        }
    }

    dirs
}

/// Configures Orbis Desktop (`connection.json`) to connect automatically to the local/LAN Orbis API.
pub fn link_desktop_to_api(api_url: &str) -> Result<Vec<PathBuf>> {
    let candidates = desktop_data_dirs();
    let mut targets: Vec<PathBuf> = candidates.iter().filter(|d| d.exists()).cloned().collect();
    if targets.is_empty()
        && let Some(primary) = candidates.into_iter().next()
    {
        targets.push(primary);
    }

    let mut updated = Vec::new();
    for dir in targets {
        fs::create_dir_all(&dir)?;
        let conn_path = dir.join("connection.json");
        let mut doc = if conn_path.exists() {
            fs::read_to_string(&conn_path)
                .ok()
                .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                .unwrap_or_else(|| serde_json::json!({}))
        } else {
            serde_json::json!({})
        };

        if let Some(obj) = doc.as_object_mut() {
            obj.insert("mode".to_string(), serde_json::json!("api"));
            obj.insert(
                "api".to_string(),
                serde_json::json!({ "server_url": api_url }),
            );
        }

        let pretty = serde_json::to_string_pretty(&doc)?;
        fs::write(&conn_path, pretty)?;
        updated.push(conn_path);
    }

    Ok(updated)
}

/// Resolve the host-side `server.json` path that the CLI should read and write.
///
/// - Respects `ORBIS_SERVER_CONFIG_FILE` if explicitly set.
/// - In Docker mode, always uses `CliState::state_dir()/server.json` (synced to `orbis_config:/etc/orbis`).
/// - In Native mode, uses the system `server_config_path()` when writable, falling back to `CliState::state_dir()/server.json` for non-root users.
pub fn effective_server_config_path() -> PathBuf {
    if let Ok(explicit) = std::env::var("ORBIS_SERVER_CONFIG_FILE")
        && !explicit.trim().is_empty()
    {
        return PathBuf::from(explicit);
    }

    let state_cfg = CliState::state_dir().join("server.json");
    if let Some(state) = CliState::load()
        && state.target == DeployTarget::Docker
    {
        return state_cfg;
    }

    if let Ok(sys_path) = orbis_infra::config::server_config_path() {
        let writable = if sys_path.exists() {
            fs::OpenOptions::new().write(true).open(&sys_path).is_ok()
        } else if let Some(parent) = sys_path.parent() {
            if parent.exists() {
                let probe = parent.join(format!(
                    ".orbis-write-test-{}",
                    uuid::Uuid::new_v4().simple()
                ));
                if fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&probe)
                    .is_ok()
                {
                    let _ = fs::remove_file(&probe);
                    true
                } else {
                    false
                }
            } else {
                fs::create_dir_all(parent).is_ok()
            }
        } else {
            false
        };
        if writable {
            return sys_path;
        }
    }

    state_cfg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_localhost_for_docker_external_postgres() {
        let mut state = CliState::default();
        state.target = DeployTarget::Docker;
        state.db_provider = DbProvider::ExternalPostgres;
        state.database_url = "postgres://orbis:pass@localhost:5432/orbis".to_string();
        assert_eq!(
            state.container_database_url(),
            "postgres://orbis:pass@host.docker.internal:5432/orbis"
        );
        assert_eq!(
            state.host_database_url(),
            "postgres://orbis:pass@localhost:5432/orbis"
        );
    }

    #[test]
    fn rewrites_host_for_managed_docker_postgres() {
        let mut state = CliState::default();
        state.target = DeployTarget::Docker;
        state.db_provider = DbProvider::DockerPostgres;
        state.database_url = "postgres://orbis:pass@127.0.0.1:5432/orbis".to_string();
        assert_eq!(
            state.container_database_url(),
            "postgres://orbis:pass@orbis-postgres:5432/orbis"
        );
        assert_eq!(
            state.host_database_url(),
            "postgres://orbis:pass@127.0.0.1:5432/orbis"
        );
    }
}
