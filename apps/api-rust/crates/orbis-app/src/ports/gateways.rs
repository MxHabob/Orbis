use crate::context::RequestContext;
use async_trait::async_trait;
use orbis_domain::entities::ai::{AiMessage, AiToolDefinition, LlmChatOutput};
use orbis_domain::errors::DomainError;
use uuid::Uuid;

#[async_trait]
pub trait LlmGatewayPort: Send + Sync {
    async fn generate_text(
        &self,
        ctx: &RequestContext,
        model: &str,
        system_prompt: &str,
        user_prompt: &str,
        temperature: f64,
    ) -> Result<String, DomainError>;

    async fn chat_with_tools(
        &self,
        ctx: &RequestContext,
        model: &str,
        system_prompt: &str,
        messages: &[AiMessage],
        tools: &[AiToolDefinition],
        temperature: f64,
    ) -> Result<LlmChatOutput, DomainError> {
        let _ = tools;
        let last_user_msg = messages
            .iter()
            .rev()
            .find(|m| m.role == "user")
            .map(|m| m.content.as_str())
            .unwrap_or_default();
        let text = self
            .generate_text(ctx, model, system_prompt, last_user_msg, temperature)
            .await?;
        Ok(LlmChatOutput {
            content: Some(text),
            tool_calls: vec![],
        })
    }
}

#[async_trait]
pub trait PaymentGatewayPort: Send + Sync {
    async fn account_scope(&self, ctx: &RequestContext) -> Result<String, DomainError>;
    async fn lookup_paid_payment(
        &self,
        _ctx: &RequestContext,
        _amount: f64,
        _currency: &str,
        _id: Uuid,
        _account_scope: &str,
    ) -> Result<Option<String>, DomainError> {
        Err(DomainError::Internal(
            "Gateway payment lookup is unavailable".into(),
        ))
    }

    async fn process_payment(
        &self,
        ctx: &RequestContext,
        amount: f64,
        currency: &str,
        source: &str,
        idempotency_key: Uuid,
        account_scope: &str,
    ) -> Result<String, DomainError>;

    async fn create_checkout_session(
        &self,
        _ctx: &RequestContext,
        _amount: f64,
        _currency: &str,
        _description: &str,
        _success_url: &str,
        _cancel_url: &str,
        _payment_id: Uuid,
    ) -> Result<orbis_domain::entities::integration_pipeline::CheckoutLinkResult, DomainError> {
        Err(DomainError::Validation(
            "Checkout link generation is not supported by this payment provider".into(),
        ))
    }
}

#[async_trait]
pub trait SurveillancePort: Send + Sync {
    async fn detect_face(
        &self,
        ctx: &RequestContext,
        image_data: &[u8],
    ) -> Result<Option<String>, DomainError>;
}

use orbis_domain::entities::solver::{
    ExamProblem, ExamSolveJobStatus, SolveJobStatus, TimetableProblem,
};

#[async_trait]
pub trait NotificationPort: Send + Sync {
    async fn send(
        &self,
        ctx: &RequestContext,
        request: &NotificationRequest,
    ) -> Result<(), DomainError>;
}

#[derive(Debug, Clone)]
pub struct NotificationRequest {
    pub channel: String,
    pub recipient: String,
    pub subject: Option<String>,
    pub body: String,
    pub integration_id: Option<uuid::Uuid>,
}

impl NotificationRequest {
    pub fn new(
        channel: impl Into<String>,
        recipient: impl Into<String>,
        subject: Option<String>,
        body: impl Into<String>,
    ) -> Self {
        Self {
            channel: channel.into(),
            recipient: recipient.into(),
            subject,
            body: body.into(),
            integration_id: None,
        }
    }

    pub fn with_integration(mut self, integration_id: uuid::Uuid) -> Self {
        self.integration_id = Some(integration_id);
        self
    }
}

#[async_trait]
pub trait OcrGatewayPort: Send + Sync {
    /// Extract text from an image or scanned document using the tenant's active OCR integration.
    /// Returns `Ok(None)` if no OCR integration is configured/enabled for the tenant.
    async fn extract_text(
        &self,
        ctx: &RequestContext,
        bytes: &[u8],
        mime_type: &str,
    ) -> Result<Option<String>, DomainError>;
}

#[async_trait]
pub trait SchedulingSolverPort: Send + Sync {
    async fn submit_timetable(
        &self,
        ctx: &RequestContext,
        problem: &TimetableProblem,
    ) -> Result<(), DomainError>;
    async fn get_timetable_status(
        &self,
        ctx: &RequestContext,
        job_id: &str,
    ) -> Result<SolveJobStatus, DomainError>;
    async fn submit_exam(
        &self,
        ctx: &RequestContext,
        problem: &ExamProblem,
    ) -> Result<(), DomainError>;
    async fn get_exam_status(
        &self,
        ctx: &RequestContext,
        job_id: &str,
    ) -> Result<ExamSolveJobStatus, DomainError>;
}
