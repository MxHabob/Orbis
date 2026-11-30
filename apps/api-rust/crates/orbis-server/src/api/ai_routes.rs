//! AI Platform API Routes — Stateless Multi-turn Chat & Tool Discovery.

use axum::{
    Json, Router,
    extract::State,
    routing::{get, post},
};
use serde::Deserialize;

use super::extractors::AuthContext;
use super::{ApiError, ApiResponse};
use crate::state::AppState;
use orbis_domain::entities::ai::{AiChatRequest, AiChatResponse, AiToolDefinition};

#[utoipa::path(
    post,
    path = "/api/v1/ai/chat",
    request_body = AiChatRequest,
    responses((status = 200, description = "AI chat response with executed domain tools and proposed actions", body = AiChatResponse)),
    security(("bearer" = [])),
    tag = "AI"
)]
async fn chat(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(payload): Json<AiChatRequest>,
) -> Result<Json<ApiResponse<AiChatResponse>>, ApiError> {
    let response = state.ai_service.chat(&ctx, payload).await?;
    Ok(ApiResponse::ok(response))
}

#[utoipa::path(
    get,
    path = "/api/v1/ai/tools",
    responses((status = 200, description = "List registered domain AI tools with schemas and permissions", body = Vec<AiToolDefinition>)),
    security(("bearer" = [])),
    tag = "AI"
)]
async fn list_tools(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<AiToolDefinition>>>, ApiError> {
    let tools = state.ai_service.get_authorized_tools(&ctx).await?;
    Ok(ApiResponse::ok(tools))
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
struct ExecuteAiActionRequest {
    tool_name: String,
    #[serde(default)]
    arguments: serde_json::Value,
}

#[utoipa::path(
    post,
    path = "/api/v1/ai/actions/execute",
    request_body = ExecuteAiActionRequest,
    responses((status = 200, description = "Execute a confirmed AI domain tool with full RBAC & scope authorization", body = serde_json::Value)),
    security(("bearer" = [])),
    tag = "AI"
)]
async fn execute_action(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(payload): Json<ExecuteAiActionRequest>,
) -> Result<Json<ApiResponse<serde_json::Value>>, ApiError> {
    let result = state
        .ai_service
        .execute_tool(&ctx, &payload.tool_name, &payload.arguments)
        .await?;
    Ok(ApiResponse::ok(result))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/ai/chat", post(chat))
        .route("/api/v1/ai/tools", get(list_tools))
        .route("/api/v1/ai/actions/execute", post(execute_action))
}
