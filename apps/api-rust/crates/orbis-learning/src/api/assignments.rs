use axum::{
    Extension, Json,
    extract::{Path, State},
};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use sea_orm::{ConnectionTrait, Statement};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{LearningApiError, LearningCaller, LearningResponse, LearningState};

#[derive(Deserialize)]
pub struct CreateAssignmentRequest {
    pub module_id: Option<Uuid>,
    pub assessment_instrument_id: Option<Uuid>,
    pub title: String,
    pub title_ar: Option<String>,
    pub submission_mode: Option<String>,
    pub max_score: Decimal,
    pub due_at: Option<DateTime<Utc>>,
    pub is_published: Option<bool>,
}

#[derive(Serialize)]
pub struct AssignmentDto {
    pub id: Uuid,
    pub course_id: Uuid,
    pub assessment_instrument_id: Option<Uuid>,
    pub title: String,
    pub title_ar: Option<String>,
    pub submission_mode: String,
    pub max_score: Decimal,
    pub is_published: bool,
}

#[derive(Deserialize)]
pub struct CreateSubmissionRequest {
    pub student_id: Uuid,
    pub group_id: Option<Uuid>,
    pub text_body: Option<String>,
    pub attachment_keys: Option<Vec<String>>,
}

#[derive(Serialize)]
pub struct SubmissionDto {
    pub id: Uuid,
    pub assignment_id: Uuid,
    pub student_id: Uuid,
    pub status: String,
    pub score: Option<Decimal>,
    pub feedback: Option<String>,
}

#[derive(Deserialize)]
pub struct GradeSubmissionRequest {
    pub score: Decimal,
    pub feedback: Option<String>,
}

pub async fn create_assignment(
    Extension(caller): Extension<LearningCaller>,
    Path(course_id): Path<Uuid>,
    State(state): State<LearningState>,
    Json(req): Json<CreateAssignmentRequest>,
) -> Result<Json<LearningResponse<AssignmentDto>>, LearningApiError> {
    if req.title.trim().is_empty() {
        return Err(LearningApiError::bad_request(
            "Assignment title is required",
        ));
    }
    let id = Uuid::new_v4();
    let now = Utc::now();
    let submission_mode = req
        .submission_mode
        .unwrap_or_else(|| "individual".to_string());
    let is_published = req.is_published.unwrap_or(false);

    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "INSERT INTO lms_assignments (id, org_id, course_id, module_id, assessment_instrument_id, title, title_ar, submission_mode, max_score, due_at, is_published, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
            vec![
                id.into(),
                caller.org_id.into(),
                course_id.into(),
                req.module_id.into(),
                req.assessment_instrument_id.into(),
                req.title.trim().into(),
                req.title_ar.clone().into(),
                submission_mode.clone().into(),
                req.max_score.into(),
                req.due_at.into(),
                is_published.into(),
                now.into(),
                now.into(),
            ],
        ))
        .await?;

    Ok(LearningResponse::ok(AssignmentDto {
        id,
        course_id,
        assessment_instrument_id: req.assessment_instrument_id,
        title: req.title.trim().to_string(),
        title_ar: req.title_ar,
        submission_mode,
        max_score: req.max_score,
        is_published,
    }))
}

pub async fn submit_assignment(
    Extension(caller): Extension<LearningCaller>,
    Path(assignment_id): Path<Uuid>,
    State(state): State<LearningState>,
    Json(req): Json<CreateSubmissionRequest>,
) -> Result<Json<LearningResponse<SubmissionDto>>, LearningApiError> {
    let id = Uuid::new_v4();
    let now = Utc::now();
    let attachment_keys_json = req
        .attachment_keys
        .map(|keys| serde_json::to_string(&keys).unwrap_or_else(|_| "[]".to_string()));

    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "INSERT INTO lms_submissions (id, org_id, assignment_id, student_id, group_id, attempt_no, text_body, attachment_keys_json, status, submitted_at)
             VALUES ($1, $2, $3, $4, $5, 1, $6, $7, 'submitted', $8)",
            vec![
                id.into(),
                caller.org_id.into(),
                assignment_id.into(),
                req.student_id.into(),
                req.group_id.into(),
                req.text_body.into(),
                attachment_keys_json.into(),
                now.into(),
            ],
        ))
        .await?;

    Ok(LearningResponse::ok(SubmissionDto {
        id,
        assignment_id,
        student_id: req.student_id,
        status: "submitted".to_string(),
        score: None,
        feedback: None,
    }))
}

