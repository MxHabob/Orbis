use async_trait::async_trait;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use orbis_app::context::RequestContext;
use orbis_app::ports::gateways::{
    LlmGatewayPort, OcrGatewayPort, PaymentGatewayPort, SchedulingSolverPort, SurveillancePort,
};
use orbis_app::ports::repositories::IntegrationRepository;
use orbis_domain::entities::solver::{
    ExamProblem, ExamSolveJobStatus, SolveJobStatus, TimetableProblem,
};
use orbis_domain::errors::DomainError;
use std::sync::Arc;
use uuid::Uuid;

use crate::adapters::{
    authen::AuthenAdapter,
    hikvision::HikvisionAdapter,
    llm_adapter::{LlmAdapter, LlmAdapterConfig, LlmProviderProtocol},
    moyasar::MoyasarAdapter,
    solver_adapter::RemoteTimefoldSolver,
};

pub struct IntegrationResolver {
    pub integration_repo: Arc<dyn IntegrationRepository>,
}

impl IntegrationResolver {
    pub fn new(integration_repo: Arc<dyn IntegrationRepository>) -> Self {
        Self { integration_repo }
    }

    pub async fn check_ocr_connection(
        &self,
        settings: &serde_json::Value,
        secrets: &std::collections::HashMap<String, String>,
    ) -> Result<(), DomainError> {
        let provider = settings
            .get("provider")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("tesseract");
        let api_key = secrets
            .get("api_key")
            .map(String::as_str)
            .map(str::trim)
            .unwrap_or_default();

        match provider {
            "google-vision" => {
                if api_key.is_empty() {
                    return Err(DomainError::Validation(
                        "Google Vision OCR integration requires an API key".into(),
                    ));
                }
                Ok(())
            }
            "azure-vision" => {
                let endpoint = settings
                    .get("endpoint")
                    .or_else(|| settings.get("api_url"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| {
                        DomainError::Validation(
                            "Azure Computer Vision OCR integration requires a Service Endpoint URL"
                                .into(),
                        )
                    })?;
                if !endpoint.starts_with("https://") && !endpoint.starts_with("http://") {
                    return Err(DomainError::Validation(
                        "Azure Computer Vision endpoint URL must start with http:// or https://"
                            .into(),
                    ));
                }
                if api_key.is_empty() {
                    return Err(DomainError::Validation(
                        "Azure Computer Vision OCR integration requires an API key".into(),
                    ));
                }
                Ok(())
            }
            "tesseract" => {
                let output = tokio::process::Command::new("tesseract")
                    .arg("--version")
                    .output()
                    .await
                    .map_err(|e| {
                        DomainError::Validation(format!(
                            "Local Tesseract OCR binary is not available on this host: {e}"
                        ))
                    })?;
                if !output.status.success() {
                    return Err(DomainError::Validation(
                        "Local Tesseract OCR binary failed health check".into(),
                    ));
                }
                Ok(())
            }
            other => Err(DomainError::Validation(format!(
                "Unsupported OCR provider: {other}"
            ))),
        }
    }

    pub async fn check_llm_connection(
        &self,
        ctx: &RequestContext,
        provider_name: &str,
        settings: &serde_json::Value,
        secrets: &std::collections::HashMap<String, String>,
    ) -> Result<(), DomainError> {
        let provider = provider_name.trim().to_ascii_lowercase();
        if !matches!(
            provider.as_str(),
            "anthropic"
                | "deepseek"
                | "gemini"
                | "groq"
                | "mistral"
                | "ollama"
                | "openai"
                | "openrouter"
                | "orbis"
        ) {
            return Err(DomainError::Validation(format!(
                "No connection verifier is available for LLM provider '{}'",
                provider_name
            )));
        }
        let protocol_override = settings
            .get("protocol")
            .and_then(serde_json::Value::as_str)
            .map(|value| value.trim().to_ascii_lowercase());
        let (protocol, default_endpoint) = match protocol_override.as_deref() {
            Some("gemini") => (
                LlmProviderProtocol::Gemini,
                "https://generativelanguage.googleapis.com",
            ),
            Some("anthropic") | Some("claude") => (
                LlmProviderProtocol::AnthropicClaude,
                "https://api.anthropic.com",
            ),
            Some("openai") | Some("openai_compatible") => (
                LlmProviderProtocol::OpenAiCompatible,
                "https://api.openai.com",
            ),
            Some(protocol) => {
                return Err(DomainError::Validation(format!(
                    "Unsupported LLM connection protocol '{}'",
                    protocol
                )));
            }
            None => match provider.as_str() {
                "gemini" | "gemini-ai" | "google" | "google-gemini" => (
                    LlmProviderProtocol::Gemini,
                    "https://generativelanguage.googleapis.com",
                ),
                "anthropic" | "claude" => (
                    LlmProviderProtocol::AnthropicClaude,
                    "https://api.anthropic.com",
                ),
                "deepseek" => (
                    LlmProviderProtocol::OpenAiCompatible,
                    "https://api.deepseek.com",
                ),
                "groq" => (
                    LlmProviderProtocol::OpenAiCompatible,
                    "https://api.groq.com/openai",
                ),
                "mistral" => (
                    LlmProviderProtocol::OpenAiCompatible,
                    "https://api.mistral.ai",
                ),
                "openrouter" => (
                    LlmProviderProtocol::OpenAiCompatible,
                    "https://openrouter.ai/api/v1",
                ),
                "orbis" | "ollama" | "local" | "vllm" | "lmstudio" => (
                    LlmProviderProtocol::OpenAiCompatible,
                    "http://localhost:11434",
                ),
                "openai" => (
                    LlmProviderProtocol::OpenAiCompatible,
                    "https://api.openai.com",
                ),
                _ => {
                    return Err(DomainError::Validation(format!(
                        "No connection verifier is available for LLM provider '{}'",
                        provider_name
                    )));
                }
            },
        };

        let api_key = secrets
            .iter()
            .find(|(name, _)| matches!(name.as_str(), "api_key" | "secret_key" | "token"))
            .map(|(_, value)| value.trim().to_string())
            .filter(|value| !value.is_empty());
        let is_local = matches!(
            provider.as_str(),
            "orbis" | "ollama" | "local" | "vllm" | "lmstudio"
        );
        if !is_local && api_key.is_none() {
            return Err(DomainError::Validation(format!(
                "The {} integration is missing a required API key",
                provider_name
            )));
        }

        let model = settings
            .get("default_model")
            .or_else(|| settings.get("model"))
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|model| !model.is_empty())
            .ok_or_else(|| {
                DomainError::Validation("An LLM model is required to verify the connection".into())
            })?;
        let endpoint = settings
            .get("endpoint_url")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|endpoint| !endpoint.is_empty())
            .unwrap_or(default_endpoint);
        let config = LlmAdapterConfig::new(protocol, endpoint)
            .with_api_key(api_key)
            .with_default_model(Some(model.to_string()))
            .with_max_tokens(Some(128))
            .with_timeout_secs(15);
        let adapter = LlmAdapter::new(config)?;
        adapter
            .generate_text(ctx, model, "Connection check", "Reply with OK.", 0.0)
            .await
            .map(|_| ())
    }

    async fn resolve_solver_adapter(
        &self,
        ctx: &RequestContext,
    ) -> Result<RemoteTimefoldSolver, DomainError> {
        let configs = self
            .integration_repo
            .find_configs_by_org(ctx.tenant_id)
            .await?;
        let active_solver = configs.into_iter().find(|c| {
            (c.category == "automation" || c.category == "scheduling")
                && (c.provider_name == "solver_service" || c.provider_name == "solver-service")
                && c.is_enabled
        });

        match active_solver {
            Some(config) => {
                let endpoint = config
                    .settings
                    .as_ref()
                    .and_then(|s| s.get("endpoint_url"))
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("http://localhost:8081")
                    .to_string();

                Ok(RemoteTimefoldSolver::new(endpoint))
            }
            None => Err(DomainError::Validation(
                "No active Timetable & Schedule Solver integration found. Please enable and configure Solver Service in App Store.".into(),
            )),
        }
    }

    async fn resolve_llm_adapter(
        &self,
        ctx: &RequestContext,
    ) -> Result<Box<dyn LlmGatewayPort>, DomainError> {
        let configs = self
            .integration_repo
            .find_configs_by_org(ctx.tenant_id)
            .await?;
        let active_ai = configs.into_iter().find(|c| {
            (c.category == "ai"
                || c.category == "llm"
                || c.category == "ai-provider"
                || c.category == "ai_provider"
                || c.category == "ai-gateway")
                && c.is_enabled
        });

        match active_ai {
            Some(config) => {
                let secrets = self
                    .integration_repo
                    .get_secrets_by_config(config.id)
                    .await?;
                let provider = config.provider_name.trim().to_lowercase();
                let settings = config.settings.as_ref();

                // Extract settings without forcing arbitrary defaults
                let custom_endpoint = settings
                    .and_then(|s| s.get("endpoint_url"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());

                let configured_model = settings
                    .and_then(|s| s.get("default_model").or_else(|| s.get("model")))
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());

                let max_tokens = settings
                    .and_then(|s| s.get("max_tokens"))
                    .and_then(|v| v.as_u64())
                    .map(|n| n as u32);

                let timeout_secs = settings
                    .and_then(|s| s.get("timeout_secs"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(60);

                let protocol_override = settings
                    .and_then(|s| s.get("protocol"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_lowercase());

                // Find API secret key
                let api_key = secrets
                    .into_iter()
                    .find(|s| {
                        s.key_name == "api_key"
                            || s.key_name == "secret_key"
                            || s.key_name == "token"
                    })
                    .map(|s| s.secret_key)
                    .filter(|k| !k.trim().is_empty());

                // Resolve protocol and standard base endpoint
                let (protocol, default_base_url) = match protocol_override.as_deref() {
                    Some("gemini") => (
                        LlmProviderProtocol::Gemini,
                        "https://generativelanguage.googleapis.com",
                    ),
                    Some("anthropic") | Some("claude") => (
                        LlmProviderProtocol::AnthropicClaude,
                        "https://api.anthropic.com",
                    ),
                    Some("openai") | Some("openai_compatible") => (
                        LlmProviderProtocol::OpenAiCompatible,
                        "https://api.openai.com",
                    ),
                    _ => {
                        // Infer from provider name
                        if provider == "gemini"
                            || provider == "gemini-ai"
                            || provider == "google"
                            || provider == "google-gemini"
                        {
                            (
                                LlmProviderProtocol::Gemini,
                                "https://generativelanguage.googleapis.com",
                            )
                        } else if provider == "anthropic" || provider == "claude" {
                            (
                                LlmProviderProtocol::AnthropicClaude,
                                "https://api.anthropic.com",
                            )
                        } else if provider == "deepseek" {
                            (
                                LlmProviderProtocol::OpenAiCompatible,
                                "https://api.deepseek.com",
                            )
                        } else if provider == "groq" {
                            (
                                LlmProviderProtocol::OpenAiCompatible,
                                "https://api.groq.com/openai",
                            )
                        } else if provider == "mistral" {
                            (
                                LlmProviderProtocol::OpenAiCompatible,
                                "https://api.mistral.ai",
                            )
                        } else if provider == "openrouter" {
                            (
                                LlmProviderProtocol::OpenAiCompatible,
                                "https://openrouter.ai/api/v1",
                            )
                        } else if provider == "orbis"
                            || provider == "ollama"
                            || provider == "local"
                            || provider == "vllm"
                            || provider == "lmstudio"
                        {
                            (
                                LlmProviderProtocol::OpenAiCompatible,
                                "http://localhost:11434",
                            )
                        } else {
                            (
                                LlmProviderProtocol::OpenAiCompatible,
                                "https://api.openai.com",
                            )
                        }
                    }
                };

                let endpoint_url = custom_endpoint.unwrap_or_else(|| default_base_url.to_string());
                let is_openrouter =
                    provider == "openrouter" || endpoint_url.contains("openrouter.ai");

                let mut adapter_config = LlmAdapterConfig::new(protocol, endpoint_url)
                    .with_api_key(api_key)
                    .with_default_model(configured_model)
                    .with_max_tokens(max_tokens)
                    .with_timeout_secs(timeout_secs);

                if is_openrouter {
                    adapter_config = adapter_config
                        .with_header("HTTP-Referer", "https://orbis.app")
                        .with_header("X-Title", "Orbis OS");
                }

                if let Some(org_id) = settings
                    .and_then(|s| s.get("organization_id"))
                    .and_then(|v| v.as_str())
                {
                    if !org_id.trim().is_empty() {
                        adapter_config =
                            adapter_config.with_header("OpenAI-Organization", org_id.trim());
                    }
                }

                let adapter = LlmAdapter::new(adapter_config)?;
                Ok(Box::new(adapter))
            }
            None => {
                // Environment variables fallback if configured on the host
                if let Ok(gemini_key) = std::env::var("GEMINI_API_KEY") {
                    if !gemini_key.trim().is_empty() {
                        let env_model = std::env::var("GEMINI_MODEL").ok();
                        let config = LlmAdapterConfig::new(
                            LlmProviderProtocol::Gemini,
                            "https://generativelanguage.googleapis.com",
                        )
                        .with_api_key(Some(gemini_key))
                        .with_default_model(env_model);
                        let adapter = LlmAdapter::new(config)?;
                        return Ok(Box::new(adapter));
                    }
                }

                if let Ok(openai_key) = std::env::var("OPENAI_API_KEY") {
                    if !openai_key.trim().is_empty() {
                        let env_url = std::env::var("OPENAI_BASE_URL")
                            .unwrap_or_else(|_| "https://api.openai.com".to_string());
                        let env_model = std::env::var("OPENAI_MODEL").ok();
                        let config =
                            LlmAdapterConfig::new(LlmProviderProtocol::OpenAiCompatible, env_url)
                                .with_api_key(Some(openai_key))
                                .with_default_model(env_model);
                        let adapter = LlmAdapter::new(config)?;
                        return Ok(Box::new(adapter));
                    }
                }

                if let Ok(anthropic_key) = std::env::var("ANTHROPIC_API_KEY") {
                    if !anthropic_key.trim().is_empty() {
                        let env_model = std::env::var("ANTHROPIC_MODEL").ok();
                        let config = LlmAdapterConfig::new(
                            LlmProviderProtocol::AnthropicClaude,
                            "https://api.anthropic.com",
                        )
                        .with_api_key(Some(anthropic_key))
                        .with_default_model(env_model);
                        let adapter = LlmAdapter::new(config)?;
                        return Ok(Box::new(adapter));
                    }
                }

                // If local Ollama is running / specified in env
                if let Ok(ollama_url) =
                    std::env::var("OLLAMA_HOST").or_else(|_| std::env::var("OLLAMA_URL"))
                {
                    if !ollama_url.trim().is_empty() {
                        let env_model = std::env::var("OLLAMA_MODEL").ok();
                        let config = LlmAdapterConfig::new(
                            LlmProviderProtocol::OpenAiCompatible,
                            ollama_url,
                        )
                        .with_default_model(env_model);
                        let adapter = LlmAdapter::new(config)?;
                        return Ok(Box::new(adapter));
                    }
                }

                Err(DomainError::Validation(
                    "No active AI / LLM integration configured for this organization. Please enable and configure an AI provider in the App Store.".into(),
                ))
            }
        }
    }
}

#[async_trait]
impl LlmGatewayPort for IntegrationResolver {
    async fn generate_text(
        &self,
        ctx: &RequestContext,
        model: &str,
        system_prompt: &str,
        user_prompt: &str,
        temperature: f64,
    ) -> Result<String, DomainError> {
        let adapter = self.resolve_llm_adapter(ctx).await?;
        adapter
            .generate_text(ctx, model, system_prompt, user_prompt, temperature)
            .await
    }

    async fn chat_with_tools(
        &self,
        ctx: &RequestContext,
        model: &str,
        system_prompt: &str,
        messages: &[orbis_domain::entities::ai::AiMessage],
        tools: &[orbis_domain::entities::ai::AiToolDefinition],
        temperature: f64,
    ) -> Result<orbis_domain::entities::ai::LlmChatOutput, DomainError> {
        let adapter = self.resolve_llm_adapter(ctx).await?;
        adapter
            .chat_with_tools(ctx, model, system_prompt, messages, tools, temperature)
            .await
    }
}

#[async_trait]
impl PaymentGatewayPort for IntegrationResolver {
    async fn account_scope(&self, ctx: &RequestContext) -> Result<String, DomainError> {
        self.moyasar_gateway(ctx).await?.account_scope(ctx).await
    }

    async fn process_payment(
        &self,
        ctx: &RequestContext,
        amount: f64,
        currency: &str,
        source: &str,
        idempotency_key: Uuid,
        account_scope: &str,
    ) -> Result<String, DomainError> {
        self.moyasar_gateway(ctx)
            .await?
            .process_payment(
                ctx,
                amount,
                currency,
                source,
                idempotency_key,
                account_scope,
            )
            .await
    }

    async fn lookup_paid_payment(
        &self,
        ctx: &RequestContext,
        amount: f64,
        currency: &str,
        id: Uuid,
        account_scope: &str,
    ) -> Result<Option<String>, DomainError> {
        self.moyasar_gateway(ctx)
            .await?
            .lookup_paid_payment(ctx, amount, currency, id, account_scope)
            .await
    }
}

impl IntegrationResolver {
    async fn moyasar_gateway(&self, ctx: &RequestContext) -> Result<MoyasarAdapter, DomainError> {
        let configs = self
            .integration_repo
            .find_configs_by_org(ctx.tenant_id)
            .await?;
        let config = configs
            .into_iter()
            .find(|config| {
                config.category == "payment-gateway"
                    && config.is_enabled
                    && config.provider_name == "moyasar"
            })
            .ok_or_else(|| {
                DomainError::Validation("No active Moyasar payment gateway found".into())
            })?;
        let secret_key = self
            .integration_repo
            .get_secrets_by_config(config.id)
            .await?
            .into_iter()
            .find(|secret| secret.key_name == "secret_key")
            .map(|secret| secret.secret_key)
            .filter(|key| !key.trim().is_empty())
            .ok_or_else(|| {
                DomainError::Validation("Moyasar secret key is not configured".into())
            })?;

        Ok(MoyasarAdapter::new(secret_key))
    }
}

#[async_trait]
impl SurveillancePort for IntegrationResolver {
    async fn detect_face(
        &self,
        ctx: &RequestContext,
        image_data: &[u8],
    ) -> Result<Option<String>, DomainError> {
        let configs = self
            .integration_repo
            .find_configs_by_org(ctx.tenant_id)
            .await?;
        let active_camera = configs.into_iter().find(|config| {
            config.is_enabled
                && (config.category == "surveillance"
                    || (config.category == "ai-vision" && config.provider_name == "authen"))
        });

        match active_camera {
            Some(config) => {
                let secrets = self
                    .integration_repo
                    .get_secrets_by_config(config.id)
                    .await?;
                let api_key = secrets
                    .into_iter()
                    .find(|s| s.key_name == "api_key")
                    .map(|s| s.secret_key)
                    .unwrap_or_default();

                if config.provider_name == "hikvision" {
                    let api_url = config
                        .settings
                        .as_ref()
                        .and_then(|s| s.get("api_url"))
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string();
                    let adapter = HikvisionAdapter::new(api_url, api_key);
                    adapter.detect_face(ctx, image_data).await
                } else if config.provider_name == "authen" {
                    let api_url = config
                        .settings
                        .as_ref()
                        .and_then(|s| s.get("api_url"))
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string();
                    let adapter = AuthenAdapter::new(api_url, api_key);
                    adapter.detect_face(ctx, image_data).await
                } else {
                    Err(DomainError::Validation(format!(
                        "Unsupported Surveillance Provider: {}",
                        config.provider_name
                    )))
                }
            }
            None => Err(DomainError::Validation(
                "No active Surveillance integration found".into(),
            )),
        }
    }
}

#[async_trait]
impl SchedulingSolverPort for IntegrationResolver {
    async fn submit_timetable(
        &self,
        ctx: &RequestContext,
        problem: &TimetableProblem,
    ) -> Result<(), DomainError> {
        let solver = self.resolve_solver_adapter(ctx).await?;
        solver.submit(problem).await
    }

    async fn get_timetable_status(
        &self,
        ctx: &RequestContext,
        job_id: &str,
    ) -> Result<SolveJobStatus, DomainError> {
        let solver = self.resolve_solver_adapter(ctx).await?;
        solver.status(job_id).await
    }

    async fn submit_exam(
        &self,
        ctx: &RequestContext,
        problem: &ExamProblem,
    ) -> Result<(), DomainError> {
        let solver = self.resolve_solver_adapter(ctx).await?;
        solver.submit_exam(problem).await
    }

    async fn get_exam_status(
        &self,
        ctx: &RequestContext,
        job_id: &str,
    ) -> Result<ExamSolveJobStatus, DomainError> {
        let solver = self.resolve_solver_adapter(ctx).await?;
        solver.status_exam(job_id).await
    }
}

#[async_trait]
impl OcrGatewayPort for IntegrationResolver {
    async fn extract_text(
        &self,
        ctx: &RequestContext,
        bytes: &[u8],
        _mime_type: &str,
    ) -> Result<Option<String>, DomainError> {
        let configs = self
            .integration_repo
            .find_configs_by_org(ctx.tenant_id)
            .await?;
        let Some(config) = configs.into_iter().find(|c| {
            c.is_enabled && (c.provider_name == "ocr-service" || c.provider_name.contains("ocr"))
        }) else {
            return Ok(None);
        };

        let provider = config
            .settings
            .as_ref()
            .and_then(|s| s.get("provider"))
            .and_then(|v| v.as_str())
            .unwrap_or("tesseract");

        let secrets = self
            .integration_repo
            .get_secrets_by_config(config.id)
            .await?;
        let api_key = secrets
            .into_iter()
            .find(|s| s.key_name == "api_key")
            .map(|s| s.secret_key)
            .unwrap_or_default();

        match provider {
            "google-vision" => {
                if api_key.trim().is_empty() {
                    return Err(DomainError::Validation(
                        "Google Vision OCR integration is missing an API key".into(),
                    ));
                }
                let client = reqwest::Client::builder()
                    .timeout(std::time::Duration::from_secs(30))
                    .build()
                    .map_err(|e| DomainError::Internal(format!("HTTP client error: {e}")))?;
                let payload = serde_json::json!({
                    "requests": [{
                        "image": { "content": BASE64_STANDARD.encode(bytes) },
                        "features": [{ "type": "DOCUMENT_TEXT_DETECTION" }]
                    }]
                });
                let resp = client
                    .post("https://vision.googleapis.com/v1/images:annotate")
                    .query(&[("key", api_key.trim())])
                    .json(&payload)
                    .send()
                    .await
                    .map_err(|e| {
                        DomainError::Validation(format!("Google Vision OCR error: {e}"))
                    })?;
                if !resp.status().is_success() {
                    let status = resp.status();
                    let body = resp.text().await.unwrap_or_default();
                    return Err(DomainError::Validation(format!(
                        "Google Vision OCR failed ({status}): {body}"
                    )));
                }
                let body: serde_json::Value = resp.json().await.map_err(|e| {
                    DomainError::Validation(format!("Google Vision parse error: {e}"))
                })?;
                let text = body["responses"][0]["fullTextAnnotation"]["text"]
                    .as_str()
                    .or_else(|| body["responses"][0]["textAnnotations"][0]["description"].as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                Ok(text)
            }
            "azure-vision" => {
                let endpoint = config
                    .settings
                    .as_ref()
                    .and_then(|s| s.get("endpoint").or_else(|| s.get("api_url")))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| {
                        DomainError::Validation(
                            "Azure Computer Vision OCR integration requires an endpoint URL".into(),
                        )
                    })?;
                if api_key.trim().is_empty() {
                    return Err(DomainError::Validation(
                        "Azure Computer Vision OCR integration is missing an API key".into(),
                    ));
                }
                let url = format!(
                    "{}/computervision/imageanalysis:analyze?api-version=2024-02-01&features=read",
                    endpoint.trim_end_matches('/')
                );
                let client = reqwest::Client::builder()
                    .timeout(std::time::Duration::from_secs(30))
                    .build()
                    .map_err(|e| DomainError::Internal(format!("HTTP client error: {e}")))?;
                let resp = client
                    .post(&url)
                    .header("Ocp-Apim-Subscription-Key", api_key.trim())
                    .header("Content-Type", "application/octet-stream")
                    .body(bytes.to_vec())
                    .send()
                    .await
                    .map_err(|e| DomainError::Validation(format!("Azure Vision OCR error: {e}")))?;
                if !resp.status().is_success() {
                    let status = resp.status();
                    let body = resp.text().await.unwrap_or_default();
                    return Err(DomainError::Validation(format!(
                        "Azure Vision OCR failed ({status}): {body}"
                    )));
                }
                let body: serde_json::Value = resp.json().await.map_err(|e| {
                    DomainError::Validation(format!("Azure Vision parse error: {e}"))
                })?;
                let lines: Vec<&str> = body["readResult"]["blocks"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .flat_map(|b| b["lines"].as_array().into_iter().flatten())
                    .filter_map(|l| l["text"].as_str())
                    .collect();
                if lines.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(lines.join("\n")))
                }
            }
            _ => {
                // Local Tesseract CLI fallback if installed on host.
                let language = config
                    .settings
                    .as_ref()
                    .and_then(|s| s.get("language"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("ara+eng");
                use tokio::io::AsyncWriteExt;
                let mut child = match tokio::process::Command::new("tesseract")
                    .args(["stdin", "stdout", "-l", language])
                    .stdin(std::process::Stdio::piped())
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::piped())
                    .spawn()
                {
                    Ok(child) => child,
                    Err(e) => {
                        tracing::warn!("Tesseract OCR binary unavailable: {e}");
                        return Ok(None);
                    }
                };
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(bytes).await;
                }
                let output = child
                    .wait_with_output()
                    .await
                    .map_err(|e| DomainError::Internal(format!("Tesseract OCR error: {e}")))?;
                if !output.status.success() {
                    return Ok(None);
                }
                let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if text.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(text))
                }
            }
        }
    }
}
