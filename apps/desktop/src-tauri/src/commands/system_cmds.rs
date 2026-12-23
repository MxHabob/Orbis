//! System Tauri IPC commands — system status, health, readiness, entitlements,
//! Application metadata, GitHub releases, and signed update management.

use crate::state::BackendState;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Debug, Clone, Serialize)]
struct UpdateDownloadProgress {
    downloaded_bytes: u64,
    total_bytes: Option<u64>,
}

pub struct PendingUpdateState {
    download_lock: tokio::sync::Mutex<()>,
    pending: tokio::sync::Mutex<Option<PendingUpdate>>,
}

struct PendingUpdate {
    update: tauri_plugin_updater::Update,
    bytes: Vec<u8>,
}

impl Default for PendingUpdateState {
    fn default() -> Self {
        Self {
            download_lock: tokio::sync::Mutex::new(()),
            pending: tokio::sync::Mutex::new(None),
        }
    }
}

// ═══════════════════════════════════════════════════════════════
// DTOs
// ═══════════════════════════════════════════════════════════════

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub build_profile: String,
    pub target_os: String,
    pub target_arch: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemEnvironmentInfo {
    pub os_locale: Option<String>,
    pub timezone: Option<String>,
}

/// Structured release-note payload for the desktop app.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ReleaseNoteItem {
    pub title: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ReleaseNoteSection {
    #[serde(default)]
    pub r#type: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub items: Vec<ReleaseNoteItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ReleaseNotesRelease {
    pub version: String,
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub sections: Vec<ReleaseNoteSection>,
    #[serde(default)]
    pub images: Vec<String>,
    #[serde(default)]
    pub resources: Vec<ReleaseResource>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ReleaseNotesDocument {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub releases: Vec<ReleaseNotesRelease>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseNotesState {
    #[serde(default, alias = "schema_version")]
    pub schema_version: u32,
    #[serde(default, alias = "last_seen_version")]
    pub last_seen_version: Option<String>,
    #[serde(default)]
    pub initialized: bool,
}

/// Published release data used by the changelog and onboarding.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseChangelogItem {
    pub version: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub published_at: Option<String>,
    pub body: Option<String>,
    pub sections: Vec<ReleaseNoteSection>,
    pub images: Vec<String>,
    pub resources: Vec<ReleaseResource>,
    pub is_current: bool,
    pub is_latest: bool,
    pub html_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ReleaseResource {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub size: u64,
}

/// Structured update check result with GitHub Releases comparison.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_notes: Option<String>,
    pub release_date: Option<String>,
    pub release_url: Option<String>,
    pub channel: String,
    pub status: String,
    pub error_message: Option<String>,
}

pub fn is_staging_build(identifier: &str) -> bool {
    identifier.ends_with(".staging")
}

fn semver(version: &str) -> Option<(u64, u64, u64)> {
    let version = version.strip_prefix('v').unwrap_or(version);
    let mut parts = version.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

fn is_allowed_section_type(value: &str) -> bool {
    matches!(
        value,
        "feature" | "improvement" | "fix" | "security" | "breaking" | "technical"
    )
}

fn normalize_release_notes(doc: &mut ReleaseNotesDocument) {
    let mut releases = std::mem::take(&mut doc.releases);
    releases.sort_by(|left, right| {
        let left_version = semver(&left.version).unwrap_or((0, 0, 0));
        let right_version = semver(&right.version).unwrap_or((0, 0, 0));
        right_version.cmp(&left_version)
    });

    let mut seen = std::collections::BTreeSet::new();
    releases.retain(|release| {
        if !semver(&release.version).is_some() || !seen.insert(release.version.clone()) {
            return false;
        }
        true
    });

    doc.releases = releases;
}

fn release_markdown(release: &ReleaseNotesRelease) -> String {
    if release.sections.is_empty() {
        return release.title.clone();
    }

    let mut markdown = String::new();
    for section in &release.sections {
        let type_label = section.r#type.as_str();
        if !is_allowed_section_type(type_label) {
            continue;
        }
        markdown.push_str(&format!("## {}\n\n", section.title));
        for item in &section.items {
            markdown.push_str(&format!("- **{}**: {}\n", item.title, item.description));
        }
        markdown.push('\n');
    }
    markdown.trim().to_string()
}

fn release_notes_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    let resource_dir = app
        .path()
        .resolve("release-notes.json", tauri::path::BaseDirectory::Resource)
        .map_err(|error| error.to_string())?;
    Ok(resource_dir)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedAppState {
    pub schema_version: u32,
    pub release_notes: ReleaseNotesState,
    #[serde(default)]
    pub update_check: Option<CachedUpdateState>,
}

impl Default for PersistedAppState {
    fn default() -> Self {
        Self {
            schema_version: 1,
            release_notes: ReleaseNotesState {
                schema_version: 1,
                last_seen_version: None,
                initialized: false,
            },
            update_check: None,
        }
    }
}

fn app_state_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    let data_dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    Ok(data_dir.join("app-state.json"))
}

fn read_persisted_app_state(app: &AppHandle) -> Result<PersistedAppState, String> {
    let path = app_state_path(app)?;
    if path.exists() {
        let raw = std::fs::read_to_string(&path)
            .map_err(|error| format!("Failed to read app state: {error}"))?;
        return Ok(serde_json::from_str(&raw).unwrap_or_default());
    }

    // One-time fallback for existing installs that used legacy `release-notes-state.json`.
    if let Some(data_dir) = path.parent() {
        let legacy_path = data_dir.join("release-notes-state.json");
        if legacy_path.exists() {
            if let Ok(raw) = std::fs::read_to_string(&legacy_path) {
                if let Ok(legacy_notes) = serde_json::from_str::<ReleaseNotesState>(&raw) {
                    return Ok(PersistedAppState {
                        schema_version: 1,
                        release_notes: legacy_notes,
                        update_check: None,
                    });
                }
            }
        }
    }

    Ok(PersistedAppState::default())
}

fn write_persisted_app_state(app: &AppHandle, state: &PersistedAppState) -> Result<(), String> {
    let path = app_state_path(app)?;
    let parent = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    std::fs::create_dir_all(parent)
        .map_err(|error| format!("Failed to create app state directory: {error}"))?;
    let json = serde_json::to_string_pretty(state)
        .map_err(|error| format!("Failed to serialize app state: {error}"))?;
    std::fs::write(path, json).map_err(|error| format!("Failed to write app state: {error}"))?;
    Ok(())
}

fn read_release_notes_state(app: &AppHandle) -> Result<ReleaseNotesState, String> {
    Ok(read_persisted_app_state(app)?.release_notes)
}

fn write_release_notes_state(app: &AppHandle, notes: &ReleaseNotesState) -> Result<(), String> {
    let mut state = read_persisted_app_state(app)?;
    state.schema_version = 1;
    state.release_notes = notes.clone();
    write_persisted_app_state(app, &state)
}

fn load_release_notes_document(app: &AppHandle) -> Result<Vec<ReleaseChangelogItem>, String> {
    let source_path = release_notes_path(app)?;
    let json = std::fs::read_to_string(source_path)
        .map_err(|error| format!("Failed to read release notes catalog: {error}"))?;
    let mut document: ReleaseNotesDocument = serde_json::from_str(&json)
        .map_err(|error| format!("Failed to parse release notes catalog: {error}"))?;

    if document.schema_version != 1 {
        document.schema_version = 1;
    }
    normalize_release_notes(&mut document);

    let installed = semver(&app.package_info().version.to_string()).unwrap_or((0, 0, 0));
    let mut result = Vec::new();

    for (index, release) in document.releases.into_iter().enumerate() {
        if semver(&release.version)
            .map(|version| version > installed)
            .unwrap_or(false)
        {
            continue;
        }

        let version = release.version.clone();
        let title = release.title.clone();
        let subtitle = release.subtitle.clone();
        let published_at = release.release_date.clone();
        let sections = release.sections.clone();
        let images = release.images.clone();
        let resources = release.resources.clone();
        let body = release_markdown(&release);

        result.push(ReleaseChangelogItem {
            version: version.clone(),
            title,
            subtitle,
            published_at,
            body: Some(body),
            sections,
            images,
            resources,
            is_current: version == app.package_info().version.to_string(),
            is_latest: index == 0,
            html_url: String::new(),
        });
    }
    Ok(result)
}

// ═══════════════════════════════════════════════════════════════
// System IPC Handlers
// ═══════════════════════════════════════════════════════════════

/// Get the application identity and target platform for diagnostics and UI.
#[tauri::command]
pub async fn system_get_app_info(app: AppHandle) -> Result<AppInfo, String> {
    let package_info = app.package_info();
    Ok(AppInfo {
        name: package_info.name.clone(),
        version: package_info.version.to_string(),
        build_profile: if cfg!(debug_assertions) {
            "debug".to_string()
        } else {
            "release".to_string()
        },
        target_os: std::env::consts::OS.to_string(),
        target_arch: std::env::consts::ARCH.to_string(),
    })
}

/// Get the host OS locale and IANA timezone for first-run localization and region defaults.
#[tauri::command]
pub fn system_get_environment() -> SystemEnvironmentInfo {
    SystemEnvironmentInfo {
        os_locale: sys_locale::get_locale(),
        timezone: iana_time_zone::get_timezone().ok(),
    }
}

/// Fetch the local release notes catalog and filter it to the installed app version.
#[tauri::command]
pub async fn system_get_changelog(app: AppHandle) -> Result<Vec<ReleaseChangelogItem>, String> {
    load_release_notes_document(&app)
}

#[tauri::command]
pub async fn system_get_release_notes_state(app: AppHandle) -> Result<ReleaseNotesState, String> {
    read_release_notes_state(&app)
}

#[tauri::command]
pub async fn system_acknowledge_release_notes(
    app: AppHandle,
    version: String,
) -> Result<(), String> {
    let mut state = read_release_notes_state(&app)?;
    state.schema_version = 1;
    state.last_seen_version = Some(version);
    state.initialized = true;
    write_release_notes_state(&app, &state)
}

const UPDATE_CACHE_TTL_SECS: i64 = 6 * 60 * 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedUpdateState {
    pub schema_version: u32,
    pub checked_at_unix: i64,
    pub result: UpdateCheckResult,
}

fn read_cached_update_state(app: &AppHandle) -> Option<CachedUpdateState> {
    let state = read_persisted_app_state(app).ok()?;
    let cached = state.update_check?;
    let installed_version = app.package_info().version.to_string();
    if cached.result.current_version != installed_version {
        return None;
    }
    Some(cached)
}

fn write_cached_update_state(app: &AppHandle, result: &UpdateCheckResult) {
    let Ok(mut state) = read_persisted_app_state(app) else {
        return;
    };
    state.schema_version = 1;
    state.update_check = Some(CachedUpdateState {
        schema_version: 1,
        checked_at_unix: chrono::Utc::now().timestamp(),
        result: result.clone(),
    });
    let _ = write_persisted_app_state(app, &state);
}

/// Return the last cached update check result from `app_data_dir/app-state.json`
/// without making any network requests.
#[tauri::command]
pub async fn system_get_cached_update_state(
    app: AppHandle,
) -> Result<Option<UpdateCheckResult>, String> {
    Ok(read_cached_update_state(&app).map(|cached| cached.result))
}

/// Check for a signed update using the configured updater endpoint, persisting
/// the latest result locally in `app_data_dir/app-state.json`.
#[tauri::command]
pub async fn system_check_for_updates(
    app: AppHandle,
    force: Option<bool>,
) -> Result<UpdateCheckResult, String> {
    use tauri_plugin_updater::UpdaterExt;

    let current_version = app.package_info().version.to_string();
    if is_staging_build(&app.config().identifier) {
        return Ok(UpdateCheckResult {
            current_version: current_version.clone(),
            latest_version: current_version,
            has_update: false,
            release_notes: None,
            release_date: None,
            release_url: None,
            channel: "staging".to_string(),
            status: "unavailable".to_string(),
            error_message: Some("Updates are not configured for staging builds.".to_string()),
        });
    }

    if !force.unwrap_or(false) {
        if let Some(cached) = read_cached_update_state(&app) {
            let age = chrono::Utc::now().timestamp() - cached.checked_at_unix;
            if age >= 0 && age < UPDATE_CACHE_TTL_SECS && cached.result.status != "unavailable" {
                return Ok(cached.result);
            }
        }
    }

    let updater = app.updater().map_err(|e| e.to_string())?;
    let update = updater.check().await.map_err(|e| e.to_string())?;

    let result = match update {
        Some(update) => UpdateCheckResult {
            current_version,
            latest_version: update.version.to_string(),
            has_update: true,
            release_notes: update.body.clone(),
            release_date: update.date.map(|date| date.to_string()),
            release_url: None,
            channel: "stable".to_string(),
            status: "update_available".to_string(),
            error_message: None,
        },
        None => UpdateCheckResult {
            current_version: current_version.clone(),
            latest_version: current_version,
            has_update: false,
            release_notes: None,
            release_date: None,
            release_url: None,
            channel: "stable".to_string(),
            status: "up_to_date".to_string(),
            error_message: None,
        },
    };
    write_cached_update_state(&app, &result);
    Ok(result)
}

#[tauri::command]
pub async fn system_download_update(
    app: AppHandle,
    pending: State<'_, PendingUpdateState>,
) -> Result<String, String> {
    use tauri_plugin_updater::UpdaterExt;

    let _download_guard = pending.download_lock.lock().await;
    if is_staging_build(&app.config().identifier) {
        return Err("Updates are not configured for staging builds.".to_string());
    }
    let update = app
        .updater()
        .map_err(|error| format!("Failed to initialize updater: {error}"))?
        .check()
        .await
        .map_err(|error| format!("Failed to check for updates: {error}"))?
        .ok_or_else(|| "No update is currently available.".to_string())?;

    let version = update.version.clone();
    let progress_app = app.clone();
    let mut downloaded_bytes = 0_u64;
    let bytes = update
        .download(
            move |chunk_length, total_bytes| {
                downloaded_bytes = downloaded_bytes.saturating_add(chunk_length as u64);
                if let Err(error) = progress_app.emit(
                    "desktop-update-progress",
                    UpdateDownloadProgress {
                        downloaded_bytes,
                        total_bytes,
                    },
                ) {
                    tracing::warn!(%error, "Could not report desktop update download progress");
                }
            },
            || tracing::info!("Update download and signature verification finished"),
        )
        .await
        .map_err(|error| format!("Failed to download or verify update: {error}"))?;

    *pending.pending.lock().await = Some(PendingUpdate { update, bytes });
    Ok(version)
}

#[tauri::command]
pub async fn system_install_update(
    app: AppHandle,
    pending: State<'_, PendingUpdateState>,
) -> Result<(), String> {
    // Take an automatic safety backup of the local SQLite database before applying an update.
    if let (Some(app_state), Some(conn_state)) = (
        app.try_state::<BackendState>()
            .and_then(|backend| backend.try_get()),
        app.try_state::<super::connection_cmds::ConnectionState>(),
    ) {
        let config_opt = conn_state.config.read().ok().map(|guard| guard.clone());
        if let Some(config) = config_opt
            && config.mode == crate::connection::ConnectionMode::Local
        {
            if let Err(error) = crate::features::database_manager::execute_backup(
                &conn_state.app_data_dir,
                &config,
                &app_state.db,
                None,
            )
            .await
            {
                tracing::warn!(%error, "Pre-update SQLite safety backup failed; continuing update");
            }
        }
    }

    let pending_update = pending
        .pending
        .lock()
        .await
        .take()
        .ok_or_else(|| "Download an update before applying it.".to_string())?;

    if let Err(error) = pending_update.update.install(&pending_update.bytes) {
        *pending.pending.lock().await = Some(pending_update);
        return Err(format!("Failed to install downloaded update: {error}"));
    }

    app.restart();
}

/// System health check.
#[tauri::command]
pub async fn system_health(
    backend: State<'_, BackendState>,
) -> Result<orbis_app::services::HealthResponse, String> {
    let state = backend.get()?;
    Ok(state.server_state.system_service.health().await)
}

/// Check if any organization exists in the system.
#[tauri::command]
pub async fn system_has_organization(backend: State<'_, BackendState>) -> Result<bool, String> {
    let state = backend.get()?;
    state
        .server_state
        .system_service
        .has_organization()
        .await
        .map_err(|e| e.to_string())
}

/// Get organization readiness status.
#[tauri::command]
pub async fn system_get_readiness(
    backend: State<'_, BackendState>,
) -> Result<orbis_app::services::OrganizationReadiness, String> {
    let state = backend.get()?;
    state
        .server_state
        .system_service
        .get_readiness()
        .await
        .map_err(|e| e.to_string())
}

/// Get system entitlement summary.
#[tauri::command]
pub async fn system_get_entitlement(
    backend: State<'_, BackendState>,
) -> Result<orbis_domain::entities::entitlement::EntitlementResult, String> {
    let state = backend.get()?;
    use orbis_app::ports::entitlement::EntitlementProvider;
    let bridge = orbis_infra::adapters::license_runtime::LicenseEntitlementBridge::new(
        state.server_state.license_runtime.clone(),
    );
    bridge
        .check_entitlement("orbis_desktop", "default")
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::is_staging_build;

    #[test]
    fn staging_identifier_disables_stable_updater() {
        assert!(is_staging_build("com.mulverse.orbis.staging"));
        assert!(!is_staging_build("com.mulverse.orbis"));
        assert!(!is_staging_build("com.mulverse.orbis.dev"));
    }
}
