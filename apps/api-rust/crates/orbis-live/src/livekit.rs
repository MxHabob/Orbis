//! LiveKit JWT Access Token issuance & Webhook signature verification.

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use chrono::Utc;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone)]
pub struct LiveKitConfig {
    pub url: String,
    pub api_key: String,
    pub api_secret: String,
}

impl LiveKitConfig {
    /// Load LiveKit configuration from environment variables (`LIVEKIT_URL`, `LIVEKIT_API_KEY`, `LIVEKIT_API_SECRET`).
    pub fn from_env() -> Option<Self> {
        let url = std::env::var("LIVEKIT_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())?;
        let api_key = std::env::var("LIVEKIT_API_KEY")
            .ok()
            .filter(|s| !s.trim().is_empty())?;
        let api_secret = std::env::var("LIVEKIT_API_SECRET")
            .ok()
            .filter(|s| !s.trim().is_empty())?;
        Some(Self {
            url,
            api_key,
            api_secret,
        })
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoGrant {
    pub room_join: bool,
    pub room: String,
    pub room_admin: bool,
    pub can_publish: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub can_publish_sources: Option<Vec<String>>,
    pub can_subscribe: bool,
    pub can_publish_data: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hidden: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize)]
struct LiveKitClaims {
    iss: String,
    sub: String,
    name: Option<String>,
    nbf: i64,
    exp: i64,
    video: VideoGrant,
}

#[derive(Debug, Deserialize)]
struct WebhookClaims {
    iss: String,
    sha256: String,
}

/// Issue a short-lived signed LiveKit Access Token (JWT HS256).
pub fn issue_access_token(
    config: &LiveKitConfig,
    identity: &str,
    name: Option<&str>,
    grant: VideoGrant,
    ttl_secs: i64,
) -> Result<String, String> {
    let now = Utc::now().timestamp();
    let claims = LiveKitClaims {
        iss: config.api_key.clone(),
        sub: identity.to_string(),
        name: name.map(ToString::to_string),
        nbf: now - 5,
        exp: now + ttl_secs.max(60),
        video: grant,
    };

    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(config.api_secret.as_bytes()),
    )
    .map_err(|e| format!("Failed to encode LiveKit JWT: {e}"))
}

/// Verify a LiveKit Webhook `Authorization` header against the raw request body.
/// LiveKit signs a JWT with `api_secret` containing `iss == api_key` and `sha256 == base64(SHA256(body))`.
pub fn verify_webhook_signature(
    config: &LiveKitConfig,
    auth_header: &str,
    raw_body: &[u8],
) -> Result<(), String> {
    let token = auth_header
        .strip_prefix("Bearer ")
        .unwrap_or(auth_header)
        .trim();
    if token.is_empty() {
        return Err("Missing LiveKit webhook authorization token".to_string());
    }

    let mut validation = Validation::new(Algorithm::HS256);
    validation.validate_exp = false;
    let decoded = decode::<WebhookClaims>(
        token,
        &DecodingKey::from_secret(config.api_secret.as_bytes()),
        &validation,
    )
    .map_err(|e| format!("Invalid LiveKit webhook JWT: {e}"))?;

    if decoded.claims.iss != config.api_key {
        return Err("LiveKit webhook issuer mismatch".to_string());
    }

    let mut hasher = Sha256::new();
    hasher.update(raw_body);
    let expected_hash = BASE64_STANDARD.encode(hasher.finalize());
    if decoded.claims.sha256 != expected_hash {
        return Err("LiveKit webhook body SHA-256 mismatch".to_string());
    }

    Ok(())
}

/// Convert a LiveKit WebSocket URL (`wss://` / `ws://`) to its Twirp HTTP base URL.
pub fn twirp_http_url(ws_url: &str) -> Result<String, String> {
    let trimmed = ws_url.trim().trim_end_matches('/');
    if let Some(rest) = trimmed.strip_prefix("wss://") {
        Ok(format!("https://{rest}"))
    } else if let Some(rest) = trimmed.strip_prefix("ws://") {
        Ok(format!("http://{rest}"))
    } else if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        Ok(trimmed.to_string())
    } else {
        Err(format!("Unsupported LiveKit URL scheme: {trimmed}"))
    }
}

