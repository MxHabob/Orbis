//! OpenAPI path & schema descriptors for Orbis Learning and Orbis Live.
//! These descriptors are used by `export_openapi` -> `@orbis/sdk` codegen so
//! mobile & web clients call strongly-typed generated SDK functions.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Serialize, Deserialize, ToSchema)]
pub struct LearningCourseItem {
    pub id: String,
    pub org_id: String,
    pub subject_id: Option<String>,
    pub section_subject_id: Option<String>,
    pub subject_name: Option<String>,
    pub subject_name_ar: Option<String>,
    pub subject_color: Option<String>,
    pub module_count: i64,
    pub lesson_count: i64,
    pub completed_lesson_count: i64,
    pub assignment_count: i64,
    pub quiz_count: i64,
    pub progress_pct: i32,
    pub title: String,
    pub title_ar: Option<String>,
    pub description: Option<String>,
    pub status: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct LearningLessonItem {
    pub id: String,
    pub module_id: String,
    pub title: String,
    pub title_ar: Option<String>,
    pub lesson_type: String,
    pub content_json: Option<String>,
    pub storage_object_key: Option<String>,
    pub duration_secs: Option<i32>,
    pub sort_order: i32,
    pub is_published: bool,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct LearningModuleItem {
    pub id: String,
    pub course_id: String,
    pub title: String,
    pub title_ar: Option<String>,
    pub sort_order: i32,
    pub is_published: bool,
    pub lessons: Vec<LearningLessonItem>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct LearningCourseTree {
    pub course: LearningCourseItem,
    pub modules: Vec<LearningModuleItem>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct LearningAssignmentItem {
    pub id: String,
    pub course_id: String,
    pub title: String,
    pub title_ar: Option<String>,
    pub max_score: String,
    pub due_at: Option<String>,
    pub is_published: bool,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct LearningQuizItem {
    pub id: String,
    pub course_id: String,
    pub title: String,
    pub max_attempts: i32,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct LearningDiscussionThread {
    pub id: String,
    pub course_id: String,
    pub title: String,
    pub body: Option<String>,
    pub is_pinned: bool,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct UpsertLessonProgressBody {
    pub student_id: String,
    pub course_id: String,
    pub progress_pct: i32,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct SubmitAssignmentBody {
    pub student_id: String,
    pub text_body: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct StartQuizAttemptBody {
    pub student_id: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct QuizAttemptCreated {
    pub id: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct QuizAnswerItem {
    pub question_id: String,
    pub answer: serde_json::Value,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct SubmitQuizAttemptBody {
    pub answers: Vec<QuizAnswerItem>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct QuizAttemptResult {
    pub total_score: Option<String>,
    pub max_score: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct CreateDiscussionThreadBody {
    pub title: String,
    pub body: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct CreateDiscussionPostBody {
    pub body: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct LiveSessionItem {
    pub id: String,
    pub title: String,
    pub title_ar: Option<String>,
    pub provider: String,
    pub room_name: String,
    pub external_join_url: Option<String>,
    pub status: String,
    pub scheduled_start_at: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct CreateLiveSessionBody {
    pub title: String,
    pub title_ar: Option<String>,
    pub provider: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct UpdateLiveSessionBody {
    pub title: String,
    pub title_ar: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct LiveJoinTokenPayload {
    pub session_id: String,
    pub provider: String,
    pub room_name: String,
    pub role: String,
    pub server_url: Option<String>,
    pub token: Option<String>,
    pub external_join_url: Option<String>,
}

#[utoipa::path(
    get,
    path = "/api/v1/learning/courses",
    tag = "Learning",
    responses((status = 200, body = crate::api::ApiResponse<Vec<LearningCourseItem>>))
)]
pub async fn list_learning_courses() {}

#[utoipa::path(
    get,
    path = "/api/v1/learning/courses/{course_id}/tree",
    tag = "Learning",
    params(("course_id" = String, Path, description = "Course UUID")),
    responses((status = 200, body = crate::api::ApiResponse<LearningCourseTree>))
)]
pub async fn get_learning_course_tree() {}

#[utoipa::path(
    get,
    path = "/api/v1/learning/courses/{course_id}/assignments",
    tag = "Learning",
    params(("course_id" = String, Path, description = "Course UUID")),
    responses((status = 200, body = crate::api::ApiResponse<Vec<LearningAssignmentItem>>))
)]
pub async fn list_learning_assignments() {}

#[utoipa::path(
    get,
    path = "/api/v1/learning/courses/{course_id}/quizzes",
    tag = "Learning",
    params(("course_id" = String, Path, description = "Course UUID")),
    responses((status = 200, body = crate::api::ApiResponse<Vec<LearningQuizItem>>))
)]
pub async fn list_learning_quizzes() {}

#[utoipa::path(
    get,
    path = "/api/v1/learning/courses/{course_id}/discussions",
    tag = "Learning",
    params(("course_id" = String, Path, description = "Course UUID")),
    responses((status = 200, body = crate::api::ApiResponse<Vec<LearningDiscussionThread>>))
)]
pub async fn list_learning_discussions() {}

#[utoipa::path(
    post,
    path = "/api/v1/learning/courses/{course_id}/discussions",
    tag = "Learning",
    params(("course_id" = String, Path, description = "Course UUID")),
    request_body = CreateDiscussionThreadBody,
    responses((status = 200, body = crate::api::ApiResponse<LearningDiscussionThread>))
)]
pub async fn create_learning_discussion() {}

#[utoipa::path(
    post,
    path = "/api/v1/learning/discussions/{thread_id}/posts",
    tag = "Learning",
    params(("thread_id" = String, Path, description = "Thread UUID")),
    request_body = CreateDiscussionPostBody,
    responses((status = 200))
)]
pub async fn create_learning_discussion_post() {}

#[utoipa::path(
    put,
    path = "/api/v1/learning/lessons/{lesson_id}/progress",
    tag = "Learning",
    params(("lesson_id" = String, Path, description = "Lesson UUID")),
    request_body = UpsertLessonProgressBody,
    responses((status = 200))
)]
pub async fn upsert_learning_lesson_progress() {}

#[utoipa::path(
    post,
    path = "/api/v1/learning/assignments/{assignment_id}/submissions",
    tag = "Learning",
    params(("assignment_id" = String, Path, description = "Assignment UUID")),
    request_body = SubmitAssignmentBody,
    responses((status = 200))
)]
pub async fn submit_learning_assignment() {}

#[utoipa::path(
    post,
    path = "/api/v1/learning/quizzes/{quiz_id}/attempts",
    tag = "Learning",
    params(("quiz_id" = String, Path, description = "Quiz UUID")),
    request_body = StartQuizAttemptBody,
    responses((status = 200, body = crate::api::ApiResponse<QuizAttemptCreated>))
)]
pub async fn start_learning_quiz_attempt() {}

