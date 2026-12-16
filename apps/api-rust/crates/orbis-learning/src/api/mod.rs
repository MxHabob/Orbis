pub mod assignments;
pub mod courses;
pub mod discussions;
pub mod progress;
pub mod quizzes;
pub mod standards;

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use sea_orm::DatabaseConnection;
use serde::Serialize;
use uuid::Uuid;

/// Shared state injected into `orbis-learning` router.
#[derive(Clone)]
pub struct LearningState {
    pub db: DatabaseConnection,
}

/// Authenticated caller metadata injected by the host server middleware.
#[derive(Debug, Clone, Copy)]
pub struct LearningCaller {
    pub org_id: Uuid,
    pub user_id: Option<Uuid>,
    pub can_manage_courses: bool,
}

#[derive(Serialize)]
pub struct LearningResponse<T: Serialize> {
    pub data: T,
}

impl<T: Serialize> LearningResponse<T> {
    pub fn ok(data: T) -> Json<Self> {
        Json(Self { data })
    }
}

#[derive(Debug)]
pub struct LearningApiError {
    pub status: StatusCode,
    pub message: String,
}

impl LearningApiError {
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: msg.into(),
        }
    }

    pub fn not_found(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: msg.into(),
        }
    }

    pub fn forbidden(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            message: msg.into(),
        }
    }

    pub fn internal(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: msg.into(),
        }
    }
}

impl IntoResponse for LearningApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(serde_json::json!({
                "code": "LEARNING_ERROR",
                "message": self.message,
            })),
        )
            .into_response()
    }
}

impl From<sea_orm::DbErr> for LearningApiError {
    fn from(err: sea_orm::DbErr) -> Self {
        Self::internal(err.to_string())
    }
}
