pub mod auth;
pub mod db;
pub mod routes;

use db::MinistryDb;
use routes::{build_router, spawn_outbox_worker};
use std::net::SocketAddr;

pub async fn serve(db: MinistryDb, port: u16) -> Result<(), String> {
    spawn_outbox_worker(db.clone());
    let app = build_router(db);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("Failed to bind ministry-api on {addr}: {e}"))?;

    tracing::info!("orbis-ministry-api listening on http://{addr}");
    axum::serve(listener, app)
        .await
        .map_err(|e| format!("ministry-api server error: {e}"))
}
