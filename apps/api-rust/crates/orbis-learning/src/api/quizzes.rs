use axum::{
    Extension, Json,
    extract::{Path, State},
};
use chrono::Utc;
use rust_decimal::Decimal;
use sea_orm::{ConnectionTrait, Statement};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{LearningApiError, LearningCaller, LearningResponse, LearningState};
use crate::grading::grade_answer;
use crate::models::{QuestionType, QuizQuestionSpec, StudentAnswerInput};
use crate::qti::parse_qti_assessment_item;

#[derive(Deserialize)]
pub struct CreateQuestionBankRequest {
    pub subject_id: Option<Uuid>,
    pub title: String,
    pub title_ar: Option<String>,
}

#[derive(Serialize)]
pub struct QuestionBankDto {
    pub id: Uuid,
    pub title: String,
    pub title_ar: Option<String>,
}

#[derive(Deserialize)]
pub struct CreateQuestionRequest {
    pub question_type: QuestionType,
    pub difficulty: Option<String>,
    pub prompt: serde_json::Value,
    pub options: Option<serde_json::Value>,
    pub answer_key: Option<serde_json::Value>,
    pub default_points: Decimal,
}

#[derive(Serialize)]
pub struct QuestionDto {
    pub id: Uuid,
    pub bank_id: Uuid,
    pub question_type: String,
    pub default_points: Decimal,
}

#[derive(Deserialize)]
pub struct ImportQtiRequest {
    pub xml: String,
    pub default_points: Option<Decimal>,
}

#[derive(Deserialize)]
pub struct CreateQuizRequest {
    pub assessment_instrument_id: Option<Uuid>,
    pub title: String,
    pub title_ar: Option<String>,
    pub time_limit_mins: Option<i32>,
    pub max_attempts: Option<i32>,
    pub pass_score_pct: Option<i32>,
}

#[derive(Serialize)]
pub struct QuizDto {
    pub id: Uuid,
    pub course_id: Uuid,
    pub title: String,
    pub max_attempts: i32,
}

#[derive(Deserialize)]
pub struct AddQuizQuestionRequest {
    pub question_id: Uuid,
    pub points: Decimal,
    pub sort_order: Option<i32>,
}

#[derive(Deserialize)]
pub struct StartQuizAttemptRequest {
    pub student_id: Uuid,
}

#[derive(Serialize)]
pub struct QuizAttemptDto {
    pub id: Uuid,
    pub quiz_id: Uuid,
    pub student_id: Uuid,
    pub status: String,
    pub total_score: Option<Decimal>,
    pub max_score: Option<Decimal>,
}

#[derive(Deserialize)]
pub struct SubmitQuizAnswersRequest {
    pub answers: Vec<StudentAnswerInput>,
}

fn parse_question_type(raw: &str) -> QuestionType {
    match raw {
        "mcq_multi" => QuestionType::McqMulti,
        "true_false" => QuestionType::TrueFalse,
        "short_answer" => QuestionType::ShortAnswer,
        "essay" => QuestionType::Essay,
        "matching" => QuestionType::Matching,
        "numeric" => QuestionType::Numeric,
        _ => QuestionType::McqSingle,
    }
}

fn question_type_str(q: QuestionType) -> &'static str {
    match q {
        QuestionType::McqSingle => "mcq_single",
        QuestionType::McqMulti => "mcq_multi",
        QuestionType::TrueFalse => "true_false",
        QuestionType::ShortAnswer => "short_answer",
        QuestionType::Essay => "essay",
        QuestionType::Matching => "matching",
        QuestionType::Numeric => "numeric",
    }
}

pub async fn create_question_bank(
    Extension(caller): Extension<LearningCaller>,
    State(state): State<LearningState>,
    Json(req): Json<CreateQuestionBankRequest>,
) -> Result<Json<LearningResponse<QuestionBankDto>>, LearningApiError> {
    if req.title.trim().is_empty() {
        return Err(LearningApiError::bad_request("Bank title is required"));
    }
    let id = Uuid::new_v4();
    let now = Utc::now();
    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "INSERT INTO lms_question_banks (id, org_id, subject_id, title, title_ar, visibility, created_at)
             VALUES ($1, $2, $3, $4, $5, 'organization', $6)",
            vec![
                id.into(),
                caller.org_id.into(),
                req.subject_id.into(),
                req.title.trim().into(),
                req.title_ar.clone().into(),
                now.into(),
            ],
        ))
        .await?;

    Ok(LearningResponse::ok(QuestionBankDto {
        id,
        title: req.title.trim().to_string(),
        title_ar: req.title_ar,
    }))
}

