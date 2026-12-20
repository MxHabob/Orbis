use sea_orm::{ConnectOptions, Database, DatabaseConnection, SqlxSqliteConnector};
use std::str::FromStr;
use std::sync::{Arc, Mutex, RwLock};

/// Swappable desktop backend state so database switches, restores, and mode
/// changes take effect immediately without requiring an app restart.
#[derive(Default)]
pub struct BackendState {
    inner: RwLock<Option<AppState>>,
}

impl BackendState {
    pub fn get(&self) -> Result<AppState, String> {
        self.inner
            .read()
            .map_err(|e| format!("Backend state lock error: {e}"))?
            .clone()
            .ok_or_else(|| "The application backend is not initialized.".to_string())
    }

    pub fn try_get(&self) -> Option<AppState> {
        self.inner.read().ok().and_then(|guard| guard.clone())
    }

    pub fn is_initialized(&self) -> bool {
        self.inner
            .read()
            .map(|guard| guard.is_some())
            .unwrap_or(false)
    }

    pub async fn replace(&self, next: Option<AppState>) -> Result<(), String> {
        let previous = {
            let mut guard = self
                .inner
                .write()
                .map_err(|e| format!("Backend state lock error: {e}"))?;
            std::mem::replace(&mut *guard, next)
        };
        if let Some(prev) = previous {
            prev.shutdown().await;
        }
        Ok(())
    }

