use axum::{
    Extension, Json,
    extract::{Path, Query, State},
};
use chrono::Utc;
use sea_orm::{ConnectionTrait, Statement};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{LearningApiError, LearningCaller, LearningResponse, LearningState};

#[derive(Deserialize)]
pub struct ListCoursesQuery {
    pub section_subject_id: Option<Uuid>,
}

#[derive(Deserialize)]
pub struct CreateCourseRequest {
    pub subject_id: Option<Uuid>,
    pub section_subject_id: Option<Uuid>,
    pub template_source_id: Option<Uuid>,
    pub title: String,
    pub title_ar: Option<String>,
    pub description: Option<String>,
}

#[derive(Serialize)]
pub struct CourseDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub subject_id: Option<Uuid>,
    pub section_subject_id: Option<Uuid>,
    pub title: String,
    pub title_ar: Option<String>,
    pub description: Option<String>,
    pub status: String,
}

#[derive(Deserialize)]
pub struct CreateModuleRequest {
    pub title: String,
    pub title_ar: Option<String>,
    pub sort_order: Option<i32>,
    pub is_published: Option<bool>,
}

#[derive(Serialize)]
pub struct ModuleDto {
    pub id: Uuid,
    pub course_id: Uuid,
    pub title: String,
    pub title_ar: Option<String>,
    pub sort_order: i32,
    pub is_published: bool,
    pub lessons: Vec<LessonDto>,
}

#[derive(Deserialize)]
pub struct CreateLessonRequest {
    pub title: String,
    pub title_ar: Option<String>,
    pub lesson_type: Option<String>,
    pub content_json: Option<String>,
    pub storage_object_key: Option<String>,
    pub duration_secs: Option<i32>,
    pub sort_order: Option<i32>,
    pub is_published: Option<bool>,
}

#[derive(Serialize)]
pub struct LessonDto {
    pub id: Uuid,
    pub module_id: Uuid,
    pub title: String,
    pub title_ar: Option<String>,
    pub lesson_type: String,
    pub storage_object_key: Option<String>,
    pub duration_secs: Option<i32>,
    pub sort_order: i32,
    pub is_published: bool,
}

#[derive(Serialize)]
pub struct CourseTreeDto {
    pub course: CourseDto,
    pub modules: Vec<ModuleDto>,
}

pub async fn list_courses(
    Extension(caller): Extension<LearningCaller>,
    Query(query): Query<ListCoursesQuery>,
    State(state): State<LearningState>,
) -> Result<Json<LearningResponse<Vec<CourseDto>>>, LearningApiError> {
    let stmt = if !caller.can_manage_courses {
        let Some(user_id) = caller.user_id else {
            return Ok(LearningResponse::ok(Vec::new()));
        };
        Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT DISTINCT c.id, c.org_id, c.subject_id, c.section_subject_id, c.title, c.title_ar, c.description, c.status, c.created_at
             FROM lms_courses c
             INNER JOIN section_subjects ss ON ss.id = c.section_subject_id AND ss.org_id = c.org_id
             INNER JOIN enrollments e ON e.section_id = ss.section_id AND e.org_id = c.org_id
             INNER JOIN students s ON s.id = e.student_id AND s.org_id = c.org_id
             WHERE c.org_id = $1 AND s.user_id = $2 AND c.status = 'published'
             ORDER BY c.created_at DESC",
            vec![caller.org_id.into(), user_id.into()],
        )
    } else if let Some(ss_id) = query.section_subject_id {
        Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT id, org_id, subject_id, section_subject_id, title, title_ar, description, status
             FROM lms_courses
             WHERE org_id = $1 AND section_subject_id = $2
             ORDER BY created_at DESC",
            vec![caller.org_id.into(), ss_id.into()],
        )
    } else {
        Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT id, org_id, subject_id, section_subject_id, title, title_ar, description, status
             FROM lms_courses
             WHERE org_id = $1
             ORDER BY created_at DESC",
            vec![caller.org_id.into()],
        )
    };

    let rows = state.db.query_all(stmt).await?;
    let mut courses = Vec::with_capacity(rows.len());
    for row in rows {
        courses.push(CourseDto {
            id: row.try_get("", "id")?,
            org_id: row.try_get("", "org_id")?,
            subject_id: row.try_get("", "subject_id")?,
            section_subject_id: row.try_get("", "section_subject_id")?,
            title: row.try_get("", "title")?,
            title_ar: row.try_get("", "title_ar")?,
            description: row.try_get("", "description")?,
            status: row.try_get("", "status")?,
        });
    }
    Ok(LearningResponse::ok(courses))
}

