use async_trait::async_trait;
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

use orbis_app::ports::security::{TokenClaims, TokenService};
use orbis_domain::entities::session::ClientPlatform;
use orbis_domain::errors::DomainError;

#[derive(Debug, Serialize, Deserialize)]
struct JwtClaims {
    sub: String,
    org_id: String,
    role: String,
    exp: usize,
    iat: usize,
    #[serde(default)]
    sid: Option<Uuid>,
    #[serde(default)]
    jti: Option<String>,
    #[serde(default)]
    platform: Option<ClientPlatform>,
    #[serde(default)]
    purpose: Option<String>,
}

pub struct JwtTokenService {
    secret: String,
}

impl JwtTokenService {
    pub fn new(secret: String) -> Self {
        Self { secret }
    }

    fn now_secs() -> Result<usize, DomainError> {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as usize)
            .map_err(|e| DomainError::Internal(format!("System clock error: {}", e)))
    }

    fn sign(&self, claims: &JwtClaims) -> Result<String, DomainError> {
        encode(
            &Header::default(),
            claims,
            &EncodingKey::from_secret(self.secret.as_bytes()),
        )
        .map_err(|e| DomainError::Internal(format!("Failed to generate token: {}", e)))
    }

    fn decode_claims(&self, token: &str, err_msg: &str) -> Result<JwtClaims, DomainError> {
        decode::<JwtClaims>(
            token,
            &DecodingKey::from_secret(self.secret.as_bytes()),
            &Validation::default(),
        )
        .map(|data| data.claims)
        .map_err(|_| DomainError::Unauthorized(err_msg.to_string()))
    }
}

#[async_trait]
impl TokenService for JwtTokenService {
    async fn generate_access_token(
        &self,
        user_id: &str,
        org_id: &str,
        role: &str,
        session_id: Uuid,
        platform: ClientPlatform,
        ttl_seconds: i64,
    ) -> Result<String, DomainError> {
        let now = Self::now_secs()?;
        let ttl = usize::try_from(ttl_seconds.max(60)).unwrap_or(900);
        let claims = JwtClaims {
            sub: user_id.to_string(),
            org_id: org_id.to_string(),
            role: role.to_string(),
            exp: now + ttl,
            iat: now,
            sid: Some(session_id),
            jti: Some(Uuid::new_v4().to_string()),
            platform: Some(platform),
            purpose: Some("access".to_string()),
        };
        self.sign(&claims)
    }

    async fn generate_refresh_token(
        &self,
        user_id: &str,
        org_id: &str,
        role: &str,
        session_id: Uuid,
        platform: ClientPlatform,
        ttl_seconds: i64,
    ) -> Result<String, DomainError> {
        let now = Self::now_secs()?;
        let ttl = usize::try_from(ttl_seconds.max(60)).unwrap_or(86_400);
        let claims = JwtClaims {
            sub: user_id.to_string(),
            org_id: org_id.to_string(),
            role: role.to_string(),
            exp: now + ttl,
            iat: now,
            sid: Some(session_id),
            jti: Some(Uuid::new_v4().to_string()),
            platform: Some(platform),
            purpose: Some("refresh".to_string()),
        };
        self.sign(&claims)
    }

    async fn generate_mfa_token(
        &self,
        user_id: &str,
        org_id: &str,
        role: &str,
    ) -> Result<String, DomainError> {
        let now = Self::now_secs()?;
        let claims = JwtClaims {
            sub: user_id.to_string(),
            org_id: org_id.to_string(),
            role: role.to_string(),
            exp: now + 5 * 60,
            iat: now,
            sid: None,
            jti: Some(Uuid::new_v4().to_string()),
            platform: None,
            purpose: Some("mfa_challenge".to_string()),
        };
        self.sign(&claims)
    }

    async fn validate_token(&self, token: &str) -> Result<TokenClaims, DomainError> {
        let claims = self.decode_claims(token, "Invalid or expired token")?;
        if !matches!(claims.purpose.as_deref(), None | Some("access")) {
            return Err(DomainError::Unauthorized(
                "Token cannot be used as an access token".to_string(),
            ));
        }

        Ok(TokenClaims {
            sub: claims.sub,
            org_id: claims.org_id,
            role: claims.role,
            sid: claims.sid,
            jti: claims.jti,
            platform: claims.platform,
            exp: Some(claims.exp),
            iat: Some(claims.iat),
        })
    }

    async fn validate_refresh_token(&self, token: &str) -> Result<TokenClaims, DomainError> {
        let claims = self.decode_claims(token, "Invalid or expired refresh token")?;
        if claims.purpose.as_deref() != Some("refresh") {
            return Err(DomainError::Unauthorized(
                "Invalid refresh token purpose".to_string(),
            ));
        }

        Ok(TokenClaims {
            sub: claims.sub,
            org_id: claims.org_id,
            role: claims.role,
            sid: claims.sid,
            jti: claims.jti,
            platform: claims.platform,
            exp: Some(claims.exp),
            iat: Some(claims.iat),
        })
    }

    async fn validate_mfa_token(&self, token: &str) -> Result<TokenClaims, DomainError> {
        let claims = self.decode_claims(token, "Invalid or expired MFA token")?;
        if claims.purpose.as_deref() != Some("mfa_challenge") {
            return Err(DomainError::Unauthorized(
                "Invalid MFA challenge token".to_string(),
            ));
        }

        Ok(TokenClaims {
            sub: claims.sub,
            org_id: claims.org_id,
            role: claims.role,
            sid: claims.sid,
            jti: claims.jti,
            platform: claims.platform,
            exp: Some(claims.exp),
            iat: Some(claims.iat),
        })
    }
}
