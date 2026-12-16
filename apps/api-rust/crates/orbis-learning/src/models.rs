//! Core domain models for ORBIS LEARNING.

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CourseStatus {
    Draft,
    Published,
    Archived,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LessonType {
    Article,
    Video,
    File,
    H5p,
    Scorm,
    LtiTool,
    LiveSession,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionType {
    McqSingle,
    McqMulti,
    TrueFalse,
    ShortAnswer,
    Essay,
    Matching,
    Numeric,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuizGradingPolicy {
    Highest,
    Latest,
    Average,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Course {
    pub id: Uuid,
    pub org_id: Uuid,
    pub subject_id: Option<Uuid>,
    pub section_subject_id: Option<Uuid>,
    pub template_source_id: Option<Uuid>,
    pub title: String,
    pub title_ar: Option<String>,
    pub description: Option<String>,
    pub status: CourseStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuizQuestionSpec {
    pub question_id: Uuid,
    pub question_type: QuestionType,
    pub max_points: Decimal,
    pub answer_key: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentAnswerInput {
    pub question_id: Uuid,
    pub answer: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GradedAnswer {
    pub question_id: Uuid,
    pub auto_graded: bool,
    pub is_correct: Option<bool>,
    pub awarded_points: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaliperActivityEvent {
    pub id: Uuid,
    pub org_id: Uuid,
    pub student_id: Uuid,
    pub course_id: Uuid,
    pub verb: String,
    pub object_type: String,
    pub object_id: Uuid,
    pub payload: Option<serde_json::Value>,
    pub occurred_at: DateTime<Utc>,
}