pub async fn create_course(
    Extension(caller): Extension<LearningCaller>,
    State(state): State<LearningState>,
    Json(req): Json<CreateCourseRequest>,
) -> Result<Json<LearningResponse<CourseDto>>, LearningApiError> {
    if req.title.trim().is_empty() {
        return Err(LearningApiError::bad_request("Course title is required"));
    }
    let id = Uuid::new_v4();
    let now = Utc::now();
    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "INSERT INTO lms_courses (id, org_id, subject_id, section_subject_id, template_source_id, title, title_ar, description, status, created_by, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'draft', $9, $10, $11)",
            vec![
                id.into(),
                caller.org_id.into(),
                req.subject_id.into(),
                req.section_subject_id.into(),
                req.template_source_id.into(),
                req.title.trim().into(),
                req.title_ar.clone().into(),
                req.description.clone().into(),
                caller.user_id.into(),
                now.into(),
                now.into(),
            ],
        ))
        .await?;

    Ok(LearningResponse::ok(CourseDto {
        id,
        org_id: caller.org_id,
        subject_id: req.subject_id,
        section_subject_id: req.section_subject_id,
        title: req.title.trim().to_string(),
        title_ar: req.title_ar,
        description: req.description,
        status: "draft".to_string(),
    }))
}

pub async fn create_module(
    Extension(caller): Extension<LearningCaller>,
    Path(course_id): Path<Uuid>,
    State(state): State<LearningState>,
    Json(req): Json<CreateModuleRequest>,
) -> Result<Json<LearningResponse<ModuleDto>>, LearningApiError> {
    if req.title.trim().is_empty() {
        return Err(LearningApiError::bad_request("Module title is required"));
    }
    let id = Uuid::new_v4();
    let now = Utc::now();
    let sort_order = req.sort_order.unwrap_or(0);
    let is_published = req.is_published.unwrap_or(false);

    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "INSERT INTO lms_modules (id, org_id, course_id, title, title_ar, sort_order, is_published, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
            vec![
                id.into(),
                caller.org_id.into(),
                course_id.into(),
                req.title.trim().into(),
                req.title_ar.clone().into(),
                sort_order.into(),
                is_published.into(),
                now.into(),
                now.into(),
            ],
        ))
        .await?;

    Ok(LearningResponse::ok(ModuleDto {
        id,
        course_id,
        title: req.title.trim().to_string(),
        title_ar: req.title_ar,
        sort_order,
        is_published,
        lessons: Vec::new(),
    }))
}

