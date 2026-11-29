//! Universal Identity & SSO Gateway Adapter.
//!
//! Mirrors `LlmAdapter` (`LlmProviderProtocol`) so all identity integrations
//! share one unified lifecycle:
//! - **Google Workspace** (`GoogleOidc`)
//! - **Microsoft 365 / Entra ID** (`MicrosoftEntra`)
//! - **Generic OpenID Connect / OAuth2** (`OidcGeneric`: Keycloak, Okta, Auth0, Authentik, Custom IdP)
//! - **Active Directory / LDAP** (`LdapBind`)

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use orbis_app::ports::security::{IdentityAssertion, IdentityGatewayConfig, OidcService};
use orbis_domain::entities::identity::{IdentityProfile, IdentityProtocol};
use orbis_domain::errors::DomainError;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Arc;
use tokio::net::TcpStream;
use tokio::sync::RwLock;

const GATEWAY_HTTP_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
const DISCOVERY_CACHE_TTL_SECS: i64 = 600;

#[derive(Debug, Clone, Deserialize)]
pub struct OidcDiscoveryDocument {
    pub issuer: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    #[serde(default)]
    pub jwks_uri: Option<String>,
    #[serde(default)]
    pub userinfo_endpoint: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct JwkKey {
    #[serde(default)]
    kid: Option<String>,
    kty: String,
    #[serde(default)]
    alg: Option<String>,
    #[serde(default)]
    n: Option<String>,
    #[serde(default)]
    e: Option<String>,
    #[serde(default)]
    x: Option<String>,
    #[serde(default)]
    y: Option<String>,
}

#[derive(Debug, Deserialize)]
struct JwkSet {
    keys: Vec<JwkKey>,
}

#[derive(Debug, Deserialize)]
struct OAuthTokenResponse {
    #[serde(default)]
    id_token: Option<String>,
    #[serde(default)]
    access_token: Option<String>,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    error_description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GoogleTokenInfo {
    #[serde(default)]
    sub: Option<String>,
    #[serde(default)]
    aud: Option<String>,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    email_verified: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    given_name: Option<String>,
    #[serde(default)]
    family_name: Option<String>,
    #[serde(default)]
    picture: Option<String>,
    #[serde(default)]
    locale: Option<String>,
}

#[derive(Clone)]
pub struct IdentityGatewayAdapter {
    client: reqwest::Client,
    discovery_cache: Arc<RwLock<HashMap<String, (DateTime<Utc>, OidcDiscoveryDocument)>>>,
    jwks_cache: Arc<RwLock<HashMap<String, (DateTime<Utc>, Vec<JwkKey>)>>>,
}

impl Default for IdentityGatewayAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl IdentityGatewayAdapter {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .timeout(GATEWAY_HTTP_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            client,
            discovery_cache: Arc::new(RwLock::new(HashMap::new())),
            jwks_cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn resolve_protocol(
        provider: &str,
        config: &IdentityGatewayConfig,
    ) -> Result<IdentityProtocol, DomainError> {
        if let Some(proto) = config.protocol {
            return Ok(proto);
        }
        IdentityProtocol::from_provider_name(provider).ok_or_else(|| {
            DomainError::Validation(format!("Unsupported identity provider '{provider}'"))
        })
    }

    pub fn resolve_issuer_url(
        protocol: IdentityProtocol,
        config: &IdentityGatewayConfig,
    ) -> Result<String, DomainError> {
        match protocol {
            IdentityProtocol::GoogleOidc => Ok("https://accounts.google.com".to_string()),
            IdentityProtocol::MicrosoftEntra => {
                if let Some(ref explicit) = config.issuer_url {
                    let trimmed = explicit.trim().trim_end_matches('/');
                    if !trimmed.is_empty() {
                        return Ok(trimmed.to_string());
                    }
                }
                let tenant = config
                    .tenant_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("common");
                Ok(format!("https://login.microsoftonline.com/{tenant}/v2.0"))
            }
            IdentityProtocol::OidcGeneric => {
                let raw = config
                    .issuer_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| {
                        DomainError::Validation("OIDC integration requires an 'issuer_url'".into())
                    })?;
                validate_https_or_local_url(raw, "OIDC issuer URL")?;
                Ok(raw.trim_end_matches('/').to_string())
            }
            IdentityProtocol::LdapBind => Err(DomainError::Validation(
                "LDAP/Active Directory uses direct bind rather than OpenID discovery".into(),
            )),
        }
    }

