//! Mulverse Platform HTTP client — typed integration boundary.
//!
//! This is the ONLY place in Orbis that communicates with Mulverse Platform.
//! All Mulverse HTTP calls are centralized here.
//!
//! # Endpoints (from ORBIS_INTEGRATION_CONTRACT.md)
//!
//! - `POST /api/v1/public/licenses/activate`  — Activate a product key
//! - `POST /api/v1/public/licenses/refresh`   — Periodic heartbeat/refresh
//! - `POST /api/v1/public/licenses/deactivate` — Release a device seat
//! - `GET  /api/v1/public/keys/active`        — Fetch active signing key
//! - `GET  /api/v1/public/updates/tauri`      — Tauri Updater endpoint

use orbis_domain::entities::license::{
    ActivationRequest, ActivationResponse, DeactivationRequest, MULVERSE_PRODUCT_KEY,
    PublicKeyInfo, RefreshRequest, SignedEntitlement, TauriUpdateManifest,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::time::Duration;
use tracing::{debug, warn};

/// Default Mulverse Platform base URL.
pub const DEFAULT_BASE_URL: &str = "https://api.mulverse.com";

/// HTTP request timeout.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// Maximum retry attempts for transient failures.
const MAX_RETRIES: u32 = 3;

/// Base delay for exponential backoff (milliseconds).
const BASE_BACKOFF_MS: u64 = 1000;

#[derive(Debug, Deserialize)]
pub struct TrialChallenge {
    pub challenge_id: String,
    pub challenge: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrbisKeyEntitlement {
    pub key: String,
    pub value: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OrbisConnectionResponse {
    pub connected: bool,
    #[serde(alias = "organization_id")]
    pub customer_id: String,
    #[serde(alias = "product_organization_id")]
    pub application_customer_id: String,
    #[serde(default)]
    pub license_id: Option<String>,
    #[serde(default)]
    pub scopes: Vec<String>,
    #[serde(default)]
    pub entitlements: Vec<OrbisKeyEntitlement>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OrbisDeployment {
    pub id: String,
    #[serde(alias = "product_organization_id")]
    pub application_customer_id: String,
    pub name: String,
    pub environment: String,
    pub status: String,
    pub verification_status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize)]
pub struct CreateOrbisDeploymentRequest {
    pub name: String,
    pub environment: String,
}

#[derive(Debug, Serialize)]
pub struct UpdateOrbisDeploymentRequest {
    pub name: Option<String>,
    pub environment: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OrbisEndpoint {
    pub id: String,
    pub deployment_id: String,
    pub url: String,
    pub network_scope: String,
    pub status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Serialize)]
pub struct CreateOrbisEndpointRequest {
    pub url: String,
    pub network_scope: String,
}

#[derive(Debug, Serialize)]
pub struct UpdateOrbisEndpointRequest {
    pub url: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RegisterTrialRequest {
    pub device_public_key: String,
    pub device_signature: String,
    pub application_id: String,
    pub challenge_id: String,
    pub challenge: String,
    pub installation_id: String,
    pub customer_id: String,
    pub customer_name: String,
    pub customer_slug: String,
    pub customer_profile: TrialCustomerProfile,
    pub platform: String,
    pub app_version: String,
    pub machine_label: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TrialCustomerProfile {
    pub name_ar: Option<String>,
    pub institution_type: String,
    pub customer_size: Option<String>,
    pub educational_track: Option<String>,
    pub country_code: Option<String>,
    pub country_name: Option<String>,
    pub region_name: Option<String>,
    pub city: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admin_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admin_email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admin_phone: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ClaimProductKeyRequest {
    pub application_key: String,
    pub customer_id: String,
    pub customer_name: String,
    pub customer_slug: String,
    pub customer_profile: TrialCustomerProfile,
}

#[derive(Debug, Deserialize)]
pub struct ClaimProductKeyResponse {
    #[serde(alias = "organization_id")]
    pub customer_id: String,
    pub license_id: String,
    pub valid_until: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Serialize)]
pub struct RefreshTrialRequest {
    pub trial_id: String,
    pub device_public_key: String,
    pub device_signature: String,
    pub application_id: String,
    pub challenge_id: String,
    pub challenge: String,
    pub installation_id: String,
    pub customer_id: String,
    pub app_version: String,
}

#[derive(Debug, Deserialize)]
pub struct TrialDevice {
    pub id: String,
    pub status: String,
    pub installation_id: String,
}

#[derive(Debug, Deserialize)]
pub struct TrialRegistrationResponse {
    pub trial: TrialDevice,
    pub signed_entitlement: SignedEntitlement,
}

#[derive(Deserialize)]
struct ApiErrorEnvelope {
    error: ApiErrorDetails,
}

#[derive(Deserialize)]
struct ApiErrorDetails {
    code: Option<String>,
    message: Option<String>,
}

fn format_api_error_body(body: &str) -> String {
    if let Ok(envelope) = serde_json::from_str::<ApiErrorEnvelope>(body) {
        let message = envelope.error.message.unwrap_or_default();
        return match (envelope.error.code, message.is_empty()) {
            (Some(code), false) => format!("{code}: {message}"),
            (Some(code), true) => code,
            (None, false) => message,
            (None, true) => body.to_string(),
        };
    }

    body.to_string()
}

/// Mulverse Platform HTTP client.
///
/// Centralized integration boundary — no Mulverse HTTP calls should exist
/// outside this module. Uses exponential backoff with jitter for resilience.
#[derive(Clone)]
pub struct MulverseClient {
    base_url: String,
    client: reqwest::Client,
}

impl MulverseClient {
    /// Create a new Mulverse client with the default production URL.
    pub fn new() -> Result<Self, String> {
        Self::with_base_url(DEFAULT_BASE_URL)
    }

    /// Create a Mulverse client with a custom base URL.
    pub fn with_base_url(base_url: &str) -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .user_agent("Orbis-Desktop/1.0")
            .timeout(REQUEST_TIMEOUT)
            .connect_timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| format!("Failed to create Mulverse HTTP client: {e}"))?;

        Ok(Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            client,
        })
    }

    /// Base URL accessor.
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub async fn verify_orbis_key(
        &self,
        api_key: &str,
    ) -> Result<OrbisConnectionResponse, MulverseApiError> {
        self.orbis_get("/api/v1/orbis/connection", api_key).await
    }

    pub async fn list_orbis_deployments(
        &self,
        api_key: &str,
    ) -> Result<Vec<OrbisDeployment>, MulverseApiError> {
        self.orbis_get("/api/v1/orbis/deployments", api_key).await
    }

    pub async fn create_orbis_deployment(
        &self,
        api_key: &str,
        request: &CreateOrbisDeploymentRequest,
    ) -> Result<OrbisDeployment, MulverseApiError> {
        self.orbis_send(
            reqwest::Method::POST,
            "/api/v1/orbis/deployments",
            api_key,
            Some(request),
        )
        .await
    }

    pub async fn update_orbis_deployment(
        &self,
        api_key: &str,
        id: &str,
        request: &UpdateOrbisDeploymentRequest,
    ) -> Result<OrbisDeployment, MulverseApiError> {
        self.orbis_send(
            reqwest::Method::PUT,
            &format!("/api/v1/orbis/deployments/{id}"),
            api_key,
            Some(request),
        )
        .await
    }

    pub async fn list_orbis_endpoints(
        &self,
        api_key: &str,
        deployment_id: &str,
    ) -> Result<Vec<OrbisEndpoint>, MulverseApiError> {
        self.orbis_get(
            &format!("/api/v1/orbis/deployments/{deployment_id}/endpoints"),
            api_key,
        )
        .await
    }

    pub async fn create_orbis_endpoint(
        &self,
        api_key: &str,
        deployment_id: &str,
        request: &CreateOrbisEndpointRequest,
    ) -> Result<OrbisEndpoint, MulverseApiError> {
        self.orbis_send(
            reqwest::Method::POST,
            &format!("/api/v1/orbis/deployments/{deployment_id}/endpoints"),
            api_key,
            Some(request),
        )
        .await
    }

    pub async fn update_orbis_endpoint(
        &self,
        api_key: &str,
        endpoint_id: &str,
        request: &UpdateOrbisEndpointRequest,
    ) -> Result<OrbisEndpoint, MulverseApiError> {
        self.orbis_send(
            reqwest::Method::PUT,
            &format!("/api/v1/orbis/deployment-endpoints/{endpoint_id}"),
            api_key,
            Some(request),
        )
        .await
    }

    async fn orbis_get<T: DeserializeOwned>(
        &self,
        path: &str,
        api_key: &str,
    ) -> Result<T, MulverseApiError> {
        self.orbis_send::<(), T>(reqwest::Method::GET, path, api_key, None)
            .await
    }

    async fn orbis_send<B: Serialize + ?Sized, T: DeserializeOwned>(
        &self,
        method: reqwest::Method,
        path: &str,
        api_key: &str,
        body: Option<&B>,
    ) -> Result<T, MulverseApiError> {
        let url = format!("{}{}", self.base_url, path);
        let mut request = self
            .client
            .request(method, url)
            .bearer_auth(api_key)
            .header(reqwest::header::ACCEPT, "application/json");
        if let Some(body) = body {
            request = request.json(body);
        }
        let response = request
            .send()
            .await
            .map_err(|error| MulverseApiError::NetworkError(error.to_string()))?;
        if response.status().is_success() {
            response
                .json::<T>()
                .await
                .map_err(|error| MulverseApiError::ParseError(error.to_string()))
        } else {
            Err(self.parse_error_response(response).await)
        }
    }

    /// Activate a product key with Mulverse Platform.
    ///
    /// `POST /api/v1/public/licenses/activate`
    pub async fn activate(
        &self,
        request: &ActivationRequest,
    ) -> Result<ActivationResponse, MulverseApiError> {
        let url = format!("{}/api/v1/public/licenses/activate", self.base_url);
        let prefix = if request.product_key.len() >= 10 {
            &request.product_key[..10]
        } else {
            &request.product_key
        };
        debug!(product_key_prefix = %prefix, "Activating with Mulverse Platform");

        let response = self.post_with_retry(&url, request).await?;

        if response.status() == reqwest::StatusCode::CREATED
            || response.status() == reqwest::StatusCode::OK
        {
            let body = response
                .json::<ActivationResponse>()
                .await
                .map_err(|e| MulverseApiError::ParseError(e.to_string()))?;
            Ok(body)
        } else {
            Err(self.parse_error_response(response).await)
        }
    }

    pub async fn claim_product_key(
        &self,
        request: &ClaimProductKeyRequest,
    ) -> Result<ClaimProductKeyResponse, MulverseApiError> {
        self.post_once(
            &format!("{}/api/v1/public/keys/claim", self.base_url),
            request,
        )
        .await
    }

    /// Refresh the license (periodic heartbeat).
    ///
    /// `POST /api/v1/public/licenses/refresh`
    pub async fn refresh(
        &self,
        request: &RefreshRequest,
    ) -> Result<ActivationResponse, MulverseApiError> {
        let url = format!("{}/api/v1/public/licenses/refresh", self.base_url);
        debug!(license_id = %request.license_id, "Refreshing license with Mulverse Platform");

        let response = self.post_with_retry(&url, request).await?;

        if response.status().is_success() {
            let body = response
                .json::<ActivationResponse>()
                .await
                .map_err(|e| MulverseApiError::ParseError(e.to_string()))?;
            Ok(body)
        } else {
            Err(self.parse_error_response(response).await)
        }
    }

    pub async fn create_trial_challenge(&self) -> Result<TrialChallenge, MulverseApiError> {
        self.post_once(
            &format!("{}/api/v1/public/trials/challenge", self.base_url),
            &serde_json::json!({}),
        )
        .await
    }

    pub async fn register_trial(
        &self,
        request: &RegisterTrialRequest,
    ) -> Result<TrialRegistrationResponse, MulverseApiError> {
        self.post_once(
            &format!("{}/api/v1/public/trials/register", self.base_url),
            request,
        )
        .await
    }

    pub async fn refresh_trial(
        &self,
        request: &RefreshTrialRequest,
    ) -> Result<TrialRegistrationResponse, MulverseApiError> {
        self.post_once(
            &format!("{}/api/v1/public/trials/refresh", self.base_url),
            request,
        )
        .await
    }

    /// Deactivate an installation (release device seat).
    ///
    /// `POST /api/v1/public/licenses/deactivate`
    pub async fn deactivate(&self, request: &DeactivationRequest) -> Result<(), MulverseApiError> {
        let url = format!("{}/api/v1/public/licenses/deactivate", self.base_url);
        debug!(license_id = %request.license_id, "Deactivating with Mulverse Platform");

        let response = self.post_with_retry(&url, request).await?;

        if response.status().is_success() {
            Ok(())
        } else {
            Err(self.parse_error_response(response).await)
        }
    }

    /// Fetch the active signing public key for key rotation.
    ///
    /// `GET /api/v1/public/keys/active`
    pub async fn get_active_key(&self) -> Result<PublicKeyInfo, MulverseApiError> {
        let url = format!("{}/api/v1/public/keys/active", self.base_url);
        debug!("Fetching active signing key from Mulverse Platform");

        let response = self.get_with_retry(&url).await?;

        if response.status().is_success() {
            let body = response
                .json::<PublicKeyInfo>()
                .await
                .map_err(|e| MulverseApiError::ParseError(e.to_string()))?;
            Ok(body)
        } else {
            Err(self.parse_error_response(response).await)
        }
    }

    /// Check for Tauri updates via the official Tauri updater endpoint.
    ///
    /// `GET /api/v1/public/updates/tauri`
    pub async fn check_tauri_updates(
        &self,
        channel: &str,
        current_version: &str,
        target: &str,
        arch: &str,
    ) -> Result<Option<TauriUpdateManifest>, MulverseApiError> {
        let mut url =
            reqwest::Url::parse(&format!("{}/api/v1/public/updates/tauri", self.base_url))
                .map_err(|e| MulverseApiError::ParseError(e.to_string()))?;
        url.query_pairs_mut()
            .append_pair("application_key", MULVERSE_PRODUCT_KEY)
            .append_pair("channel", channel)
            .append_pair("current_version", current_version)
            .append_pair("target", target)
            .append_pair("arch", arch);
        let url = url.to_string();
        debug!(version = %current_version, target = %target, arch = %arch, "Checking for updates with Mulverse Platform");

        let response = self.get_with_retry(&url).await?;

        if response.status() == reqwest::StatusCode::NO_CONTENT {
            return Ok(None);
        }

        if response.status().is_success() {
            let body = response
                .json::<TauriUpdateManifest>()
                .await
                .map_err(|e| MulverseApiError::ParseError(e.to_string()))?;
            Ok(Some(body))
        } else {
            Err(self.parse_error_response(response).await)
        }
    }

    /// Check if the Mulverse Platform is reachable.
    pub async fn is_reachable(&self) -> bool {
        let url = format!("{}/api/v1/public/keys/active", self.base_url);
        match self.client.get(&url).send().await {
            Ok(resp) => resp.status().is_success(),
            Err(_) => false,
        }
    }

    // ── Internal helpers ─────────────────────────────────────────

    async fn post_once<T, R>(&self, url: &str, body: &T) -> Result<R, MulverseApiError>
    where
        T: Serialize + ?Sized,
        R: DeserializeOwned,
    {
        let response = self
            .client
            .post(url)
            .json(body)
            .send()
            .await
            .map_err(|error| MulverseApiError::NetworkError(error.to_string()))?;
        if response.status().is_success() {
            response
                .json::<R>()
                .await
                .map_err(|error| MulverseApiError::ParseError(error.to_string()))
        } else {
            Err(self.parse_error_response(response).await)
        }
    }

    /// POST with exponential backoff and jitter for transient failures.
    async fn post_with_retry<T: serde::Serialize>(
        &self,
        url: &str,
        body: &T,
    ) -> Result<reqwest::Response, MulverseApiError> {
        let mut last_error = None;

        for attempt in 0..MAX_RETRIES {
            match self.client.post(url).json(body).send().await {
                Ok(response) => return Ok(response),
                Err(e) => {
                    if e.is_timeout() || e.is_connect() {
                        let delay = backoff_with_jitter(attempt);
                        warn!(
                            attempt = attempt + 1,
                            max = MAX_RETRIES,
                            delay_ms = delay.as_millis() as u64,
                            error = %e,
                            "Mulverse request failed, retrying"
                        );
                        tokio::time::sleep(delay).await;
                        last_error = Some(e);
                    } else {
                        return Err(MulverseApiError::NetworkError(e.to_string()));
                    }
                }
            }
        }

        Err(MulverseApiError::NetworkError(
            last_error
                .map(|e| e.to_string())
                .unwrap_or_else(|| "Max retries exceeded".to_string()),
        ))
    }

    /// GET with exponential backoff and jitter.
    async fn get_with_retry(&self, url: &str) -> Result<reqwest::Response, MulverseApiError> {
        let mut last_error = None;

        for attempt in 0..MAX_RETRIES {
            match self.client.get(url).send().await {
                Ok(response) => return Ok(response),
                Err(e) => {
                    if e.is_timeout() || e.is_connect() {
                        let delay = backoff_with_jitter(attempt);
                        warn!(
                            attempt = attempt + 1,
                            max = MAX_RETRIES,
                            delay_ms = delay.as_millis() as u64,
                            error = %e,
                            "Mulverse request failed, retrying"
                        );
                        tokio::time::sleep(delay).await;
                        last_error = Some(e);
                    } else {
                        return Err(MulverseApiError::NetworkError(e.to_string()));
                    }
                }
            }
        }

        Err(MulverseApiError::NetworkError(
            last_error
                .map(|e| e.to_string())
                .unwrap_or_else(|| "Max retries exceeded".to_string()),
        ))
    }

    /// Parse a non-success HTTP response into a typed error.
    async fn parse_error_response(&self, response: reqwest::Response) -> MulverseApiError {
        let status = response.status();
        let body = match response.text().await {
            Ok(body) => format_api_error_body(&body),
            Err(error) => {
                return MulverseApiError::ParseError(format!(
                    "HTTP {status} error response could not be read: {error}"
                ));
            }
        };

        match status.as_u16() {
            400 => MulverseApiError::ValidationError(body),
            403 => MulverseApiError::Forbidden(body),
            404 => MulverseApiError::NotFound(body),
            409 => MulverseApiError::Conflict(body),
            429 => MulverseApiError::RateLimited,
            500..=599 => MulverseApiError::ServerError(body),
            _ => MulverseApiError::UnexpectedStatus(status.as_u16(), body),
        }
    }
}

/// Calculate exponential backoff delay with jitter.
fn backoff_with_jitter(attempt: u32) -> Duration {
    let base = BASE_BACKOFF_MS * 2u64.pow(attempt);
    let jitter = rand_jitter(base);
    Duration::from_millis(base + jitter)
}

/// Simple jitter without external RNG dependency.
fn rand_jitter(max_ms: u64) -> u64 {
    use std::time::SystemTime;
    let seed = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos() as u64;
    seed % (max_ms.max(1))
}

// ═══════════════════════════════════════════════════════════════
// ERROR TYPES
// ═══════════════════════════════════════════════════════════════

#[derive(Debug, Clone)]
pub enum MulverseApiError {
    /// Network/connectivity error — Mulverse is unreachable.
    NetworkError(String),
    /// 400 — Validation error.
    ValidationError(String),
    /// 403 — Forbidden (key/license revoked or expired).
    Forbidden(String),
    /// 404 — Not found (key not found).
    NotFound(String),
    /// 409 — Conflict, including seat limits and license-key assignment errors.
    Conflict(String),
    /// 429 — Rate limited.
    RateLimited,
    /// 5xx — Server error.
    ServerError(String),
    /// Response body could not be parsed.
    ParseError(String),
    /// Unexpected HTTP status code.
    UnexpectedStatus(u16, String),
}

impl std::fmt::Display for MulverseApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NetworkError(e) => write!(f, "Network error: {e}"),
            Self::ValidationError(e) => write!(f, "Validation error: {e}"),
            Self::Forbidden(e) => write!(f, "Forbidden: {e}"),
            Self::NotFound(e) => write!(f, "Not found: {e}"),
            Self::Conflict(e) => write!(f, "Conflict: {e}"),
            Self::RateLimited => write!(f, "Rate limited by Mulverse Platform"),
            Self::ServerError(e) => write!(f, "Mulverse server error: {e}"),
            Self::ParseError(e) => write!(f, "Response parse error: {e}"),
            Self::UnexpectedStatus(code, e) => write!(f, "Unexpected status {code}: {e}"),
        }
    }
}