pub async fn grade_submission(
    Extension(caller): Extension<LearningCaller>,
    Path(submission_id): Path<Uuid>,
    State(state): State<LearningState>,
    Json(req): Json<GradeSubmissionRequest>,
) -> Result<Json<LearningResponse<SubmissionDto>>, LearningApiError> {
    let now = Utc::now();
    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "UPDATE lms_submissions
             SET score = $1, feedback = $2, graded_by = $3, graded_at = $4, status = 'graded'
             WHERE id = $5 AND org_id = $6",
            vec![
                req.score.into(),
                req.feedback.clone().into(),
                caller.user_id.into(),
                now.into(),
                submission_id.into(),
                caller.org_id.into(),
            ],
        ))
        .await?;

    let row = state
        .db
        .query_one(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT id, assignment_id, student_id, status, score, feedback
             FROM lms_submissions WHERE id = $1 AND org_id = $2",
            vec![submission_id.into(), caller.org_id.into()],
        ))
        .await?
        .ok_or_else(|| LearningApiError::not_found("Submission not found"))?;

    Ok(LearningResponse::ok(SubmissionDto {
        id: row.try_get("", "id")?,
        assignment_id: row.try_get("", "assignment_id")?,
        student_id: row.try_get("", "student_id")?,
        status: row.try_get("", "status")?,
        score: row.try_get("", "score")?,
        feedback: row.try_get("", "feedback")?,
    }))
}

pub async fn list_assignments(
    Extension(caller): Extension<LearningCaller>,
    Path(course_id): Path<Uuid>,
    State(state): State<LearningState>,
) -> Result<Json<LearningResponse<Vec<AssignmentDto>>>, LearningApiError> {
    let rows = state
        .db
        .query_all(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT id, course_id, assessment_instrument_id, title, title_ar, submission_mode, max_score, is_published
             FROM lms_assignments
             WHERE course_id = $1 AND org_id = $2
             ORDER BY created_at DESC",
            vec![course_id.into(), caller.org_id.into()],
        ))
        .await?;
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        items.push(AssignmentDto {
            id: row.try_get("", "id")?,
            course_id: row.try_get("", "course_id")?,
            assessment_instrument_id: row.try_get("", "assessment_instrument_id")?,
            title: row.try_get("", "title")?,
            title_ar: row.try_get("", "title_ar")?,
            submission_mode: row.try_get("", "submission_mode")?,
            max_score: row.try_get("", "max_score")?,
            is_published: row.try_get("", "is_published")?,
        });
    }
    Ok(LearningResponse::ok(items))
}

#[derive(Deserialize)]
pub struct UpdateAssignmentRequest {
    pub title: Option<String>,
    pub title_ar: Option<String>,
    pub max_score: Option<Decimal>,
    pub is_published: Option<bool>,
}

pub async fn update_assignment(
    Extension(caller): Extension<LearningCaller>,
    Path(assignment_id): Path<Uuid>,
    State(state): State<LearningState>,
    Json(req): Json<UpdateAssignmentRequest>,
) -> Result<Json<LearningResponse<AssignmentDto>>, LearningApiError> {
    if !caller.can_manage_courses {
        return Err(LearningApiError::forbidden(
            "Course management permission required",
        ));
    }
    let backend = state.db.get_database_backend();
    let existing = state
        .db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT id, course_id, assessment_instrument_id, title, title_ar, submission_mode, max_score, is_published
             FROM lms_assignments WHERE id = $1 AND org_id = $2",
            vec![assignment_id.into(), caller.org_id.into()],
        ))
        .await?
        .ok_or_else(|| LearningApiError::not_found("Assignment not found"))?;

    let course_id: Uuid = existing.try_get("", "course_id")?;
    let assessment_instrument_id: Option<Uuid> =
        existing.try_get("", "assessment_instrument_id")?;
    let submission_mode: String = existing.try_get("", "submission_mode")?;
    let title = req
        .title
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| existing.try_get("", "title").unwrap_or_default());
    let title_ar = match req.title_ar {
        Some(v) => {
            let trimmed = v.trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        }
        None => existing.try_get("", "title_ar").ok().flatten(),
    };
    let max_score = req
        .max_score
        .unwrap_or_else(|| existing.try_get("", "max_score").unwrap_or_default());
    let is_published = req
        .is_published
        .unwrap_or_else(|| existing.try_get("", "is_published").unwrap_or(false));

    let now = Utc::now();
    state
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "UPDATE lms_assignments
             SET title = $1, title_ar = $2, max_score = $3, is_published = $4, updated_at = $5
             WHERE id = $6 AND org_id = $7",
            vec![
                title.clone().into(),
                title_ar.clone().into(),
                max_score.into(),
                is_published.into(),
                now.into(),
                assignment_id.into(),
                caller.org_id.into(),
            ],
        ))
        .await?;

    Ok(LearningResponse::ok(AssignmentDto {
        id: assignment_id,
        course_id,
        assessment_instrument_id,
        title,
        title_ar,
        submission_mode,
        max_score,
        is_published,
    }))
}

pub async fn delete_assignment(
    Extension(caller): Extension<LearningCaller>,
    Path(assignment_id): Path<Uuid>,
    State(state): State<LearningState>,
) -> Result<Json<LearningResponse<super::courses::DeleteResultDto>>, LearningApiError> {
    if !caller.can_manage_courses {
        return Err(LearningApiError::forbidden(
            "Course management permission required",
        ));
    }
    let res = state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "DELETE FROM lms_assignments WHERE id = $1 AND org_id = $2",
            vec![assignment_id.into(), caller.org_id.into()],
        ))
        .await?;
    if res.rows_affected() == 0 {
        return Err(LearningApiError::not_found("Assignment not found"));
    }
    Ok(LearningResponse::ok(super::courses::DeleteResultDto {
        deleted: true,
        id: assignment_id,
    }))
}