    pub async fn fetch_discovery(
        &self,
        issuer: &str,
    ) -> Result<OidcDiscoveryDocument, DomainError> {
        let normalized = issuer.trim_end_matches('/');
        let now = Utc::now();
        {
            let cache = self.discovery_cache.read().await;
            if let Some((cached_at, doc)) = cache.get(normalized) {
                if (now - *cached_at) < Duration::seconds(DISCOVERY_CACHE_TTL_SECS) {
                    return Ok(doc.clone());
                }
            }
        }

        let well_known = format!("{normalized}/.well-known/openid-configuration");
        let response = self.client.get(&well_known).send().await.map_err(|err| {
            DomainError::Validation(format!(
                "Could not reach OpenID discovery endpoint '{well_known}': {err}"
            ))
        })?;
        if !response.status().is_success() {
            return Err(DomainError::Validation(format!(
                "OpenID discovery failed with HTTP {}",
                response.status().as_u16()
            )));
        }
        let doc: OidcDiscoveryDocument = response.json().await.map_err(|_| {
            DomainError::Validation("Provider returned an invalid OpenID discovery document".into())
        })?;

        let mut cache = self.discovery_cache.write().await;
        if cache.len() > 256 {
            cache.retain(|_, (ts, _)| (now - *ts) < Duration::seconds(DISCOVERY_CACHE_TTL_SECS));
        }
        cache.insert(normalized.to_string(), (now, doc.clone()));
        Ok(doc)
    }

    async fn fetch_jwks(
        &self,
        jwks_uri: &str,
        force_refresh: bool,
    ) -> Result<Vec<JwkKey>, DomainError> {
        let now = Utc::now();
        if !force_refresh {
            let cache = self.jwks_cache.read().await;
            if let Some((cached_at, keys)) = cache.get(jwks_uri) {
                if (now - *cached_at) < Duration::seconds(DISCOVERY_CACHE_TTL_SECS) {
                    return Ok(keys.clone());
                }
            }
        }

        let response = self.client.get(jwks_uri).send().await.map_err(|err| {
            DomainError::Validation(format!("Failed to download JWKS keys: {err}"))
        })?;
        if !response.status().is_success() {
            return Err(DomainError::Validation(format!(
                "JWKS endpoint returned HTTP {}",
                response.status().as_u16()
            )));
        }
        let jwks: JwkSet = response.json().await.map_err(|_| {
            DomainError::Validation("Provider returned malformed JWKS key set".into())
        })?;

        let mut cache = self.jwks_cache.write().await;
        if cache.len() > 256 {
            cache.retain(|_, (ts, _)| (now - *ts) < Duration::seconds(DISCOVERY_CACHE_TTL_SECS));
        }
        cache.insert(jwks_uri.to_string(), (now, jwks.keys.clone()));
        Ok(jwks.keys)
    }

