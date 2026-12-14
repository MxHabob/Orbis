//! Orbis Live — Optional Live Virtual Classroom & WebRTC Sidecar Client.
//!
//! Compiled only when the `live` Cargo feature is enabled.
//! Heavy media processing runs in an external LiveKit sidecar; this crate
//! handles room coordination and token issuance.

use axum::{Json, Router, routing::get};
use orbis_entitlements::{ModuleDescriptor, ModuleId};
use serde::Serialize;

#[derive(Serialize)]
pub struct LiveModuleStatus {
    pub module: &'static str,
    pub status: &'static str,
}

/// Return the module descriptor for `ModuleRegistry`.
pub fn descriptor() -> ModuleDescriptor {
    ModuleDescriptor {
        id: ModuleId::Live,
        display_name: "Orbis Live",
        route_prefix: "/api/v1/live",
        mandatory: false,
    }
}

async fn status() -> Json<LiveModuleStatus> {
    Json(LiveModuleStatus {
        module: ModuleId::Live.as_str(),
        status: "ready",
    })
}

/// Build the `orbis-live` router.
pub fn routes<S>() -> Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    Router::new().route("/api/v1/live/status", get(status))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptor_matches_live_module() {
        let d = descriptor();
        assert_eq!(d.id, ModuleId::Live);
        assert!(!d.mandatory);
        assert_eq!(d.route_prefix, "/api/v1/live");
    }
}
