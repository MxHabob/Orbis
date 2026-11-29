use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum ClientPlatform {
    #[default]
    Web,
    Desktop,
    Mobile,
}

impl ClientPlatform {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Web => "web",
            Self::Desktop => "desktop",
            Self::Mobile => "mobile",
        }
    }

    pub fn from_header_or_ua(explicit: Option<&str>, user_agent: Option<&str>) -> Self {
        if let Some(raw) = explicit {
            match raw.trim().to_ascii_lowercase().as_str() {
                "desktop" | "tauri" => return Self::Desktop,
                "mobile" | "ios" | "android" => return Self::Mobile,
                "web" | "browser" => return Self::Web,
                _ => {}
            }
        }
        if let Some(ua) = user_agent {
            let lower = ua.to_ascii_lowercase();
            if lower.contains("orbisdesktop") || lower.contains("tauri") {
                return Self::Desktop;
            }
            if lower.contains("expo")
                || lower.contains("reactnative")
                || lower.contains("okhttp")
                || lower.contains("cfnetwork")
                || lower.contains("orbismobile")
            {
                return Self::Mobile;
            }
        }
        Self::Web
    }
}

impl std::fmt::Display for ClientPlatform {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<&str> for ClientPlatform {
    fn from(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "desktop" | "tauri" => Self::Desktop,
            "mobile" | "ios" | "android" => Self::Mobile,
            _ => Self::Web,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: Uuid,
    pub user_id: Uuid,
    pub device_id: Option<Uuid>,
    /// SHA-256 hex digest of the current access token.
    pub token: String,
    /// SHA-256 hex digest of the current refresh token.
    pub refresh_token: Option<String>,
    /// SHA-256 hex digest of the immediately preceding refresh token (for grace-window handling).
    pub previous_refresh_token: Option<String>,
    pub family_id: Option<String>,
    pub platform: ClientPlatform,
    pub is_revoked: bool,
    pub revoked_reason: Option<String>,
    pub is_current: bool,
    pub is_trusted: bool,
    pub is_mfa_verified: bool,
    pub expires_at: DateTime<Utc>,
    pub refresh_expires_at: Option<DateTime<Utc>>,
    pub absolute_expires_at: DateTime<Utc>,
    pub last_active_at: Option<DateTime<Utc>>,
    pub rotated_at: Option<DateTime<Utc>>,
    pub client_ip: Option<String>,
    pub user_agent: Option<String>,
    pub device_name: Option<String>,
    pub device_os: Option<String>,
    pub device_browser: Option<String>,
    pub created_at: DateTime<Utc>,
}
