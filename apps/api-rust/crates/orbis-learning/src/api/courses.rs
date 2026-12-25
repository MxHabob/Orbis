use axum::{
    Extension, Json,
    extract::{Path, Query, State},
};
use chrono::Utc;
use sea_orm::{ConnectionTrait, Statement};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    LearningApiError, LearningCaller, LearningResponse, LearningState,
    ensure_manage_course_ownership, section_subject_in_scope, teacher_owns_section_subject,
};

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
    pub content_json: Option<String>,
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
    let stmt = if !caller.can_manage_courses && !caller.can_observe_courses {
        let Some(user_id) = caller.user_id else {
            return Ok(LearningResponse::ok(Vec::new()));
        };
        Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT DISTINCT c.id, c.org_id, COALESCE(c.subject_id, ss.subject_id) AS subject_id, c.section_subject_id,
                    sub.name AS subject_name, sub.name_ar AS subject_name_ar, sub.color AS subject_color,
                    (SELECT COUNT(*) FROM lms_modules m WHERE m.course_id = c.id AND m.org_id = c.org_id) AS module_count,
                    (SELECT COUNT(*) FROM lms_lessons l INNER JOIN lms_modules m ON m.id = l.module_id WHERE m.course_id = c.id AND m.org_id = c.org_id) AS lesson_count,
                    (SELECT COUNT(*) FROM lms_lesson_progress lp INNER JOIN lms_lessons l ON l.id = lp.lesson_id INNER JOIN lms_modules m ON m.id = l.module_id WHERE m.course_id = c.id AND m.org_id = c.org_id AND lp.student_id = s.id AND lp.status = 'completed') AS completed_lesson_count,
                    (SELECT COUNT(*) FROM lms_assignments a WHERE a.course_id = c.id AND a.org_id = c.org_id AND a.is_published = TRUE) AS assignment_count,
                    (SELECT COUNT(*) FROM lms_quizzes q WHERE q.course_id = c.id AND q.org_id = c.org_id AND q.is_published = TRUE) AS quiz_count,
                    c.title, c.title_ar, c.description, c.status, c.created_at
             FROM lms_courses c
             INNER JOIN enrollments e ON e.org_id = c.org_id
             INNER JOIN students s ON s.id = e.student_id AND s.org_id = c.org_id
             INNER JOIN section_subjects ss ON ss.section_id = e.section_id AND ss.org_id = c.org_id
                AND (c.section_subject_id = ss.id OR (c.section_subject_id IS NULL AND c.subject_id = ss.subject_id))
             LEFT JOIN subjects sub ON sub.id = COALESCE(c.subject_id, ss.subject_id) AND sub.org_id = c.org_id
             WHERE c.org_id = $1 AND s.user_id = $2 AND c.status = 'published'
             ORDER BY c.created_at DESC",
            vec![caller.org_id.into(), user_id.into()],
        )
    } else if !caller.can_observe_courses {
        let Some(user_id) = caller.user_id else {
            return Ok(LearningResponse::ok(Vec::new()));
        };
        Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT DISTINCT c.id, c.org_id, COALESCE(c.subject_id, ss.subject_id) AS subject_id, c.section_subject_id,
                    sub.name AS subject_name, sub.name_ar AS subject_name_ar, sub.color AS subject_color,
                    (SELECT COUNT(*) FROM lms_modules m WHERE m.course_id = c.id AND m.org_id = c.org_id) AS module_count,
                    (SELECT COUNT(*) FROM lms_lessons l INNER JOIN lms_modules m ON m.id = l.module_id WHERE m.course_id = c.id AND m.org_id = c.org_id) AS lesson_count,
                    0::bigint AS completed_lesson_count,
                    (SELECT COUNT(*) FROM lms_assignments a WHERE a.course_id = c.id AND a.org_id = c.org_id) AS assignment_count,
                    (SELECT COUNT(*) FROM lms_quizzes q WHERE q.course_id = c.id AND q.org_id = c.org_id) AS quiz_count,
                    c.title, c.title_ar, c.description, c.status, c.created_at
             FROM lms_courses c
             LEFT JOIN section_subjects ss ON ss.id = c.section_subject_id AND ss.org_id = c.org_id
             LEFT JOIN subjects sub ON sub.id = COALESCE(c.subject_id, ss.subject_id) AND sub.org_id = c.org_id
             WHERE c.org_id = $1
               AND ($2 IS NULL OR c.section_subject_id = $2)
               AND (
                   c.created_by = $3
                   OR EXISTS (
                       SELECT 1
                       FROM section_subjects ss2
                       INNER JOIN employees emp ON emp.org_id = c.org_id AND emp.user_id = $3 AND emp.is_deleted = false
                       WHERE ss2.org_id = c.org_id
                         AND (ss2.instructor_id = emp.id OR ss2.assistant_instructor_id = emp.id OR ss2.substitute_instructor_id = emp.id)
                         AND (
                             ss2.id = c.section_subject_id
                             OR (c.section_subject_id IS NULL AND c.subject_id = ss2.subject_id)
                         )
                   )
               )
             ORDER BY c.created_at DESC",
            vec![
                caller.org_id.into(),
                query.section_subject_id.into(),
                user_id.into(),
            ],
        )
    } else if let Some(ss_id) = query.section_subject_id {
        Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT c.id, c.org_id, COALESCE(c.subject_id, ss.subject_id) AS subject_id, c.section_subject_id,
                    sub.name AS subject_name, sub.name_ar AS subject_name_ar, sub.color AS subject_color,
                    (SELECT COUNT(*) FROM lms_modules m WHERE m.course_id = c.id AND m.org_id = c.org_id) AS module_count,
                    (SELECT COUNT(*) FROM lms_lessons l INNER JOIN lms_modules m ON m.id = l.module_id WHERE m.course_id = c.id AND m.org_id = c.org_id) AS lesson_count,
                    0::bigint AS completed_lesson_count,
                    (SELECT COUNT(*) FROM lms_assignments a WHERE a.course_id = c.id AND a.org_id = c.org_id) AS assignment_count,
                    (SELECT COUNT(*) FROM lms_quizzes q WHERE q.course_id = c.id AND q.org_id = c.org_id) AS quiz_count,
                    c.title, c.title_ar, c.description, c.status
             FROM lms_courses c
             LEFT JOIN section_subjects ss ON ss.id = c.section_subject_id AND ss.org_id = c.org_id
             LEFT JOIN subjects sub ON sub.id = COALESCE(c.subject_id, ss.subject_id) AND sub.org_id = c.org_id
             WHERE c.org_id = $1 AND c.section_subject_id = $2
             ORDER BY c.created_at DESC",
            vec![caller.org_id.into(), ss_id.into()],
        )
    } else {
        Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT c.id, c.org_id, COALESCE(c.subject_id, ss.subject_id) AS subject_id, c.section_subject_id,
                    sub.name AS subject_name, sub.name_ar AS subject_name_ar, sub.color AS subject_color,
                    (SELECT COUNT(*) FROM lms_modules m WHERE m.course_id = c.id AND m.org_id = c.org_id) AS module_count,
                    (SELECT COUNT(*) FROM lms_lessons l INNER JOIN lms_modules m ON m.id = l.module_id WHERE m.course_id = c.id AND m.org_id = c.org_id) AS lesson_count,
                    0::bigint AS completed_lesson_count,
                    (SELECT COUNT(*) FROM lms_assignments a WHERE a.course_id = c.id AND a.org_id = c.org_id) AS assignment_count,
                    (SELECT COUNT(*) FROM lms_quizzes q WHERE q.course_id = c.id AND q.org_id = c.org_id) AS quiz_count,
                    c.title, c.title_ar, c.description, c.status
             FROM lms_courses c
             LEFT JOIN section_subjects ss ON ss.id = c.section_subject_id AND ss.org_id = c.org_id
             LEFT JOIN subjects sub ON sub.id = COALESCE(c.subject_id, ss.subject_id) AND sub.org_id = c.org_id
             WHERE c.org_id = $1
             ORDER BY c.created_at DESC",
            vec![caller.org_id.into()],
        )
    };

    let rows = state.db.query_all(stmt).await?;
    let mut courses = Vec::with_capacity(rows.len());
    for row in rows {
        let lesson_count: i64 = row.try_get("", "lesson_count").unwrap_or(0);
        let completed_lesson_count: i64 = row.try_get("", "completed_lesson_count").unwrap_or(0);
        let progress_pct = if lesson_count > 0 {
            ((completed_lesson_count as f64 / lesson_count as f64) * 100.0).round() as i32
        } else {
            0
        };
        courses.push(CourseDto {
            id: row.try_get("", "id")?,
            org_id: row.try_get("", "org_id")?,
            subject_id: row.try_get("", "subject_id")?,
            section_subject_id: row.try_get("", "section_subject_id")?,
            subject_name: row.try_get("", "subject_name").ok(),
            subject_name_ar: row.try_get("", "subject_name_ar").ok(),
            subject_color: row.try_get("", "subject_color").ok(),
            module_count: row.try_get("", "module_count").unwrap_or(0),
            lesson_count,
            completed_lesson_count,
            assignment_count: row.try_get("", "assignment_count").unwrap_or(0),
            quiz_count: row.try_get("", "quiz_count").unwrap_or(0),
            progress_pct,
            title: row.try_get("", "title")?,
            title_ar: row.try_get("", "title_ar")?,
            description: row.try_get("", "description")?,
            status: row.try_get("", "status")?,
        });
    }
    if caller.can_observe_courses
        && let Some(ref units) = caller.org_unit_scope
    {
        let mut filtered = Vec::with_capacity(courses.len());
        for c in courses {
            if let Some(ss_id) = c.section_subject_id {
                if section_subject_in_scope(&state.db, caller.org_id, ss_id, units).await? {
                    filtered.push(c);
                }
            } else {
                filtered.push(c);
            }
        }
        courses = filtered;
    }

    Ok(LearningResponse::ok(courses))
}