impl MulverseApiError {
    pub fn requires_application_key_claim(&self) -> bool {
        matches!(
            self,
            Self::Conflict(message)
                if message.contains(
                    "This application key is not assigned to an customer. Claim it or assign it before activation."
                )
        )
    }

    pub fn is_network_error(&self) -> bool {
        matches!(
            self,
            Self::NetworkError(_) | Self::RateLimited | Self::ServerError(_)
        )
    }

    pub fn is_license_error(&self) -> bool {
        matches!(
            self,
            Self::Forbidden(_) | Self::NotFound(_) | Self::Conflict(_)
        )
    }

    pub fn is_trial_revoked(&self) -> bool {
        matches!(
            self,
            Self::Forbidden(message)
                if message
                    .trim()
                    .to_ascii_lowercase()
                    .ends_with("this device trial has been revoked")
        )
    }
}

impl From<MulverseApiError> for orbis_domain::errors::DomainError {
    fn from(err: MulverseApiError) -> Self {
        match err {
            MulverseApiError::NetworkError(e) => {
                orbis_domain::errors::DomainError::Internal(format!("Mulverse unreachable: {e}"))
            }
            MulverseApiError::ValidationError(e) => {
                orbis_domain::errors::DomainError::Validation(format!("Mulverse: {e}"))
            }
            MulverseApiError::Forbidden(e) => {
                orbis_domain::errors::DomainError::Forbidden(format!("License: {e}"))
            }
            MulverseApiError::NotFound(e) => {
                orbis_domain::errors::DomainError::NotFound(format!("License: {e}"))
            }
            MulverseApiError::Conflict(e) => {
                orbis_domain::errors::DomainError::Conflict(format!("Mulverse: {e}"))
            }
            MulverseApiError::RateLimited => {
                orbis_domain::errors::DomainError::Internal("Mulverse rate limited".to_string())
            }
            MulverseApiError::ServerError(e) => {
                orbis_domain::errors::DomainError::Internal(format!("Mulverse server: {e}"))
            }
            MulverseApiError::ParseError(e) => {
                orbis_domain::errors::DomainError::Internal(format!("Mulverse parse: {e}"))
            }
            MulverseApiError::UnexpectedStatus(code, e) => {
                orbis_domain::errors::DomainError::Internal(format!("Mulverse {code}: {e}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ClaimProductKeyRequest, MulverseApiError, OrbisConnectionResponse, RefreshTrialRequest,
        RegisterTrialRequest, TrialCustomerProfile, format_api_error_body,
    };
    use orbis_domain::entities::license::CANONICAL_PRODUCT_ID;

    #[test]
    fn api_error_envelope_displays_message_instead_of_raw_json() {
        assert_eq!(
            format_api_error_body(
                r#"{"error":{"code":"CONFLICT","message":"No license is assigned to this product key"}}"#
            ),
            "CONFLICT: No license is assigned to this product key"
        );
    }

    #[test]
    fn api_error_body_falls_back_to_plain_text() {
        assert_eq!(
            format_api_error_body("upstream unavailable"),
            "upstream unavailable"
        );
    }

    #[test]
    fn only_unassigned_application_key_conflicts_require_claiming() {
        assert!(
            MulverseApiError::Conflict(
                "CONFLICT: This application key is not assigned to an customer. Claim it or assign it before activation."
                    .to_owned()
            )
            .requires_application_key_claim()
        );
        assert!(
            !MulverseApiError::Conflict(
                "CONFLICT: The license is not assigned to the active customer".to_owned()
            )
            .requires_application_key_claim()
        );
        assert!(
            !MulverseApiError::NotFound("Key not recognized".to_owned())
                .requires_application_key_claim()
        );
    }

    #[test]
    fn connection_response_accepts_current_and_legacy_field_names() {
        let current: OrbisConnectionResponse = serde_json::from_value(serde_json::json!({
            "connected": true,
            "customer_id": "customer-id",
            "application_customer_id": "application-customer-id"
        }))
        .expect("current connection response should deserialize");
        assert_eq!(current.customer_id, "customer-id");
        assert_eq!(current.application_customer_id, "application-customer-id");

        let legacy: OrbisConnectionResponse = serde_json::from_value(serde_json::json!({
            "connected": true,
            "organization_id": "customer-id",
            "product_organization_id": "application-customer-id"
        }))
        .expect("legacy connection response should deserialize");
        assert_eq!(legacy.customer_id, "customer-id");
        assert_eq!(legacy.application_customer_id, "application-customer-id");
    }

    #[test]
    fn claim_request_serializes_with_application_and_customer_fields() {
        let request = ClaimProductKeyRequest {
            application_key: "ORBIS-KEY".to_owned(),
            customer_id: "customer-id".to_owned(),
            customer_name: "School".to_owned(),
            customer_slug: "school".to_owned(),
            customer_profile: TrialCustomerProfile {
                name_ar: None,
                institution_type: "school".to_owned(),
                customer_size: Some("medium".to_owned()),
                educational_track: None,
                country_code: None,
                country_name: None,
                region_name: None,
                city: None,
                admin_name: None,
                admin_email: None,
                admin_phone: None,
            },
        };
        let serialized = serde_json::to_value(request).expect("request should serialize");
        assert_eq!(serialized["application_key"], "ORBIS-KEY");
        assert_eq!(serialized["customer_id"], "customer-id");
        assert_eq!(serialized["customer_profile"]["customer_size"], "medium");
        assert!(serialized.get("product_key").is_none());
        assert!(serialized.get("organization_id").is_none());
        assert!(
            serialized["customer_profile"]
                .get("organization_size")
                .is_none()
        );
    }

    #[test]
    fn trial_requests_serialize_the_canonical_application_id() {
        let registration = RegisterTrialRequest {
            device_public_key: "public-key".to_owned(),
            device_signature: "signature".to_owned(),
            application_id: CANONICAL_PRODUCT_ID.to_owned(),
            challenge_id: "challenge-id".to_owned(),
            challenge: "challenge".to_owned(),
            installation_id: "installation-id".to_owned(),
            customer_id: "customer-id".to_owned(),
            customer_name: "School".to_owned(),
            customer_slug: "school".to_owned(),
            customer_profile: TrialCustomerProfile {
                name_ar: None,
                institution_type: "school".to_owned(),
                customer_size: None,
                educational_track: None,
                country_code: None,
                country_name: None,
                region_name: None,
                city: None,
                admin_name: None,
                admin_email: None,
                admin_phone: None,
            },
            platform: "windows".to_owned(),
            app_version: "1.0.0".to_owned(),
            machine_label: None,
        };
        let refresh = RefreshTrialRequest {
            trial_id: "trial-id".to_owned(),
            device_public_key: "public-key".to_owned(),
            device_signature: "signature".to_owned(),
            application_id: CANONICAL_PRODUCT_ID.to_owned(),
            challenge_id: "challenge-id".to_owned(),
            challenge: "challenge".to_owned(),
            installation_id: "installation-id".to_owned(),
            customer_id: "customer-id".to_owned(),
            app_version: "1.0.0".to_owned(),
        };

        assert_eq!(
            serde_json::to_value(registration).expect("registration should serialize")["application_id"],
            CANONICAL_PRODUCT_ID
        );
        assert_eq!(
            serde_json::to_value(refresh).expect("refresh should serialize")["application_id"],
            CANONICAL_PRODUCT_ID
        );
    }

    #[test]
    fn only_explicit_trial_revocation_is_terminal() {
        assert!(
            MulverseApiError::Forbidden("FORBIDDEN: This device trial has been revoked".to_owned())
                .is_trial_revoked()
        );
        assert!(
            !MulverseApiError::Forbidden(
                "This trial device is already bound to another organization".to_owned()
            )
            .is_trial_revoked()
        );
    }
}