    async fn verify_jwt_with_jwks(
        &self,
        id_token: &str,
        protocol: IdentityProtocol,
        config: &IdentityGatewayConfig,
        discovery: &OidcDiscoveryDocument,
    ) -> Result<IdentityProfile, DomainError> {
        let header = decode_header(id_token)
            .map_err(|_| DomainError::Unauthorized("Malformed OpenID Connect JWT header".into()))?;
        let jwks_uri = discovery.jwks_uri.as_deref().ok_or_else(|| {
            DomainError::Validation("Identity provider discovery lacks a jwks_uri".into())
        })?;

        let mut keys = self.fetch_jwks(jwks_uri, false).await?;
        let select_key = |pool: &[JwkKey]| -> Option<JwkKey> {
            if let Some(ref kid) = header.kid {
                pool.iter()
                    .find(|k| k.kid.as_deref() == Some(kid.as_str()))
                    .cloned()
            } else {
                pool.first().cloned()
            }
        };

        let jwk = match select_key(&keys) {
            Some(k) => k,
            None => {
                // Retry once on JWKS key rotation before rejecting.
                keys = self.fetch_jwks(jwks_uri, true).await?;
                select_key(&keys).ok_or_else(|| {
                    DomainError::Unauthorized(
                        "No matching signing key found in provider JWKS".into(),
                    )
                })?
            }
        };

        let decoding_key = decoding_key_from_jwk(&jwk)?;
        let alg = jwk
            .alg
            .as_deref()
            .and_then(parse_jwk_alg)
            .unwrap_or(header.alg);

        let mut validation = Validation::new(alg);
        validation.validate_exp = true;
        validation.validate_nbf = false;
        if let Some(ref client_id) = config.client_id {
            let trimmed = client_id.trim();
            if !trimmed.is_empty() {
                validation.set_audience(&[trimmed]);
            } else {
                validation.validate_aud = false;
            }
        } else {
            validation.validate_aud = false;
        }

        // Microsoft multi-tenant issuers embed the user's concrete tenant GUID in the `iss`
        // claim when the discovery template uses `{tenantid}`, so we validate issuer explicitly below.
        if protocol != IdentityProtocol::MicrosoftEntra {
            validation.set_issuer(&[discovery.issuer.as_str()]);
        }

        let token_data = decode::<Value>(id_token, &decoding_key, &validation).map_err(|err| {
            DomainError::Unauthorized(format!(
                "Token signature or claims verification failed: {err}"
            ))
        })?;
        let claims = token_data.claims;

        if protocol == IdentityProtocol::MicrosoftEntra {
            let iss = claims
                .get("iss")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let valid_ms_iss =
                iss.starts_with("https://login.microsoftonline.com/") || iss == discovery.issuer;
            if !valid_ms_iss {
                return Err(DomainError::Unauthorized(
                    "Invalid Microsoft token issuer".into(),
                ));
            }
            if let Some(ref configured_tenant) = config.tenant_id {
                let tid_clean = configured_tenant.trim();
                if !tid_clean.is_empty()
                    && !matches!(tid_clean, "common" | "organizations" | "consumers")
                {
                    let claim_tid = claims
                        .get("tid")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    if !claim_tid.eq_ignore_ascii_case(tid_clean) {
                        return Err(DomainError::Unauthorized(
                            "Microsoft account does not belong to the configured Entra tenant"
                                .into(),
                        ));
                    }
                }
            }
        }

        Ok(profile_from_oidc_claims(&claims))
    }

    async fn fetch_userinfo(
        &self,
        userinfo_url: &str,
        access_token: &str,
    ) -> Result<IdentityProfile, DomainError> {
        let resp = self
            .client
            .get(userinfo_url)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|err| {
                DomainError::Unauthorized(format!(
                    "Failed to call provider userinfo endpoint: {err}"
                ))
            })?;
        if !resp.status().is_success() {
            return Err(DomainError::Unauthorized(format!(
                "Provider userinfo rejected token (HTTP {})",
                resp.status().as_u16()
            )));
        }
        let json: Value = resp
            .json()
            .await
            .map_err(|_| DomainError::Unauthorized("Invalid userinfo payload".into()))?;
        Ok(profile_from_oidc_claims(&json))
    }

    async fn verify_google_tokeninfo(
        &self,
        id_token: &str,
        expected_client_id: Option<&str>,
    ) -> Result<IdentityProfile, DomainError> {
        let mut url = url::Url::parse("https://oauth2.googleapis.com/tokeninfo")
            .map_err(|_| DomainError::Internal("Invalid Google tokeninfo URL".into()))?;
        url.query_pairs_mut().append_pair("id_token", id_token);
        let response = self.client.get(url).send().await.map_err(|err| {
            DomainError::Unauthorized(format!("Google token verification request failed: {err}"))
        })?;
        if !response.status().is_success() {
            return Err(DomainError::Unauthorized("Invalid Google ID token".into()));
        }
        let info: GoogleTokenInfo = response
            .json()
            .await
            .map_err(|_| DomainError::Unauthorized("Invalid Google tokeninfo response".into()))?;
        if let Some(cid) = expected_client_id.map(str::trim).filter(|s| !s.is_empty()) {
            if info.aud.as_deref() != Some(cid) {
                return Err(DomainError::Unauthorized(
                    "Google ID token audience does not match organization OAuth client ID".into(),
                ));
            }
        }
        let email_verified = info
            .email_verified
            .as_deref()
            .is_some_and(|v| v == "true" || v == "1");
        Ok(IdentityProfile {
            subject: info.sub,
            name: info.name,
            given_name: info.given_name,
            family_name: info.family_name,
            email: info.email,
            email_verified: Some(email_verified),
            picture: info.picture,
            locale: info.locale,
        })
    }