#[utoipa::path(
    post,
    path = "/api/v1/learning/attempts/{attempt_id}/submit",
    tag = "Learning",
    params(("attempt_id" = String, Path, description = "Attempt UUID")),
    request_body = SubmitQuizAttemptBody,
    responses((status = 200, body = crate::api::ApiResponse<QuizAttemptResult>))
)]
pub async fn submit_learning_quiz_attempt() {}

#[utoipa::path(
    get,
    path = "/api/v1/live/sessions",
    tag = "Live",
    responses((status = 200, body = crate::api::ApiResponse<Vec<LiveSessionItem>>))
)]
pub async fn list_live_sessions() {}

#[utoipa::path(
    post,
    path = "/api/v1/live/sessions",
    tag = "Live",
    request_body = CreateLiveSessionBody,
    responses((status = 200, body = crate::api::ApiResponse<LiveSessionItem>))
)]
pub async fn create_live_session() {}

#[utoipa::path(
    patch,
    path = "/api/v1/live/sessions/{id}",
    tag = "Live",
    params(("id" = String, Path, description = "Session UUID")),
    request_body = UpdateLiveSessionBody,
    responses((status = 200, body = crate::api::ApiResponse<LiveSessionItem>))
)]
pub async fn update_live_session() {}

#[utoipa::path(
    post,
    path = "/api/v1/live/sessions/{id}/join-token",
    tag = "Live",
    params(("id" = String, Path, description = "Session UUID")),
    responses((status = 200, body = crate::api::ApiResponse<LiveJoinTokenPayload>))
)]
pub async fn request_live_join_token() {}

#[utoipa::path(
    post,
    path = "/api/v1/live/sessions/{id}/start",
    tag = "Live",
    params(("id" = String, Path, description = "Session UUID")),
    responses((status = 200, body = crate::api::ApiResponse<LiveSessionItem>))
)]
pub async fn start_live_session() {}

#[utoipa::path(
    post,
    path = "/api/v1/live/sessions/{id}/end",
    tag = "Live",
    params(("id" = String, Path, description = "Session UUID")),
    responses((status = 200, body = crate::api::ApiResponse<LiveSessionItem>))
)]
pub async fn end_live_session() {}

#[utoipa::path(
    post,
    path = "/api/v1/live/sessions/{id}/cancel",
    tag = "Live",
    params(("id" = String, Path, description = "Session UUID")),
    responses((status = 200, body = crate::api::ApiResponse<LiveSessionItem>))
)]
pub async fn cancel_live_session() {}

#[utoipa::path(
    delete,
    path = "/api/v1/live/sessions/{id}",
    tag = "Live",
    params(("id" = String, Path, description = "Session UUID")),
    responses((status = 200))
)]
pub async fn delete_live_session() {}
