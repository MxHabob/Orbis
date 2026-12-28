//! Orbis Live — Optional Live Virtual Classroom & WebRTC Sidecar Client.
//!
//! Compiled only when the `live` Cargo feature is enabled.
//! Heavy media processing runs in an external LiveKit sidecar (or external providers
//! like Zoom/Meet/Jitsi); this crate handles room coordination, enrollment checks,
//! token issuance, auto-attendance, and webhooks.

pub mod api;
pub mod livekit;

use axum::{
    Router,
    routing::{get, patch, post},
};
use orbis_entitlements::{ModuleDescriptor, ModuleId};

use api::LiveState;

/// Return the module descriptor for `ModuleRegistry`.
pub fn descriptor() -> ModuleDescriptor {
    ModuleDescriptor {
        id: ModuleId::Live,
        display_name: "Orbis Live",
        route_prefix: "/api/v1/live",
        mandatory: false,
    }
}

/// Build the authenticated `orbis-live` router (protected by entitlement + permission middleware).
pub fn routes(state: LiveState) -> Router {
    Router::new()
        .route("/api/v1/live/status", get(api::status))
        .route(
            "/api/v1/live/sessions",
            get(api::list_sessions).post(api::create_session),
        )
        .route(
            "/api/v1/live/sessions/:id",
            patch(api::update_session).delete(api::delete_session),
        )
        .route("/api/v1/live/sessions/:id/start", post(api::start_session))
        .route("/api/v1/live/sessions/:id/end", post(api::end_session))
        .route(
            "/api/v1/live/sessions/:id/cancel",
            post(api::cancel_session),
        )
        .route(
            "/api/v1/live/sessions/:id/join-token",
            post(api::join_token),
        )
        .route(
            "/api/v1/live/sessions/:id/moderation/participant",
            post(api::moderate_participant),
        )
        .route(
            "/api/v1/live/sessions/:id/moderation/mute-all",
            post(api::mute_all),
        )
        .route(
            "/api/v1/live/sessions/:id/moderation/room",
            post(api::update_room_moderation),
        )
        .with_state(state)
}

/// Build the LiveKit webhook router (authenticated via LiveKit JWT + SHA-256 body hash).
pub fn webhook_routes(state: LiveState) -> Router {
    Router::new()
        .route(
            "/api/v1/live/webhooks/livekit",
            post(api::handle_livekit_webhook),
        )
        .with_state(state)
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