    pub async fn shutdown(&self) {
        let previous = { self.inner.write().ok().and_then(|mut guard| guard.take()) };
        if let Some(prev) = previous {
            prev.shutdown().await;
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub db: DatabaseConnection,
    database_target: Arc<str>,
    pub server_state: orbis_server::state::AppState,
    pub server_router: axum::Router,
    pub camera_stream_manager: Arc<crate::features::camera_stream::CameraStreamManager>,
    pub app_data_dir: std::path::PathBuf,
    background_tasks: Arc<Mutex<Vec<tokio::task::AbortHandle>>>,
}

impl AppState {
    pub(crate) fn uses_database(&self, database_url: &str) -> bool {
        self.database_target.as_ref() == database_url
    }

    pub async fn shutdown(&self) {
        if let Ok(mut handles) = self.background_tasks.lock() {
            for handle in handles.drain(..) {
                handle.abort();
            }
        }
        self.camera_stream_manager.stop().await;
        if let Err(err) = self.db.clone().close().await {
            tracing::warn!("Desktop database close failed during shutdown: {err}");
        }
    }

    pub async fn init(
        app_data_dir: &std::path::Path,
        db_url: &str,
        migrate: bool,
    ) -> Result<Self, String> {
        let db = if db_url.starts_with("sqlite:") {
            let sqlite_opts = sea_orm::sqlx::sqlite::SqliteConnectOptions::from_str(db_url)
                .map_err(|e| format!("Invalid SQLite URL: {e}"))?
                .journal_mode(sea_orm::sqlx::sqlite::SqliteJournalMode::Wal)
                .synchronous(sea_orm::sqlx::sqlite::SqliteSynchronous::Normal)
                .foreign_keys(true)
                .busy_timeout(std::time::Duration::from_secs(15))
                .pragma("temp_store", "MEMORY")
                .pragma("cache_size", "-64000")
                .pragma("mmap_size", "268435456");

            let pool = sea_orm::sqlx::sqlite::SqlitePoolOptions::new()
                .max_connections(6)
                .acquire_timeout(std::time::Duration::from_secs(15))
                .connect_with(sqlite_opts)
                .await
                .map_err(|e| e.to_string())?;

            SqlxSqliteConnector::from_sqlx_sqlite_pool(pool)
        } else {
            let mut connect_options = ConnectOptions::new(db_url.to_owned());
            connect_options
                .max_connections(20)
                .connect_timeout(std::time::Duration::from_secs(10))
                .acquire_timeout(std::time::Duration::from_secs(15))
                .sqlx_logging(false);

            Database::connect(connect_options)
                .await
                .map_err(|e| e.to_string())?
        };

        let mfa_encryption_key = Self::load_or_generate_mfa_encryption_key(app_data_dir)?;

        use orbis_infra::migration::{Migrator, pending_migration_names, run_migrations};
        use sea_orm_migration::{MigratorTrait, SchemaManager};
        if migrate {
            run_migrations(&db).await.map_err(|e| e.to_string())?;
        } else {
            if !SchemaManager::new(&db)
                .has_table("seaql_migrations")
                .await
                .map_err(|e| e.to_string())?
            {
                let pending_count = Migrator::migrations().len();
                return Err(format!(
                    "SCHEMA_MIGRATION_REQUIRED:{pending_count}:Orbis schema has not been initialized"
                ));
            }
            let pending = pending_migration_names(&db)
                .await
                .map_err(|e| e.to_string())?;
            if !pending.is_empty() {
                return Err(format!(
                    "SCHEMA_MIGRATION_REQUIRED:{}:Database schema updates are required",
                    pending.len()
                ));
            }
        }

        let app_version = env!("CARGO_PKG_VERSION").to_string();
        let mulverse_url = std::env::var("MULVERSE_API_URL").ok();
        let license_data_dir = std::env::var_os("ORBIS_LICENSE_DATA_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| app_data_dir.to_path_buf());
        let license_runtime: Arc<dyn orbis_app::ports::license::LicenseRuntime> = Arc::new(
            orbis_infra::adapters::license_runtime::MulverseLicenseRuntime::new(
                &license_data_dir,
                &app_version,
                mulverse_url.as_deref(),
            )
            .map_err(|e| format!("Failed to create license runtime: {e}"))?,
        );
        license_runtime
            .initialize()
            .await
            .map_err(|e| format!("Failed to initialize license runtime: {e}"))?;

        let jwt_secret = Self::load_or_generate_jwt_secret(app_data_dir)?;
        let server_mulverse = Arc::new(
            orbis_infra::adapters::mulverse_client::MulverseClient::new()
                .map_err(|e| e.to_string())?,
        );
        let server_state = orbis_server::state::AppState::build(
            db.clone(),
            license_runtime.clone(),
            server_mulverse,
            jwt_secret,
            mfa_encryption_key,
        );
        let server_router = orbis_server::app_router(server_state.clone());

        let camera_stream_manager = Arc::new(
            crate::features::camera_stream::CameraStreamManager::new(app_data_dir),
        );

        if let Err(err) = server_state.report_service.recover_pending_jobs().await {
            tracing::warn!("Desktop pending report job recovery failed: {err}");
        }

        let event_delivery_handle = orbis_infra::event_delivery::spawn(
            db.clone(),
            server_state.notification_service.clone(),
            server_state.storage_resolver.clone(),
            server_state.student_service.clone(),
            server_state.finance_service.clone(),
        );

        let autopilot_scheduler =
            Arc::new(orbis_infra::autopilot::scheduler::AutopilotScheduler::new(
                server_state.autopilot_service.clone(),
                server_state.org_repo.clone(),
            ));
        let scheduler_handle = autopilot_scheduler.spawn(60);

        let license_sync_handle =
            orbis_infra::adapters::license_runtime::spawn_background_sync(license_runtime, 30);

        let report_cleanup_service = server_state.report_service.clone();
        let report_cleanup_handle = tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(60 * 60));
            interval.tick().await;
            loop {
                interval.tick().await;
                match report_cleanup_service.cleanup_expired_reports().await {
                    Ok(removed) if removed > 0 => {
                        tracing::info!(removed, "Desktop expired report files cleaned up");
                    }
                    Ok(_) => {}
                    Err(err) => {
                        tracing::warn!("Desktop expired report cleanup failed: {err}");
                    }
                }
            }
        });

        let notification_cleanup = server_state.notification_service.clone();
        let desktop_session_repo = server_state.session_repo.clone();
        let cleanup_handle = tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(60 * 60 * 6));
            interval.tick().await;
            loop {
                interval.tick().await;
                match notification_cleanup.cleanup_expired().await {
                    Ok(removed) if removed > 0 => {
                        tracing::info!(removed, "Desktop expired notifications cleaned up");
                    }
                    Ok(_) => {}
                    Err(err) => {
                        tracing::warn!("Desktop expired notification cleanup failed: {err}");
                    }
                }
                let cutoff = chrono::Utc::now() - chrono::Duration::days(7);
                if let Err(err) = desktop_session_repo.cleanup_expired(cutoff).await {
                    tracing::warn!("Desktop expired session cleanup failed: {err}");
                }
            }
        });

        let background_tasks = Arc::new(Mutex::new(vec![
            event_delivery_handle.abort_handle(),
            scheduler_handle.abort_handle(),
            license_sync_handle.abort_handle(),
            report_cleanup_handle.abort_handle(),
            cleanup_handle.abort_handle(),
        ]));

        Ok(Self {
            db,
            database_target: Arc::from(db_url),
            server_state,
            server_router,
            camera_stream_manager,
            app_data_dir: app_data_dir.to_path_buf(),
            background_tasks,
        })
    }

    /// Load or generate a per-installation JWT secret.
    /// Stored in AppData/jwt_secret — never hardcoded.
    fn load_or_generate_jwt_secret(app_data_dir: &std::path::Path) -> Result<String, String> {
        let secret_path = app_data_dir.join("jwt_secret");
        if secret_path.exists() {
            std::fs::read_to_string(&secret_path)
                .map(|s| s.trim().to_string())
                .map_err(|e| format!("Failed to read JWT secret: {e}"))
        } else {
            use rand::Rng;
            let secret: String = rand::thread_rng()
                .sample_iter(&rand::distributions::Alphanumeric)
                .take(64)
                .map(char::from)
                .collect();
            if let Some(parent) = secret_path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create AppData dir: {e}"))?;
            }
            write_private_secret(&secret_path, &secret)
                .map_err(|e| format!("Failed to write JWT secret: {e}"))?;
            Ok(secret)
        }
    }

    fn load_or_generate_mfa_encryption_key(
        app_data_dir: &std::path::Path,
    ) -> Result<String, String> {
        let key_path = app_data_dir.join("mfa_encryption_key");
        if key_path.exists() {
            std::fs::read_to_string(&key_path)
                .map(|key| key.trim().to_string())
                .map_err(|error| format!("Failed to read MFA encryption key: {error}"))
        } else {
            use rand::Rng;
            let key: String = rand::thread_rng()
                .sample_iter(&rand::distributions::Alphanumeric)
                .take(64)
                .map(char::from)
                .collect();
            if let Some(parent) = key_path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|error| format!("Failed to create AppData dir: {error}"))?;
            }
            write_private_secret(&key_path, &key)
                .map_err(|error| format!("Failed to write MFA encryption key: {error}"))?;
            Ok(key)
        }
    }
}

fn write_private_secret(path: &std::path::Path, contents: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()?;
    Ok(())
}