pub async fn create_question(
    Extension(caller): Extension<LearningCaller>,
    Path(bank_id): Path<Uuid>,
    State(state): State<LearningState>,
    Json(req): Json<CreateQuestionRequest>,
) -> Result<Json<LearningResponse<QuestionDto>>, LearningApiError> {
    let id = Uuid::new_v4();
    let now = Utc::now();
    let qt = question_type_str(req.question_type);
    let difficulty = req.difficulty.unwrap_or_else(|| "medium".to_string());

    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "INSERT INTO lms_questions (id, org_id, bank_id, question_type, difficulty, prompt_json, options_json, answer_key_json, default_points, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
            vec![
                id.into(),
                caller.org_id.into(),
                bank_id.into(),
                qt.into(),
                difficulty.into(),
                req.prompt.to_string().into(),
                req.options.map(|v| v.to_string()).into(),
                req.answer_key.map(|v| v.to_string()).into(),
                req.default_points.into(),
                now.into(),
            ],
        ))
        .await?;

    Ok(LearningResponse::ok(QuestionDto {
        id,
        bank_id,
        question_type: qt.to_string(),
        default_points: req.default_points,
    }))
}

pub async fn import_qti_question(
    Extension(caller): Extension<LearningCaller>,
    Path(bank_id): Path<Uuid>,
    State(state): State<LearningState>,
    Json(req): Json<ImportQtiRequest>,
) -> Result<Json<LearningResponse<QuestionDto>>, LearningApiError> {
    let parsed = parse_qti_assessment_item(&req.xml).map_err(LearningApiError::bad_request)?;
    let id = Uuid::new_v4();
    let now = Utc::now();
    let qt = question_type_str(parsed.question_type);
    let points = req.default_points.unwrap_or(Decimal::ONE);
    let prompt_json = serde_json::json!({
        "title": parsed.title,
        "text": parsed.prompt_text,
        "qti_identifier": parsed.identifier,
    })
    .to_string();

    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "INSERT INTO lms_questions (id, org_id, bank_id, question_type, difficulty, prompt_json, default_points, created_at)
             VALUES ($1, $2, $3, $4, 'medium', $5, $6, $7)",
            vec![
                id.into(),
                caller.org_id.into(),
                bank_id.into(),
                qt.into(),
                prompt_json.into(),
                points.into(),
                now.into(),
            ],
        ))
        .await?;

    Ok(LearningResponse::ok(QuestionDto {
        id,
        bank_id,
        question_type: qt.to_string(),
        default_points: points,
    }))
}

pub async fn create_quiz(
    Extension(caller): Extension<LearningCaller>,
    Path(course_id): Path<Uuid>,
    State(state): State<LearningState>,
    Json(req): Json<CreateQuizRequest>,
) -> Result<Json<LearningResponse<QuizDto>>, LearningApiError> {
    if req.title.trim().is_empty() {
        return Err(LearningApiError::bad_request("Quiz title is required"));
    }
    let id = Uuid::new_v4();
    let now = Utc::now();
    let max_attempts = req.max_attempts.unwrap_or(1).max(1);
    let pass_score_pct = req.pass_score_pct.unwrap_or(50).clamp(0, 100);

    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "INSERT INTO lms_quizzes (id, org_id, course_id, assessment_instrument_id, title, title_ar, time_limit_mins, max_attempts, shuffle_questions, shuffle_options, pass_score_pct, grading_policy, is_published, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, false, false, $9, 'highest', true, $10)",
            vec![
                id.into(),
                caller.org_id.into(),
                course_id.into(),
                req.assessment_instrument_id.into(),
                req.title.trim().into(),
                req.title_ar.into(),
                req.time_limit_mins.into(),
                max_attempts.into(),
                pass_score_pct.into(),
                now.into(),
            ],
        ))
        .await?;

    Ok(LearningResponse::ok(QuizDto {
        id,
        course_id,
        title: req.title.trim().to_string(),
        max_attempts,
    }))
}

