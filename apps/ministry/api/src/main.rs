use orbis_ministry_api::db::MinistryDb;
use orbis_ministry_api::serve;
use std::path::PathBuf;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "orbis_ministry_api=info".into()),
        )
        .init();

    let port: u16 = std::env::var("MINISTRY_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3100);

    let db = match std::env::var("MINISTRY_DATABASE_URL") {
        Ok(url) if !url.trim().is_empty() => MinistryDb::connect_url(&url)
            .await
            .expect("Failed to connect MINISTRY_DATABASE_URL"),
        _ => {
            let path = PathBuf::from(
                std::env::var("MINISTRY_DB_PATH")
                    .unwrap_or_else(|_| "./data/ministry.db".to_string()),
            );
            MinistryDb::connect_sqlite(&path)
                .await
                .expect("Failed to initialize SQLite ministry.db")
        }
    };

    if let Err(err) = serve(db, port).await {
        tracing::error!("{err}");
        std::process::exit(1);
    }
}