pub async fn create_course(
    Extension(caller): Extension<LearningCaller>,
    State(state): State<LearningState>,
    Json(req): Json<CreateCourseRequest>,
) -> Result<Json<LearningResponse<CourseDto>>, LearningApiError> {
    if !caller.can_manage_courses {
        return Err(LearningApiError::forbidden(
            "Course management permission required",
        ));
    }
    if req.title.trim().is_empty() {
        return Err(LearningApiError::bad_request("Course title is required"));
    }
    if let Some(ss_id) = req.section_subject_id
        && !caller.can_observe_courses
    {
        let Some(user_id) = caller.user_id else {
            return Err(LearningApiError::forbidden("User session required"));
        };
        if !teacher_owns_section_subject(&state.db, caller.org_id, user_id, ss_id).await? {
            return Err(LearningApiError::forbidden(
                "You can only create courses for classes assigned to you",
            ));
        }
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
        subject_name: None,
        subject_name_ar: None,
        subject_color: None,
        module_count: 0,
        lesson_count: 0,
        completed_lesson_count: 0,
        assignment_count: 0,
        quiz_count: 0,
        progress_pct: 0,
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
    ensure_manage_course_ownership(&state.db, &caller, course_id).await?;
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
                req.content_json.clone().into(),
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
        content_json: req.content_json,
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
        subject_name: None,
        subject_name_ar: None,
        subject_color: None,
        module_count: 0,
        lesson_count: 0,
        completed_lesson_count: 0,
        assignment_count: 0,
        quiz_count: 0,
        progress_pct: 0,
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
                "SELECT id, module_id, title, title_ar, lesson_type, content_json, storage_object_key, duration_secs, sort_order, is_published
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
                content_json: l_row.try_get("", "content_json").ok(),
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

#[derive(Serialize)]
pub struct SyncCourseGradesDto {
    pub course_id: Uuid,
    pub section_subject_id: Uuid,
    pub synced_students: usize,
}

/// Sync graded LMS assignments & quiz attempts for a linked course into Orbis `grades`.
pub async fn sync_course_grades(
    Extension(caller): Extension<LearningCaller>,
    Path(course_id): Path<Uuid>,
    State(state): State<LearningState>,
) -> Result<Json<LearningResponse<SyncCourseGradesDto>>, LearningApiError> {
    let backend = state.db.get_database_backend();
    let course_row = state
        .db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT section_subject_id FROM lms_courses WHERE id = $1 AND org_id = $2",
            vec![course_id.into(), caller.org_id.into()],
        ))
        .await?
        .ok_or_else(|| LearningApiError::not_found("Course not found"))?;

    let section_subject_id: Option<Uuid> = course_row.try_get("", "section_subject_id")?;
    let section_subject_id = section_subject_id.ok_or_else(|| {
        LearningApiError::bad_request("Link this course to a section subject before syncing grades")
    })?;

    let ss_row = state
        .db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT period_id FROM section_subjects WHERE id = $1 AND org_id = $2",
            vec![section_subject_id.into(), caller.org_id.into()],
        ))
        .await?
        .ok_or_else(|| LearningApiError::not_found("Linked section subject not found"))?;
    let period_id: Option<Uuid> = ss_row.try_get("", "period_id")?;

    let mut totals: std::collections::HashMap<Uuid, (f64, f64)> = std::collections::HashMap::new();

    let assignment_rows = state
        .db
        .query_all(Statement::from_sql_and_values(
            backend,
            "SELECT s.student_id, s.score, a.max_score
             FROM lms_assignment_submissions s
             INNER JOIN lms_assignments a ON a.id = s.assignment_id AND a.org_id = s.org_id
             WHERE a.course_id = $1 AND s.org_id = $2 AND s.status = 'graded' AND s.score IS NOT NULL",
            vec![course_id.into(), caller.org_id.into()],
        ))
        .await?;
    for r in assignment_rows {
        let sid: Uuid = r.try_get("", "student_id")?;
        let score: rust_decimal::Decimal = r.try_get("", "score")?;
        let max_score: rust_decimal::Decimal = r.try_get("", "max_score")?;
        let entry = totals.entry(sid).or_insert((0.0, 0.0));
        entry.0 += score.to_string().parse::<f64>().unwrap_or(0.0);
        entry.1 += max_score.to_string().parse::<f64>().unwrap_or(0.0);
    }

    let quiz_rows = state
        .db
        .query_all(Statement::from_sql_and_values(
            backend,
            "SELECT qa.student_id, qa.total_score, qa.max_score
             FROM lms_quiz_attempts qa
             INNER JOIN lms_quizzes q ON q.id = qa.quiz_id AND q.org_id = qa.org_id
             WHERE q.course_id = $1 AND qa.org_id = $2 AND qa.status = 'graded' AND qa.total_score IS NOT NULL",
            vec![course_id.into(), caller.org_id.into()],
        ))
        .await?;
    for r in quiz_rows {
        let sid: Uuid = r.try_get("", "student_id")?;
        let score: rust_decimal::Decimal = r.try_get("", "total_score")?;
        let max_score: rust_decimal::Decimal = r.try_get("", "max_score")?;
        let entry = totals.entry(sid).or_insert((0.0, 0.0));
        entry.0 += score.to_string().parse::<f64>().unwrap_or(0.0);
        entry.1 += max_score.to_string().parse::<f64>().unwrap_or(0.0);
    }

    let now = Utc::now();
    let mut synced_students = 0usize;
    for (student_id, (score_f, max_f)) in totals {
        let score_dec = rust_decimal::Decimal::from_f64_retain(score_f).unwrap_or_default();
        let max_dec = rust_decimal::Decimal::from_f64_retain(max_f).unwrap_or_default();

        let existing = state
            .db
            .query_one(Statement::from_sql_and_values(
                backend,
                "SELECT id FROM grades
                 WHERE org_id = $1 AND student_id = $2 AND section_subject_id = $3 AND component_code = 'LMS'",
                vec![
                    caller.org_id.into(),
                    student_id.into(),
                    section_subject_id.into(),
                ],
            ))
            .await?;

        if let Some(row) = existing {
            let grade_id: Uuid = row.try_get("", "id")?;
            state
                .db
                .execute(Statement::from_sql_and_values(
                    backend,
                    "UPDATE grades SET score = $1, max_score = $2, updated_at = $3 WHERE id = $4 AND org_id = $5",
                    vec![
                        score_dec.into(),
                        max_dec.into(),
                        now.into(),
                        grade_id.into(),
                        caller.org_id.into(),
                    ],
                ))
                .await?;
        } else {
            let grade_id = Uuid::new_v4();
            state
                .db
                .execute(Statement::from_sql_and_values(
                    backend,
                    "INSERT INTO grades (id, org_id, period_id, student_id, section_subject_id, component_code, component_type, score, max_score, created_at, updated_at)
                     VALUES ($1, $2, $3, $4, $5, 'LMS', 'lms', $6, $7, $8, $9)",
                    vec![
                        grade_id.into(),
                        caller.org_id.into(),
                        period_id.into(),
                        student_id.into(),
                        section_subject_id.into(),
                        score_dec.into(),
                        max_dec.into(),
                        now.into(),
                        now.into(),
                    ],
                ))
                .await?;
        }
        synced_students += 1;
    }

    Ok(LearningResponse::ok(SyncCourseGradesDto {
        course_id,
        section_subject_id,
        synced_students,
    }))
}