/// Issue a short-lived server-to-server admin token for LiveKit RoomService Twirp calls.
pub fn issue_room_admin_token(config: &LiveKitConfig, room: &str) -> Result<String, String> {
    issue_access_token(
        config,
        "orbis-server",
        None,
        VideoGrant {
            room_join: false,
            room: room.to_string(),
            room_admin: true,
            can_publish: false,
            can_publish_sources: None,
            can_subscribe: false,
            can_publish_data: false,
            hidden: Some(true),
        },
        60,
    )
}

async fn post_twirp<B: Serialize, R: for<'de> Deserialize<'de>>(
    client: &reqwest::Client,
    config: &LiveKitConfig,
    room: &str,
    method: &str,
    body: &B,
) -> Result<R, String> {
    let base = twirp_http_url(&config.url)?;
    let token = issue_room_admin_token(config, room)?;
    let url = format!("{base}/twirp/livekit.RoomService/{method}");
    let resp = client
        .post(&url)
        .bearer_auth(token)
        .json(body)
        .send()
        .await
        .map_err(|e| format!("LiveKit {method} request failed: {e}"))?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("LiveKit {method} returned {status}: {text}"));
    }
    resp.json::<R>()
        .await
        .map_err(|e| format!("Invalid LiveKit {method} response: {e}"))
}

#[derive(Serialize)]
struct UpdateParticipantBody<'a> {
    room: &'a str,
    identity: &'a str,
    permission: ParticipantPermissionBody,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ParticipantPermissionBody {
    can_subscribe: bool,
    can_publish: bool,
    can_publish_data: bool,
    can_publish_sources: Vec<i32>,
}

/// Update a participant's LiveKit publish/data permissions in real time.
/// TrackSource enum values in LiveKit protobuf: 1=CAMERA, 2=MICROPHONE, 3=SCREEN_SHARE.
pub async fn update_participant_permission(
    client: &reqwest::Client,
    config: &LiveKitConfig,
    room: &str,
    identity: &str,
    can_publish_audio: bool,
    can_publish_video: bool,
    can_publish_screen: bool,
    can_publish_data: bool,
) -> Result<(), String> {
    let mut sources = Vec::new();
    if can_publish_video {
        sources.push(1);
    }
    if can_publish_audio {
        sources.push(2);
    }
    if can_publish_screen {
        sources.push(3);
    }
    let can_publish = !sources.is_empty();
    let _: serde_json::Value = post_twirp(
        client,
        config,
        room,
        "UpdateParticipant",
        &UpdateParticipantBody {
            room,
            identity,
            permission: ParticipantPermissionBody {
                can_subscribe: true,
                can_publish,
                can_publish_data,
                can_publish_sources: sources,
            },
        },
    )
    .await?;
    Ok(())
}

/// Remove a participant from a LiveKit room immediately.
pub async fn remove_participant(
    client: &reqwest::Client,
    config: &LiveKitConfig,
    room: &str,
    identity: &str,
) -> Result<(), String> {
    #[derive(Serialize)]
    struct Body<'a> {
        room: &'a str,
        identity: &'a str,
    }
    let _: serde_json::Value = post_twirp(
        client,
        config,
        room,
        "RemoveParticipant",
        &Body { room, identity },
    )
    .await?;
    Ok(())
}

#[derive(Deserialize)]
struct ListParticipantsResponse {
    #[serde(default)]
    participants: Vec<LiveKitParticipantInfo>,
}

#[derive(Deserialize)]
struct LiveKitParticipantInfo {
    identity: String,
    #[serde(default)]
    tracks: Vec<LiveKitTrackInfo>,
}

#[derive(Deserialize)]
struct LiveKitTrackInfo {
    sid: String,
    #[serde(default, rename = "type")]
    track_type: serde_json::Value,
    #[serde(default)]
    muted: bool,
}

fn is_audio_track(t: &LiveKitTrackInfo) -> bool {
    match &t.track_type {
        serde_json::Value::Number(n) => n.as_i64() == Some(0),
        serde_json::Value::String(s) => s.eq_ignore_ascii_case("AUDIO"),
        _ => false,
    }
}

