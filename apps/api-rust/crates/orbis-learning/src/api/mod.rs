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
use sea_orm::{ConnectionTrait, DatabaseConnection, Statement};
use serde::Serialize;
use uuid::Uuid;

/// Shared state injected into `orbis-learning` router.
#[derive(Clone)]
pub struct LearningState {
    pub db: DatabaseConnection,
}

/// Authenticated caller metadata injected by the host server middleware.
#[derive(Debug, Clone)]
pub struct LearningCaller {
    pub org_id: Uuid,
    pub user_id: Option<Uuid>,
    pub can_manage_courses: bool,
    pub can_observe_courses: bool,
    pub org_unit_scope: Option<Vec<Uuid>>,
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

pub(crate) async fn teacher_owns_section_subject(
    db: &DatabaseConnection,
    org_id: Uuid,
    user_id: Uuid,
    section_subject_id: Uuid,
) -> Result<bool, LearningApiError> {
    let backend = db.get_database_backend();
    let row = db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT 1 AS ok
             FROM section_subjects ss
             INNER JOIN employees e
               ON e.org_id = ss.org_id
              AND e.user_id = $2
              AND e.is_deleted = false
             WHERE ss.org_id = $1
               AND ss.id = $3
               AND (
                   ss.instructor_id = e.id
                   OR ss.assistant_instructor_id = e.id
                   OR ss.substitute_instructor_id = e.id
               )
             LIMIT 1",
            vec![org_id.into(), user_id.into(), section_subject_id.into()],
        ))
        .await?;
    Ok(row.is_some())
}

pub(crate) async fn section_subject_in_scope(
    db: &DatabaseConnection,
    org_id: Uuid,
    section_subject_id: Uuid,
    allowed_units: &[Uuid],
) -> Result<bool, LearningApiError> {
    let backend = db.get_database_backend();
    let row = db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT sec.org_unit_id
             FROM section_subjects ss
             INNER JOIN sections sec ON sec.id = ss.section_id AND sec.org_id = ss.org_id
             WHERE ss.org_id = $1 AND ss.id = $2
             LIMIT 1",
            vec![org_id.into(), section_subject_id.into()],
        ))
        .await?;
    let Some(row) = row else {
        return Ok(false);
    };
    let unit_id: Option<Uuid> = row.try_get("", "org_unit_id")?;
    Ok(match unit_id {
        Some(uid) => allowed_units.contains(&uid),
        None => true,
    })
}

pub(crate) async fn ensure_manage_course_ownership(
    db: &DatabaseConnection,
    caller: &LearningCaller,
    course_id: Uuid,
) -> Result<(), LearningApiError> {
    if !caller.can_manage_courses {
        return Err(LearningApiError::forbidden(
            "Course management permission required",
        ));
    }
    let backend = db.get_database_backend();
    let row = db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT section_subject_id, created_by FROM lms_courses WHERE id = $1 AND org_id = $2",
            vec![course_id.into(), caller.org_id.into()],
        ))
        .await?
        .ok_or_else(|| LearningApiError::not_found("Course not found"))?;

    let ss_id: Option<Uuid> = row.try_get("", "section_subject_id")?;
    if caller.can_observe_courses {
        if let (Some(units), Some(ss)) = (caller.org_unit_scope.as_deref(), ss_id)
            && !section_subject_in_scope(db, caller.org_id, ss, units).await?
        {
            return Err(LearningApiError::forbidden(
                "Course is outside your organizational unit scope",
            ));
        }
        return Ok(());
    }

    let Some(user_id) = caller.user_id else {
        return Err(LearningApiError::forbidden("User session required"));
    };
    let created_by: Option<Uuid> = row.try_get("", "created_by")?;
    if created_by == Some(user_id) {
        return Ok(());
    }
    if let Some(ss) = ss_id
        && teacher_owns_section_subject(db, caller.org_id, user_id, ss).await?
    {
        return Ok(());
    }
    Err(LearningApiError::forbidden(
        "You can only manage your own courses or classes assigned to you",
    ))
}
