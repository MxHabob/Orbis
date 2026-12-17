use chrono::{DateTime, Utc};
use orbis_app::context::RequestContext;
use orbis_app::ports::lms::LmsAiPort;
use orbis_domain::errors::DomainError;
use rust_decimal::Decimal;
use sea_orm::prelude::async_trait::async_trait;
use sea_orm::{ConnectionTrait, DatabaseConnection, Statement};
use serde_json::json;
use uuid::Uuid;

pub struct LmsAiAdapter {
    db: DatabaseConnection,
}

impl LmsAiAdapter {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }

    fn parse_uuid_arg(args: &serde_json::Value, key: &str) -> Result<Uuid, DomainError> {
        let raw = args
            .get(key)
            .and_then(|v| v.as_str())
            .ok_or_else(|| DomainError::Validation(format!("Missing required field '{key}'")))?;
        Uuid::parse_str(raw)
            .map_err(|_| DomainError::Validation(format!("Invalid UUID for '{key}'")))
    }

    fn parse_opt_uuid_arg(
        args: &serde_json::Value,
        key: &str,
    ) -> Result<Option<Uuid>, DomainError> {
        let Some(raw) = args.get(key).and_then(|v| v.as_str()) else {
            return Ok(None);
        };
        if raw.trim().is_empty() {
            return Ok(None);
        }
        Uuid::parse_str(raw)
            .map(Some)
            .map_err(|_| DomainError::Validation(format!("Invalid UUID for '{key}'")))
    }

    fn parse_required_str(args: &serde_json::Value, key: &str) -> Result<String, DomainError> {
        let val = args
            .get(key)
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| DomainError::Validation(format!("Missing required field '{key}'")))?;
        Ok(val.to_string())
    }

    async fn ensure_org_row_exists(
        &self,
        table: &str,
        id: Uuid,
        org_id: Uuid,
        label: &str,
    ) -> Result<(), DomainError> {
        let sql = format!("SELECT id FROM {table} WHERE id = $1 AND org_id = $2");
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                sql,
                vec![id.into(), org_id.into()],
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Database error checking {label}: {e}")))?;

        if row.is_none() {
            return Err(DomainError::NotFound(format!("{label} not found")));
        }
        Ok(())
    }
}