/// Mute all published audio tracks for non-host participants in a LiveKit room.
pub async fn mute_all_participants(
    client: &reqwest::Client,
    config: &LiveKitConfig,
    room: &str,
    except_identity: Option<&str>,
) -> Result<usize, String> {
    #[derive(Serialize)]
    struct ListBody<'a> {
        room: &'a str,
    }
    #[derive(Serialize)]
    struct MuteBody<'a> {
        room: &'a str,
        identity: &'a str,
        track_sid: &'a str,
        muted: bool,
    }
    let list: ListParticipantsResponse =
        post_twirp(client, config, room, "ListParticipants", &ListBody { room }).await?;
    let mut muted_count = 0usize;
    for p in list.participants {
        if except_identity == Some(p.identity.as_str()) {
            continue;
        }
        for track in p.tracks {
            if !track.muted && is_audio_track(&track) {
                let res: Result<serde_json::Value, _> = post_twirp(
                    client,
                    config,
                    room,
                    "MutePublishedTrack",
                    &MuteBody {
                        room,
                        identity: &p.identity,
                        track_sid: &track.sid,
                        muted: true,
                    },
                )
                .await;
                if res.is_ok() {
                    muted_count += 1;
                }
            }
        }
    }
    Ok(muted_count)
}

/// Update room metadata on LiveKit so all connected and late-joining clients see room state.
pub async fn update_room_metadata(
    client: &reqwest::Client,
    config: &LiveKitConfig,
    room: &str,
    metadata: &str,
) -> Result<(), String> {
    #[derive(Serialize)]
    struct Body<'a> {
        room: &'a str,
        metadata: &'a str,
    }
    let _: serde_json::Value = post_twirp(
        client,
        config,
        room,
        "UpdateRoomMetadata",
        &Body { room, metadata },
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> LiveKitConfig {
        LiveKitConfig {
            url: "ws://localhost:7880".to_string(),
            api_key: "devkey".to_string(),
            api_secret: "secret_key_for_testing_only_32_bytes!".to_string(),
        }
    }

    #[test]
    fn issue_and_decode_livekit_token() {
        let cfg = test_config();
        let token = issue_access_token(
            &cfg,
            "user-123",
            Some("Student A"),
            VideoGrant {
                room_join: true,
                room: "orbis-room-1".to_string(),
                room_admin: false,
                can_publish: false,
                can_publish_sources: None,
                can_subscribe: true,
                can_publish_data: true,
                hidden: None,
            },
            900,
        )
        .expect("token should encode");

        let decoded = decode::<LiveKitClaims>(
            &token,
            &DecodingKey::from_secret(cfg.api_secret.as_bytes()),
            &Validation::new(Algorithm::HS256),
        )
        .expect("token should decode");

        assert_eq!(decoded.claims.iss, "devkey");
        assert_eq!(decoded.claims.sub, "user-123");
        assert_eq!(decoded.claims.name.as_deref(), Some("Student A"));
        assert_eq!(decoded.claims.video.room, "orbis-room-1");
        assert!(!decoded.claims.video.room_admin);
        assert!(!decoded.claims.video.can_publish);
    }

    #[test]
    fn verify_webhook_signature_accepts_valid_and_rejects_tampered() {
        let cfg = test_config();
        let body = br#"{"event":"participant_joined","room":{"name":"orbis-room-1"}}"#;
        let mut hasher = Sha256::new();
        hasher.update(body);
        let hash_b64 = BASE64_STANDARD.encode(hasher.finalize());

        #[derive(Serialize)]
        struct TestHookClaims {
            iss: String,
            sha256: String,
            exp: i64,
        }

        let jwt = encode(
            &Header::new(Algorithm::HS256),
            &TestHookClaims {
                iss: cfg.api_key.clone(),
                sha256: hash_b64,
                exp: Utc::now().timestamp() + 300,
            },
            &EncodingKey::from_secret(cfg.api_secret.as_bytes()),
        )
        .unwrap();

        assert!(verify_webhook_signature(&cfg, &format!("Bearer {jwt}"), body).is_ok());
        assert!(verify_webhook_signature(&cfg, &format!("Bearer {jwt}"), b"tampered").is_err());
    }
}
