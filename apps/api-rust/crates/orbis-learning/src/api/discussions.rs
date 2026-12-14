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
pub struct CreateThreadRequest {
    pub lesson_id: Option<Uuid>,
    pub title: String,
    pub body: String,
}

#[derive(Serialize)]
pub struct DiscussionThreadDto {
    pub id: Uuid,
    pub course_id: Uuid,
    pub title: String,
    pub is_pinned: bool,
}

#[derive(Deserialize)]
pub struct CreatePostRequest {
    pub body: String,
}

#[derive(Serialize)]
pub struct DiscussionPostDto {
    pub id: Uuid,
    pub thread_id: Uuid,
    pub body: String,
    pub is_accepted_answer: bool,
}

pub async fn create_thread(
    Extension(caller): Extension<LearningCaller>,
    Path(course_id): Path<Uuid>,
    State(state): State<LearningState>,
    Json(req): Json<CreateThreadRequest>,
) -> Result<Json<LearningResponse<DiscussionThreadDto>>, LearningApiError> {
    if req.title.trim().is_empty() || req.body.trim().is_empty() {
        return Err(LearningApiError::bad_request(
            "Thread title and body are required",
        ));
    }
    let author_id = caller.user_id.unwrap_or(caller.org_id);
    let thread_id = Uuid::new_v4();
    let post_id = Uuid::new_v4();
    let now = Utc::now();

    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "INSERT INTO lms_discussion_threads (id, org_id, course_id, lesson_id, author_user_id, title, is_pinned, is_locked, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, false, false, $7)",
            vec![
                thread_id.into(),
                caller.org_id.into(),
                course_id.into(),
                req.lesson_id.into(),
                author_id.into(),
                req.title.trim().into(),
                now.into(),
            ],
        ))
        .await?;

    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "INSERT INTO lms_discussion_posts (id, org_id, thread_id, author_user_id, body, is_accepted_answer, created_at)
             VALUES ($1, $2, $3, $4, $5, false, $6)",
            vec![
                post_id.into(),
                caller.org_id.into(),
                thread_id.into(),
                author_id.into(),
                req.body.trim().into(),
                now.into(),
            ],
        ))
        .await?;

    Ok(LearningResponse::ok(DiscussionThreadDto {
        id: thread_id,
        course_id,
        title: req.title.trim().to_string(),
        is_pinned: false,
    }))
}

pub async fn list_threads(
    Extension(caller): Extension<LearningCaller>,
    Path(course_id): Path<Uuid>,
    State(state): State<LearningState>,
) -> Result<Json<LearningResponse<Vec<DiscussionThreadDto>>>, LearningApiError> {
    let rows = state
        .db
        .query_all(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT id, course_id, title, is_pinned
             FROM lms_discussion_threads
             WHERE org_id = $1 AND course_id = $2
             ORDER BY is_pinned DESC, created_at DESC",
            vec![caller.org_id.into(), course_id.into()],
        ))
        .await?;

    let mut threads = Vec::with_capacity(rows.len());
    for row in rows {
        threads.push(DiscussionThreadDto {
            id: row.try_get("", "id")?,
            course_id: row.try_get("", "course_id")?,
            title: row.try_get("", "title")?,
            is_pinned: row.try_get("", "is_pinned")?,
        });
    }
    Ok(LearningResponse::ok(threads))
}

pub async fn create_post(
    Extension(caller): Extension<LearningCaller>,
    Path(thread_id): Path<Uuid>,
    State(state): State<LearningState>,
    Json(req): Json<CreatePostRequest>,
) -> Result<Json<LearningResponse<DiscussionPostDto>>, LearningApiError> {
    if req.body.trim().is_empty() {
        return Err(LearningApiError::bad_request("Post body is required"));
    }
    let author_id = caller.user_id.unwrap_or(caller.org_id);
    let post_id = Uuid::new_v4();
    let now = Utc::now();

    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "INSERT INTO lms_discussion_posts (id, org_id, thread_id, author_user_id, body, is_accepted_answer, created_at)
             VALUES ($1, $2, $3, $4, $5, false, $6)",
            vec![
                post_id.into(),
                caller.org_id.into(),
                thread_id.into(),
                author_id.into(),
                req.body.trim().into(),
                now.into(),
            ],
        ))
        .await?;

    Ok(LearningResponse::ok(DiscussionPostDto {
        id: post_id,
        thread_id,
        body: req.body.trim().to_string(),
        is_accepted_answer: false,
    }))
}
