use async_trait::async_trait;
use orbis_domain::entities::identity::{IdentityProfile, IdentityProtocol};
use orbis_domain::entities::session::ClientPlatform;
use orbis_domain::errors::DomainError;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[async_trait]
pub trait TokenService: Send + Sync {
    async fn generate_access_token(
        &self,
        user_id: &str,
        org_id: &str,
        role: &str,
        session_id: Uuid,
        platform: ClientPlatform,
        ttl_seconds: i64,
    ) -> Result<String, DomainError>;
    async fn generate_refresh_token(
        &self,
        user_id: &str,
        org_id: &str,
        role: &str,
        session_id: Uuid,
        platform: ClientPlatform,
        ttl_seconds: i64,
    ) -> Result<String, DomainError>;
    async fn generate_mfa_token(
        &self,
        user_id: &str,
        org_id: &str,
        role: &str,
    ) -> Result<String, DomainError>;
    async fn validate_token(&self, token: &str) -> Result<TokenClaims, DomainError>;
    async fn validate_refresh_token(&self, token: &str) -> Result<TokenClaims, DomainError>;
    async fn validate_mfa_token(&self, token: &str) -> Result<TokenClaims, DomainError>;
}

#[derive(Debug, Clone)]
pub struct TokenClaims {
    pub sub: String,
    pub org_id: String,
    pub role: String,
    pub sid: Option<Uuid>,
    pub jti: Option<String>,
    pub platform: Option<ClientPlatform>,
    pub exp: Option<usize>,
    pub iat: Option<usize>,
}

#[async_trait]
pub trait PasswordHasher: Send + Sync {
    async fn hash(&self, password: &str) -> Result<String, DomainError>;
    async fn verify(&self, password: &str, hash: &str) -> Result<bool, DomainError>;
}

#[async_trait]
pub trait TotpService: Send + Sync {
    fn generate_secret(&self) -> String;
    fn generate_qr_uri(&self, issuer: &str, account_name: &str, secret: &str) -> String;
    fn generate_recovery_codes(&self, count: usize) -> Vec<String>;
    fn encrypt_secret(&self, secret: &str) -> Result<String, DomainError>;
    fn decrypt_secret(&self, secret: &str) -> Result<String, DomainError>;
    fn verify_code(&self, secret: &str, code: &str) -> bool;
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IdentityGatewayConfig {
    pub protocol: Option<IdentityProtocol>,
    pub provider_id: String,
    pub issuer_url: Option<String>,
    pub tenant_id: Option<String>,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub domain: Option<String>,
    pub scopes: Option<String>,
    pub auto_link_by_email: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IdentityAssertion {
    IdToken(String),
    AuthorizationCode {
        code: String,
        redirect_uri: String,
        code_verifier: Option<String>,
    },
}

#[async_trait]
pub trait OidcService: Send + Sync {
    async fn verify_google_token(&self, id_token: &str) -> Result<IdentityProfile, DomainError>;

    async fn verify_identity(
        &self,
        _config: &IdentityGatewayConfig,
        assertion: IdentityAssertion,
    ) -> Result<IdentityProfile, DomainError> {
        match assertion {
            IdentityAssertion::IdToken(token) => self.verify_google_token(&token).await,
            IdentityAssertion::AuthorizationCode { .. } => Err(DomainError::Validation(
                "Authorization code exchange is not supported by this identity adapter".into(),
            )),
        }
    }

    async fn build_authorization_url(
        &self,
        _config: &IdentityGatewayConfig,
        _redirect_uri: &str,
        _state: &str,
        _code_challenge: Option<&str>,
        _nonce: Option<&str>,
    ) -> Result<String, DomainError> {
        Err(DomainError::Validation(
            "OAuth authorization URL generation is not supported by this identity adapter".into(),
        ))
    }
}
