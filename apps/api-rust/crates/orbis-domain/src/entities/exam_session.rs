use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Policy governing which Control System features are active for an exam session.
/// Allows schools, institutes, and universities to tailor seating, secret numbers,
/// committees, and approval gates without imposing school-only rules on others.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ControlPolicy {
    pub use_seating_numbers: bool,
    pub use_secret_numbers: bool,
    pub use_committees: bool,
    pub require_grade_approval: bool,
    pub allow_blind_grading: bool,
    /// `"session"` (one secret number per student across the session) or `"schedule"` (per subject exam).
    pub secret_scope: String,
    /// `"alphabetical_ar"` | `"alphabetical_en"` | `"student_code"` | `"custom"`
    pub seating_ordering: String,
    /// Grade level IDs excluded from seating/secrets/control by default.
    pub excluded_grade_level_ids: Vec<Uuid>,
    /// Section IDs excluded from seating/secrets/control by default.
    pub excluded_section_ids: Vec<Uuid>,
}

impl Default for ControlPolicy {
    fn default() -> Self {
        Self {
            use_seating_numbers: true,
            use_secret_numbers: true,
            use_committees: true,
            require_grade_approval: true,
            allow_blind_grading: true,
            secret_scope: "schedule".to_string(),
            seating_ordering: "alphabetical_ar".to_string(),
            excluded_grade_level_ids: Vec::new(),
            excluded_section_ids: Vec::new(),
        }
    }
}

impl ControlPolicy {
    pub fn default_for_institution(institution_type: &str, session_type: &str) -> Self {
        let normalized_inst = institution_type.trim().to_lowercase();
        let normalized_type = session_type.trim().to_lowercase();
        match normalized_inst.as_str() {
            "university" | "college" | "higher_education" => Self {
                use_seating_numbers: normalized_type != "quiz",
                use_secret_numbers: matches!(
                    normalized_type.as_str(),
                    "final" | "re_sit" | "supplementary"
                ),
                use_committees: true,
                require_grade_approval: true,
                allow_blind_grading: true,
                secret_scope: "schedule".to_string(),
                seating_ordering: "student_code".to_string(),
                excluded_grade_level_ids: Vec::new(),
                excluded_section_ids: Vec::new(),
            },
            "institute" | "training_center" | "vocational_institute" | "language_center" => Self {
                use_seating_numbers: false,
                use_secret_numbers: false,
                use_committees: matches!(
                    normalized_type.as_str(),
                    "final" | "certification" | "placement"
                ),
                require_grade_approval: normalized_type == "final"
                    || normalized_type == "certification",
                allow_blind_grading: false,
                secret_scope: "session".to_string(),
                seating_ordering: "alphabetical_ar".to_string(),
                excluded_grade_level_ids: Vec::new(),
                excluded_section_ids: Vec::new(),
            },
            _ => Self {
                use_seating_numbers: normalized_type != "quiz",
                use_secret_numbers: matches!(
                    normalized_type.as_str(),
                    "final" | "midterm" | "re_sit" | "supplementary"
                ),
                use_committees: true,
                require_grade_approval: true,
                allow_blind_grading: true,
                secret_scope: "schedule".to_string(),
                seating_ordering: "alphabetical_ar".to_string(),
                excluded_grade_level_ids: Vec::new(),
                excluded_section_ids: Vec::new(),
            },
        }
    }

    pub fn from_json_value(value: Option<&serde_json::Value>) -> Self {
        value
            .and_then(|v| serde_json::from_value::<ControlPolicy>(v.clone()).ok())
            .unwrap_or_default()
    }

    pub fn to_json_value(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or_else(|_| serde_json::json!({}))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamSession {
    pub id: Uuid,
    pub org_id: Uuid,
    pub period_id: Uuid,
    pub name: String,
    pub name_ar: Option<String>,
    pub session_type: String,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub status: String, // draft, scheduled, active, grading, completed, archived
    #[serde(default = "default_institution_scope")]
    pub institution_scope: String,
    #[serde(default)]
    pub control_policy: ControlPolicy,
    #[serde(default)]
    pub seating_locked: bool,
    #[serde(default)]
    pub secrets_locked: bool,
    pub grades_approved_at: Option<DateTime<Utc>>,
    pub grades_approved_by: Option<Uuid>,
    pub results_published_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

fn default_institution_scope() -> String {
    "school".to_string()
}