#[derive(Deserialize)]
pub struct UpdateCourseRequest {
    pub subject_id: Option<Uuid>,
    pub section_subject_id: Option<Uuid>,
    pub title: Option<String>,
    pub title_ar: Option<String>,
    pub description: Option<String>,
    pub status: Option<String>,
}

#[derive(Serialize)]
pub struct DeleteResultDto {
    pub deleted: bool,
    pub id: Uuid,
}

pub async fn update_course(
    Extension(caller): Extension<LearningCaller>,
    Path(course_id): Path<Uuid>,
    State(state): State<LearningState>,
    Json(req): Json<UpdateCourseRequest>,
) -> Result<Json<LearningResponse<CourseDto>>, LearningApiError> {
    ensure_manage_course_ownership(&state.db, &caller, course_id).await?;
    let backend = state.db.get_database_backend();
    let existing = state
        .db
        .query_one(Statement::from_sql_and_values(
            backend,
            "SELECT id, org_id, subject_id, section_subject_id, title, title_ar, description, status
             FROM lms_courses WHERE id = $1 AND org_id = $2",
            vec![course_id.into(), caller.org_id.into()],
        ))
        .await?
        .ok_or_else(|| LearningApiError::not_found("Course not found"))?;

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
    let description = req
        .description
        .or_else(|| existing.try_get("", "description").ok().flatten());
    let subject_id = req
        .subject_id
        .or_else(|| existing.try_get("", "subject_id").ok().flatten());
    let section_subject_id = req
        .section_subject_id
        .or_else(|| existing.try_get("", "section_subject_id").ok().flatten());
    let status = match req.status {
        Some(s) => match s.as_str() {
            "draft" | "published" | "archived" => s,
            _ => return Err(LearningApiError::bad_request("Invalid course status")),
        },
        None => existing
            .try_get("", "status")
            .unwrap_or_else(|_| "draft".to_string()),
    };

    let now = Utc::now();
    state
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "UPDATE lms_courses
             SET subject_id = $1, section_subject_id = $2, title = $3, title_ar = $4, description = $5, status = $6, updated_at = $7
             WHERE id = $8 AND org_id = $9",
            vec![
                subject_id.into(),
                section_subject_id.into(),
                title.clone().into(),
                title_ar.clone().into(),
                description.clone().into(),
                status.clone().into(),
                now.into(),
                course_id.into(),
                caller.org_id.into(),
            ],
        ))
        .await?;

    Ok(LearningResponse::ok(CourseDto {
        id: course_id,
        org_id: caller.org_id,
        subject_id,
        section_subject_id,
        subject_name: None,
        subject_name_ar: None,
        subject_color: None,
        module_count: 0,
        lesson_count: 0,
        completed_lesson_count: 0,
        assignment_count: 0,
        quiz_count: 0,
        progress_pct: 0,
        title,
        title_ar,
        description,
        status,
    }))
}