pub async fn create_lesson(
    Extension(caller): Extension<LearningCaller>,
    Path(module_id): Path<Uuid>,
    State(state): State<LearningState>,
    Json(req): Json<CreateLessonRequest>,
) -> Result<Json<LearningResponse<LessonDto>>, LearningApiError> {
    if req.title.trim().is_empty() {
        return Err(LearningApiError::bad_request("Lesson title is required"));
    }
    let id = Uuid::new_v4();
    let now = Utc::now();
    let lesson_type = req.lesson_type.unwrap_or_else(|| "article".to_string());
    let sort_order = req.sort_order.unwrap_or(0);
    let is_published = req.is_published.unwrap_or(false);

    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "INSERT INTO lms_lessons (id, org_id, module_id, title, title_ar, lesson_type, content_json, storage_object_key, duration_secs, sort_order, is_published, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
            vec![
                id.into(),
                caller.org_id.into(),
                module_id.into(),
                req.title.trim().into(),
                req.title_ar.clone().into(),
                lesson_type.clone().into(),
                req.content_json.into(),
                req.storage_object_key.clone().into(),
                req.duration_secs.into(),
                sort_order.into(),
                is_published.into(),
                now.into(),
                now.into(),
            ],
        ))
        .await?;

    Ok(LearningResponse::ok(LessonDto {
        id,
        module_id,
        title: req.title.trim().to_string(),
        title_ar: req.title_ar,
        lesson_type,
        storage_object_key: req.storage_object_key,
        duration_secs: req.duration_secs,
        sort_order,
        is_published,
    }))
}

pub async fn get_course_tree(
    Extension(caller): Extension<LearningCaller>,
    Path(course_id): Path<Uuid>,
    State(state): State<LearningState>,
) -> Result<Json<LearningResponse<CourseTreeDto>>, LearningApiError> {
    let course_row = state
        .db
        .query_one(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT id, org_id, subject_id, section_subject_id, title, title_ar, description, status
             FROM lms_courses WHERE id = $1 AND org_id = $2",
            vec![course_id.into(), caller.org_id.into()],
        ))
        .await?
        .ok_or_else(|| LearningApiError::not_found("Course not found"))?;

    let course = CourseDto {
        id: course_row.try_get("", "id")?,
        org_id: course_row.try_get("", "org_id")?,
        subject_id: course_row.try_get("", "subject_id")?,
        section_subject_id: course_row.try_get("", "section_subject_id")?,
        title: course_row.try_get("", "title")?,
        title_ar: course_row.try_get("", "title_ar")?,
        description: course_row.try_get("", "description")?,
        status: course_row.try_get("", "status")?,
    };

    let mod_rows = state
        .db
        .query_all(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT id, course_id, title, title_ar, sort_order, is_published
             FROM lms_modules WHERE course_id = $1 AND org_id = $2 ORDER BY sort_order ASC",
            vec![course_id.into(), caller.org_id.into()],
        ))
        .await?;

    let mut modules = Vec::with_capacity(mod_rows.len());
    for m_row in mod_rows {
        let mod_id: Uuid = m_row.try_get("", "id")?;
        let lesson_rows = state
            .db
            .query_all(Statement::from_sql_and_values(
                state.db.get_database_backend(),
                "SELECT id, module_id, title, title_ar, lesson_type, storage_object_key, duration_secs, sort_order, is_published
                 FROM lms_lessons WHERE module_id = $1 AND org_id = $2 ORDER BY sort_order ASC",
                vec![mod_id.into(), caller.org_id.into()],
            ))
            .await?;

        let mut lessons = Vec::with_capacity(lesson_rows.len());
        for l_row in lesson_rows {
            lessons.push(LessonDto {
                id: l_row.try_get("", "id")?,
                module_id: l_row.try_get("", "module_id")?,
                title: l_row.try_get("", "title")?,
                title_ar: l_row.try_get("", "title_ar")?,
                lesson_type: l_row.try_get("", "lesson_type")?,
                storage_object_key: l_row.try_get("", "storage_object_key")?,
                duration_secs: l_row.try_get("", "duration_secs")?,
                sort_order: l_row.try_get("", "sort_order")?,
                is_published: l_row.try_get("", "is_published")?,
            });
        }

        modules.push(ModuleDto {
            id: mod_id,
            course_id: m_row.try_get("", "course_id")?,
            title: m_row.try_get("", "title")?,
            title_ar: m_row.try_get("", "title_ar")?,
            sort_order: m_row.try_get("", "sort_order")?,
            is_published: m_row.try_get("", "is_published")?,
            lessons,
        });
    }

    Ok(LearningResponse::ok(CourseTreeDto { course, modules }))
}
