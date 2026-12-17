use crate::context::RequestContext;
use async_trait::async_trait;
use orbis_domain::errors::DomainError;

#[async_trait]
pub trait LmsAiPort: Send + Sync {
    async fn create_course(
        &self,
        ctx: &RequestContext,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, DomainError>;

    async fn create_module(
        &self,
        ctx: &RequestContext,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, DomainError>;

    async fn create_lesson(
        &self,
        ctx: &RequestContext,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, DomainError>;

    async fn create_question_bank(
        &self,
        ctx: &RequestContext,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, DomainError>;

    async fn create_question(
        &self,
        ctx: &RequestContext,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, DomainError>;

    async fn create_quiz(
        &self,
        ctx: &RequestContext,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, DomainError>;

    async fn create_assignment(
        &self,
        ctx: &RequestContext,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, DomainError>;
}