pub async fn attach_quiz_question(
    Extension(caller): Extension<LearningCaller>,
    Path(quiz_id): Path<Uuid>,
    State(state): State<LearningState>,
    Json(req): Json<AddQuizQuestionRequest>,
) -> Result<Json<LearningResponse<serde_json::Value>>, LearningApiError> {
    let id = Uuid::new_v4();
    let sort_order = req.sort_order.unwrap_or(0);
    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "INSERT INTO lms_quiz_questions (id, org_id, quiz_id, question_id, points, sort_order)
             VALUES ($1, $2, $3, $4, $5, $6)",
            vec![
                id.into(),
                caller.org_id.into(),
                quiz_id.into(),
                req.question_id.into(),
                req.points.into(),
                sort_order.into(),
            ],
        ))
        .await?;

    Ok(LearningResponse::ok(
        serde_json::json!({ "attached": true, "id": id }),
    ))
}

pub async fn start_quiz_attempt(
    Extension(caller): Extension<LearningCaller>,
    Path(quiz_id): Path<Uuid>,
    State(state): State<LearningState>,
    Json(req): Json<StartQuizAttemptRequest>,
) -> Result<Json<LearningResponse<QuizAttemptDto>>, LearningApiError> {
    let id = Uuid::new_v4();
    let now = Utc::now();
    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "INSERT INTO lms_quiz_attempts (id, org_id, quiz_id, student_id, attempt_no, status, started_at)
             VALUES ($1, $2, $3, $4, 1, 'in_progress', $5)",
            vec![
                id.into(),
                caller.org_id.into(),
                quiz_id.into(),
                req.student_id.into(),
                now.into(),
            ],
        ))
        .await?;

    Ok(LearningResponse::ok(QuizAttemptDto {
        id,
        quiz_id,
        student_id: req.student_id,
        status: "in_progress".to_string(),
        total_score: None,
        max_score: None,
    }))
}

pub async fn submit_quiz_attempt(
    Extension(caller): Extension<LearningCaller>,
    Path(attempt_id): Path<Uuid>,
    State(state): State<LearningState>,
    Json(req): Json<SubmitQuizAnswersRequest>,
) -> Result<Json<LearningResponse<QuizAttemptDto>>, LearningApiError> {
    let attempt_row = state
        .db
        .query_one(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT quiz_id, student_id FROM lms_quiz_attempts WHERE id = $1 AND org_id = $2",
            vec![attempt_id.into(), caller.org_id.into()],
        ))
        .await?
        .ok_or_else(|| LearningApiError::not_found("Quiz attempt not found"))?;

    let quiz_id: Uuid = attempt_row.try_get("", "quiz_id")?;
    let student_id: Uuid = attempt_row.try_get("", "student_id")?;

    let q_rows = state
        .db
        .query_all(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT qq.question_id, qq.points, q.question_type, q.answer_key_json
             FROM lms_quiz_questions qq
             INNER JOIN lms_questions q ON q.id = qq.question_id AND q.org_id = qq.org_id
             WHERE qq.quiz_id = $1 AND qq.org_id = $2",
            vec![quiz_id.into(), caller.org_id.into()],
        ))
        .await?;

    let mut total_score = Decimal::ZERO;
    let mut max_score = Decimal::ZERO;

    for row in q_rows {
        let question_id: Uuid = row.try_get("", "question_id")?;
        let points: Decimal = row.try_get("", "points")?;
        let qtype_raw: String = row.try_get("", "question_type")?;
        let answer_key_str: Option<String> = row.try_get("", "answer_key_json")?;
        let answer_key: serde_json::Value = answer_key_str
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_else(|| serde_json::json!({}));

        max_score += points;

        if let Some(student_input) = req.answers.iter().find(|a| a.question_id == question_id) {
            let spec = QuizQuestionSpec {
                question_id,
                question_type: parse_question_type(&qtype_raw),
                max_points: points,
                answer_key,
            };
            let graded = grade_answer(&spec, student_input);
            total_score += graded.awarded_points;

            let ans_id = Uuid::new_v4();
            state
                .db
                .execute(Statement::from_sql_and_values(
                    state.db.get_database_backend(),
                    "INSERT INTO lms_quiz_answers (id, org_id, attempt_id, question_id, answer_json, is_correct, awarded_points)
                     VALUES ($1, $2, $3, $4, $5, $6, $7)",
                    vec![
                        ans_id.into(),
                        caller.org_id.into(),
                        attempt_id.into(),
                        question_id.into(),
                        student_input.answer.to_string().into(),
                        graded.is_correct.into(),
                        graded.awarded_points.into(),
                    ],
                ))
                .await?;
        }
    }

    let now = Utc::now();
    state
        .db
        .execute(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "UPDATE lms_quiz_attempts
             SET status = 'graded', total_score = $1, max_score = $2, submitted_at = $3
             WHERE id = $4 AND org_id = $5",
            vec![
                total_score.into(),
                max_score.into(),
                now.into(),
                attempt_id.into(),
                caller.org_id.into(),
            ],
        ))
        .await?;

    Ok(LearningResponse::ok(QuizAttemptDto {
        id: attempt_id,
        quiz_id,
        student_id,
        status: "graded".to_string(),
        total_score: Some(total_score),
        max_score: Some(max_score),
    }))
}

