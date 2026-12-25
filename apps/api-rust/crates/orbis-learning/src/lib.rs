//! Orbis Learning — Native Enterprise LMS Module.
//!
//! Compiled only when the `learning` Cargo feature is enabled.

pub mod api;
pub mod grading;
pub mod models;
pub mod qti;

use api::{LearningState, assignments, courses, discussions, progress, quizzes, standards};
use axum::{
    Json, Router,
    routing::{delete, get, patch, post, put},
};
use orbis_entitlements::{ModuleDescriptor, ModuleId};
use serde::Serialize;

#[derive(Serialize)]
pub struct LearningModuleStatus {
    pub module: &'static str,
    pub status: &'static str,
    pub standards: [&'static str; 5],
}

/// Return the module descriptor for `ModuleRegistry`.
pub fn descriptor() -> ModuleDescriptor {
    ModuleDescriptor {
        id: ModuleId::Learning,
        display_name: "Orbis Learning",
        route_prefix: "/api/v1/learning",
        mandatory: false,
    }
}

async fn status() -> Json<LearningModuleStatus> {
    Json(LearningModuleStatus {
        module: ModuleId::Learning.as_str(),
        status: "ready",
        standards: ["H5P", "SCORM", "QTI", "LTI-1.3", "Caliper"],
    })
}

/// Build the `orbis-learning` router with its own isolated `LearningState`.
pub fn routes<S>(state: LearningState) -> Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    Router::new()
        .route("/api/v1/learning/status", get(status))
        .route(
            "/api/v1/learning/courses",
            get(courses::list_courses).post(courses::create_course),
        )
        .route(
            "/api/v1/learning/courses/:course_id",
            patch(courses::update_course).delete(courses::delete_course),
        )
        .route(
            "/api/v1/learning/courses/:course_id/tree",
            get(courses::get_course_tree),
        )
        .route(
            "/api/v1/learning/courses/:course_id/sync-grades",
            post(courses::sync_course_grades),
        )
        .route(
            "/api/v1/learning/courses/:course_id/modules",
            post(courses::create_module),
        )
        .route(
            "/api/v1/learning/modules/:module_id",
            patch(courses::update_module).delete(courses::delete_module),
        )
        .route(
            "/api/v1/learning/modules/:module_id/lessons",
            post(courses::create_lesson),
        )
        .route(
            "/api/v1/learning/lessons/:lesson_id",
            patch(courses::update_lesson).delete(courses::delete_lesson),
        )
        .route(
            "/api/v1/learning/lessons/:lesson_id/progress",
            put(progress::upsert_lesson_progress),
        )
        .route(
            "/api/v1/learning/courses/:course_id/analytics",
            get(progress::get_course_analytics),
        )
        .route(
            "/api/v1/learning/courses/:course_id/assignments",
            get(assignments::list_assignments).post(assignments::create_assignment),
        )
        .route(
            "/api/v1/learning/assignments/:assignment_id",
            patch(assignments::update_assignment).delete(assignments::delete_assignment),
        )
        .route(
            "/api/v1/learning/assignments/:assignment_id/submissions",
            post(assignments::submit_assignment),
        )
        .route(
            "/api/v1/learning/submissions/:submission_id/grade",
            put(assignments::grade_submission),
        )
        .route(
            "/api/v1/learning/question-banks",
            get(quizzes::list_question_banks).post(quizzes::create_question_bank),
        )
        .route(
            "/api/v1/learning/question-banks/:bank_id",
            delete(quizzes::delete_question_bank),
        )
        .route(
            "/api/v1/learning/question-banks/:bank_id/questions",
            get(quizzes::list_questions).post(quizzes::create_question),
        )
        .route(
            "/api/v1/learning/question-banks/:bank_id/import-qti",
            post(quizzes::import_qti_question),
        )
        .route(
            "/api/v1/learning/courses/:course_id/quizzes",
            get(quizzes::list_quizzes).post(quizzes::create_quiz),
        )
        .route(
            "/api/v1/learning/quizzes/:quiz_id",
            delete(quizzes::delete_quiz),
        )
        .route(
            "/api/v1/learning/quizzes/:quiz_id/questions",
            post(quizzes::attach_quiz_question),
        )
        .route(
            "/api/v1/learning/quizzes/:quiz_id/attempts",
            post(quizzes::start_quiz_attempt),
        )
        .route(
            "/api/v1/learning/attempts/:attempt_id/submit",
            post(quizzes::submit_quiz_attempt),
        )
        .route(
            "/api/v1/learning/courses/:course_id/discussions",
            get(discussions::list_threads).post(discussions::create_thread),
        )
        .route(
            "/api/v1/learning/discussions/:thread_id/posts",
            post(discussions::create_post),
        )
        .route(
            "/api/v1/learning/lessons/:lesson_id/scorm-state",
            get(standards::get_scorm_state).put(standards::upsert_scorm_state),
        )
        .route(
            "/api/v1/learning/courses/:course_id/caliper-events",
            get(standards::export_caliper_events),
        )
        .route(
            "/api/v1/learning/lti/config",
            get(standards::get_lti_config),
        )
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        Extension,
        body::Body,
        http::{Request, StatusCode},
    };
    use orbis_infra::migration::Migrator;
    use sea_orm::Database;
    use sea_orm_migration::MigratorTrait;
    use serde_json::json;
    use tower::ServiceExt;
    use uuid::Uuid;

    #[test]
    fn descriptor_matches_learning_module() {
        let d = descriptor();
        assert_eq!(d.id, ModuleId::Learning);
        assert!(!d.mandatory);
        assert_eq!(d.route_prefix, "/api/v1/learning");
    }

    async fn json_request(
        app: &Router,
        method: &str,
        uri: &str,
        caller: api::LearningCaller,
        body: Option<serde_json::Value>,
    ) -> (StatusCode, serde_json::Value) {
        let mut builder = Request::builder().method(method).uri(uri);
        let req_body = if let Some(val) = body {
            builder = builder.header("content-type", "application/json");
            Body::from(val.to_string())
        } else {
            Body::empty()
        };
        let mut req = builder.body(req_body).unwrap();
        req.extensions_mut().insert(caller);

        let resp = app.clone().oneshot(req).await.unwrap();
        let status = resp.status();
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let parsed: serde_json::Value =
            serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}));
        (status, parsed)
    }

    #[tokio::test]
    async fn end_to_end_lms_flow_and_tenant_isolation() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        Migrator::up(&db, None).await.unwrap();

        let app: Router = routes(LearningState { db });
        let org_a = api::LearningCaller {
            org_id: Uuid::new_v4(),
            user_id: Some(Uuid::new_v4()),
            can_manage_courses: true,
            can_observe_courses: true,
            org_unit_scope: None,
        };
        let org_b = api::LearningCaller {
            org_id: Uuid::new_v4(),
            user_id: Some(Uuid::new_v4()),
            can_manage_courses: true,
            can_observe_courses: true,
            org_unit_scope: None,
        };
        let student_id = Uuid::new_v4();
        let section_subject_id = Uuid::new_v4();

        // 1. Create course linked to section_subject_id
        let (st, course_res) = json_request(
            &app,
            "POST",
            "/api/v1/learning/courses",
            org_a.clone(),
            Some(json!({
                "section_subject_id": section_subject_id,
                "title": "Physics 101",
                "title_ar": "الفيزياء ١٠١"
            })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let course_id = course_res["data"]["id"].as_str().unwrap();

        // Tenant B cannot access Tenant A's course tree
        let (st_b, _) = json_request(
            &app,
            "GET",
            &format!("/api/v1/learning/courses/{course_id}/tree"),
            org_b.clone(),
            None,
        )
        .await;
        assert_eq!(st_b, StatusCode::NOT_FOUND);

        // 2. Add module & lesson, then record progress & check analytics
        let (st, mod_res) = json_request(
            &app,
            "POST",
            &format!("/api/v1/learning/courses/{course_id}/modules"),
            org_a.clone(),
            Some(json!({ "title": "Unit 1", "sort_order": 1, "is_published": true })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let module_id = mod_res["data"]["id"].as_str().unwrap();

        let (st, les_res) = json_request(
            &app,
            "POST",
            &format!("/api/v1/learning/modules/{module_id}/lessons"),
            org_a.clone(),
            Some(json!({ "title": "Intro Video", "lesson_type": "video", "duration_secs": 300 })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let lesson_id = les_res["data"]["id"].as_str().unwrap();

        let (st, _) = json_request(
            &app,
            "PUT",
            &format!("/api/v1/learning/lessons/{lesson_id}/progress"),
            org_a.clone(),
            Some(json!({
                "student_id": student_id,
                "course_id": course_id,
                "progress_pct": 100,
                "last_position_secs": 300
            })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);

        let (st, analytics_res) = json_request(
            &app,
            "GET",
            &format!("/api/v1/learning/courses/{course_id}/analytics"),
            org_a.clone(),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(analytics_res["data"]["completed_lessons_count"], 1);

        // 3. Question bank, question, quiz, attempt & auto-grading
        let (st, bank_res) = json_request(
            &app,
            "POST",
            "/api/v1/learning/question-banks",
            org_a.clone(),
            Some(json!({ "title": "Mechanics Bank" })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let bank_id = bank_res["data"]["id"].as_str().unwrap();

        let (st, q_res) = json_request(
            &app,
            "POST",
            &format!("/api/v1/learning/question-banks/{bank_id}/questions"),
            org_a.clone(),
            Some(json!({
                "question_type": "mcq_single",
                "prompt": { "text": "Unit of force?" },
                "answer_key": { "correct": "N" },
                "default_points": "10"
            })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let question_id = q_res["data"]["id"].as_str().unwrap();

        let (st, quiz_res) = json_request(
            &app,
            "POST",
            &format!("/api/v1/learning/courses/{course_id}/quizzes"),
            org_a.clone(),
            Some(json!({ "title": "Quiz 1", "max_attempts": 2 })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let quiz_id = quiz_res["data"]["id"].as_str().unwrap();

        let (st, _) = json_request(
            &app,
            "POST",
            &format!("/api/v1/learning/quizzes/{quiz_id}/questions"),
            org_a.clone(),
            Some(json!({ "question_id": question_id, "points": "10", "sort_order": 1 })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);

        let (st, att_res) = json_request(
            &app,
            "POST",
            &format!("/api/v1/learning/quizzes/{quiz_id}/attempts"),
            org_a.clone(),
            Some(json!({ "student_id": student_id })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let attempt_id = att_res["data"]["id"].as_str().unwrap();

        let (st, sub_res) = json_request(
            &app,
            "POST",
            &format!("/api/v1/learning/attempts/{attempt_id}/submit"),
            org_a.clone(),
            Some(json!({
                "answers": [{ "question_id": question_id, "answer": { "selected": "N" } }]
            })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(sub_res["data"]["status"], "graded");
        assert_eq!(sub_res["data"]["total_score"], "10");

        // 4. Standards layer: SCORM/H5P state + Caliper export + LTI 1.3 config
        let (st, scorm_res) = json_request(
            &app,
            "PUT",
            &format!("/api/v1/learning/lessons/{lesson_id}/scorm-state"),
            org_a.clone(),
            Some(json!({
                "student_id": student_id,
                "course_id": course_id,
                "lesson_status": "completed",
                "score_raw": 95.0,
                "cmi_data": { "cmi.core.lesson_location": "slide_10" }
            })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(scorm_res["data"]["progress_pct"], 100);

        let (st, scorm_get) = json_request(
            &app,
            "GET",
            &format!("/api/v1/learning/lessons/{lesson_id}/scorm-state?student_id={student_id}"),
            org_a.clone(),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(
            scorm_get["data"]["cmi_data"]["cmi.core.lesson_location"],
            "slide_10"
        );

        let (st, caliper_res) = json_request(
            &app,
            "GET",
            &format!("/api/v1/learning/courses/{course_id}/caliper-events"),
            org_a.clone(),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert!(caliper_res["data"]["data"].as_array().unwrap().len() >= 2);

        let (st, lti_res) = json_request(
            &app,
            "GET",
            "/api/v1/learning/lti/config",
            org_a.clone(),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(lti_res["data"]["protocol"], "LTI-1.3-Advantage");

        let _ = Extension(org_a);
    }
}
