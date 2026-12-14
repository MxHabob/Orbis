use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::academic_calculation::OutcomePolicy;
use super::academic_policy::{
    AcademicPolicy, PolicyGradeBand, RankingScope, RoundingMode, TiePolicy,
};
use super::admission::AdmissionConfiguration;
use super::entity_profile::EntityProfile;
use super::session::ClientPlatform;
use crate::errors::DomainError;
use rust_decimal::Decimal;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum FinancialClearanceMode {
    Ignore,
    Warn,
    Block,
}

impl Default for FinancialClearanceMode {
    fn default() -> Self {
        Self::Warn
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(default)]
pub struct PromotionSettings {
    pub financial_clearance_mode: FinancialClearanceMode,
    pub check_attendance: bool,
    pub auto_assess_target_fees: bool,
    pub level_progression_order: Vec<String>,
}

impl Default for PromotionSettings {
    fn default() -> Self {
        Self {
            financial_clearance_mode: FinancialClearanceMode::Warn,
            check_attendance: true,
            auto_assess_target_fees: false,
            level_progression_order: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OrganizationSettings {
    /// Unified Entity Profile — single source of truth for institution type, calendar structure,
    /// grading rules, academic policies, exam controls, and DocForge defaults.
    #[serde(default)]
    pub entity_profile: Option<EntityProfile>,
    #[serde(default)]
    pub academic: AcademicSettings,
    #[serde(default)]
    pub promotion: PromotionSettings,
    #[serde(default)]
    pub student_sort: StudentSortSettings,
    #[serde(default)]
    pub enrollment: EnrollmentSettings,
    #[serde(default, alias = "registration")]
    pub admission: AdmissionConfiguration,
    #[serde(default)]
    pub finance: FinanceSettings,
    #[serde(default)]
    pub notifications: NotificationSettings,
    #[serde(default)]
    pub ai: AiSettings,
    #[serde(default)]
    pub autopilot: AutopilotSettings,
    #[serde(default)]
    pub security: SecuritySettings,
    #[serde(default)]
    pub workflow: WorkflowApprovalSettings,
    #[serde(default)]
    pub timetable_rules: super::solver::TimetableRulesSettings,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, utoipa::ToSchema)]
#[serde(default)]
pub struct WorkflowApprovalSettings {
    /// Per-override-type approval chain rules (keyed by override_type string,
    /// e.g. "admission_approval", "grade_change", "capacity_override").
    /// Missing or empty entries fall back to the built-in system policy.
    pub policies: std::collections::BTreeMap<String, WorkflowApprovalPolicyRule>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, utoipa::ToSchema)]
#[serde(default)]
pub struct WorkflowApprovalPolicyRule {
    /// Ordered list of role IDs for branch/unit-scoped requests.
    pub unit_roles: Vec<String>,
    /// Ordered list of role IDs for organization-wide requests.
    pub org_roles: Vec<String>,
    /// Optional expiration window in days (1..=90).
    pub expires_days: Option<i64>,
}

impl OrganizationSettings {
    /// Resolve the authoritative Entity Profile for this organization.
    /// If an explicit `entity_profile` is stored, returns it; otherwise synthesizes
    /// the preset for `institution_type` merged with any legacy `academic` overrides.
    pub fn resolved_entity_profile(&self, institution_type: &str) -> EntityProfile {
        if let Some(profile) = &self.entity_profile {
            return profile.clone();
        }
        let mut profile = EntityProfile::for_institution_type(institution_type);
        profile.policy.passing_threshold_percentage = self.academic.passing_threshold_percentage;
        profile.policy.honors_threshold_percentage = self.academic.honors_threshold_percentage;
        profile.policy.gpa_honors_threshold = self.academic.gpa_honors_threshold;
        profile.policy.gpa_good_standing_threshold = self.academic.gpa_good_standing_threshold;
        profile.policy.gpa_warning_threshold = self.academic.gpa_warning_threshold;
        profile.policy.minimum_final_exam_score = self.academic.minimum_final_exam_score;
        profile.policy.minimum_final_exam_percentage = self.academic.minimum_final_exam_percentage;
        profile.policy.max_failed_subjects_for_conditional_pass =
            self.academic.max_failed_subjects_for_conditional_pass;
        profile.policy.min_attendance_rate = self.academic.min_attendance_rate;
        profile.policy.ranking_enabled = self.academic.ranking_enabled;
        profile.policy.max_displayed_rank = self.academic.max_displayed_rank;
        profile.policy.show_tied_rank_label = self.academic.show_tied_rank_label;
        profile.policy.ranking_scope = self.academic.ranking_scope;
        profile.policy.tie_policy = self.academic.tie_policy;
        profile.policy.rounding_mode = self.academic.rounding_mode;
        profile.policy.decimal_places = self.academic.decimal_places;
        if !self.academic.grade_bands.is_empty() {
            profile.policy.grade_bands = self.academic.grade_bands.clone();
        }
        profile
    }

