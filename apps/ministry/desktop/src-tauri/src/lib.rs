use orbis_ministry_api::db::MinistryDb;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .expect("Failed to resolve app_data_dir");
            let db_path = data_dir.join("ministry_office.db");

            tauri::async_runtime::spawn(async move {
                match MinistryDb::connect_sqlite(&db_path).await {
                    Ok(db) => {
                        let port = db
                            .get_office_settings()
                            .await
                            .map(|s| s.listen_port)
                            .unwrap_or(3100);
                        if let Err(err) = orbis_ministry_api::serve(db, port).await {
                            tracing::error!("Embedded ministry API failed: {err}");
                        }
                    }
                    Err(err) => {
                        tracing::error!("Failed to initialize ministry SQLite db: {err}");
                    }
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
