//! Connection Tauri IPC commands — manage connection setup before AppState exists.
//!
//! These commands can be called BEFORE the database is connected.
//! They read/write the connection config file, validate endpoints, and perform health checks.

use crate::connection::{
    ApiConfig, ConnectionConfig, ConnectionMode, ConnectionValidation, LocalConfig,
    RemoteHealthResult,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::{Emitter, Manager, State};

/// Managed state for connection config — available before database init.
pub struct ConnectionState {
    pub app_data_dir: std::path::PathBuf,
    pub config: Arc<std::sync::RwLock<ConnectionConfig>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveConfigRequest {
    pub mode: String,
    pub server_url: Option<String>,
    pub database_engine: Option<String>,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub database_name: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub ssl_mode: Option<String>,
    pub db_filename: Option<String>,
    pub custom_path: Option<String>,
    pub wal_mode: Option<bool>,
    pub busy_timeout_ms: Option<u64>,
}

/// Get the current connection configuration (sanitized so passwords aren't exposed).
#[tauri::command]
pub async fn connection_get_config(
    conn_state: State<'_, ConnectionState>,
) -> Result<ConnectionConfig, String> {
    let config = conn_state
        .config
        .read()
        .map_err(|e| format!("Lock error: {e}"))?;
    Ok(config.sanitized())
}

/// Update the connection configuration and persist to disk.
#[tauri::command]
pub async fn connection_set_config(
    conn_state: State<'_, ConnectionState>,
    mode: String,
    server_url: Option<String>,
    db_filename: Option<String>,
    custom_path: Option<String>,
    wal_mode: Option<bool>,
    busy_timeout_ms: Option<u64>,
) -> Result<ConnectionConfig, String> {
    let existing = conn_state
        .config
        .read()
        .map_err(|e| format!("Lock error: {e}"))?
        .clone();

    let new_config = match mode.as_str() {
        "local" => ConnectionConfig {
            mode: ConnectionMode::Local,
            local: Some(LocalConfig {
                db_filename: db_filename
                    .filter(|filename| !filename.trim().is_empty())
                    .ok_or("Choose a database file name")?,
                custom_path: custom_path.filter(|p| !p.trim().is_empty()),
                wal_mode: wal_mode.unwrap_or(true),
                busy_timeout_ms: busy_timeout_ms.unwrap_or(5000),
            }),
            api: None,
            settings: existing.settings,
        },
        "remote" | "api" => {
            let url = server_url.ok_or("Server URL is required for remote mode")?;
            let url = crate::connection::normalize_server_url(&url)?;
            ConnectionConfig {
                mode: ConnectionMode::Api,
                local: None,
                api: Some(ApiConfig { server_url: url }),
                settings: existing.settings,
            }
        }
        _ => return Err(format!("Invalid connection mode: {mode}")),
    };

    // Save to disk
    new_config.save(&conn_state.app_data_dir)?;

    // Update in-memory state
    let mut config = conn_state
        .config
        .write()
        .map_err(|e| format!("Lock error: {e}"))?;
    *config = new_config.clone();

    Ok(new_config.sanitized())
}

/// Reset connection to default local configuration.
#[tauri::command]
pub async fn connection_reset(
    conn_state: State<'_, ConnectionState>,
) -> Result<ConnectionConfig, String> {
    let default_config = ConnectionConfig::default_local();
    let config_path = ConnectionConfig::config_path(&conn_state.app_data_dir);
    if config_path.exists() {
        std::fs::remove_file(&config_path)
            .map_err(|error| format!("Failed to reset connection configuration: {error}"))?;
    }

    let mut config = conn_state
        .config
        .write()
        .map_err(|e| format!("Lock error: {e}"))?;
    *config = default_config.clone();

    Ok(default_config)
}

/// Validate the current connection configuration.
#[tauri::command]
pub async fn connection_validate(
    conn_state: State<'_, ConnectionState>,
) -> Result<ConnectionValidation, String> {
    if !ConnectionConfig::config_path(&conn_state.app_data_dir).exists() {
        return Ok(ConnectionValidation {
            is_valid: false,
            mode: "unconfigured".to_string(),
            message: "Choose a database or server connection to continue".to_string(),
            resolved_url: None,
            resolved_path: None,
        });
    }
    let config = conn_state
        .config
        .read()
        .map_err(|e| format!("Lock error: {e}"))?;
    Ok(config.validate(&conn_state.app_data_dir))
}

/// Check health of a remote server.
#[tauri::command]
pub async fn connection_check_remote_health(
    server_url: String,
) -> Result<RemoteHealthResult, String> {
    Ok(crate::connection::check_remote_health(&server_url).await)
}

/// Connect to the configured database and initialize AppState.
/// This is the key command that transitions from "connection setup" to "connected".
#[tauri::command]
pub async fn connection_connect(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    conn_state: State<'_, ConnectionState>,
) -> Result<serde_json::Value, String> {
    let _lock = crate::features::database_manager::OPERATION_LOCK
        .lock()
        .await;
    let config = conn_state
        .config
        .read()
        .map_err(|e| format!("Lock error: {e}"))?
        .clone();

    // Validate first
    let validation = config.validate(&conn_state.app_data_dir);
    if !validation.is_valid {
        return Err(validation.message);
    }

    let backend_state = app.state::<crate::state::BackendState>();

    match config.mode {
        ConnectionMode::Local => {
            let db_url = config
                .resolve_database_url(&conn_state.app_data_dir)?
                .ok_or_else(|| {
                    "No database URL is configured for local connection mode".to_string()
                })?;
            let already_connected = backend_state
                .try_get()
                .is_some_and(|active| active.uses_database(&db_url));
            if !already_connected {
                backend_state.replace(None).await?;
                let app_state =
                    crate::state::AppState::init(&conn_state.app_data_dir, &db_url, true)
                        .await
                        .map_err(|e| {
                            format!("Failed to initialize local database connection: {e}")
                        })?;
                backend_state.replace(Some(app_state)).await?;
            }
            if window.label() != "main" {
                let _ = app.emit_to("main", "connection-updated", ());
            }
            Ok(serde_json::json!({
                "connected": true,
                "mode": "local",
                "message": "Connected to local database"
            }))
        }
        ConnectionMode::Api => {
            let server_url = validation
                .resolved_url
                .ok_or("Remote server URL not configured")?;

            // Health check first
            let health = crate::connection::check_remote_health(&server_url).await;
            if !health.reachable {
                return Err(format!(
                    "Cannot connect to remote server: {}",
                    health
                        .error
                        .unwrap_or_else(|| "Server unreachable".to_string())
                ));
            }

            // Shut down any previously active local backend cleanly when switching to API mode
            backend_state.replace(None).await?;
            if window.label() != "main" {
                let _ = app.emit_to("main", "connection-updated", ());
            }

            Ok(serde_json::json!({
                "connected": true,
                "mode": "api",
                "server_url": server_url,
                "server_version": health.version,
                "message": "Connected to Orbis API"
            }))
        }
    }
}
