use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromotionDecision {
    Promote,
    Retain,
    ResitPending,
    Graduate,
    Exclude,
}

impl std::str::FromStr for PromotionDecision {
    type Err = crate::errors::DomainError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "promote" | "promoted" => Ok(Self::Promote),
            "retain" | "retained" => Ok(Self::Retain),
            "resit_pending" | "resit" | "resit_eligible" => Ok(Self::ResitPending),
            "graduate" | "graduated" => Ok(Self::Graduate),
            "exclude" | "excluded" => Ok(Self::Exclude),
            _ => Err(crate::errors::DomainError::Validation(
                "Invalid progression decision".into(),
            )),
        }
    }
}

impl std::fmt::Display for PromotionDecision {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PromotionDecision::Promote => write!(f, "promote"),
            PromotionDecision::Retain => write!(f, "retain"),
            PromotionDecision::ResitPending => write!(f, "resit_pending"),
            PromotionDecision::Graduate => write!(f, "graduate"),
            PromotionDecision::Exclude => write!(f, "exclude"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProgressionJobStatus {
    Draft,
    PreviewReady,
    Executing,
    Completed,
    Failed,
    RolledBack,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressionJob {
    pub id: Uuid,
    pub org_id: Uuid,
    pub source_period_id: Uuid,
    pub target_period_id: Option<Uuid>,
    pub name: String,
    pub status: ProgressionJobStatus,
    pub total_students: u32,
    pub promoted_count: u32,
    pub retained_count: u32,
    pub graduated_count: u32,
    pub excluded_count: u32,
    pub executed_by: Option<Uuid>,
    pub executed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressionDetail {
    pub id: Uuid,
    pub job_id: Uuid,
    pub student_id: Uuid,
    pub enrollment_id: Uuid,
    /// Target-period enrollment created by this decision, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_enrollment_id: Option<Uuid>,
    pub source_section_id: Option<Uuid>,
    pub target_section_id: Option<Uuid>,
    pub decision: PromotionDecision,
    pub reason: String,
    pub manual_override: bool,
    pub override_by: Option<Uuid>,
    pub override_reason: Option<String>,
    pub final_gpa: Option<rust_decimal::Decimal>,
    pub attendance_rate: Option<rust_decimal::Decimal>,
    pub created_at: DateTime<Utc>,
}