pub async fn list_question_banks(
    Extension(caller): Extension<LearningCaller>,
    State(state): State<LearningState>,
) -> Result<Json<LearningResponse<Vec<QuestionBankDto>>>, LearningApiError> {
    let rows = state
        .db
        .query_all(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT id, title, title_ar FROM lms_question_banks WHERE org_id = $1 ORDER BY created_at DESC",
            vec![caller.org_id.into()],
        ))
        .await?;
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        items.push(QuestionBankDto {
            id: row.try_get("", "id")?,
            title: row.try_get("", "title")?,
            title_ar: row.try_get("", "title_ar")?,
        });
    }
    Ok(LearningResponse::ok(items))
}

pub async fn delete_question_bank(
    Extension(caller): Extension<LearningCaller>,
    Path(bank_id): Path<Uuid>,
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
            "DELETE FROM lms_question_banks WHERE id = $1 AND org_id = $2",
            vec![bank_id.into(), caller.org_id.into()],
        ))
        .await?;
    if res.rows_affected() == 0 {
        return Err(LearningApiError::not_found("Question bank not found"));
    }
    Ok(LearningResponse::ok(super::courses::DeleteResultDto {
        deleted: true,
        id: bank_id,
    }))
}

pub async fn list_questions(
    Extension(caller): Extension<LearningCaller>,
    Path(bank_id): Path<Uuid>,
    State(state): State<LearningState>,
) -> Result<Json<LearningResponse<Vec<QuestionDto>>>, LearningApiError> {
    let rows = state
        .db
        .query_all(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT id, bank_id, question_type, default_points
             FROM lms_questions
             WHERE bank_id = $1 AND org_id = $2
             ORDER BY created_at DESC",
            vec![bank_id.into(), caller.org_id.into()],
        ))
        .await?;
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        items.push(QuestionDto {
            id: row.try_get("", "id")?,
            bank_id: row.try_get("", "bank_id")?,
            question_type: row.try_get("", "question_type")?,
            default_points: row.try_get("", "default_points")?,
        });
    }
    Ok(LearningResponse::ok(items))
}

pub async fn list_quizzes(
    Extension(caller): Extension<LearningCaller>,
    Path(course_id): Path<Uuid>,
    State(state): State<LearningState>,
) -> Result<Json<LearningResponse<Vec<QuizDto>>>, LearningApiError> {
    let rows = state
        .db
        .query_all(Statement::from_sql_and_values(
            state.db.get_database_backend(),
            "SELECT id, course_id, title, max_attempts
             FROM lms_quizzes
             WHERE course_id = $1 AND org_id = $2
             ORDER BY created_at DESC",
            vec![course_id.into(), caller.org_id.into()],
        ))
        .await?;
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        items.push(QuizDto {
            id: row.try_get("", "id")?,
            course_id: row.try_get("", "course_id")?,
            title: row.try_get("", "title")?,
            max_attempts: row.try_get("", "max_attempts")?,
        });
    }
    Ok(LearningResponse::ok(items))
}

pub async fn delete_quiz(
    Extension(caller): Extension<LearningCaller>,
    Path(quiz_id): Path<Uuid>,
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
            "DELETE FROM lms_quizzes WHERE id = $1 AND org_id = $2",
            vec![quiz_id.into(), caller.org_id.into()],
        ))
        .await?;
    if res.rows_affected() == 0 {
        return Err(LearningApiError::not_found("Quiz not found"));
    }
    Ok(LearningResponse::ok(super::courses::DeleteResultDto {
        deleted: true,
        id: quiz_id,
    }))
}
