use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GradeImportStatus {
    Staged,
    Approved,
    Committed,
    Rejected,
}

impl GradeImportStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Staged => "staged",
            Self::Approved => "approved",
            Self::Committed => "committed",
            Self::Rejected => "rejected",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "committed" => Self::Committed,
            "approved" => Self::Approved,
            "rejected" => Self::Rejected,
            _ => Self::Staged,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GradeImportJob {
    pub id: Uuid,
    pub org_id: Uuid,
    pub period_id: Uuid,
    pub section_subject_id: Uuid,
    pub component_code: Option<String>,
    pub component_id: Option<Uuid>,
    pub is_final: bool,
    #[serde(default)]
    pub is_secret_marking: bool,
    #[serde(default)]
    pub secret_schedule_id: Option<Uuid>,
    pub status: GradeImportStatus,
    pub row_count: usize,
    pub valid_count: usize,
    pub rejected_count: usize,
    pub commit_error: Option<String>,
    pub source_file_name: Option<String>,
    pub source_file_sha256: Option<String>,
    pub approved_by: Option<Uuid>,
    pub approved_at: Option<DateTime<Utc>>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub committed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GradeImportRow {
    pub id: Uuid,
    pub job_id: Uuid,
    pub row_number: u32,
    pub student_number: String,
    pub student_id: Option<Uuid>,
    /// Enrollment resolved at staging time so commit cannot choose another
    /// registration when a learner has multiple attempts in the same offering.
    #[serde(default)]
    pub enrollment_id: Option<Uuid>,
    pub score: Decimal,
    pub max_score: Option<Decimal>,
    pub is_absent: bool,
    pub is_excused: bool,
    pub is_exempt: bool,
    pub is_deprived: bool,
    pub notes: Option<String>,
    pub errors: Vec<String>,
    pub grade_id: Option<Uuid>,
}