pub async fn delete_course(
    Extension(caller): Extension<LearningCaller>,
    Path(course_id): Path<Uuid>,
    State(state): State<LearningState>,
) -> Result<Json<LearningResponse<DeleteResultDto>>, LearningApiError> {
    ensure_manage_course_ownership(&state.db, &caller, course_id).await?;
    let res = state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "DELETE FROM lms_courses WHERE id = $1 AND org_id = $2",
            vec![course_id.into(), caller.org_id.into()],
        ))
        .await?;
    if res.rows_affected() == 0 {
        return Err(LearningApiError::not_found("Course not found"));
    }
    Ok(LearningResponse::ok(DeleteResultDto {
        deleted: true,
        id: course_id,
    }))
}

#[derive(Deserialize)]
pub struct UpdateModuleRequest {
    pub title: Option<String>,
    pub title_ar: Option<String>,
    pub sort_order: Option<i32>,
    pub is_published: Option<bool>,
}

pub async fn update_module(
    Extension(caller): Extension<LearningCaller>,
    Path(module_id): Path<Uuid>,
    State(state): State<LearningState>,
    Json(req): Json<UpdateModuleRequest>,
) -> Result<Json<LearningResponse<ModuleDto>>, LearningApiError> {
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
            "SELECT id, course_id, title, title_ar, sort_order, is_published
             FROM lms_modules WHERE id = $1 AND org_id = $2",
            vec![module_id.into(), caller.org_id.into()],
        ))
        .await?
        .ok_or_else(|| LearningApiError::not_found("Module not found"))?;

    let course_id: Uuid = existing.try_get("", "course_id")?;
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
    let sort_order = req
        .sort_order
        .unwrap_or_else(|| existing.try_get("", "sort_order").unwrap_or(0));
    let is_published = req
        .is_published
        .unwrap_or_else(|| existing.try_get("", "is_published").unwrap_or(false));

    let now = Utc::now();
    state
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "UPDATE lms_modules
             SET title = $1, title_ar = $2, sort_order = $3, is_published = $4, updated_at = $5
             WHERE id = $6 AND org_id = $7",
            vec![
                title.clone().into(),
                title_ar.clone().into(),
                sort_order.into(),
                is_published.into(),
                now.into(),
                module_id.into(),
                caller.org_id.into(),
            ],
        ))
        .await?;

    Ok(LearningResponse::ok(ModuleDto {
        id: module_id,
        course_id,
        title,
        title_ar,
        sort_order,
        is_published,
        lessons: Vec::new(),
    }))
}

