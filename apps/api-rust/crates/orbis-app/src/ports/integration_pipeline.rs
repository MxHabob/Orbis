use crate::context::RequestContext;
use async_trait::async_trait;
use orbis_domain::entities::integration::{IntegrationConfig, IntegrationSecret};
use orbis_domain::entities::integration_pipeline::{
    DiscoveredCapability, IntegrationCapability, NormalizedWebhookEvent, ProviderManifest,
};
use orbis_domain::errors::DomainError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineRequest {
    pub capability: IntegrationCapability,
    pub amount: Option<f64>,
    pub currency: Option<String>,
    pub source: Option<String>,
    pub idempotency_key: Option<Uuid>,
    pub payload: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineResult {
    pub provider_id: String,
    pub integration_id: Uuid,
    pub external_reference: String,
    pub status: String,
    pub raw: serde_json::Value,
}

/// Unified driver contract for every integration category & provider.
#[async_trait]
pub trait IntegrationDriver: Send + Sync {
    fn manifest(&self) -> ProviderManifest;

    async fn verify_connection(
        &self,
        config: &IntegrationConfig,
        secrets: &HashMap<String, String>,
    ) -> Result<(), DomainError>;

    async fn execute(
        &self,
        ctx: &RequestContext,
        config: &IntegrationConfig,
        secrets: &[IntegrationSecret],
        request: &PipelineRequest,
    ) -> Result<PipelineResult, DomainError>;

    fn verify_and_normalize_webhook(
        &self,
        config: &IntegrationConfig,
        secrets: &[IntegrationSecret],
        signature_header: Option<&str>,
        raw_body: &[u8],
    ) -> Result<NormalizedWebhookEvent, DomainError> {
        let _ = (config, secrets, signature_header, raw_body);
        Err(DomainError::Validation(format!(
            "Webhooks are not supported for provider '{}'",
            config.provider_name
        )))
    }
}

/// Capability discovery & unified pipeline port exposed to application services and HTTP routes.
#[async_trait]
pub trait IntegrationPipelinePort: Send + Sync {
    fn list_manifests(&self, category: Option<&str>) -> Vec<ProviderManifest>;

    async fn discover_capabilities(
        &self,
        org_id: Uuid,
        category: Option<&str>,
    ) -> Result<Vec<DiscoveredCapability>, DomainError>;

    async fn execute(
        &self,
        ctx: &RequestContext,
        request: &PipelineRequest,
    ) -> Result<PipelineResult, DomainError>;

    async fn handle_webhook(
        &self,
        provider_id: &str,
        integration_id: Uuid,
        signature_header: Option<&str>,
        raw_body: &[u8],
    ) -> Result<NormalizedWebhookEvent, DomainError>;
}