    /// Resolve the authoritative `AcademicPolicy` directly from the Entity Profile.
    pub fn resolved_academic_policy(&self, org_id: Uuid, institution_type: &str) -> AcademicPolicy {
        self.resolved_entity_profile(institution_type)
            .to_academic_policy(org_id)
    }

    /// Synchronize legacy `academic` fields from an updated `EntityProfile` so all
    /// consumers read the exact same source of truth.
    pub fn apply_entity_profile(&mut self, profile: EntityProfile) {
        self.academic.default_grading_system = profile.grading.grading_system.clone();
        self.academic.passing_threshold_percentage = profile.policy.passing_threshold_percentage;
        self.academic.honors_threshold_percentage = profile.policy.honors_threshold_percentage;
        self.academic.gpa_honors_threshold = profile.policy.gpa_honors_threshold;
        self.academic.gpa_good_standing_threshold = profile.policy.gpa_good_standing_threshold;
        self.academic.gpa_warning_threshold = profile.policy.gpa_warning_threshold;
        self.academic.minimum_final_exam_score = profile.policy.minimum_final_exam_score;
        self.academic.minimum_final_exam_percentage = profile.policy.minimum_final_exam_percentage;
        self.academic.max_failed_subjects_for_conditional_pass =
            profile.policy.max_failed_subjects_for_conditional_pass;
        self.academic.min_attendance_rate = profile.policy.min_attendance_rate;
        self.academic.ranking_enabled = profile.policy.ranking_enabled;
        self.academic.max_displayed_rank = profile.policy.max_displayed_rank;
        self.academic.show_tied_rank_label = profile.policy.show_tied_rank_label;
        self.academic.ranking_scope = profile.policy.ranking_scope;
        self.academic.tie_policy = profile.policy.tie_policy;
        self.academic.rounding_mode = profile.policy.rounding_mode;
        self.academic.decimal_places = profile.policy.decimal_places;
        self.academic.grade_bands = profile.policy.grade_bands.clone();
        self.entity_profile = Some(profile);
    }

