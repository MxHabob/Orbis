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
