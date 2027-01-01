//! Orbis API — Shared contracts, error handling, and module re-exports.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use orbis_domain::errors::DomainError;

// ── Shared DTOs ────────────────────────────────────────────────

/// Uniform success envelope.
#[derive(Serialize, ToSchema)]
pub struct ApiResponse<T: Serialize> {
    pub data: T,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
}

impl<T: Serialize> ApiResponse<T> {
    pub fn ok(data: T) -> Json<Self> {
        Json(Self {
            data,
            request_id: None,
        })
    }
    pub fn ok_with_id(data: T, request_id: String) -> Json<Self> {
        Json(Self {
            data,
            request_id: Some(request_id),
        })
    }
}

/// Paginated response envelope.
#[derive(Serialize, ToSchema)]
pub struct PaginatedResponse<T: Serialize> {
    pub items: Vec<T>,
    pub count: usize,
    pub next_cursor: Option<String>,
    pub has_more: bool,
}

impl<T: Serialize> PaginatedResponse<T> {
    pub fn from_cursor_page(
        page: orbis_domain::queries::pagination::CursorPage<T>,
    ) -> Json<ApiResponse<Self>> {
        ApiResponse::ok(Self {
            count: page.count,
            next_cursor: page.next_cursor,
            has_more: page.has_more,
            items: page.items,
        })
    }
}

/// Uniform error response body.
#[derive(Serialize, Deserialize, ToSchema)]
pub struct OrbisErrorBody {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
}

// ── ApiError ───────────────────────────────────────────────────

/// Central API error type that converts to proper HTTP responses.
pub struct ApiError {
    pub status: StatusCode,
    pub body: OrbisErrorBody,
}

impl ApiError {
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            body: OrbisErrorBody {
                code: "NOT_FOUND".into(),
                message: msg.into(),
                details: None,
                request_id: None,
            },
        }
    }

    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            body: OrbisErrorBody {
                code: "VALIDATION_ERROR".into(),
                message: msg.into(),
                details: None,
                request_id: None,
            },
        }
    }

    pub fn unauthorized(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            body: OrbisErrorBody {
                code: "UNAUTHORIZED".into(),
                message: msg.into(),
                details: None,
                request_id: None,
            },
        }
    }

    pub fn forbidden(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            body: OrbisErrorBody {
                code: "FORBIDDEN".into(),
                message: msg.into(),
                details: None,
                request_id: None,
            },
        }
    }

    pub fn conflict(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::CONFLICT,
            body: OrbisErrorBody {
                code: "CONFLICT".into(),
                message: msg.into(),
                details: None,
                request_id: None,
            },
        }
    }

    pub fn internal(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            body: OrbisErrorBody {
                code: "INTERNAL_ERROR".into(),
                message: msg.into(),
                details: None,
                request_id: None,
            },
        }
    }

    pub fn payment_required(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::PAYMENT_REQUIRED,
            body: OrbisErrorBody {
                code: "LICENSE_REQUIRED".into(),
                message: msg.into(),
                details: None,
                request_id: None,
            },
        }
    }

    pub fn with_request_id(mut self, id: impl Into<String>) -> Self {
        self.body.request_id = Some(id.into());
        self
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(self.body)).into_response()
    }
}

impl From<DomainError> for ApiError {
    fn from(err: DomainError) -> Self {
        match &err {
            DomainError::NotFound(_) => Self::not_found(err.to_string()),
            DomainError::Validation(_) => Self::bad_request(err.to_string()),
            DomainError::Conflict(_) => Self::conflict(err.to_string()),
            DomainError::BusinessRule(_) => Self::bad_request(err.to_string()),
            DomainError::PeriodOverrideRequired(targets) => Self {
                status: StatusCode::CONFLICT,
                body: OrbisErrorBody {
                    code: "PERIOD_OVERRIDE_REQUIRED".into(),
                    message: err.to_string(),
                    details: Some(serde_json::json!({ "targets": targets })),
                    request_id: None,
                },
            },
            DomainError::AuthenticationFailed => Self::unauthorized("Authentication failed"),
            DomainError::Unauthorized(_) => Self::unauthorized(err.to_string()),
            DomainError::AuthPolicy {
                code,
                message,
                status,
                details,
            } => Self {
                status: StatusCode::from_u16(*status).unwrap_or(StatusCode::UNAUTHORIZED),
                body: OrbisErrorBody {
                    code: code.clone(),
                    message: message.clone(),
                    details: details.clone(),
                    request_id: None,
                },
            },
            DomainError::Forbidden(_) => Self::forbidden(err.to_string()),
            DomainError::LicenseRequired(msg) => {
                Self::payment_required(format!("License required: {msg}"))
            }
            DomainError::AlreadyInitialized => {
                Self::conflict("System has already been initialized")
            }
            DomainError::BootstrapFailed(msg) => {
                Self::bad_request(format!("Bootstrap failed: {msg}"))
            }
            DomainError::ConcurrencyConflict(_) => Self::conflict(err.to_string()),
            DomainError::Storage(msg) => {
                tracing::error!(storage_error = %msg, "Storage error");
                if crate::is_production_env() {
                    Self::internal("Storage service error")
                } else {
                    Self::internal(format!("Storage error: {msg}"))
                }
            }
            DomainError::LicenseKeyRequiresClaim => {
                Self::bad_request("License key requires a valid claim")
            }
            DomainError::Internal(_) => {
                tracing::error!(error = %err, "Internal server error");
                if crate::is_production_env() {
                    Self::internal("An internal server error occurred")
                } else {
                    Self::internal(err.to_string())
                }
            }
        }
    }
}

// ── Route modules ──────────────────────────────────────────────

pub mod academic_routes;
pub mod ai_routes;
pub mod assessment_routes;
pub mod autopilot_routes;
pub mod bootstrap_routes;
pub mod calendar_routes;
pub mod document_routes;
pub mod employee_routes;
pub mod entitlement_routes;
pub mod exam_routes;
pub mod extractors;
pub mod finance_routes;
pub mod folder_routes;
pub mod grade_import_parser;
pub mod group_routes;
pub mod iam_routes;
pub mod integration_routes;
pub mod learning_live_openapi;
pub mod manual_sheets;
pub mod ministry_sync_routes;
pub mod mulverse_routes;
pub mod notification_routes;
pub mod onboarding_routes;
pub mod org_routes;
pub mod override_routes;
pub mod person_routes;
pub mod progression_routes;
pub mod report_routes;
pub mod scheduling_routes;
pub mod serde_helpers;
pub mod storage_routes;
pub mod student_routes;