    pub async fn exchange_code(
        &self,
        protocol: IdentityProtocol,
        config: &IdentityGatewayConfig,
        code: &str,
        redirect_uri: &str,
        code_verifier: Option<&str>,
    ) -> Result<IdentityProfile, DomainError> {
        let issuer = Self::resolve_issuer_url(protocol, config)?;
        let discovery = self.fetch_discovery(&issuer).await?;

        let client_id = config
            .client_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                DomainError::Validation(
                    "OAuth Client ID is not configured for this identity provider".into(),
                )
            })?;

        let mut form: Vec<(&str, &str)> = vec![
            ("grant_type", "authorization_code"),
            ("code", code.trim()),
            ("redirect_uri", redirect_uri.trim()),
            ("client_id", client_id),
        ];
        if let Some(secret) = config
            .client_secret
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            form.push(("client_secret", secret));
        }
        if let Some(verifier) = code_verifier.map(str::trim).filter(|s| !s.is_empty()) {
            form.push(("code_verifier", verifier));
        }

        let response = self
            .client
            .post(&discovery.token_endpoint)
            .form(&form)
            .send()
            .await
            .map_err(|err| {
                DomainError::Unauthorized(format!("OAuth code exchange failed: {err}"))
            })?;
        let token_res: OAuthTokenResponse = response.json().await.map_err(|_| {
            DomainError::Unauthorized("Provider returned an invalid token exchange payload".into())
        })?;

        if let Some(err_code) = token_res.error {
            let desc = token_res.error_description.unwrap_or(err_code);
            return Err(DomainError::Unauthorized(format!(
                "Identity provider rejected authorization code: {desc}"
            )));
        }

        if let Some(ref id_token) = token_res.id_token {
            return self
                .verify_jwt_with_jwks(id_token, protocol, config, &discovery)
                .await;
        }
        if let (Some(access_token), Some(userinfo_url)) = (
            token_res.access_token.as_deref(),
            discovery.userinfo_endpoint.as_deref(),
        ) {
            return self.fetch_userinfo(userinfo_url, access_token).await;
        }

        Err(DomainError::Unauthorized(
            "Provider token response contained neither an id_token nor a userinfo-capable access token"
                .into(),
        ))
    }

    pub async fn verify_connection(
        &self,
        provider_name: &str,
        settings: &Value,
        secrets: &HashMap<String, String>,
    ) -> Result<(), DomainError> {
        let protocol = IdentityProtocol::from_provider_name(provider_name).ok_or_else(|| {
            DomainError::Validation(format!(
                "No live connection verifier is available for identity provider '{provider_name}'"
            ))
        })?;

        match protocol {
            IdentityProtocol::GoogleOidc => {
                let domain = required_setting(settings, "domain", "Google Workspace")?;
                if !matches!(url::Host::parse(domain), Ok(url::Host::Domain(_))) {
                    return Err(DomainError::Validation(
                        "Google Workspace organization domain is invalid".into(),
                    ));
                }
                let client_id = setting_str(settings, "client_id").unwrap_or_default();
                let client_secret = secret_str(secrets, "client_secret").unwrap_or_default();
                if client_id.is_empty() != client_secret.is_empty() {
                    return Err(DomainError::Validation(
                        "Google Workspace OAuth client ID and secret must be provided together"
                            .into(),
                    ));
                }
                let discovery = self.fetch_discovery("https://accounts.google.com").await?;
                if discovery.issuer != "https://accounts.google.com"
                    || discovery.authorization_endpoint.is_empty()
                    || discovery.token_endpoint.is_empty()
                {
                    return Err(DomainError::Validation(
                        "Google returned an incomplete OpenID configuration".into(),
                    ));
                }
                Ok(())
            }
            IdentityProtocol::MicrosoftEntra => {
                let tenant_id = required_setting(settings, "tenant_id", "Microsoft 365")?
                    .parse::<uuid::Uuid>()
                    .map_err(|_| {
                        DomainError::Validation(
                            "Microsoft 365 tenant ID must be a valid UUID".into(),
                        )
                    })?
                    .to_string();
                let client_id = required_setting(settings, "client_id", "Microsoft 365")?;
                let client_secret = required_secret(secrets, "client_secret", "Microsoft 365")?;

                let discovery = self
                    .fetch_discovery(&format!(
                        "https://login.microsoftonline.com/{tenant_id}/v2.0"
                    ))
                    .await?;
                let response = self
                    .client
                    .post(&discovery.token_endpoint)
                    .form(&[
                        ("client_id", client_id),
                        ("client_secret", client_secret),
                        ("scope", "https://graph.microsoft.com/.default"),
                        ("grant_type", "client_credentials"),
                    ])
                    .send()
                    .await
                    .map_err(|_| {
                        DomainError::Validation("Microsoft 365 connection check failed".into())
                    })?;
                if !response.status().is_success() {
                    return Err(DomainError::Validation(format!(
                        "Microsoft 365 rejected credentials (HTTP {})",
                        response.status().as_u16()
                    )));
                }
                let token: Value = response.json().await.map_err(|_| {
                    DomainError::Validation(
                        "Microsoft returned an invalid OAuth token response".into(),
                    )
                })?;
                if token
                    .get("access_token")
                    .and_then(Value::as_str)
                    .is_none_or(str::is_empty)
                {
                    return Err(DomainError::Validation(
                        "Microsoft did not return an access token".into(),
                    ));
                }
                Ok(())
            }
            IdentityProtocol::OidcGeneric => {
                let issuer = required_setting(settings, "issuer_url", "OpenID Connect (SSO)")?;
                validate_https_or_local_url(issuer, "OpenID Connect issuer URL")?;
                let _client_id = required_setting(settings, "client_id", "OpenID Connect (SSO)")?;
                let discovery = self.fetch_discovery(issuer).await?;
                if discovery.authorization_endpoint.is_empty()
                    || discovery.token_endpoint.is_empty()
                    || discovery.jwks_uri.as_deref().is_none_or(str::is_empty)
                {
                    return Err(DomainError::Validation(
                        "OpenID provider discovery is missing authorization, token, or JWKS endpoints"
                            .into(),
                    ));
                }
                Ok(())
            }
            IdentityProtocol::LdapBind => {
                let server_url = required_setting(settings, "server_url", "Active Directory")?;
                let parsed = url::Url::parse(server_url)
                    .map_err(|_| DomainError::Validation("LDAP server URL is invalid".into()))?;
                if !matches!(parsed.scheme(), "ldap" | "ldaps") {
                    return Err(DomainError::Validation(
                        "Active Directory server URL must use ldap:// or ldaps://".into(),
                    ));
                }
                let host = parsed.host_str().ok_or_else(|| {
                    DomainError::Validation("Active Directory URL is missing a host".into())
                })?;
                let default_port = if parsed.scheme() == "ldaps" { 636 } else { 389 };
                let port = parsed.port().unwrap_or(default_port);

                let _bind_dn = required_setting(settings, "bind_dn", "Active Directory")?;
                let _bind_password = required_secret(secrets, "bind_password", "Active Directory")?;
                let _base_dn = required_setting(settings, "base_dn", "Active Directory")?;

                if let Ok(ip) = host.parse::<IpAddr>() {
                    let addr = std::net::SocketAddr::new(ip, port);
                    tokio::time::timeout(GATEWAY_HTTP_TIMEOUT, TcpStream::connect(addr))
                        .await
                        .map_err(|_| {
                            DomainError::Validation(
                                "Active Directory server connection timed out".into(),
                            )
                        })?
                        .map_err(|_| {
                            DomainError::Validation(
                                "Could not reach the Active Directory server".into(),
                            )
                        })?;
                } else {
                    tokio::time::timeout(GATEWAY_HTTP_TIMEOUT, TcpStream::connect((host, port)))
                        .await
                        .map_err(|_| {
                            DomainError::Validation(
                                "Active Directory server connection timed out".into(),
                            )
                        })?
                        .map_err(|_| {
                            DomainError::Validation(
                                "Could not resolve or reach the Active Directory host".into(),
                            )
                        })?;
                }
                Ok(())
            }
        }
    }
}

