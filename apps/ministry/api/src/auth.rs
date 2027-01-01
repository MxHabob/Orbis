use axum::{
    async_trait,
    extract::FromRequestParts,
    http::{StatusCode, header::AUTHORIZATION, request::Parts},
    Json,
};
use chrono::{Duration, Utc};
use hmac::{Hmac, Mac};
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

const LICENSE_SIGNING_SECRET: &[u8] = b"orbis-ministry-license-v1-signing-key";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MinistryRole {
    OfficeDirector,
    ControlReviewer,
    SyncOfficer,
    Auditor,
}

impl MinistryRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::OfficeDirector => "office_director",
            Self::ControlReviewer => "control_reviewer",
            Self::SyncOfficer => "sync_officer",
            Self::Auditor => "auditor",
        }
    }

    pub fn from_str(raw: &str) -> Option<Self> {
        match raw {
            "office_director" => Some(Self::OfficeDirector),
            "control_reviewer" => Some(Self::ControlReviewer),
            "sync_officer" => Some(Self::SyncOfficer),
            "auditor" => Some(Self::Auditor),
            _ => None,
        }
    }

    pub fn can_manage_users(&self) -> bool {
        matches!(self, Self::OfficeDirector)
    }

    pub fn can_manage_settings(&self) -> bool {
        matches!(self, Self::OfficeDirector)
    }

    pub fn can_manage_schools(&self) -> bool {
        matches!(self, Self::OfficeDirector | Self::SyncOfficer)
    }

    pub fn can_review_batches(&self) -> bool {
        matches!(self, Self::OfficeDirector | Self::ControlReviewer)
    }

    pub fn can_view_audit(&self) -> bool {
        matches!(self, Self::OfficeDirector | Self::Auditor)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JwtClaims {
    pub sub: String,
    pub username: String,
    pub role: String,
    pub exp: usize,
}

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_id: String,
    pub username: String,
    pub role: MinistryRole,
}

pub fn jwt_secret() -> String {
    std::env::var("MINISTRY_JWT_SECRET")
        .unwrap_or_else(|_| "orbis-ministry-local-jwt-secret-change-in-prod".to_string())
}

pub fn sign_jwt(user_id: &str, username: &str, role: MinistryRole) -> Result<String, String> {
    let exp = (Utc::now() + Duration::hours(24)).timestamp() as usize;
    let claims = JwtClaims {
        sub: user_id.to_string(),
        username: username.to_string(),
        role: role.as_str().to_string(),
        exp,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(jwt_secret().as_bytes()),
    )
    .map_err(|e| format!("JWT encode failed: {e}"))
}

pub fn verify_jwt(token: &str) -> Result<AuthUser, String> {
    let data = decode::<JwtClaims>(
        token,
        &DecodingKey::from_secret(jwt_secret().as_bytes()),
        &Validation::default(),
    )
    .map_err(|e| format!("Invalid token: {e}"))?;

    let role = MinistryRole::from_str(&data.claims.role)
        .ok_or_else(|| "Unknown user role".to_string())?;

    Ok(AuthUser {
        user_id: data.claims.sub,
        username: data.claims.username,
        role,
    })
}

#[async_trait]
impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
{
    type Rejection = (StatusCode, Json<serde_json::Value>);

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|h| h.to_str().ok())
            .ok_or_else(|| {
                (
                    StatusCode::UNAUTHORIZED,
                    Json(serde_json::json!({ "error": "Missing Authorization header" })),
                )
            })?;

        let token = auth_header.strip_prefix("Bearer ").ok_or_else(|| {
            (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({ "error": "Invalid Bearer token format" })),
            )
        })?;

        verify_jwt(token).map_err(|e| {
            (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({ "error": e })),
            )
        })
    }
}

pub fn hash_password(password: &str) -> Result<String, String> {
    bcrypt::hash(password, bcrypt::DEFAULT_COST).map_err(|e| format!("Password hash error: {e}"))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    bcrypt::verify(password, hash).unwrap_or(false)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedLicense {
    pub plan: String,
    pub max_schools: i64,
    pub expires_at: String,
}

/// Validates license key format: `ORB-MIN-<PLAN>-<MAX_SCHOOLS>-<YYYYMMDD>-<HEX8_HMAC>`
pub fn verify_license_key(key: &str, office_code: &str) -> Result<ParsedLicense, String> {
    let parts: Vec<&str> = key.trim().split('-').collect();
    if parts.len() != 6 || parts[0] != "ORB" || parts[1] != "MIN" {
        return Err("Invalid license key format (expected ORB-MIN-PLAN-MAX-YYYYMMDD-SIG)".into());
    }
    let plan = parts[2].to_lowercase();
    let max_schools: i64 = parts[3]
        .parse()
        .map_err(|_| "Invalid max_schools in license key".to_string())?;
    let date_raw = parts[4];
    if date_raw.len() != 8 {
        return Err("Invalid expiry date in license key".into());
    }
    let expires_at = format!(
        "{}-{}-{}T23:59:59Z",
        &date_raw[0..4],
        &date_raw[4..6],
        &date_raw[6..8]
    );
    let sig_hex = parts[5].to_lowercase();

    let payload = format!("{}:{}:{}:{}", office_code, plan, max_schools, date_raw);
    let mut mac = HmacSha256::new_from_slice(LICENSE_SIGNING_SECRET)
        .map_err(|e| format!("HMAC error: {e}"))?;
    mac.update(payload.as_bytes());
    let expected = hex::encode(&mac.finalize().into_bytes()[..4]);

    if expected != sig_hex {
        return Err("License signature verification failed".into());
    }

    Ok(ParsedLicense {
        plan,
        max_schools,
        expires_at,
    })
}
