use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

/// Static catalog entry for a Ministry of Education district/regional office.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MinistryOfficeEntry {
    pub code: String,
    pub country_code: String,
    pub region_ar: String,
    pub region_en: String,
    pub name_ar: String,
    pub name: String,
    pub api_url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SyncBatchStatus {
    Draft,
    Sending,
    Synced,
    Approved,
    Rejected,
    Failed,
}

impl SyncBatchStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Sending => "sending",
            Self::Synced => "synced",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
            Self::Failed => "failed",
        }
    }

    pub fn from_str_loose(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "sending" => Self::Sending,
            "synced" => Self::Synced,
            "approved" => Self::Approved,
            "rejected" => Self::Rejected,
            "failed" => Self::Failed,
            _ => Self::Draft,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SyncTransportMode {
    Online,
    OfflineExport,
}

impl SyncTransportMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Online => "online",
            Self::OfflineExport => "offline_export",
        }
    }

    pub fn from_str_loose(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "offline_export" => Self::OfflineExport,
            _ => Self::Online,
        }
    }
}

/// Organization's saved connection configuration to its supervising Ministry District Office.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MinistryOfficeConfig {
    pub id: Uuid,
    pub org_id: Uuid,
    pub office_code: String,
    pub office_name: String,
    pub office_name_ar: String,
    pub api_url: String,
    pub school_code: String,
    /// Stored encrypted/secret on the school server; masked when returned to the UI.
    pub sync_secret: String,
    pub auto_sync_enabled: bool,
    pub last_tested_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// History record of a grades & reports sync batch sent to or exported for the Ministry District Office.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MinistrySyncBatch {
    pub id: Uuid,
    pub org_id: Uuid,
    pub period_id: Uuid,
    pub period_name: String,
    pub office_code: String,
    pub office_name_ar: String,
    pub sync_type: String,
    pub transport_mode: SyncTransportMode,
    pub status: SyncBatchStatus,
    pub records_count: i32,
    pub reports_count: i32,
    pub payload_hash: String,
    pub remote_batch_id: Option<String>,
    pub office_feedback: Option<String>,
    pub synced_by: Option<Uuid>,
    pub synced_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Single student grade record included in a Ministry sync payload.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GradeSyncRecord {
    pub snapshot_id: Uuid,
    pub student_id: Uuid,
    pub student_number: String,
    pub national_id: Option<String>,
    pub seat_number: Option<String>,
    pub student_name: String,
    pub student_name_ar: String,
    pub section_name: Option<String>,
    pub grade_level: Option<String>,
    pub subject_name: Option<String>,
    pub result_type: String,
    pub result_key: String,
    pub score: Option<f64>,
    pub max_score: Option<f64>,
    pub percentage: Option<f64>,
    pub grade_label: Option<String>,
    pub outcome: Option<String>,
    pub policy_version: u32,
    pub revision: u32,
    pub approved_at: Option<DateTime<Utc>>,
    pub payload: serde_json::Value,
}

/// Official report PDF/JSON attachment included in a Ministry sync payload.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ReportSyncAttachment {
    pub report_code: String,
    pub title: String,
    pub title_ar: String,
    pub format: String,
    pub sha256: String,
    pub content_base64: String,
}

/// Signed payload exchanged between a school Orbis instance and the Ministry District Desktop App.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MinistrySyncPayload {
    pub schema_version: String,
    pub batch_id: Uuid,
    pub school_code: String,
    pub school_name: String,
    pub school_name_ar: String,
    pub country_code: Option<String>,
    pub region_name: Option<String>,
    pub license_number: Option<String>,
    pub office_code: String,
    pub period_id: Uuid,
    pub period_name: String,
    pub academic_year_name: Option<String>,
    pub generated_at: DateTime<Utc>,
    pub grades: Vec<GradeSyncRecord>,
    pub reports: Vec<ReportSyncAttachment>,
    pub payload_hash: String,
}

/// Summary returned before executing or exporting a sync batch.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SyncPreviewResponse {
    pub period_id: Uuid,
    pub period_name: String,
    pub approved_grades_count: usize,
    pub unapproved_grades_count: usize,
    pub available_reports: Vec<String>,
    pub warnings: Vec<String>,
    pub sample_grades: Vec<GradeSyncRecord>,
}
