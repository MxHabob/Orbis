use axum::{
    Extension, Json,
    extract::{Path, State},
};
use chrono::Utc;
use sea_orm::{ConnectionTrait, Statement};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{LearningApiError, LearningCaller, LearningResponse, LearningState};

#[derive(Deserialize)]
pub struct UpsertLessonProgressRequest {
    pub student_id: Uuid,
    pub course_id: Uuid,
    pub progress_pct: i32,
    pub last_position_secs: Option<i32>,
}

#[derive(Serialize)]
pub struct LessonProgressDto {
    pub lesson_id: Uuid,
    pub student_id: Uuid,
    pub status: String,
    pub progress_pct: i32,
    pub last_position_secs: Option<i32>,
}

#[derive(Serialize)]
pub struct CourseAnalyticsSummaryDto {
    pub course_id: Uuid,
    pub total_events: i64,
    pub completed_lessons_count: i64,
}

pub async fn upsert_lesson_progress(
    Extension(caller): Extension<LearningCaller>,
    Path(lesson_id): Path<Uuid>,
    State(state): State<LearningState>,
    Json(req): Json<UpsertLessonProgressRequest>,
) -> Result<Json<LearningResponse<LessonProgressDto>>, LearningApiError> {
    let pct = req.progress_pct.clamp(0, 100);
    let status = if pct >= 100 {
        "completed"
    } else if pct > 0 {
        "in_progress"
    } else {
        "not_started"
    };
    let now = Utc::now();
    let completed_at = if pct >= 100 { Some(now) } else { None };
    let id = Uuid::new_v4();

    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "INSERT INTO lms_lesson_progress (id, org_id, lesson_id, student_id, status, progress_pct, last_position_secs, completed_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
             ON CONFLICT (org_id, lesson_id, student_id)
             DO UPDATE SET status = EXCLUDED.status, progress_pct = EXCLUDED.progress_pct, last_position_secs = EXCLUDED.last_position_secs, completed_at = EXCLUDED.completed_at, updated_at = EXCLUDED.updated_at",
            vec![
                id.into(),
                caller.org_id.into(),
                lesson_id.into(),
                req.student_id.into(),
                status.into(),
                pct.into(),
                req.last_position_secs.into(),
                completed_at.into(),
                now.into(),
            ],
        ))
        .await?;

    // Record Caliper-compatible activity event
    let event_id = Uuid::new_v4();
    let verb = if pct >= 100 {
        "completed"
    } else {
        "progressed"
    };
    let payload = serde_json::json!({ "progress_pct": pct }).to_string();
    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "INSERT INTO lms_activity_events (id, org_id, student_id, course_id, verb, object_type, object_id, payload_json, occurred_at)
             VALUES ($1, $2, $3, $4, $5, 'lesson', $6, $7, $8)",
            vec![
                event_id.into(),
                caller.org_id.into(),
                req.student_id.into(),
                req.course_id.into(),
                verb.into(),
                lesson_id.into(),
                payload.into(),
                now.into(),
            ],
        ))
        .await?;

    Ok(LearningResponse::ok(LessonProgressDto {
        lesson_id,
        student_id: req.student_id,
        status: status.to_string(),
        progress_pct: pct,
        last_position_secs: req.last_position_secs,
    }))
}

pub async fn get_course_analytics(
    Extension(caller): Extension<LearningCaller>,
    Path(course_id): Path<Uuid>,
    State(state): State<LearningState>,
) -> Result<Json<LearningResponse<CourseAnalyticsSummaryDto>>, LearningApiError> {
    let ev_row = state
        .db
        .query_one(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT COUNT(*) AS cnt FROM lms_activity_events WHERE org_id = $1 AND course_id = $2",
            vec![caller.org_id.into(), course_id.into()],
        ))
        .await?;
    let total_events: i64 = ev_row.and_then(|r| r.try_get("", "cnt").ok()).unwrap_or(0);

    let comp_row = state
        .db
        .query_one(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT COUNT(*) AS cnt FROM lms_activity_events WHERE org_id = $1 AND course_id = $2 AND verb = 'completed'",
            vec![caller.org_id.into(), course_id.into()],
        ))
        .await?;
    let completed_lessons_count: i64 = comp_row
        .and_then(|r| r.try_get("", "cnt").ok())
        .unwrap_or(0);

    Ok(LearningResponse::ok(CourseAnalyticsSummaryDto {
        course_id,
        total_events,
        completed_lessons_count,
    }))
}