#[async_trait]
impl OidcService for IdentityGatewayAdapter {
    async fn verify_google_token(&self, id_token: &str) -> Result<IdentityProfile, DomainError> {
        let cfg = IdentityGatewayConfig {
            protocol: Some(IdentityProtocol::GoogleOidc),
            provider_id: "google".into(),
            ..Default::default()
        };
        self.verify_identity(&cfg, IdentityAssertion::IdToken(id_token.to_string()))
            .await
    }

    async fn verify_identity(
        &self,
        config: &IdentityGatewayConfig,
        assertion: IdentityAssertion,
    ) -> Result<IdentityProfile, DomainError> {
        let protocol = Self::resolve_protocol(&config.provider_id, config)?;
        match assertion {
            IdentityAssertion::AuthorizationCode {
                code,
                redirect_uri,
                code_verifier,
            } => {
                self.exchange_code(
                    protocol,
                    config,
                    &code,
                    &redirect_uri,
                    code_verifier.as_deref(),
                )
                .await
            }
            IdentityAssertion::IdToken(id_token) => {
                let issuer = Self::resolve_issuer_url(protocol, config)?;
                match self.fetch_discovery(&issuer).await {
                    Ok(discovery) => {
                        match self
                            .verify_jwt_with_jwks(&id_token, protocol, config, &discovery)
                            .await
                        {
                            Ok(profile) => Ok(profile),
                            Err(jwks_err) if protocol == IdentityProtocol::GoogleOidc => {
                                // Google One Tap / mobile SDKs occasionally supply tokens accepted by tokeninfo.
                                self.verify_google_tokeninfo(&id_token, config.client_id.as_deref())
                                    .await
                                    .map_err(|_| jwks_err)
                            }
                            Err(err) => Err(err),
                        }
                    }
                    Err(disc_err) if protocol == IdentityProtocol::GoogleOidc => self
                        .verify_google_tokeninfo(&id_token, config.client_id.as_deref())
                        .await
                        .map_err(|_| disc_err),
                    Err(err) => Err(err),
                }
            }
        }
    }