pub async fn delete_module(
    Extension(caller): Extension<LearningCaller>,
    Path(module_id): Path<Uuid>,
    State(state): State<LearningState>,
) -> Result<Json<LearningResponse<DeleteResultDto>>, LearningApiError> {
    if !caller.can_manage_courses {
        return Err(LearningApiError::forbidden(
            "Course management permission required",
        ));
    }
    let res = state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "DELETE FROM lms_modules WHERE id = $1 AND org_id = $2",
            vec![module_id.into(), caller.org_id.into()],
        ))
        .await?;
    if res.rows_affected() == 0 {
        return Err(LearningApiError::not_found("Module not found"));
    }
    Ok(LearningResponse::ok(DeleteResultDto {
        deleted: true,
        id: module_id,
    }))
}

#[derive(Deserialize)]
pub struct UpdateLessonRequest {
    pub title: Option<String>,
    pub title_ar: Option<String>,
    pub lesson_type: Option<String>,
    pub duration_secs: Option<i32>,
    pub sort_order: Option<i32>,
    pub is_published: Option<bool>,
}

pub async fn update_lesson(
    Extension(caller): Extension<LearningCaller>,
    Path(lesson_id): Path<Uuid>,
    State(state): State<LearningState>,
    Json(req): Json<UpdateLessonRequest>,
) -> Result<Json<LearningResponse<LessonDto>>, LearningApiError> {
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
            "SELECT id, module_id, title, title_ar, lesson_type, storage_object_key, duration_secs, sort_order, is_published
             FROM lms_lessons WHERE id = $1 AND org_id = $2",
            vec![lesson_id.into(), caller.org_id.into()],
        ))
        .await?
        .ok_or_else(|| LearningApiError::not_found("Lesson not found"))?;

    let module_id: Uuid = existing.try_get("", "module_id")?;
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
    let lesson_type = req.lesson_type.unwrap_or_else(|| {
        existing
            .try_get("", "lesson_type")
            .unwrap_or_else(|_| "article".to_string())
    });
    let storage_object_key = existing.try_get("", "storage_object_key").ok().flatten();
    let duration_secs = req
        .duration_secs
        .or_else(|| existing.try_get("", "duration_secs").ok().flatten());
    let sort_order = req
        .sort_order
        .unwrap_or_else(|| existing.try_get("", "sort_order").unwrap_or(0));
    let is_published = req
        .is_published
        .unwrap_or_else(|| existing.try_get("", "is_published").unwrap_or(false));

    let now = Utc::now();
    state
        .db
        .execute(Statement::from_sql_and_values(
            backend,
            "UPDATE lms_lessons
             SET title = $1, title_ar = $2, lesson_type = $3, duration_secs = $4, sort_order = $5, is_published = $6, updated_at = $7
             WHERE id = $8 AND org_id = $9",
            vec![
                title.clone().into(),
                title_ar.clone().into(),
                lesson_type.clone().into(),
                duration_secs.into(),
                sort_order.into(),
                is_published.into(),
                now.into(),
                lesson_id.into(),
                caller.org_id.into(),
            ],
        ))
        .await?;

    Ok(LearningResponse::ok(LessonDto {
        id: lesson_id,
        module_id,
        title,
        title_ar,
        lesson_type,
        content_json: None,
        storage_object_key,
        duration_secs,
        sort_order,
        is_published,
    }))
}

pub async fn delete_lesson(
    Extension(caller): Extension<LearningCaller>,
    Path(lesson_id): Path<Uuid>,
    State(state): State<LearningState>,
) -> Result<Json<LearningResponse<DeleteResultDto>>, LearningApiError> {
    if !caller.can_manage_courses {
        return Err(LearningApiError::forbidden(
            "Course management permission required",
        ));
    }
    let res = state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "DELETE FROM lms_lessons WHERE id = $1 AND org_id = $2",
            vec![lesson_id.into(), caller.org_id.into()],
        ))
        .await?;
    if res.rows_affected() == 0 {
        return Err(LearningApiError::not_found("Lesson not found"));
    }
    Ok(LearningResponse::ok(DeleteResultDto {
        deleted: true,
        id: lesson_id,
    }))
}