    /// Synchronize `entity_profile.policy` from `self.academic` so a single `update_settings`
    /// call keeps both representations consistent.
    pub fn sync_entity_profile_from_academic(&mut self) {
        let Some(ref mut profile) = self.entity_profile else {
            return;
        };
        if !self.academic.default_grading_system.is_empty() {
            profile.grading.grading_system = self.academic.default_grading_system.clone();
        }
        profile.policy.passing_threshold_percentage = self.academic.passing_threshold_percentage;
        profile.policy.honors_threshold_percentage = self.academic.honors_threshold_percentage;
        profile.policy.gpa_honors_threshold = self.academic.gpa_honors_threshold;
        profile.policy.gpa_good_standing_threshold = self.academic.gpa_good_standing_threshold;
        profile.policy.gpa_warning_threshold = self.academic.gpa_warning_threshold;
        profile.policy.minimum_final_exam_score = self.academic.minimum_final_exam_score;
        profile.policy.minimum_final_exam_percentage = self.academic.minimum_final_exam_percentage;
        profile.policy.max_failed_subjects_for_conditional_pass =
            self.academic.max_failed_subjects_for_conditional_pass;
        profile.policy.min_attendance_rate = self.academic.min_attendance_rate;
        profile.policy.ranking_enabled = self.academic.ranking_enabled;
        profile.policy.max_displayed_rank = self.academic.max_displayed_rank;
        profile.policy.show_tied_rank_label = self.academic.show_tied_rank_label;
        profile.policy.ranking_scope = self.academic.ranking_scope;
        profile.policy.tie_policy = self.academic.tie_policy;
        profile.policy.rounding_mode = self.academic.rounding_mode;
        profile.policy.decimal_places = self.academic.decimal_places;
        if !self.academic.grade_bands.is_empty() {
            profile.policy.grade_bands = self.academic.grade_bands.clone();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum StudentSortField {
    StudentNumber,
    Name,
    CreatedAt,
    AdmittedAt,
    Status,
    BirthDate,
    Gender,
    Section,
}

impl StudentSortField {
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "student_number" => Some(Self::StudentNumber),
            "name" => Some(Self::Name),
            "created_at" => Some(Self::CreatedAt),
            "admitted_at" => Some(Self::AdmittedAt),
            "status" => Some(Self::Status),
            "birth_date" => Some(Self::BirthDate),
            "gender" => Some(Self::Gender),
            "section" => Some(Self::Section),
            _ => None,
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::StudentNumber => "student_number",
            Self::Name => "name",
            Self::CreatedAt => "created_at",
            Self::AdmittedAt => "admitted_at",
            Self::Status => "status",
            Self::BirthDate => "birth_date",
            Self::Gender => "gender",
            Self::Section => "section",
        }
    }
}

impl Default for StudentSortField {
    fn default() -> Self {
        Self::StudentNumber
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum StudentSortDirection {
    Asc,
    Desc,
}

impl StudentSortDirection {
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "asc" => Some(Self::Asc),
            "desc" => Some(Self::Desc),
            _ => None,
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::Asc => "asc",
            Self::Desc => "desc",
        }
    }
}

impl Default for StudentSortDirection {
    fn default() -> Self {
        Self::Asc
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(default)]
pub struct StudentSortSettings {
    pub field: StudentSortField,
    pub direction: StudentSortDirection,
    #[serde(default)]
    pub then_by: Vec<StudentSortCriterion>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(default)]
pub struct StudentSortCriterion {
    pub field: StudentSortField,
    pub direction: StudentSortDirection,
}

impl Default for StudentSortCriterion {
    fn default() -> Self {
        Self {
            field: StudentSortField::default(),
            direction: StudentSortDirection::default(),
        }
    }
}

impl Default for StudentSortSettings {
    fn default() -> Self {
        Self {
            field: StudentSortField::default(),
            direction: StudentSortDirection::default(),
            then_by: Vec::new(),
        }
    }
}

impl StudentSortSettings {
    pub fn criteria(&self) -> Vec<StudentSortCriterion> {
        let mut criteria = vec![StudentSortCriterion {
            field: self.field,
            direction: self.direction,
        }];
        for criterion in self.then_by.iter().take(2) {
            if !criteria
                .iter()
                .any(|existing| existing.field == criterion.field)
            {
                criteria.push(*criterion);
            }
        }
        criteria
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AiSettings {
    pub mobile_chat_enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SessionConcurrencyStrategy {
    EvictOldest,
    RejectNew,
    Unlimited,
}

impl Default for SessionConcurrencyStrategy {
    fn default() -> Self {
        Self::EvictOldest
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(default)]
pub struct PlatformSessionPolicy {
    /// Short-lived access JWT lifetime in minutes (silently rotated while active).
    pub access_token_ttl_minutes: u32,
    /// Inactivity timeout in minutes; 0 disables idle expiry (bounded by absolute_lifetime_hours).
    pub idle_timeout_minutes: u32,
    /// Hard maximum session lifetime in hours from initial login regardless of activity.
    pub absolute_lifetime_hours: u32,
    /// Countdown warning window in seconds before idle or absolute expiry.
    pub warning_before_expiry_seconds: u32,
    /// Days to remember a trusted MFA device for this platform.
    pub remember_trusted_device_days: u32,
    /// Whether users on this platform may keep persistent sessions across restarts.
    pub allow_stay_signed_in: bool,
}

impl PlatformSessionPolicy {
    pub fn web_default() -> Self {
        Self {
            access_token_ttl_minutes: 15,
            idle_timeout_minutes: 30,
            absolute_lifetime_hours: 12,
            warning_before_expiry_seconds: 120,
            remember_trusted_device_days: 14,
            allow_stay_signed_in: true,
        }
    }

    pub fn desktop_default() -> Self {
        Self {
            access_token_ttl_minutes: 30,
            idle_timeout_minutes: 120,
            absolute_lifetime_hours: 168,
            warning_before_expiry_seconds: 300,
            remember_trusted_device_days: 30,
            allow_stay_signed_in: true,
        }
    }

    pub fn mobile_default() -> Self {
        Self {
            access_token_ttl_minutes: 15,
            idle_timeout_minutes: 10080,
            absolute_lifetime_hours: 720,
            warning_before_expiry_seconds: 300,
            remember_trusted_device_days: 30,
            allow_stay_signed_in: true,
        }
    }

    pub fn validate(&self, platform_name: &str) -> Result<(), DomainError> {
        if !(5..=240).contains(&self.access_token_ttl_minutes) {
            return Err(DomainError::Validation(format!(
                "{platform_name} access token TTL must be between 5 and 240 minutes"
            )));
        }
        if self.idle_timeout_minutes > 43_200 {
            return Err(DomainError::Validation(format!(
                "{platform_name} idle timeout cannot exceed 30 days (43,200 minutes)"
            )));
        }
        if !(1..=2160).contains(&self.absolute_lifetime_hours) {
            return Err(DomainError::Validation(format!(
                "{platform_name} absolute session lifetime must be between 1 and 2160 hours"
            )));
        }
        if self.idle_timeout_minutes > 0
            && u64::from(self.idle_timeout_minutes) > u64::from(self.absolute_lifetime_hours) * 60
        {
            return Err(DomainError::Validation(format!(
                "{platform_name} idle timeout cannot exceed its absolute session lifetime"
            )));
        }
        if self.warning_before_expiry_seconds > 1800 {
            return Err(DomainError::Validation(format!(
                "{platform_name} expiry warning window cannot exceed 1800 seconds"
            )));
        }
        if self.remember_trusted_device_days > 365 {
            return Err(DomainError::Validation(format!(
                "{platform_name} trusted device window cannot exceed 365 days"
            )));
        }
        Ok(())
    }
}

impl Default for PlatformSessionPolicy {
    fn default() -> Self {
        Self::web_default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(default)]
pub struct SecuritySettings {
    /// Failed password attempts before temporary/manual lockout; 0 disables lockout.
    pub max_failed_login_attempts: u32,
    /// Lockout duration in minutes; 0 requires manual administrator unlock.
    pub lockout_duration_minutes: u32,
    /// Require MFA enrollment/verification for admin roles.
    pub require_mfa_for_admins: bool,
    /// Allow email/password sign-in.
    pub allow_password_login: bool,
    /// Allow Google OIDC sign-in.
    pub allow_google_sso: bool,
    /// Maximum concurrent active sessions per user; 0 = unlimited.
    pub max_concurrent_sessions_per_user: u32,
    /// Strategy applied when max_concurrent_sessions_per_user is reached.
    pub concurrency_strategy: SessionConcurrencyStrategy,
    /// Grace window in seconds for concurrent refresh token retries (multi-tab / spotty network).
    pub refresh_rotation_grace_seconds: u32,
    /// Minimum seconds between DB updates to session.last_active_at.
    pub idle_activity_touch_interval_seconds: u32,
    /// Policy for Web Browser sessions.
    #[serde(default = "PlatformSessionPolicy::web_default")]
    pub web: PlatformSessionPolicy,
    /// Policy for Native Desktop (Tauri) sessions.
    #[serde(default = "PlatformSessionPolicy::desktop_default")]
    pub desktop: PlatformSessionPolicy,
    /// Policy for Mobile (iOS / Android) sessions.
    #[serde(default = "PlatformSessionPolicy::mobile_default")]
    pub mobile: PlatformSessionPolicy,
}

impl Default for SecuritySettings {
    fn default() -> Self {
        Self {
            max_failed_login_attempts: 5,
            lockout_duration_minutes: 15,
            require_mfa_for_admins: false,
            allow_password_login: true,
            allow_google_sso: true,
            max_concurrent_sessions_per_user: 5,
            concurrency_strategy: SessionConcurrencyStrategy::EvictOldest,
            refresh_rotation_grace_seconds: 10,
            idle_activity_touch_interval_seconds: 60,
            web: PlatformSessionPolicy::web_default(),
            desktop: PlatformSessionPolicy::desktop_default(),
            mobile: PlatformSessionPolicy::mobile_default(),
        }
    }
}

impl SecuritySettings {
    pub fn policy_for(&self, platform: ClientPlatform) -> &PlatformSessionPolicy {
        match platform {
            ClientPlatform::Web => &self.web,
            ClientPlatform::Desktop => &self.desktop,
            ClientPlatform::Mobile => &self.mobile,
        }
    }

    pub fn validate(&self) -> Result<(), DomainError> {
        self.validate_with_external_provider(false)
    }

    pub fn validate_with_external_provider(
        &self,
        has_external_provider: bool,
    ) -> Result<(), DomainError> {
        if self.max_failed_login_attempts > 25 {
            return Err(DomainError::Validation(
                "Max failed login attempts cannot exceed 25".into(),
            ));
        }
        if self.lockout_duration_minutes > 1440 {
            return Err(DomainError::Validation(
                "Lockout duration cannot exceed 1440 minutes (24 hours)".into(),
            ));
        }
        if !self.allow_password_login && !self.allow_google_sso && !has_external_provider {
            return Err(DomainError::Validation(
                "At least one sign-in method must remain enabled".into(),
            ));
        }
        if self.max_concurrent_sessions_per_user > 50 {
            return Err(DomainError::Validation(
                "Max concurrent sessions per user cannot exceed 50".into(),
            ));
        }
        if self.refresh_rotation_grace_seconds > 60 {
            return Err(DomainError::Validation(
                "Refresh rotation grace window cannot exceed 60 seconds".into(),
            ));
        }
        if !(15..=600).contains(&self.idle_activity_touch_interval_seconds) {
            return Err(DomainError::Validation(
                "Activity touch interval must be between 15 and 600 seconds".into(),
            ));
        }
        self.web.validate("Web")?;
        self.desktop.validate("Desktop")?;
        self.mobile.validate("Mobile")?;
        Ok(())
    }
}

fn default_show_tied_rank_label() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AcademicSettings {
    pub default_grading_system: String, // e.g., "percentage", "letter", "gpa"
    pub default_passing_score: Decimal,
    pub default_max_score: Decimal,
    pub passing_threshold_percentage: Decimal,
    pub honors_threshold_percentage: Decimal,
    pub gpa_honors_threshold: Decimal,
    pub gpa_good_standing_threshold: Decimal,
    pub gpa_warning_threshold: Decimal,
    pub minimum_final_exam_score: Option<Decimal>,
    /// Minimum final-exam percentage relative to the actual exam maximum.
    #[serde(default)]
    pub minimum_final_exam_percentage: Option<Decimal>,
    pub max_failed_subjects_for_conditional_pass: usize,
    pub min_attendance_rate: Decimal,
    pub ranking_enabled: bool,
    pub max_displayed_rank: Option<u32>,
    #[serde(default = "default_show_tied_rank_label")]
    pub show_tied_rank_label: bool,
    pub ranking_scope: RankingScope,
    pub tie_policy: TiePolicy,
    pub rounding_mode: RoundingMode,
    pub decimal_places: u32,
    #[serde(default)]
    pub outcome_policy: Option<OutcomePolicy>,
    pub enrollment_auto_close: bool,
    pub allow_late_enrollment: bool,
    pub late_enrollment_approval: bool,
    pub grade_entry_auto_close: bool,
    pub allow_grade_edit_after_close: bool,
    pub grade_edit_approval: bool,
    pub auto_graduate_final_level: bool,
    pub exclude_withdrawn: bool,
    /// Configurable grade bands for letter-grade evaluation (source of truth for AcademicPolicy).
    #[serde(default)]
    pub grade_bands: Vec<PolicyGradeBand>,
}

impl Default for AcademicSettings {
    fn default() -> Self {
        Self {
            default_grading_system: "percentage".to_string(),
            default_passing_score: Decimal::from(50),
            default_max_score: Decimal::from(100),
            passing_threshold_percentage: Decimal::from(50),
            honors_threshold_percentage: Decimal::from(85),
            gpa_honors_threshold: Decimal::new(35, 1),
            gpa_good_standing_threshold: Decimal::from(2),
            gpa_warning_threshold: Decimal::new(175, 2),
            minimum_final_exam_score: None,
            minimum_final_exam_percentage: None,
            max_failed_subjects_for_conditional_pass: 2,
            min_attendance_rate: Decimal::from(75),
            ranking_enabled: true,
            max_displayed_rank: None,
            show_tied_rank_label: true,
            ranking_scope: RankingScope::Class,
            tie_policy: TiePolicy::StandardCompetition,
            rounding_mode: RoundingMode::RoundHalfUp,
            decimal_places: 2,
            outcome_policy: None,
            enrollment_auto_close: true,
            allow_late_enrollment: false,
            late_enrollment_approval: true,
            grade_entry_auto_close: true,
            allow_grade_edit_after_close: false,
            grade_edit_approval: true,
            auto_graduate_final_level: false,
            exclude_withdrawn: true,
            grade_bands: Vec::new(),
        }
    }
}

impl AcademicSettings {
    /// Convert legacy `AcademicSettings` into an `AcademicPolicy`, delegating defaults
    /// to `EntityProfile::for_institution_type` instead of hardcoded school constants.
    pub fn to_academic_policy(&self, org_id: Uuid) -> AcademicPolicy {
        self.to_academic_policy_for_institution(org_id, "school")
    }

    pub fn to_academic_policy_for_institution(
        &self,
        org_id: Uuid,
        institution_type: &str,
    ) -> AcademicPolicy {
        let mut policy =
            EntityProfile::for_institution_type(institution_type).to_academic_policy(org_id);
        policy.passing_threshold_percentage = self.passing_threshold_percentage;
        policy.honors_threshold_percentage = self.honors_threshold_percentage;
        policy.gpa_honors_threshold = self.gpa_honors_threshold;
        policy.gpa_good_standing_threshold = self.gpa_good_standing_threshold;
        policy.gpa_warning_threshold = self.gpa_warning_threshold;
        policy.minimum_final_exam_score = self.minimum_final_exam_score;
        policy.minimum_final_exam_percentage = self.minimum_final_exam_percentage;
        policy.max_failed_subjects_for_conditional_pass =
            self.max_failed_subjects_for_conditional_pass;
        policy.min_attendance_rate = self.min_attendance_rate;
        policy.rounding_mode = self.rounding_mode;
        policy.decimal_places = self.decimal_places;
        policy.ranking_scope = self.ranking_scope;
        policy.tie_policy = self.tie_policy;
        policy.ranking_enabled = self.ranking_enabled;
        policy.max_displayed_rank = self.max_displayed_rank;
        policy.show_tied_rank_label = self.show_tied_rank_label;
        if !self.grade_bands.is_empty() {
            policy.grade_bands = self.grade_bands.clone();
        }
        policy
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EnrollmentSettings {
    pub registration_enabled: bool,
    pub require_admin_approval: bool,
    pub allow_waitlist: bool,
    pub sibling_priority_enabled: bool,
    pub max_class_size_default: i32,
    pub allow_late_enrollment: bool,
    pub is_configured: bool,
}

impl Default for EnrollmentSettings {
    fn default() -> Self {
        Self {
            registration_enabled: true,
            require_admin_approval: true,
            allow_waitlist: true,
            sibling_priority_enabled: true,
            max_class_size_default: 25,
            allow_late_enrollment: false,
            is_configured: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FinanceSettings {
    pub currency: String,
    pub tax_rate: f64,
    pub invoice_due_days: i32,
    pub late_fee_type: String, // "fixed" or "percentage"
    pub late_fee_value: f64,
    pub allow_partial_payments: bool,
    pub cashier_cash_accounts: Option<std::collections::BTreeMap<Uuid, Uuid>>,
    /// Integration UUID for the primary payment gateway (e.g. Mada, Stripe, Moyasar)
    pub primary_payment_gateway_id: Option<Uuid>,
    /// Integration UUID for B2B/B2C invoicing (e.g. Orbis Finance, Xero)
    pub invoicing_integration_id: Option<Uuid>,
}

impl Default for FinanceSettings {
    fn default() -> Self {
        Self {
            currency: "SAR".to_string(),
            // Taxes are jurisdiction-specific and must be configured explicitly.
            tax_rate: 0.0,
            invoice_due_days: 14,
            late_fee_type: "fixed".to_string(),
            late_fee_value: 0.0,
            allow_partial_payments: true,
            cashier_cash_accounts: None,
            primary_payment_gateway_id: None,
            invoicing_integration_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationSettings {
    #[serde(default)]
    pub default_integration_ids: HashMap<String, Uuid>,
    /// Default Integration UUID for Email delivery (e.g. SendGrid, Amazon SES)
    pub email_integration_id: Option<Uuid>,
    /// Default Integration UUID for SMS delivery (e.g. Twilio, Unifonic)
    pub sms_integration_id: Option<Uuid>,
    /// Default Integration UUID for WhatsApp delivery (e.g. WhatsApp Business API, Infobip)
    pub whatsapp_integration_id: Option<Uuid>,

    pub notify_parents_on_absence: bool,
    pub notify_parents_on_grade_publish: bool,
    pub finance_reminder_days: Vec<i32>,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            default_integration_ids: HashMap::new(),
            email_integration_id: None,
            sms_integration_id: None,
            whatsapp_integration_id: None,
            notify_parents_on_absence: true,
            notify_parents_on_grade_publish: true,
            finance_reminder_days: vec![7, 3, 1],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AutopilotSettings {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_mode")]
    pub mode: String, // "automatic", "suggested", "manual"
    #[serde(default)]
    pub auto_open_enrollment: bool,
    #[serde(default = "default_true")]
    pub auto_close_enrollment: bool,
    #[serde(default = "default_true")]
    pub auto_record_attendance: bool,
    #[serde(default = "default_true")]
    pub auto_fee_assignment: bool,
    #[serde(default = "default_true")]
    pub auto_grade_entry_reminder: bool,
    #[serde(default)]
    pub auto_period_lock: bool,
    #[serde(default)]
    pub auto_promotion: bool,
    #[serde(default)]
    pub auto_exam_scheduling: bool,
    #[serde(default = "default_true")]
    pub auto_report_generation: bool,
    #[serde(default = "default_grace_days")]
    pub grace_days: i32,
    #[serde(default = "default_lead_hours")]
    pub notify_before_deadline_hours: i32,
    #[serde(default = "default_max_retries")]
    pub max_retries: i32,
    #[serde(default)]
    pub auto_advance_periods: bool,
    #[serde(default)]
    pub auto_lock_grades: bool,
    #[serde(default = "default_grade_entry_auto_close_days")]
    pub grade_entry_auto_close_days: i32,
    #[serde(default)]
    pub allow_grade_edit_after_close: bool,
}

fn default_true() -> bool {
    true
}

fn default_mode() -> String {
    "suggested".to_string()
}

fn default_grace_days() -> i32 {
    3
}

fn default_lead_hours() -> i32 {
    24
}

fn default_max_retries() -> i32 {
    3
}

fn default_grade_entry_auto_close_days() -> i32 {
    7
}

impl Default for AutopilotSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: "suggested".to_string(),
            auto_open_enrollment: false,
            auto_close_enrollment: true,
            auto_record_attendance: true,
            auto_fee_assignment: true,
            auto_grade_entry_reminder: true,
            auto_period_lock: false,
            auto_promotion: false,
            auto_exam_scheduling: false,
            auto_report_generation: true,
            grace_days: 3,
            notify_before_deadline_hours: 24,
            max_retries: 3,
            auto_advance_periods: false,
            auto_lock_grades: false,
            grade_entry_auto_close_days: 7,
            allow_grade_edit_after_close: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{OrganizationSettings, StudentSortDirection, StudentSortField};

    #[test]
    fn missing_ai_settings_default_to_mobile_chat_disabled() {
        let settings: OrganizationSettings = serde_json::from_value(serde_json::json!({}))
            .expect("legacy organization settings should deserialize");

        assert!(!settings.ai.mobile_chat_enabled);
    }

    #[test]
    fn mobile_chat_setting_round_trips() {
        let settings: OrganizationSettings = serde_json::from_value(serde_json::json!({
            "ai": { "mobile_chat_enabled": true }
        }))
        .expect("AI settings should deserialize");

        let serialized = serde_json::to_value(settings).expect("settings should serialize");
        assert_eq!(serialized["ai"]["mobile_chat_enabled"], true);
    }

    #[test]
    fn student_sort_defaults_and_round_trips() {
        let legacy: OrganizationSettings = serde_json::from_value(serde_json::json!({}))
            .expect("legacy settings should use the default student sort");
        assert_eq!(legacy.student_sort.field, StudentSortField::StudentNumber);
        assert_eq!(legacy.student_sort.direction, StudentSortDirection::Asc);

        let configured: OrganizationSettings = serde_json::from_value(serde_json::json!({
            "student_sort": {
                "field": "name",
                "direction": "desc",
                "then_by": [
                    { "field": "created_at", "direction": "asc" }
                ]
            }
        }))
        .expect("configured student sort should deserialize");
        assert_eq!(configured.student_sort.field, StudentSortField::Name);
        assert_eq!(
            configured.student_sort.direction,
            StudentSortDirection::Desc
        );
        assert_eq!(
            configured.student_sort.criteria()[1],
            super::StudentSortCriterion {
                field: StudentSortField::CreatedAt,
                direction: StudentSortDirection::Asc,
            }
        );
        let serialized = serde_json::to_value(configured).expect("student sort should serialize");
        assert_eq!(
            serialized["student_sort"]["then_by"][0]["field"],
            "created_at"
        );
    }

    #[test]
    fn security_settings_have_platform_specific_defaults_and_validate() {
        let settings: OrganizationSettings = serde_json::from_value(serde_json::json!({}))
            .expect("legacy organization settings should use default security policy");
        assert_eq!(settings.security.web.idle_timeout_minutes, 30);
        assert_eq!(settings.security.web.absolute_lifetime_hours, 12);
        assert_eq!(settings.security.desktop.idle_timeout_minutes, 120);
        assert_eq!(settings.security.desktop.absolute_lifetime_hours, 168);
        assert_eq!(settings.security.mobile.idle_timeout_minutes, 10080);
        assert_eq!(settings.security.mobile.absolute_lifetime_hours, 720);
        assert!(settings.security.validate().is_ok());

        let mut invalid = settings.security.clone();
        invalid.allow_password_login = false;
        invalid.allow_google_sso = false;
        assert!(invalid.validate().is_err());

        let mut bad_idle = settings.security.clone();
        bad_idle.web.absolute_lifetime_hours = 1;
        bad_idle.web.idle_timeout_minutes = 90;
        assert!(bad_idle.validate().is_err());
    }
}
