use orbis_worker::WorkerConfig;
use sea_orm::Database;
use tracing::{error, info};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let config = match WorkerConfig::from_env() {
        Ok(cfg) => cfg,
        Err(err) => {
            error!("{err}");
            std::process::exit(1);
        }
    };

    info!(
        autopilot_tick_secs = config.autopilot_tick_secs,
        event_poll_interval_ms = config.event_poll_interval_ms,
        "Starting orbis-worker"
    );

    let db = match Database::connect(&config.database_url).await {
        Ok(conn) => conn,
        Err(err) => {
            error!("Failed to connect to database: {err}");
            std::process::exit(1);
        }
    };

    if let Err(err) = db.ping().await {
        error!("Database ping failed on startup: {err}");
        std::process::exit(1);
    }

    info!("orbis-worker connected to database; awaiting scheduled ticks or shutdown signal");

    let mut tick_interval = tokio::time::interval(config.autopilot_interval());
    loop {
        tokio::select! {
            _ = tick_interval.tick() => {
                // Background worker tick hook for decoupled event delivery,
                // autopilot schedules, and async module jobs.
            }
            signal = tokio::signal::ctrl_c() => {
                if let Err(err) = signal {
                    error!("Failed to listen for shutdown signal: {err}");
                }
                break;
            }
        }
    }

    info!("orbis-worker shutting down gracefully");
}