#[async_trait]
impl LmsAiPort for LmsAiAdapter {
    async fn create_course(
        &self,
        ctx: &RequestContext,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, DomainError> {
        let title = Self::parse_required_str(args, "title")?;
        let title_ar = args
            .get("title_ar")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let description = args
            .get("description")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let subject_id = Self::parse_opt_uuid_arg(args, "subject_id")?;
        let section_subject_id = Self::parse_opt_uuid_arg(args, "section_subject_id")?;

        let id = Uuid::new_v4();
        let now = Utc::now();
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "INSERT INTO lms_courses (id, org_id, subject_id, section_subject_id, template_source_id, title, title_ar, description, status, created_by, created_at, updated_at)
                 VALUES ($1, $2, $3, $4, NULL, $5, $6, $7, 'draft', $8, $9, $10)",
                vec![
                    id.into(),
                    ctx.tenant_id.into(),
                    subject_id.into(),
                    section_subject_id.into(),
                    title.clone().into(),
                    title_ar.clone().into(),
                    description.clone().into(),
                    ctx.user_id().into(),
                    now.into(),
                    now.into(),
                ],
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to create course: {e}")))?;

        Ok(json!({
            "id": id,
            "title": title,
            "title_ar": title_ar,
            "status": "draft",
            "subject_id": subject_id,
            "section_subject_id": section_subject_id,
        }))
    }

    async fn create_module(
        &self,
        ctx: &RequestContext,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, DomainError> {
        let course_id = Self::parse_uuid_arg(args, "course_id")?;
        self.ensure_org_row_exists("lms_courses", course_id, ctx.tenant_id, "Course")
            .await?;

        let title = Self::parse_required_str(args, "title")?;
        let title_ar = args
            .get("title_ar")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let sort_order = args.get("sort_order").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let is_published = args
            .get("is_published")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let id = Uuid::new_v4();
        let now = Utc::now();
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "INSERT INTO lms_modules (id, org_id, course_id, title, title_ar, sort_order, is_published, created_at, updated_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
                vec![
                    id.into(),
                    ctx.tenant_id.into(),
                    course_id.into(),
                    title.clone().into(),
                    title_ar.clone().into(),
                    sort_order.into(),
                    is_published.into(),
                    now.into(),
                    now.into(),
                ],
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to create module: {e}")))?;

        Ok(json!({
            "id": id,
            "course_id": course_id,
            "title": title,
            "title_ar": title_ar,
            "sort_order": sort_order,
            "is_published": is_published,
        }))
    }

    async fn create_lesson(
        &self,
        ctx: &RequestContext,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, DomainError> {
        let module_id = Self::parse_uuid_arg(args, "module_id")?;
        self.ensure_org_row_exists("lms_modules", module_id, ctx.tenant_id, "Module")
            .await?;

        let title = Self::parse_required_str(args, "title")?;
        let title_ar = args
            .get("title_ar")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let lesson_type = args
            .get("lesson_type")
            .and_then(|v| v.as_str())
            .unwrap_or("article")
            .to_string();
        let content_json = args
            .get("content_text")
            .and_then(|v| v.as_str())
            .map(|text| json!({ "markdown": text }).to_string());
        let duration_secs = args
            .get("duration_secs")
            .and_then(|v| v.as_i64())
            .map(|n| n as i32);
        let sort_order = args.get("sort_order").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let is_published = args
            .get("is_published")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let id = Uuid::new_v4();
        let now = Utc::now();
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "INSERT INTO lms_lessons (id, org_id, module_id, title, title_ar, lesson_type, content_json, storage_object_key, duration_secs, sort_order, is_published, created_at, updated_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, NULL, $8, $9, $10, $11, $12)",
                vec![
                    id.into(),
                    ctx.tenant_id.into(),
                    module_id.into(),
                    title.clone().into(),
                    title_ar.clone().into(),
                    lesson_type.clone().into(),
                    content_json.into(),
                    duration_secs.into(),
                    sort_order.into(),
                    is_published.into(),
                    now.into(),
                    now.into(),
                ],
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to create lesson: {e}")))?;

        Ok(json!({
            "id": id,
            "module_id": module_id,
            "title": title,
            "title_ar": title_ar,
            "lesson_type": lesson_type,
            "sort_order": sort_order,
            "is_published": is_published,
        }))
    }

    async fn create_question_bank(
        &self,
        ctx: &RequestContext,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, DomainError> {
        let title = Self::parse_required_str(args, "title")?;
        let title_ar = args
            .get("title_ar")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let subject_id = Self::parse_opt_uuid_arg(args, "subject_id")?;

        let id = Uuid::new_v4();
        let now = Utc::now();
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "INSERT INTO lms_question_banks (id, org_id, subject_id, title, title_ar, visibility, created_at)
                 VALUES ($1, $2, $3, $4, $5, 'organization', $6)",
                vec![
                    id.into(),
                    ctx.tenant_id.into(),
                    subject_id.into(),
                    title.clone().into(),
                    title_ar.clone().into(),
                    now.into(),
                ],
            ))
            .await
            .map_err(|e| {
                DomainError::Internal(format!("Failed to create question bank: {e}"))
            })?;

        Ok(json!({
            "id": id,
            "title": title,
            "title_ar": title_ar,
            "subject_id": subject_id,
        }))
    }

    async fn create_question(
        &self,
        ctx: &RequestContext,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, DomainError> {
        let bank_id = Self::parse_uuid_arg(args, "bank_id")?;
        self.ensure_org_row_exists(
            "lms_question_banks",
            bank_id,
            ctx.tenant_id,
            "Question bank",
        )
        .await?;

        let question_type = Self::parse_required_str(args, "question_type")?;
        let prompt_text = Self::parse_required_str(args, "prompt_text")?;
        let difficulty = args
            .get("difficulty")
            .and_then(|v| v.as_str())
            .unwrap_or("medium")
            .to_string();
        let options_json = args.get("options").map(|v| v.to_string());
        let answer_key_json = args
            .get("correct_answer")
            .map(|v| json!({ "answer": v }).to_string());
        let default_points = args
            .get("default_points")
            .and_then(|v| v.as_f64())
            .and_then(|f| Decimal::try_from(f).ok())
            .unwrap_or_else(|| Decimal::from(1));

        let id = Uuid::new_v4();
        let now = Utc::now();
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "INSERT INTO lms_questions (id, org_id, bank_id, question_type, difficulty, prompt_json, options_json, answer_key_json, default_points, created_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
                vec![
                    id.into(),
                    ctx.tenant_id.into(),
                    bank_id.into(),
                    question_type.clone().into(),
                    difficulty.clone().into(),
                    json!({ "text": prompt_text }).to_string().into(),
                    options_json.into(),
                    answer_key_json.into(),
                    default_points.into(),
                    now.into(),
                ],
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to create question: {e}")))?;

        Ok(json!({
            "id": id,
            "bank_id": bank_id,
            "question_type": question_type,
            "difficulty": difficulty,
            "default_points": default_points,
        }))
    }

    async fn create_quiz(
        &self,
        ctx: &RequestContext,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, DomainError> {
        let course_id = Self::parse_uuid_arg(args, "course_id")?;
        self.ensure_org_row_exists("lms_courses", course_id, ctx.tenant_id, "Course")
            .await?;

        let title = Self::parse_required_str(args, "title")?;
        let title_ar = args
            .get("title_ar")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let time_limit_mins = args
            .get("time_limit_mins")
            .and_then(|v| v.as_i64())
            .map(|n| n as i32);
        let max_attempts = args
            .get("max_attempts")
            .and_then(|v| v.as_i64())
            .unwrap_or(1)
            .max(1) as i32;
        let pass_score_pct = args
            .get("pass_score_pct")
            .and_then(|v| v.as_i64())
            .unwrap_or(50)
            .clamp(0, 100) as i32;

        let id = Uuid::new_v4();
        let now = Utc::now();
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "INSERT INTO lms_quizzes (id, org_id, course_id, assessment_instrument_id, title, title_ar, time_limit_mins, max_attempts, shuffle_questions, shuffle_options, pass_score_pct, grading_policy, is_published, created_at)
                 VALUES ($1, $2, $3, NULL, $4, $5, $6, $7, false, false, $8, 'highest', true, $9)",
                vec![
                    id.into(),
                    ctx.tenant_id.into(),
                    course_id.into(),
                    title.clone().into(),
                    title_ar.clone().into(),
                    time_limit_mins.into(),
                    max_attempts.into(),
                    pass_score_pct.into(),
                    now.into(),
                ],
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to create quiz: {e}")))?;

        let mut attached_count = 0usize;
        if let Some(q_ids) = args.get("question_ids").and_then(|v| v.as_array()) {
            for (idx, q_val) in q_ids.iter().enumerate() {
                if let Some(q_str) = q_val.as_str()
                    && let Ok(q_id) = Uuid::parse_str(q_str)
                    && self
                        .ensure_org_row_exists("lms_questions", q_id, ctx.tenant_id, "Question")
                        .await
                        .is_ok()
                {
                    let link_id = Uuid::new_v4();
                    let _ = self
                        .db
                        .execute(Statement::from_sql_and_values(
                            self.db.get_database_backend(),
                            "INSERT INTO lms_quiz_questions (id, org_id, quiz_id, question_id, points, sort_order)
                             VALUES ($1, $2, $3, $4, $5, $6)",
                            vec![
                                link_id.into(),
                                ctx.tenant_id.into(),
                                id.into(),
                                q_id.into(),
                                Decimal::from(1).into(),
                                (idx as i32).into(),
                            ],
                        ))
                        .await;
                    attached_count += 1;
                }
            }
        }

        Ok(json!({
            "id": id,
            "course_id": course_id,
            "title": title,
            "title_ar": title_ar,
            "max_attempts": max_attempts,
            "pass_score_pct": pass_score_pct,
            "attached_questions": attached_count,
        }))
    }

    async fn create_assignment(
        &self,
        ctx: &RequestContext,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, DomainError> {
        let course_id = Self::parse_uuid_arg(args, "course_id")?;
        self.ensure_org_row_exists("lms_courses", course_id, ctx.tenant_id, "Course")
            .await?;

        let module_id = Self::parse_opt_uuid_arg(args, "module_id")?;
        if let Some(mid) = module_id {
            self.ensure_org_row_exists("lms_modules", mid, ctx.tenant_id, "Module")
                .await?;
        }

        let title = Self::parse_required_str(args, "title")?;
        let title_ar = args
            .get("title_ar")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let submission_mode = args
            .get("submission_mode")
            .and_then(|v| v.as_str())
            .unwrap_or("individual")
            .to_string();
        let max_score = args
            .get("max_score")
            .and_then(|v| v.as_f64())
            .and_then(|f| Decimal::try_from(f).ok())
            .unwrap_or_else(|| Decimal::from(100));
        let due_at = args
            .get("due_at")
            .and_then(|v| v.as_str())
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.with_timezone(&Utc));
        let is_published = args
            .get("is_published")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let id = Uuid::new_v4();
        let now = Utc::now();
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "INSERT INTO lms_assignments (id, org_id, course_id, module_id, assessment_instrument_id, title, title_ar, submission_mode, max_score, due_at, is_published, created_at, updated_at)
                 VALUES ($1, $2, $3, $4, NULL, $5, $6, $7, $8, $9, $10, $11, $12)",
                vec![
                    id.into(),
                    ctx.tenant_id.into(),
                    course_id.into(),
                    module_id.into(),
                    title.clone().into(),
                    title_ar.clone().into(),
                    submission_mode.clone().into(),
                    max_score.into(),
                    due_at.into(),
                    is_published.into(),
                    now.into(),
                    now.into(),
                ],
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to create assignment: {e}")))?;

        Ok(json!({
            "id": id,
            "course_id": course_id,
            "module_id": module_id,
            "title": title,
            "title_ar": title_ar,
            "submission_mode": submission_mode,
            "max_score": max_score,
            "is_published": is_published,
        }))
    }
}