    async fn build_authorization_url(
        &self,
        config: &IdentityGatewayConfig,
        redirect_uri: &str,
        state: &str,
        code_challenge: Option<&str>,
        nonce: Option<&str>,
    ) -> Result<String, DomainError> {
        let protocol = Self::resolve_protocol(&config.provider_id, config)?;
        let issuer = Self::resolve_issuer_url(protocol, config)?;
        let discovery = self.fetch_discovery(&issuer).await?;
        let client_id = config
            .client_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                DomainError::Validation(
                    "OAuth Client ID must be configured before initiating SSO sign-in".into(),
                )
            })?;

        let mut url = url::Url::parse(&discovery.authorization_endpoint).map_err(|_| {
            DomainError::Validation("Provider returned an invalid authorization endpoint".into())
        })?;
        let scopes = config
            .scopes
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("openid email profile");

        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair("client_id", client_id);
            pairs.append_pair("redirect_uri", redirect_uri);
            pairs.append_pair("response_type", "code");
            pairs.append_pair("scope", scopes);
            pairs.append_pair("state", state);
            if let Some(challenge) = code_challenge.map(str::trim).filter(|s| !s.is_empty()) {
                pairs.append_pair("code_challenge", challenge);
                pairs.append_pair("code_challenge_method", "S256");
            }
            if let Some(n) = nonce.map(str::trim).filter(|s| !s.is_empty()) {
                pairs.append_pair("nonce", n);
            }
            if protocol == IdentityProtocol::GoogleOidc {
                if let Some(domain) = config
                    .domain
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    pairs.append_pair("hd", domain);
                }
                pairs.append_pair("prompt", "select_account");
            }
        }
        Ok(url.to_string())
    }
}

fn validate_https_or_local_url(raw: &str, label: &str) -> Result<(), DomainError> {
    let parsed = url::Url::parse(raw)
        .map_err(|_| DomainError::Validation(format!("{label} is not a valid URL")))?;
    let host = parsed.host_str().unwrap_or_default();
    let is_loopback = matches!(host, "localhost" | "127.0.0.1" | "::1")
        || host.parse::<IpAddr>().is_ok_and(|ip| match ip {
            IpAddr::V4(v4) => v4.is_private() || v4.is_loopback(),
            IpAddr::V6(v6) => v6.is_loopback(),
        });
    if parsed.scheme() != "https" && !(parsed.scheme() == "http" && is_loopback) {
        return Err(DomainError::Validation(format!(
            "{label} must use HTTPS (except localhost or private LAN hosts)"
        )));
    }
    Ok(())
}

fn decoding_key_from_jwk(jwk: &JwkKey) -> Result<DecodingKey, DomainError> {
    match jwk.kty.as_str() {
        "RSA" => {
            let n = jwk
                .n
                .as_deref()
                .ok_or_else(|| DomainError::Unauthorized("RSA JWK missing modulus".into()))?;
            let e = jwk
                .e
                .as_deref()
                .ok_or_else(|| DomainError::Unauthorized("RSA JWK missing exponent".into()))?;
            DecodingKey::from_rsa_components(n, e)
                .map_err(|_| DomainError::Unauthorized("Invalid RSA JWK components".into()))
        }
        "EC" => {
            let x = jwk
                .x
                .as_deref()
                .ok_or_else(|| DomainError::Unauthorized("EC JWK missing x coordinate".into()))?;
            let y = jwk
                .y
                .as_deref()
                .ok_or_else(|| DomainError::Unauthorized("EC JWK missing y coordinate".into()))?;
            DecodingKey::from_ec_components(x, y)
                .map_err(|_| DomainError::Unauthorized("Invalid EC JWK components".into()))
        }
        other => Err(DomainError::Unauthorized(format!(
            "Unsupported JWK key type '{other}'"
        ))),
    }
}

fn parse_jwk_alg(alg: &str) -> Option<Algorithm> {
    match alg {
        "RS256" => Some(Algorithm::RS256),
        "RS384" => Some(Algorithm::RS384),
        "RS512" => Some(Algorithm::RS512),
        "ES256" => Some(Algorithm::ES256),
        "ES384" => Some(Algorithm::ES384),
        _ => None,
    }
}

fn profile_from_oidc_claims(claims: &Value) -> IdentityProfile {
    let email = claims
        .get("email")
        .or_else(|| claims.get("preferred_username"))
        .or_else(|| claims.get("upn"))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    let email_verified = claims.get("email_verified").and_then(|v| {
        v.as_bool()
            .or_else(|| v.as_str().map(|s| s == "true" || s == "1"))
    });
    IdentityProfile {
        subject: claims
            .get("sub")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
        name: claims
            .get("name")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
        given_name: claims
            .get("given_name")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
        family_name: claims
            .get("family_name")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
        email,
        email_verified,
        picture: claims
            .get("picture")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
        locale: claims
            .get("locale")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
    }
}

fn setting_str<'a>(settings: &'a Value, key: &str) -> Option<&'a str> {
    settings
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn secret_str<'a>(secrets: &'a HashMap<String, String>, key: &str) -> Option<&'a str> {
    secrets
        .get(key)
        .map(String::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn required_setting<'a>(
    settings: &'a Value,
    key: &str,
    provider: &str,
) -> Result<&'a str, DomainError> {
    setting_str(settings, key).ok_or_else(|| {
        DomainError::Validation(format!(
            "The {provider} integration is missing the required '{key}' setting"
        ))
    })
}

fn required_secret<'a>(
    secrets: &'a HashMap<String, String>,
    key: &str,
    provider: &str,
) -> Result<&'a str, DomainError> {
    secret_str(secrets, key).ok_or_else(|| {
        DomainError::Validation(format!(
            "The {provider} integration is missing the required '{key}' credential"
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_all_identity_providers_to_unified_protocols() {
        assert_eq!(
            IdentityProtocol::from_provider_name("google-workspace"),
            Some(IdentityProtocol::GoogleOidc)
        );
        assert_eq!(
            IdentityProtocol::from_provider_name("microsoft-365"),
            Some(IdentityProtocol::MicrosoftEntra)
        );
        assert_eq!(
            IdentityProtocol::from_provider_name("oidc-sso"),
            Some(IdentityProtocol::OidcGeneric)
        );
        assert_eq!(
            IdentityProtocol::from_provider_name("active-directory"),
            Some(IdentityProtocol::LdapBind)
        );
    }

    #[tokio::test]
    async fn rejects_untrusted_http_oidc_issuer_without_network() {
        let gateway = IdentityGatewayAdapter::new();
        let settings = serde_json::json!({
            "issuer_url": "http://evil.example.com",
            "client_id": "orbis-client"
        });
        assert!(
            gateway
                .verify_connection("oidc-sso", &settings, &HashMap::new())
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn rejects_non_ldap_scheme_before_network() {
        let gateway = IdentityGatewayAdapter::new();
        let settings = serde_json::json!({
            "server_url": "https://ad.school.local",
            "bind_dn": "CN=admin,DC=school,DC=local",
            "base_dn": "DC=school,DC=local"
        });
        let mut secrets = HashMap::new();
        secrets.insert("bind_password".into(), "secret".into());
        assert!(
            gateway
                .verify_connection("active-directory", &settings, &secrets)
                .await
                .is_err()
        );
    }
}
