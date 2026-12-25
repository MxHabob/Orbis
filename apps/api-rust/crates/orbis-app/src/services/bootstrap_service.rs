//! Bootstrap Service — Orchestrates first-time organization initialization.
//!
//! This is NOT a domain service. It is an application-level orchestrator that
//! coordinates existing domain services (Organization, IAM, Identity, Settings)
//! to create a valid, usable Orbis institution from a fresh database.
//!
//! Responsibilities:
//! - Validate bootstrap request
//! - Check idempotency (prevent duplicate bootstrap)
//! - Create organization via OrganizationService / Repository
//! - Create initial administrator (Person → User → Identity → Role)
//! - Initialize required organization settings
//! - Initialize required system roles and permissions
//! - Verify initialization completeness
//! - Return strongly-typed bootstrap result

use chrono::Utc;
use orbis_domain::entities::academic_calculation::{
    AstNode, CalculationInput, CalculationOutput, CalculationPlan, CalculationUnit, GradeBand,
    OutcomePolicy, RoundingRule, WeightedItem,
};
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::sync::Arc;
use uuid::Uuid;

fn bootstrap_org_context(org_id: Uuid) -> crate::context::RequestContext {
    crate::context::RequestContext {
        tenant_id: org_id,
        actor: orbis_domain::iam::actor::Actor::System,
        request_id: format!("bootstrap:{org_id}:organization"),
        source: crate::context::ActionSource::System,
        org_unit_path: None,
    }
}

use orbis_domain::entities::academic_policy::{
    PolicyGradeBand, RankingScope, RoundingMode, TiePolicy,
};
use orbis_domain::entities::entity_profile::SubjectPolicyOverride;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstitutionBlueprintConfig {
    pub grading_system: String,
    pub calculation_inputs: Vec<(String, Decimal)>,
    pub passing_threshold_percentage: Decimal,
    pub honors_threshold_percentage: Decimal,
    pub minimum_final_exam_score: Option<Decimal>,
    pub minimum_final_exam_percentage: Option<Decimal>,
    pub max_failed_subjects_for_conditional_pass: usize,
    pub min_attendance_rate: Decimal,
    pub ranking_scope: RankingScope,
    pub tie_policy: TiePolicy,
    pub rounding_mode: RoundingMode,
    pub decimal_places: u32,
    pub max_class_size_default: i32,
    pub allow_late_enrollment: bool,
    pub number_prefix: String,
    pub grade_bands: Vec<GradeBand>,
    /// Country-mandated subject rules that can be represented independently
    /// of the institution-wide pass threshold.
    #[serde(default)]
    pub subject_overrides: Vec<SubjectPolicyOverride>,
}

impl InstitutionBlueprintConfig {
    pub fn from_institution_type(institution_type: &InstitutionType) -> Self {
        Self::from_institution_type_and_profile(
            institution_type,
            &orbis_domain::entities::country_profile::CountryProfile::yemen(),
        )
    }

    pub fn from_institution_type_and_profile(
        institution_type: &InstitutionType,
        profile: &orbis_domain::entities::country_profile::CountryProfile,
    ) -> Self {
        let (passing_score, honors_score) = if let Some(ref policy) = profile.grading_policy {
            match institution_type {
                InstitutionType::School | InstitutionType::Institute => {
                    (policy.passing_percentage, policy.honors_percentage)
                }
                InstitutionType::University => (Decimal::from(60), Decimal::from(90)),
                InstitutionType::General => (Decimal::ZERO, Decimal::ZERO),
            }
        } else {
            match institution_type {
                InstitutionType::School | InstitutionType::Institute => {
                    (Decimal::from(50), Decimal::from(85))
                }
                InstitutionType::University => (Decimal::from(60), Decimal::from(90)),
                InstitutionType::General => (Decimal::ZERO, Decimal::ZERO),
            }
        };

        let mut grade_bands: Vec<GradeBand> = if let Some(ref policy) = profile.grading_policy {
            policy
                .grade_bands
                .iter()
                .map(|b| GradeBand {
                    code: b.code.clone(),
                    label: b.label.clone(),
                    label_ar: (!b.label_ar.is_empty()).then(|| b.label_ar.clone()),
                    minimum_score: b.minimum_score,
                })
                .collect()
        } else {
            vec![
                GradeBand {
                    code: "A".to_string(),
                    label: "Excellent".to_string(),
                    label_ar: Some("ممتاز".to_string()),
                    minimum_score: Decimal::from(90),
                },
                GradeBand {
                    code: "B".to_string(),
                    label: "Very good".to_string(),
                    label_ar: Some("جيد جداً".to_string()),
                    minimum_score: Decimal::from(80),
                },
                GradeBand {
                    code: "C".to_string(),
                    label: "Good".to_string(),
                    label_ar: Some("جيد".to_string()),
                    minimum_score: Decimal::from(65),
                },
                GradeBand {
                    code: "D".to_string(),
                    label: "Pass".to_string(),
                    label_ar: Some("مقبول".to_string()),
                    minimum_score: passing_score,
                },
                GradeBand {
                    code: "F".to_string(),
                    label: "Not passed".to_string(),
                    label_ar: Some("راسب".to_string()),
                    minimum_score: Decimal::ZERO,
                },
            ]
        };
        if *institution_type == InstitutionType::General {
            grade_bands.clear();
        }

        // Egypt Ministerial Decision 231/2025 (in force from 2025-10-21):
        // Religious Education requires 70% to pass and is excluded from the
        // aggregate. Failure still affects promotion. Scope to the canonical
        // catalog code seeded by the Egyptian country profile.
        let subject_overrides = if profile.country_code.eq_ignore_ascii_case("EG")
            && matches!(
                institution_type,
                InstitutionType::School | InstitutionType::Institute
            ) {
            vec![SubjectPolicyOverride {
                subject_id: None,
                subject_code: Some("REL-01".into()),
                org_unit_id: None,
                passing_threshold_percentage: Some(Decimal::from(70)),
                minimum_final_exam_percentage: None,
                counts_in_total: false,
                counts_in_gpa: false,
                affects_promotion: true,
            }]
        } else {
            Vec::new()
        };

        match institution_type {
            InstitutionType::School => {
                let calculation_inputs = match profile.country_code.as_str() {
                    // Official Yemeni Ministry of Education term aggregation: Coursework (20) + Exam (30) = 50 pts (40% / 60%)
                    "YE" => vec![
                        ("coursework".to_string(), Decimal::new(4, 1)),
                        ("examination".to_string(), Decimal::new(6, 1)),
                    ],
                    // Saudi Ministry of Education term: Coursework (40%) + Midterm (20%) + Final Exam (40%)
                    "SA" => vec![
                        ("coursework".to_string(), Decimal::new(4, 1)),
                        ("midterm".to_string(), Decimal::new(2, 1)),
                        ("examination".to_string(), Decimal::new(4, 1)),
                    ],
                    // Egyptian Ministry of Education term: Year Work (40%) + Final Exam (60%)
                    "EG" => vec![
                        ("coursework".to_string(), Decimal::new(4, 1)),
                        ("examination".to_string(), Decimal::new(6, 1)),
                    ],
                    _ => vec![
                        ("coursework".to_string(), Decimal::new(4, 1)),
                        ("examination".to_string(), Decimal::new(5, 1)),
                        ("participation".to_string(), Decimal::new(1, 1)),
                    ],
                };

                Self {
                    grading_system: "percentage".to_string(),
                    calculation_inputs,
                    passing_threshold_percentage: passing_score,
                    honors_threshold_percentage: honors_score,
                    // This absolute score is only a documented Yemeni default. Other
                    // country packs need a stage/component-aware threshold before one
                    // can be applied safely across exams with different maxima.
                    minimum_final_exam_score: (profile.country_code == "YE")
                        .then_some(Decimal::from(10)),
                    minimum_final_exam_percentage: profile
                        .grading_policy
                        .as_ref()
                        .and_then(|policy| policy.minimum_final_exam_percentage),
                    max_failed_subjects_for_conditional_pass: 2,
                    min_attendance_rate: Decimal::from(75),
                    ranking_scope: RankingScope::Class,
                    tie_policy: TiePolicy::StandardCompetition,
                    rounding_mode: RoundingMode::RoundHalfUp,
                    decimal_places: 0,
                    max_class_size_default: 30,
                    allow_late_enrollment: false,
                    number_prefix: "STD".to_string(),
                    grade_bands,
                    subject_overrides,
                }
            }
            InstitutionType::University => {
                let (calculation_inputs, minimum_final_exam_score) = if profile.country_code == "YE"
                {
                    // Yemeni Ministry of Higher Education standard: 30% coursework/midterm + 70% final exam
                    (
                        vec![
                            ("coursework".to_string(), Decimal::new(3, 1)),
                            ("final_exam".to_string(), Decimal::new(7, 1)),
                        ],
                        None,
                    )
                } else {
                    (
                        vec![
                            ("continuous_assessment".to_string(), Decimal::new(4, 1)),
                            ("final_assessment".to_string(), Decimal::new(6, 1)),
                        ],
                        None,
                    )
                };

                Self {
                    grading_system: "gpa".to_string(),
                    calculation_inputs,
                    passing_threshold_percentage: passing_score,
                    honors_threshold_percentage: honors_score,
                    minimum_final_exam_score,
                    minimum_final_exam_percentage: None,
                    max_failed_subjects_for_conditional_pass: 1,
                    min_attendance_rate: Decimal::from(75),
                    ranking_scope: RankingScope::Cohort,
                    tie_policy: TiePolicy::StandardCompetition,
                    rounding_mode: RoundingMode::RoundHalfUp,
                    decimal_places: 2,
                    max_class_size_default: 50,
                    allow_late_enrollment: true,
                    number_prefix: "UNI".to_string(),
                    grade_bands,
                    subject_overrides,
                }
            }
            InstitutionType::Institute => Self {
                grading_system: "percentage".to_string(),
                calculation_inputs: vec![
                    ("theory".to_string(), Decimal::new(3, 1)),
                    ("practical".to_string(), Decimal::new(5, 1)),
                    ("competency".to_string(), Decimal::new(2, 1)),
                ],
                passing_threshold_percentage: passing_score.max(Decimal::from(60)),
                honors_threshold_percentage: honors_score,
                minimum_final_exam_score: (profile.country_code == "YE")
                    .then_some(Decimal::from(10)),
                minimum_final_exam_percentage: None,
                max_failed_subjects_for_conditional_pass: 2,
                min_attendance_rate: Decimal::from(80),
                ranking_scope: RankingScope::Class,
                tie_policy: TiePolicy::StandardCompetition,
                rounding_mode: RoundingMode::RoundHalfUp,
                decimal_places: if profile.country_code == "YE" { 0 } else { 1 },
                max_class_size_default: 25,
                allow_late_enrollment: false,
                number_prefix: "INS".to_string(),
                grade_bands,
                subject_overrides,
            },
            InstitutionType::General => Self {
                grading_system: "none".into(),
                calculation_inputs: Vec::new(),
                passing_threshold_percentage: Decimal::ZERO,
                honors_threshold_percentage: Decimal::ZERO,
                minimum_final_exam_score: None,
                minimum_final_exam_percentage: None,
                max_failed_subjects_for_conditional_pass: 0,
                min_attendance_rate: Decimal::ZERO,
                ranking_scope: RankingScope::Class,
                tie_policy: TiePolicy::StandardCompetition,
                rounding_mode: RoundingMode::RoundHalfUp,
                decimal_places: 2,
                max_class_size_default: 0,
                allow_late_enrollment: true,
                number_prefix: "GEN".into(),
                grade_bands,
                subject_overrides: Vec::new(),
            },
        }
    }

    fn calculation_plan(&self) -> Result<CalculationPlan, DomainError> {
        if self.calculation_inputs.is_empty() {
            return Err(DomainError::Validation(
                "An institution calculation plan requires at least one input".into(),
            ));
        }
        let total_weight: Decimal = self
            .calculation_inputs
            .iter()
            .map(|(_, weight)| *weight)
            .sum();
        if self
            .calculation_inputs
            .iter()
            .any(|(name, weight)| name.trim().is_empty() || *weight < Decimal::ZERO)
            || (total_weight - Decimal::ONE).abs() > Decimal::new(1, 6)
        {
            return Err(DomainError::Validation(
                "Calculation inputs require names, non-negative weights, and a total weight of 1"
                    .into(),
            ));
        }

        let unit = CalculationUnit::score("percentage");
        let inputs = self
            .calculation_inputs
            .iter()
            .map(|(name, _)| CalculationInput {
                name: name.clone(),
                unit: unit.clone(),
                minimum: Some(Decimal::ZERO),
                maximum: Some(Decimal::from(100)),
                is_required: true,
            })
            .collect();
        let expression = AstNode::WeightedSum {
            items: self
                .calculation_inputs
                .iter()
                .map(|(name, weight)| WeightedItem {
                    node: AstNode::Variable { name: name.clone() },
                    weight: *weight,
                })
                .collect(),
            normalize: false,
        };

        Ok(CalculationPlan {
            version: 1,
            inputs,
            outputs: vec![CalculationOutput {
                name: "final_percentage".into(),
                unit,
                expression,
                rounding: Some(RoundingRule {
                    mode: self.rounding_mode,
                    decimal_places: self.decimal_places,
                }),
            }],
        })
    }

    pub fn apply_to_settings(&self, settings: &mut OrganizationSettings) {
        settings.academic.default_grading_system = self.grading_system.clone();
        settings.academic.default_passing_score = self.passing_threshold_percentage;
        settings.academic.default_max_score = Decimal::from(100);
        settings.academic.passing_threshold_percentage = self.passing_threshold_percentage;
        settings.academic.honors_threshold_percentage = self.honors_threshold_percentage;
        settings.academic.minimum_final_exam_score = self.minimum_final_exam_score;
        settings.academic.minimum_final_exam_percentage = self.minimum_final_exam_percentage;
        settings.academic.max_failed_subjects_for_conditional_pass =
            self.max_failed_subjects_for_conditional_pass;
        settings.academic.min_attendance_rate = self.min_attendance_rate;
        settings.academic.ranking_scope = self.ranking_scope;
        settings.academic.tie_policy = self.tie_policy;
        settings.academic.rounding_mode = self.rounding_mode;
        settings.academic.decimal_places = self.decimal_places;
        settings.academic.outcome_policy = Some(OutcomePolicy {
            unit: CalculationUnit::Score {
                scale: "percentage".to_string(),
            },
            pass_at_or_above: Some(self.passing_threshold_percentage),
            honors_at_or_above: Some(self.honors_threshold_percentage),
            grade_bands: self.grade_bands.clone(),
        });
        // Populate the richer PolicyGradeBand for AcademicPolicy.evaluate_percentage().
        // GradeBand from CalcEngine has `code` + `label` (combined ar+en) + `minimum_score`.
        // PolicyGradeBand splits label/label_ar and adds grade_points.
        settings.academic.grade_bands = self
            .grade_bands
            .iter()
            .map(|b| {
                // bootstrap_service formats label as "Arabic - English" in from_institution_type_and_profile
                let (label_ar, label) = if let Some(idx) = b.label.find(" - ") {
                    (b.label[..idx].to_string(), b.label[idx + 3..].to_string())
                } else {
                    (b.label.clone(), b.label.clone())
                };
                // Derive grade_points from code convention
                let grade_points = match b.code.as_str() {
                    "A+" => Decimal::from_str_exact("4.0").unwrap_or(Decimal::from(4)),
                    "A" => Decimal::from(4),
                    "B+" => Decimal::from_str_exact("3.5").unwrap_or(Decimal::from(3)),
                    "B" => Decimal::from(3),
                    "C+" => Decimal::from_str_exact("2.5").unwrap_or(Decimal::from(2)),
                    "C" => Decimal::from(2),
                    "D+" => Decimal::from_str_exact("1.5").unwrap_or(Decimal::ONE),
                    "D" => Decimal::ONE,
                    _ => Decimal::ZERO,
                };
                PolicyGradeBand {
                    code: b.code.clone(),
                    label,
                    label_ar,
                    minimum_score: b.minimum_score,
                    grade_points,
                }
            })
            .collect();
        settings.academic.ranking_enabled = true;
        settings.academic.max_displayed_rank = None;
        settings.enrollment.max_class_size_default = self.max_class_size_default;
        settings.enrollment.allow_late_enrollment = self.allow_late_enrollment;
    }
}
use orbis_domain::entities::group::Group;
use orbis_domain::entities::identity::{IdentityProvider, UserIdentity};
use orbis_domain::entities::organization::{InstitutionType, Organization};
use orbis_domain::entities::person::Person;
use orbis_domain::entities::role::Role;
use orbis_domain::entities::role_permission::RolePermission;
use orbis_domain::entities::settings::OrganizationSettings;
use orbis_domain::entities::user::User;
use orbis_domain::entities::user_role_assignment::UserRoleAssignment;
use orbis_domain::errors::DomainError;
use rust_decimal::Decimal;

use super::coa_loader::CoaBlueprintLoader;
use crate::ports::event_bus::EventBus;
use crate::ports::reporting::{ReportDefinitionRepository, ReportTemplateRepository};
use crate::ports::repositories::{
    AccountRepository, CurrencyRepository, GroupRepository, OrganizationRepository,
    PersonRepository, RoleRepository, SettingsRepository, SystemRepository, UserIdentityRepository,
    UserRepository,
};
use crate::ports::security::PasswordHasher;
use orbis_domain::entities::currency::Currency;

fn all_admin_permission_pairs() -> Vec<(&'static str, &'static str)> {
    [
        ("organization", &["read", "write"][..]),
        (
            "user",
            &["read", "write", "delete", "role_write", "password_write"][..],
        ),
        (
            "period",
            &["read", "write", "activate", "lock", "unlock"][..],
        ),
        ("org_unit", &["read", "write", "delete"][..]),
        ("class", &["read", "write", "delete"][..]),
        ("section", &["read", "write", "delete"][..]),
        ("subject", &["read", "write", "delete"][..]),
        ("schedule", &["read", "write", "delete"][..]),
        ("schedule_substitution", &["read", "write"][..]),
        ("assessment", &["read", "write", "delete"][..]),
        (
            "grade",
            &[
                "read",
                "write",
                "approve",
                "entry_manage",
                "analytics",
                "report",
            ][..],
        ),
        (
            "student",
            &["read", "write", "create", "update", "delete"][..],
        ),
        ("guardian", &["read", "write", "delete"][..]),
        ("enrollment", &["read", "write", "promote", "transfer"][..]),
        ("workflow", &["read", "write", "approve", "execute"][..]),
        ("attendance", &["read", "write", "analytics", "report"][..]),
        ("behavior", &["read", "write", "delete", "ai"][..]),
        ("document", &["read", "write", "delete"][..]),
        (
            "template",
            &[
                "read",
                "write",
                "publish",
                "delete",
                "import",
                "export",
                "generate_single",
                "generate_batch",
                "generate_download",
                "asset_upload",
                "asset_delete",
                "component_write",
                "component_delete",
            ][..],
        ),
        ("exam_session", &["read", "write", "activate", "delete"][..]),
        ("seating_number", &["generate", "read"][..]),
        ("secret_number", &["generate", "read", "reveal"][..]),
        ("exam_hall", &["read", "write", "allocate"][..]),
        ("proctor", &["read", "assign"][..]),
        ("student_order", &["read", "rebuild", "freeze"][..]),
        ("exam_schedule", &["read", "write"][..]),
        ("notification", &["read", "write"][..]),
        ("dashboard", &["read"][..]),
        ("audit", &["read"][..]),
        ("data", &["import", "export"][..]),
        (
            "finance",
            &["read", "write", "payment", "backdate", "future_date"][..],
        ),
        ("promotion", &["read", "write", "execute"][..]),
        (
            "employee",
            &["read", "write", "create", "update", "delete"][..],
        ),
        ("group", &["read", "write", "delete", "assign"][..]),
        (
            "lms",
            &[
                "course:read",
                "course:write",
                "course:observe",
                "grade:write",
                "quiz:attempt",
                "discussion:write",
                "analytics:read",
            ][..],
        ),
        (
            "live",
            &[
                "session:read",
                "session:manage",
                "session:join",
                "session:observe",
            ][..],
        ),
        ("system", &["autopilot"][..]),
    ]
    .into_iter()
    .flat_map(|(resource, actions)| actions.iter().map(move |action| (resource, *action)))
    .collect()
}

fn all_admin_permission_strings() -> Vec<String> {
    all_admin_permission_pairs()
        .into_iter()
        .map(|(resource, action)| format!("{resource}:{action}"))
        .collect()
}

fn default_org_admin_group_permissions() -> Vec<String> {
    all_admin_permission_strings()
        .into_iter()
        .filter(|permission| permission != "system:autopilot")
        .collect()
}

// ═══════════════════════════════════════════════════════════════
// Bootstrap Request
// ═══════════════════════════════════════════════════════════════

/// Complete request to bootstrap a new Orbis institution.
/// Contains all information required to create a valid organization + administrator.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapRequest {
    // ── Institution ───────────────────────────────────────────
    pub institution_type: String,
    pub organization_name: String,
    pub organization_name_ar: Option<String>,
    pub organization_slug: Option<String>,
    pub organization_code: Option<String>,
    pub country_name: Option<String>,
    pub ministry_name: Option<String>,
    pub region_name: Option<String>,

    // ── Enriched Organization Profile ─────────────────────────
    pub educational_track: Option<String>,
    pub organization_size: Option<String>,
    pub country_code: Option<String>,
    pub city: Option<String>,
    pub phone: Option<String>,
    pub website: Option<String>,
    pub tax_id: Option<String>,
    pub license_number: Option<String>,

    // ── Mulverse Ecosystem ─────────────────────────────────────
    pub mulverse_node_id: Option<String>,

    // ── Localization ──────────────────────────────────────────
    pub timezone: String,
    pub locale: String,
    pub date_format: Option<String>,
    pub format_locale: Option<String>,
    pub time_format: Option<String>,
    pub is_hijri_enabled: Option<bool>,
    pub base_currency_code: Option<String>,

    // ── Branding ──────────────────────────────────────────────
    pub primary_color: Option<String>,

    // ── Administrator ─────────────────────────────────────────
    pub admin_first_name: String,
    pub admin_last_name: String,
    pub admin_first_name_ar: Option<String>,
    pub admin_last_name_ar: Option<String>,
    pub admin_email: String,
    pub admin_password: String,
    pub admin_phone: Option<String>,
}

// ═══════════════════════════════════════════════════════════════
// Bootstrap Result
// ═══════════════════════════════════════════════════════════════

/// Strongly-typed result of a successful bootstrap.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapResult {
    pub success: bool,
    pub organization_id: Uuid,
    pub organization_name: String,
    pub organization_slug: String,
    pub institution_type: String,
    pub admin_user_id: Uuid,
    pub admin_email: String,
    pub setup_required: bool,
    pub warnings: Vec<String>,
}

/// Status of the bootstrap system.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BootstrapStatus {
    /// No organization exists — bootstrap is required.
    Required,
    /// Bootstrap is currently in progress (set via in-flight flag).
    InProgress,
    /// Bootstrap completed successfully — organization exists with admin.
    Completed,
}

/// Bootstrap status response for the frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapStatusResponse {
    pub status: BootstrapStatus,
    pub organization_id: Option<Uuid>,
    pub organization_name: Option<String>,
    pub organization_name_ar: Option<String>,
    pub institution_type: Option<String>,
    pub has_admin: bool,
    pub manifest_status: Option<String>,
    pub current_stage: Option<String>,
    pub completed_stages: u32,
    pub failed_stages: u32,
    pub total_stages: u32,
    pub country_profile_version: Option<u32>,
}

// ═══════════════════════════════════════════════════════════════
// Bootstrap Service
// ═══════════════════════════════════════════════════════════════

pub struct BootstrapService {
    pub org_repo: Arc<dyn OrganizationRepository>,
    pub user_repo: Arc<dyn UserRepository>,
    pub person_repo: Arc<dyn PersonRepository>,
    pub user_identity_repo: Arc<dyn UserIdentityRepository>,
    pub group_repo: Arc<dyn GroupRepository>,
    pub role_repo: Arc<dyn RoleRepository>,
    pub settings_repo: Arc<dyn SettingsRepository>,
    pub system_repo: Arc<dyn SystemRepository>,
    pub currency_repo: Arc<dyn CurrencyRepository>,
    pub account_repo: Arc<dyn AccountRepository>,
    pub cost_center_repo: Option<Arc<dyn crate::ports::repositories::CostCenterRepository>>,
    pub report_definition_repo: Arc<dyn ReportDefinitionRepository>,
    pub report_template_repo: Arc<dyn ReportTemplateRepository>,
    pub password_hasher: Arc<dyn PasswordHasher>,
    pub event_bus: Arc<dyn EventBus>,
    bootstrap_lock: Arc<tokio::sync::Mutex<()>>,
}

impl BootstrapService {
    pub fn new(
        org_repo: Arc<dyn OrganizationRepository>,
        user_repo: Arc<dyn UserRepository>,
        person_repo: Arc<dyn PersonRepository>,
        user_identity_repo: Arc<dyn UserIdentityRepository>,
        group_repo: Arc<dyn GroupRepository>,
        role_repo: Arc<dyn RoleRepository>,
        settings_repo: Arc<dyn SettingsRepository>,
        system_repo: Arc<dyn SystemRepository>,
        currency_repo: Arc<dyn CurrencyRepository>,
        account_repo: Arc<dyn AccountRepository>,
        report_definition_repo: Arc<dyn ReportDefinitionRepository>,
        report_template_repo: Arc<dyn ReportTemplateRepository>,
        password_hasher: Arc<dyn PasswordHasher>,
        event_bus: Arc<dyn EventBus>,
    ) -> Self {
        Self {
            org_repo,
            user_repo,
            person_repo,
            user_identity_repo,
            group_repo,
            role_repo,
            settings_repo,
            system_repo,
            currency_repo,
            account_repo,
            cost_center_repo: None,
            report_definition_repo,
            report_template_repo,
            password_hasher,
            event_bus,
            bootstrap_lock: Arc::new(tokio::sync::Mutex::new(())),
        }
    }

    pub fn with_cost_center_repo(
        mut self,
        repo: Arc<dyn crate::ports::repositories::CostCenterRepository>,
    ) -> Self {
        self.cost_center_repo = Some(repo);
        self
    }

    // ─────────────────────────────────────────────────────────
    // Bootstrap Status
    // ─────────────────────────────────────────────────────────

    /// Determine the current bootstrap status by inspecting actual database state.
    pub async fn get_status(&self) -> Result<BootstrapStatusResponse, DomainError> {
        let has_org = self.system_repo.has_organization().await?;

        if !has_org {
            return Ok(BootstrapStatusResponse {
                status: BootstrapStatus::Required,
                organization_id: None,
                organization_name: None,
                organization_name_ar: None,
                institution_type: None,
                has_admin: false,
                manifest_status: None,
                current_stage: None,
                completed_stages: 0,
                failed_stages: 0,
                total_stages: 0,
                country_profile_version: None,
            });
        }

        let org_id = self.system_repo.get_first_org_id().await?;
        let org_name = self.system_repo.get_org_name().await?;
        let has_admin = self.system_repo.has_admin().await?;
        let org = match org_id {
            Some(id) => self.org_repo.find_by_id(id).await?,
            None => None,
        };
        let institution_type = org.as_ref().map(|organization| {
            organization
                .metadata
                .as_ref()
                .and_then(|metadata| metadata.get("institution_type"))
                .and_then(serde_json::Value::as_str)
                .unwrap_or(&organization.institution_type)
                .to_owned()
        });
        let manifest = org
            .as_ref()
            .and_then(|organization| organization.metadata.as_ref())
            .and_then(|metadata| metadata.get("bootstrap_manifest"));
        let manifest_status = manifest
            .and_then(|value| value.get("status"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        let country_profile_version = manifest
            .and_then(|value| value.get("country_profile"))
            .and_then(|value| value.get("version"))
            .and_then(serde_json::Value::as_u64)
            .and_then(|version| u32::try_from(version).ok());
        let stages = manifest
            .and_then(|value| value.get("stages"))
            .and_then(serde_json::Value::as_object);
        let total_stages = stages.map_or(0, |stages| stages.len() as u32);
        let completed_stages = stages.map_or(0, |stages| {
            stages
                .values()
                .filter(|value| value.as_str() == Some("completed"))
                .count() as u32
        });
        let failed_stages = stages.map_or(0, |stages| {
            stages
                .values()
                .filter(|value| value.as_str() == Some("failed"))
                .count() as u32
        });
        let current_stage = stages.and_then(|stages| {
            stages
                .iter()
                .find(|(_, value)| value.as_str() == Some("running"))
                .or_else(|| {
                    stages
                        .iter()
                        .find(|(_, value)| value.as_str() == Some("failed"))
                })
                .map(|(name, _)| name.clone())
        });

        let status = match manifest_status.as_deref() {
            Some("completed") if has_admin => BootstrapStatus::Completed,
            Some(_) => BootstrapStatus::InProgress,
            None if has_admin => BootstrapStatus::Completed,
            None => BootstrapStatus::Required,
        };

        Ok(BootstrapStatusResponse {
            status,
            organization_id: org_id,
            organization_name: org_name,
            organization_name_ar: org.as_ref().and_then(|o| o.name_ar.clone()),
            institution_type,
            has_admin,
            manifest_status,
            current_stage,
            completed_stages,
            failed_stages,
            total_stages,
            country_profile_version,
        })
    }

    // ─────────────────────────────────────────────────────────
    // Execute Bootstrap
    // ─────────────────────────────────────────────────────────

    /// Execute the complete bootstrap sequence.
    ///
    /// This is idempotent: if an organization + admin already exist,
    /// it returns `DomainError::AlreadyInitialized`.
    ///
    /// If only an organization exists (no admin), it will complete the
    /// bootstrap by creating the admin — this handles crash recovery.
    pub async fn execute(&self, mut req: BootstrapRequest) -> Result<BootstrapResult, DomainError> {
        let _bootstrap_guard = self.bootstrap_lock.lock().await;
        let _database_guard = self.system_repo.acquire_bootstrap_lock().await?;
        // ── Step 1: Validate request ──────────────────────────
        self.validate_request(&req)?;

        // ── Step 2: Check idempotency ─────────────────────────
        let has_org = self.system_repo.has_organization().await?;
        let has_admin = self.system_repo.has_admin().await?;

        let existing_org = if has_org {
            let org_id = self.system_repo.get_first_org_id().await?.ok_or_else(|| {
                DomainError::Internal("Organization flag set but no org found".into())
            })?;
            Some(self.org_repo.find_by_id(org_id).await?.ok_or_else(|| {
                DomainError::Internal("Organization ID exists but record not found".into())
            })?)
        } else {
            None
        };
        let manifest_status = existing_org
            .as_ref()
            .and_then(|org| org.metadata.as_ref())
            .and_then(|metadata| metadata.get("bootstrap_manifest"))
            .and_then(|manifest| manifest.get("status"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        if has_org
            && has_admin
            && manifest_status
                .as_deref()
                .is_none_or(|status| status == "completed")
        {
            return Err(DomainError::AlreadyInitialized);
        }

        let mut warnings = Vec::new();

        // ── Step 3: Create or recover organization ────────────
        let org = if let Some(org) = existing_org {
            // Recovery: organization exists but admin doesn't.
            // Reuse the existing organization and its completed manifest stages.
            warnings.push("Organization already existed — resuming bootstrap".to_string());
            org
        } else {
            self.create_organization(&req).await?
        };

        let org_id = org.id;
        if has_org {
            req.institution_type = org.institution_type.clone();
            req.country_code = org
                .metadata
                .as_ref()
                .and_then(|metadata| metadata.get("country_code"))
                .and_then(|value| value.as_str())
                .map(str::to_owned)
                .or(req.country_code);
            req.base_currency_code = org.base_currency_code.clone().or(req.base_currency_code);
        }
        let manifest_has_admin = org
            .metadata
            .as_ref()
            .and_then(|metadata| metadata.get("bootstrap_manifest"))
            .and_then(|manifest| manifest.get("admin_user_id"))
            .and_then(serde_json::Value::as_str)
            .is_some();
        if manifest_has_admin
            || (has_admin
                && manifest_status
                    .as_deref()
                    .is_some_and(|status| status != "completed"))
        {
            self.restore_bootstrap_admin(org_id, &org, &mut req).await?;
        }
        let institution_type = InstitutionType::from_str_loose(&req.institution_type);
        let country_profile = orbis_domain::entities::country_profile::CountryProfile::resolve(
            req.country_code.as_deref(),
        );

        // Persist bootstrap progress on the organization itself. This keeps
        // initialization resumable without introducing a second job table and
        // prevents completed policy stages from being re-applied on recovery.
        self.ensure_bootstrap_manifest(org_id, &institution_type, &country_profile)
            .await?;

        // ── Step 4: Initialize organization settings ──────────
        self.run_bootstrap_stage(
            org_id,
            "settings",
            self.initialize_settings(org_id, &institution_type, &country_profile, &req),
        )
        .await?;

        // ── Step 5: Seed system reference currencies ──────────
        self.run_bootstrap_stage(
            org_id,
            "currencies",
            self.seed_system_currencies(org_id, &country_profile, &req),
        )
        .await?;

        // ── Step 6: Initialize Chart of Accounts scaffold ─────
        self.run_bootstrap_stage(
            org_id,
            "chart_of_accounts",
            self.initialize_chart_of_accounts(org_id, &country_profile, &req),
        )
        .await?;

        // ── Step 7: Create system roles ───────────────────────
        self.run_bootstrap_stage(org_id, "roles", self.create_system_roles(org_id))
            .await?;

        // ── Step 8: Create system user groups ─────────────────
        self.run_bootstrap_stage(org_id, "groups", self.create_default_user_groups(org_id))
            .await?;

        // ── Step 9: Provision reporting catalog and templates ─
        self.run_bootstrap_stage(
            org_id,
            "report_catalog",
            self.report_definition_repo.provision_catalog(org_id),
        )
        .await?;
        self.run_bootstrap_stage(
            org_id,
            "templates",
            self.report_template_repo
                .provision_system_templates(org_id, org_id),
        )
        .await?;

        // ── Step 10: Create initial administrator ─────────────
        self.set_bootstrap_stage(org_id, "administrator", "running")
            .await?;
        let (admin_user, _admin_person) = match self.create_administrator(org_id, &req).await {
            Ok(admin) => admin,
            Err(error) => {
                self.set_bootstrap_stage(org_id, "administrator", "failed")
                    .await?;
                return Err(error);
            }
        };
        self.record_bootstrap_admin(org_id, &admin_user).await?;
        self.set_bootstrap_stage(org_id, "administrator", "completed")
            .await?;

        // ── Step 11: Assign admin role ────────────────────────
        self.run_bootstrap_stage(
            org_id,
            "administrator_roles",
            self.assign_admin_role(org_id, admin_user.id),
        )
        .await?;

        // ── Step 12: Verify ───────────────────────────────────
        let verified = self.verify_bootstrap(org_id).await?;
        if !verified {
            self.set_bootstrap_stage(org_id, "verification", "failed")
                .await?;
            return Err(DomainError::Internal(
                "Bootstrap verification detected incomplete state".into(),
            ));
        }
        self.set_bootstrap_stage(org_id, "verification", "completed")
            .await?;
        self.finish_bootstrap_manifest(org_id).await?;

        Ok(BootstrapResult {
            success: true,
            organization_id: org_id,
            organization_name: org.name.clone(),
            organization_slug: org.slug.clone(),
            institution_type: institution_type.as_str().to_string(),
            admin_user_id: admin_user.id,
            admin_email: req.admin_email.clone(),
            setup_required: true, // Onboarding always required after bootstrap
            warnings,
        })
    }

    // ─────────────────────────────────────────────────────────
    // Internal: Validate
    // ─────────────────────────────────────────────────────────

    fn validate_request(&self, req: &BootstrapRequest) -> Result<(), DomainError> {
        if req.organization_name.trim().is_empty() {
            return Err(DomainError::Validation(
                "Organization name is required".into(),
            ));
        }
        if req.admin_first_name.trim().is_empty() {
            return Err(DomainError::Validation(
                "Administrator first name is required".into(),
            ));
        }
        if req.admin_last_name.trim().is_empty() {
            return Err(DomainError::Validation(
                "Administrator last name is required".into(),
            ));
        }
        if req.admin_email.trim().is_empty() {
            return Err(DomainError::Validation(
                "Administrator email is required".into(),
            ));
        }
        if req.admin_password.len() < 8 {
            return Err(DomainError::Validation(
                "Administrator password must be at least 8 characters".into(),
            ));
        }
        if req.timezone.trim().is_empty() {
            return Err(DomainError::Validation("Timezone is required".into()));
        }
        if req.locale.trim().is_empty() {
            return Err(DomainError::Validation("Locale is required".into()));
        }

        // Validate institution type
        let _inst = InstitutionType::from_str_loose(&req.institution_type);

        // Validate email format (basic)
        if !req.admin_email.contains('@') || !req.admin_email.contains('.') {
            return Err(DomainError::Validation(
                "Invalid administrator email format".into(),
            ));
        }

        Ok(())
    }

    async fn ensure_bootstrap_manifest(
        &self,
        org_id: Uuid,
        institution_type: &InstitutionType,
        country_profile: &orbis_domain::entities::country_profile::CountryProfile,
    ) -> Result<(), DomainError> {
        let mut org = self
            .org_repo
            .find_by_id(org_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Organization not found".into()))?;
        let metadata = org.metadata.get_or_insert_with(|| serde_json::json!({}));
        let metadata_object = metadata.as_object_mut().ok_or_else(|| {
            DomainError::Validation("Organization metadata must be a JSON object".into())
        })?;
        metadata_object
            .entry("bootstrap_manifest")
            .or_insert_with(|| {
                serde_json::json!({
                    "version": 1,
                    "configuration_fingerprint": format!(
                        "bootstrap-v2:{}:{}:{}",
                        country_profile.country_code,
                        country_profile.version,
                        institution_type.as_str(),
                    ),
                    "country_profile": {
                        "code": country_profile.country_code,
                        "version": country_profile.version,
                    },
                    "institution_type": institution_type.as_str(),
                    "status": "in_progress",
                    "started_at": Utc::now().to_rfc3339(),
                    "updated_at": Utc::now().to_rfc3339(),
                    "stages": {},
                })
            });
        org.updated_at = Utc::now();
        self.org_repo
            .save(&bootstrap_org_context(org.id), &org)
            .await
    }

    async fn bootstrap_stage_completed(
        &self,
        org_id: Uuid,
        stage: &str,
    ) -> Result<bool, DomainError> {
        let Some(org) = self.org_repo.find_by_id(org_id).await? else {
            return Err(DomainError::NotFound("Organization not found".into()));
        };
        Ok(org
            .metadata
            .as_ref()
            .and_then(|metadata| metadata.get("bootstrap_manifest"))
            .and_then(|manifest| manifest.get("stages"))
            .and_then(|stages| stages.get(stage))
            .and_then(serde_json::Value::as_str)
            == Some("completed"))
    }

    async fn run_bootstrap_stage<T, F>(
        &self,
        org_id: Uuid,
        stage: &str,
        operation: F,
    ) -> Result<(), DomainError>
    where
        F: Future<Output = Result<T, DomainError>>,
    {
        if self.bootstrap_stage_completed(org_id, stage).await? {
            return Ok(());
        }
        self.set_bootstrap_stage(org_id, stage, "running").await?;
        match operation.await {
            Ok(_) => self.set_bootstrap_stage(org_id, stage, "completed").await,
            Err(error) => {
                self.set_bootstrap_stage(org_id, stage, "failed").await?;
                Err(error)
            }
        }
    }

    async fn set_bootstrap_stage(
        &self,
        org_id: Uuid,
        stage: &str,
        status: &str,
    ) -> Result<(), DomainError> {
        let mut org = self
            .org_repo
            .find_by_id(org_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Organization not found".into()))?;
        let metadata = org.metadata.get_or_insert_with(|| serde_json::json!({}));
        let metadata_object = metadata.as_object_mut().ok_or_else(|| {
            DomainError::Validation("Organization metadata must be a JSON object".into())
        })?;
        let manifest = metadata_object
            .entry("bootstrap_manifest")
            .or_insert_with(|| serde_json::json!({"version": 1, "stages": {}}));
        let manifest_object = manifest.as_object_mut().ok_or_else(|| {
            DomainError::Validation("Bootstrap manifest must be a JSON object".into())
        })?;
        manifest_object
            .entry("stages")
            .or_insert_with(|| serde_json::json!({}))
            .as_object_mut()
            .ok_or_else(|| {
                DomainError::Validation("Bootstrap manifest stages must be an object".into())
            })?
            .insert(stage.to_owned(), serde_json::json!(status));
        manifest_object.insert(
            "updated_at".into(),
            serde_json::json!(Utc::now().to_rfc3339()),
        );
        manifest_object.insert("status".into(), serde_json::json!("in_progress"));
        org.updated_at = Utc::now();
        self.org_repo
            .save(&bootstrap_org_context(org.id), &org)
            .await
    }

    async fn finish_bootstrap_manifest(&self, org_id: Uuid) -> Result<(), DomainError> {
        let mut org = self
            .org_repo
            .find_by_id(org_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Organization not found".into()))?;
        let manifest = org
            .metadata
            .as_mut()
            .and_then(|metadata| metadata.get_mut("bootstrap_manifest"))
            .and_then(serde_json::Value::as_object_mut)
            .ok_or_else(|| DomainError::Validation("Bootstrap manifest is missing".into()))?;
        let now = Utc::now().to_rfc3339();
        manifest.insert("status".into(), serde_json::json!("completed"));
        manifest.insert("completed_at".into(), serde_json::json!(now.clone()));
        manifest.insert("updated_at".into(), serde_json::json!(now));
        org.updated_at = Utc::now();
        self.org_repo
            .save(&bootstrap_org_context(org.id), &org)
            .await
    }

    async fn restore_bootstrap_admin(
        &self,
        org_id: Uuid,
        org: &Organization,
        req: &mut BootstrapRequest,
    ) -> Result<(), DomainError> {
        let manifest_admin_id = org
            .metadata
            .as_ref()
            .and_then(|metadata| metadata.get("bootstrap_manifest"))
            .and_then(|manifest| manifest.get("admin_user_id"))
            .and_then(serde_json::Value::as_str)
            .map(Uuid::parse_str)
            .transpose()
            .map_err(|_| {
                DomainError::Validation("Bootstrap administrator reference is invalid".into())
            })?;
        let admin = if let Some(admin_id) = manifest_admin_id {
            self.user_repo.find_by_id(admin_id).await?
        } else {
            self.user_repo.find_by_email(&req.admin_email).await?
        }
        .ok_or_else(|| {
            DomainError::Conflict(
                "Bootstrap is incomplete but its original administrator could not be restored"
                    .into(),
            )
        })?;
        if admin.org_id != org_id || admin.is_deleted {
            return Err(DomainError::Conflict(
                "Bootstrap administrator does not belong to this organization".into(),
            ));
        }
        req.admin_email = admin.email.ok_or_else(|| {
            DomainError::Conflict("Bootstrap administrator has no email address".into())
        })?;
        Ok(())
    }

    async fn record_bootstrap_admin(&self, org_id: Uuid, admin: &User) -> Result<(), DomainError> {
        let mut org = self
            .org_repo
            .find_by_id(org_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Organization not found".into()))?;
        let manifest = org
            .metadata
            .as_mut()
            .and_then(|metadata| metadata.get_mut("bootstrap_manifest"))
            .and_then(serde_json::Value::as_object_mut)
            .ok_or_else(|| DomainError::Validation("Bootstrap manifest is missing".into()))?;
        let person = self
            .person_repo
            .find_by_id(admin.person_id)
            .await
            .ok()
            .flatten();
        manifest.insert("admin_user_id".into(), serde_json::json!(admin.id));
        if let Some(full_name) = person
            .as_ref()
            .map(|p| p.full_name())
            .filter(|n| !n.trim().is_empty())
        {
            manifest.insert("admin_name".into(), serde_json::json!(full_name));
        }
        manifest.insert(
            "admin_email".into(),
            serde_json::json!(admin.email.as_deref().unwrap_or_default()),
        );
        if let Some(phone) = admin
            .phone
            .as_deref()
            .or_else(|| person.as_ref().and_then(|p| p.phone.as_deref()))
            .filter(|p| !p.trim().is_empty())
        {
            manifest.insert("admin_phone".into(), serde_json::json!(phone));
        }
        manifest.insert(
            "updated_at".into(),
            serde_json::json!(Utc::now().to_rfc3339()),
        );
        org.updated_at = Utc::now();
        self.org_repo
            .save(&bootstrap_org_context(org.id), &org)
            .await
    }

    // ─────────────────────────────────────────────────────────
    // Internal: Create Organization
    // ─────────────────────────────────────────────────────────

    async fn create_organization(
        &self,
        req: &BootstrapRequest,
    ) -> Result<Organization, DomainError> {
        // Automatically determine base slug from request, English name, or Arabic name
        let mut target_slug = req
            .organization_slug
            .as_deref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| slugify_string(s))
            .unwrap_or_else(|| {
                generate_smart_slug(&req.organization_name, req.organization_name_ar.as_deref())
            });

        if target_slug.is_empty() {
            target_slug = "institution".to_string();
        }

        // Auto-resolve collisions by appending counter if needed
        let mut final_slug = target_slug.clone();
        let mut counter = 1;
        while self.org_repo.find_by_slug(&final_slug).await?.is_some() {
            counter += 1;
            final_slug = format!("{}-{}", target_slug, counter);
        }

        let country_profile = orbis_domain::entities::country_profile::CountryProfile::resolve(
            req.country_code.as_deref(),
        );
        let institution_type = InstitutionType::from_str_loose(&req.institution_type);
        let now = Utc::now();

        let effective_tz = if req.timezone.trim().is_empty() {
            country_profile.default_timezone.clone()
        } else {
            req.timezone.clone()
        };
        let effective_locale = if req.locale.trim().is_empty() {
            country_profile.default_locale.clone()
        } else {
            req.locale.clone()
        };

        let mut org = Organization::new(
            req.organization_name.clone(),
            final_slug.clone(),
            effective_tz,
            effective_locale,
        )?;
        org.institution_type = institution_type.as_str().to_string();

        // Apply optional fields from bootstrap request
        org.name_ar = req.organization_name_ar.clone();
        let auto_code = req
            .organization_code
            .as_deref()
            .map(|c| c.trim())
            .filter(|c| !c.is_empty())
            .map(|c| c.to_uppercase())
            .unwrap_or_else(|| {
                let prefix: String = final_slug
                    .split('-')
                    .filter_map(|w| w.chars().next())
                    .take(4)
                    .collect::<String>()
                    .to_uppercase();
                if prefix.len() >= 2 {
                    format!("{}-01", prefix)
                } else {
                    format!(
                        "{}-01",
                        final_slug
                            .chars()
                            .take(3)
                            .collect::<String>()
                            .to_uppercase()
                    )
                }
            });
        org.code = Some(auto_code);
        org.date_format = req
            .date_format
            .clone()
            .or_else(|| Some(country_profile.default_date_format().to_string()));
        org.format_locale = req.format_locale.clone();
        org.time_format = req.time_format.clone();
        org.is_hijri_enabled = req
            .is_hijri_enabled
            .unwrap_or_else(|| country_profile.recommends_hijri());
        org.base_currency_code = req
            .base_currency_code
            .clone()
            .or_else(|| Some(country_profile.default_currency.clone()));
        org.primary_color = req.primary_color.clone().or(Some("#4f46e5".to_string()));
        org.is_verified = true; // Bootstrap-created org is verified

        let resolved_ministry = req.ministry_name.clone().or_else(|| {
            country_profile
                .authority_for(institution_type.as_str())
                .map(|a| a.ministry_name_ar.clone())
        });
        let resolved_country_name = req
            .country_name
            .clone()
            .unwrap_or_else(|| country_profile.name.clone());

        org.metadata = Some(serde_json::json!({
            "institution_type": institution_type.as_str(),
            "educational_track": req.educational_track,
            "organization_size": req.organization_size,
            "country_code": country_profile.country_code,
            "country_name": resolved_country_name,
            "country_name_ar": country_profile.name_ar,
            "country_profile_version": country_profile.version,
            "country_profile_metadata": country_profile.metadata,
            "ministry_name": resolved_ministry,
            "region_name": req.region_name,
            "city": req.city,
            "phone": req.phone,
            "website": req.website,
            "tax_id": req.tax_id,
            "license_number": req.license_number,
            "mulverse_node_id": req.mulverse_node_id.clone().unwrap_or_else(|| Uuid::new_v4().to_string()),
            "ecosystem": "Mulverse",
            "bootstrapped_at": now.to_rfc3339(),
            "bootstrap_version": "2.0",
        }));
        org.created_at = now;
        org.updated_at = now;

        self.org_repo
            .save(&bootstrap_org_context(org.id), &org)
            .await?;

        Ok(org)
    }

    // ─────────────────────────────────────────────────────────
    // Internal: Initialize Settings
    // ─────────────────────────────────────────────────────────

    async fn initialize_settings(
        &self,
        org_id: Uuid,
        institution_type: &InstitutionType,
        country_profile: &orbis_domain::entities::country_profile::CountryProfile,
        req: &BootstrapRequest,
    ) -> Result<(), DomainError> {
        let mut settings = OrganizationSettings::default();
        let blueprint = InstitutionBlueprintConfig::from_institution_type_and_profile(
            institution_type,
            country_profile,
        );
        blueprint.apply_to_settings(&mut settings);
        let mut entity_profile =
            orbis_domain::entities::entity_profile::EntityProfile::for_institution_type(
                institution_type.as_str(),
            );
        entity_profile.country_code = Some(country_profile.country_code.clone());
        entity_profile.country_profile_version = Some(country_profile.version.max(1) as u32);
        entity_profile.calculation_plan = if *institution_type == InstitutionType::General {
            None
        } else {
            Some(blueprint.calculation_plan()?)
        };
        entity_profile.grading.grading_system = blueprint.grading_system.clone();
        entity_profile.grading.gpa_enabled = blueprint.grading_system == "gpa";
        entity_profile.policy.passing_threshold_percentage = blueprint.passing_threshold_percentage;
        entity_profile.policy.honors_threshold_percentage = blueprint.honors_threshold_percentage;
        entity_profile.policy.minimum_final_exam_score = blueprint.minimum_final_exam_score;
        entity_profile.policy.minimum_final_exam_percentage =
            blueprint.minimum_final_exam_percentage;
        entity_profile
            .policy
            .max_failed_subjects_for_conditional_pass =
            blueprint.max_failed_subjects_for_conditional_pass;
        entity_profile.policy.min_attendance_rate = blueprint.min_attendance_rate;
        entity_profile.policy.ranking_scope = blueprint.ranking_scope;
        entity_profile.policy.tie_policy = blueprint.tie_policy;
        entity_profile.policy.rounding_mode = blueprint.rounding_mode;
        entity_profile.policy.decimal_places = blueprint.decimal_places;
        entity_profile.policy.grade_bands = settings.academic.grade_bands.clone();
        entity_profile.policy.subject_overrides = blueprint.subject_overrides.clone();
        settings.apply_entity_profile(entity_profile);

        // Apply country- & institution-specific Day-1 operational defaults
        // (registration rules, student sorting, academic/enrollment flags, finance,
        // notifications, autopilot, and workflow policies).
        country_profile.apply_operational_defaults(
            &mut settings,
            institution_type.as_str(),
            req.base_currency_code.as_deref(),
        );

        self.settings_repo
            .save_settings(&bootstrap_org_context(org_id), org_id, &settings)
            .await?;
        Ok(())
    }

    // ─────────────────────────────────────────────────────────
    // Internal: Seed System Currencies
    // ─────────────────────────────────────────────────────────

    /// Seed reference currencies used by the setup region catalog.
    async fn seed_system_currencies(
        &self,
        org_id: Uuid,
        country_profile: &orbis_domain::entities::country_profile::CountryProfile,
        req: &BootstrapRequest,
    ) -> Result<(), DomainError> {
        let now = Utc::now();
        let base_code = req
            .base_currency_code
            .as_deref()
            .unwrap_or(&country_profile.default_currency)
            .to_uppercase();

        let standard_currencies = [
            ("SAR", "Saudi Riyal", Some("ريال سعودي"), "ر.س", "after", 2),
            ("USD", "US Dollar", Some("دولار أمريكي"), "$", "before", 2),
            ("AED", "UAE Dirham", Some("درهم إماراتي"), "د.إ", "after", 2),
            ("YER", "Yemeni Rial", Some("ريال يمني"), "ر.ي", "after", 2),
            ("EUR", "Euro", Some("يورو"), "€", "after", 2),
            (
                "GBP",
                "British Pound",
                Some("جنيه إسترليني"),
                "£",
                "before",
                2,
            ),
            (
                "KWD",
                "Kuwaiti Dinar",
                Some("دينار كويتي"),
                "د.ك",
                "after",
                3,
            ),
            (
                "BHD",
                "Bahraini Dinar",
                Some("دينار بحريني"),
                "د.ب",
                "after",
                3,
            ),
            ("QAR", "Qatari Riyal", Some("ريال قطري"), "ر.ق", "after", 2),
            ("OMR", "Omani Rial", Some("ريال عماني"), "ر.ع", "after", 3),
            (
                "EGP",
                "Egyptian Pound",
                Some("جنيه مصري"),
                "ج.م",
                "after",
                2,
            ),
            (
                "JOD",
                "Jordanian Dinar",
                Some("دينار أردني"),
                "د.أ",
                "after",
                3,
            ),
            ("IQD", "Iraqi Dinar", Some("دينار عراقي"), "د.ع", "after", 3),
        ];

        for (code, name, name_ar, symbol, pos, dec) in standard_currencies {
            let is_base = code == base_code;
            let currency = Currency {
                code: code.to_string(),
                org_id,
                name: name.to_string(),
                name_ar: name_ar.map(|s| s.to_string()),
                symbol: symbol.to_string(),
                symbol_position: pos.to_string(),
                decimal_places: dec,
                is_base,
                is_active: true,
                updated_at: now,
            };
            self.currency_repo.save(&currency).await?;
        }

        Ok(())
    }

    // ─────────────────────────────────────────────────────────
    // Internal: Initialize Chart of Accounts
    // ─────────────────────────────────────────────────────────

    /// Initialize standard double-entry Chart of Accounts scaffold from institution blueprint.
    async fn initialize_chart_of_accounts(
        &self,
        org_id: Uuid,
        country_profile: &orbis_domain::entities::country_profile::CountryProfile,
        req: &BootstrapRequest,
    ) -> Result<(), DomainError> {
        let ctx = crate::context::RequestContext {
            tenant_id: org_id,
            actor: orbis_domain::iam::actor::Actor::System,
            request_id: format!("bootstrap:{org_id}:chart_of_accounts"),
            source: crate::context::ActionSource::System,
            org_unit_path: None,
        };
        let currency_code = req
            .base_currency_code
            .clone()
            .unwrap_or_else(|| country_profile.default_currency.clone());

        let accounts =
            match CoaBlueprintLoader::parse_accounts(org_id, &currency_code, &req.institution_type)
            {
                Ok(accs) => accs,
                Err(e) => {
                    tracing::error!(
                        "Failed to parse COA blueprint for {}: {}",
                        req.institution_type,
                        e
                    );
                    return Err(DomainError::Internal(format!(
                        "Failed to parse COA blueprint: {}",
                        e
                    )));
                }
            };

        let mut persisted_ids = std::collections::HashMap::new();
        for mut account in accounts {
            let blueprint_id = account.id;
            if let Some(existing) = self
                .account_repo
                .find_by_code(org_id, &account.code)
                .await?
            {
                persisted_ids.insert(blueprint_id, existing.id);
                continue;
            }
            if let Some(parent_id) = account.parent_id {
                account.parent_id = Some(*persisted_ids.get(&parent_id).ok_or_else(|| {
                    DomainError::Internal("Chart of accounts parent is missing".into())
                })?);
            }
            self.account_repo.save(&ctx, &account).await?;
            persisted_ids.insert(blueprint_id, account.id);
        }

        // Seed Inter-Branch Clearing Control account (1109) if absent
        if self
            .account_repo
            .find_by_code(org_id, "1109")
            .await?
            .is_none()
        {
            let now = Utc::now();
            let clearing_ctrl = orbis_domain::entities::account::Account {
                id: Uuid::new_v4(),
                org_id,
                code: "1109".into(),
                name: "Inter-Branch Clearing".into(),
                name_ar: Some("جاري الفروع".into()),
                account_type: orbis_domain::entities::account::AccountType::Asset,
                sub_type: Some("branch_clearing".into()),
                parent_id: None,
                path: "/1109/".into(),
                depth: 1,
                currency_code: None,
                allow_multi_currency: true,
                org_unit_id: None,
                entity_type: None,
                entity_id: None,
                is_control_account: true,
                is_system_account: true,
                is_active: true,
                balances: serde_json::json!({}),
                created_by: None,
                updated_by: None,
                version: 1,
                created_at: now,
                updated_at: now,
            };
            self.account_repo.save(&ctx, &clearing_ctrl).await?;
        }

        // Seed default Cost Center (CC-001) if repository is configured
        if let Some(ref cc_repo) = self.cost_center_repo {
            if cc_repo.find_by_code(org_id, "CC-001").await?.is_none() {
                let now = Utc::now();
                let cc_id = Uuid::new_v4();
                let cc = orbis_domain::entities::cost_center::CostCenter {
                    id: cc_id,
                    org_id,
                    parent_id: None,
                    path: orbis_domain::entities::cost_center::CostCenter::root_path(cc_id),
                    depth: 0,
                    code: "CC-001".into(),
                    name: "General Administration".into(),
                    name_ar: Some("الإدارة العامة".into()),
                    center_type: "general".into(),
                    org_unit_id: None,
                    is_active: true,
                    created_by: None,
                    updated_by: None,
                    created_at: now,
                    updated_at: now,
                };
                cc_repo.save(&ctx, &cc).await?;
            }
        }

        Ok(())
    }

    // ─────────────────────────────────────────────────────────
    // Internal: Create System Roles
    // ─────────────────────────────────────────────────────────

    /// Create the required system roles for the organization.
    /// Idempotent — skips roles that already exist.
    async fn create_system_roles(&self, org_id: Uuid) -> Result<(), DomainError> {
        let now = Utc::now();
        let principal_exists = self
            .role_repo
            .find_by_id(org_id, "principal")
            .await?
            .is_some();

        let system_roles = vec![
            ("super_admin", "Super Administrator", Some("مدير النظام")),
            (
                "org_admin",
                "Organization Administrator",
                Some("مدير المؤسسة"),
            ),
            ("principal", "Principal", Some("المدير")),
            ("teacher", "Teacher", Some("معلم")),
            ("guardian", "Guardian", Some("ولي أمر")),
            ("student", "Student", Some("طالب")),
            ("accountant", "Accountant", Some("محاسب")),
            ("registrar", "Registrar", Some("أمين القبول والتسجيل")),
        ];

        for (role_id, name, name_ar) in system_roles {
            let role = Role {
                id: role_id.to_string(),
                org_id,
                name: name.to_string(),
                name_ar: name_ar.map(|s| s.to_string()),
                is_system: true,
                created_at: now,
                updated_at: now,
            };

            self.role_repo.save_role(&role).await?;
        }

        // Create admin permissions for super_admin and org_admin roles
        self.create_admin_permissions(org_id, "super_admin").await?;
        self.create_admin_permissions(org_id, "org_admin").await?;
        if !principal_exists {
            let principal_permissions = ["read", "write", "approve"].map(|action| RolePermission {
                id: Uuid::new_v4(),
                role_id: "principal".into(),
                org_id,
                resource: "workflow".into(),
                action: action.into(),
                condition: None,
                created_at: now,
            });
            self.role_repo
                .save_role_permissions(org_id, "principal", &principal_permissions)
                .await?;
        }
        Ok(())
    }

    async fn create_default_user_groups(&self, org_id: Uuid) -> Result<(), DomainError> {
        let now = Utc::now();
        let groups = [
            (
                "Organization Administrators",
                "مديرو المؤسسة",
                "org_admin",
                vec![],
            ),
            (
                "Principals",
                "المديرون",
                "principal",
                vec![
                    "organization:read",
                    "period:read",
                    "period:write",
                    "period:activate",
                    "org_unit:read",
                    "section:read",
                    "section:write",
                    "subject:read",
                    "subject:write",
                    "schedule:read",
                    "schedule:write",
                    "schedule_substitution:read",
                    "schedule_substitution:write",
                    "assessment:read",
                    "assessment:write",
                    "grade:read",
                    "grade:write",
                    "grade:approve",
                    "grade:entry_manage",
                    "grade:analytics",
                    "grade:report",
                    "student:read",
                    "student:create",
                    "student:update",
                    "student:write",
                    "guardian:read",
                    "guardian:write",
                    "enrollment:read",
                    "enrollment:write",
                    "enrollment:promote",
                    "enrollment:transfer",
                    "workflow:read",
                    "workflow:write",
                    "workflow:approve",
                    "attendance:read",
                    "attendance:write",
                    "attendance:analytics",
                    "attendance:report",
                    "behavior:read",
                    "behavior:write",
                    "document:read",
                    "document:write",
                    "template:read",
                    "template:write",
                    "template:publish",
                    "template:import",
                    "template:export",
                    "template:generate_single",
                    "template:generate_batch",
                    "template:generate_download",
                    "report:read",
                    "finance:read",
                    "finance:report",
                    "exam_session:read",
                    "exam_session:write",
                    "seating_number:read",
                    "secret_number:read",
                    "exam_hall:read",
                    "exam_hall:write",
                    "proctor:read",
                    "proctor:assign",
                    "student_order:read",
                    "exam_schedule:read",
                    "exam_schedule:write",
                    "notification:read",
                    "notification:write",
                    "dashboard:read",
                    "audit:read",
                    "data:import",
                    "data:export",
                    "promotion:read",
                    "promotion:write",
                    "promotion:execute",
                    "employee:read",
                    "employee:write",
                    "employee:create",
                    "employee:update",
                    "employee:report",
                    "group:read",
                    "live:session:read",
                    "live:session:manage",
                    "live:session:join",
                    "live:session:observe",
                    "lms:course:read",
                    "lms:course:write",
                    "lms:course:observe",
                    "lms:grade:write",
                    "lms:discussion:write",
                    "lms:analytics:read",
                ],
            ),
            (
                "Teachers",
                "المعلمون",
                "teacher",
                vec![
                    "section:read",
                    "subject:read",
                    "schedule:read",
                    "assessment:read",
                    "grade:read",
                    "grade:write",
                    "grade:entry_manage",
                    "student:read",
                    "enrollment:read",
                    "attendance:read",
                    "attendance:write",
                    "behavior:read",
                    "behavior:write",
                    "document:read",
                    "exam_session:read",
                    "seating_number:read",
                    "secret_number:read",
                    "exam_hall:read",
                    "proctor:read",
                    "exam_schedule:read",
                    "notification:read",
                    "dashboard:read",
                    "live:session:read",
                    "live:session:manage",
                    "live:session:join",
                    "lms:course:read",
                    "lms:course:write",
                    "lms:grade:write",
                    "lms:discussion:write",
                    "lms:analytics:read",
                ],
            ),
            (
                "Accountants",
                "المحاسبون",
                "accountant",
                vec![
                    "finance:read",
                    "finance:write",
                    "finance:payment",
                    "finance:report",
                    "finance:period_close",
                    "finance:reverse",
                    "payroll:read",
                    "payroll:write",
                    "student:read",
                    "enrollment:read",
                    "template:read",
                    "template:generate_single",
                    "template:generate_download",
                    "report:read",
                    "data:export",
                    "dashboard:read",
                    "notification:read",
                ],
            ),
            (
                "Staff",
                "الموظفون",
                "staff",
                vec![
                    "section:read",
                    "subject:read",
                    "schedule:read",
                    "attendance:read",
                    "document:read",
                    "notification:read",
                    "dashboard:read",
                    "live:session:read",
                    "live:session:manage",
                    "live:session:join",
                    "lms:course:read",
                    "lms:course:write",
                    "lms:grade:write",
                    "lms:discussion:write",
                    "lms:analytics:read",
                ],
            ),
            (
                "Registrars",
                "موظفو القبول والتسجيل",
                "registrar",
                vec![
                    "period:read",
                    "section:read",
                    "subject:read",
                    "student:read",
                    "student:create",
                    "student:update",
                    "guardian:read",
                    "guardian:write",
                    "enrollment:read",
                    "enrollment:write",
                    "enrollment:promote",
                    "enrollment:transfer",
                    "document:read",
                    "document:write",
                    "template:read",
                    "template:import",
                    "template:export",
                    "template:generate_single",
                    "template:generate_download",
                    "report:read",
                    "data:import",
                    "data:export",
                    "notification:read",
                    "dashboard:read",
                    "live:session:read",
                    "live:session:manage",
                    "live:session:join",
                    "lms:course:read",
                    "lms:course:write",
                    "lms:grade:write",
                    "lms:discussion:write",
                    "lms:analytics:read",
                ],
            ),
            (
                "Guardians",
                "أولياء الأمور",
                "guardian",
                vec!["dashboard:read", "notification:read"],
            ),
            (
                "Students",
                "الطلاب",
                "student",
                vec!["dashboard:read", "notification:read"],
            ),
        ];

        for (name, name_ar, role_id, configured_permissions) in groups {
            let existing = self.group_repo.find_by_name(org_id, name).await?;
            let mut group = if let Some(group) = existing {
                if !group.is_system {
                    return Err(DomainError::Conflict(format!(
                        "A non-system group already uses the reserved default name '{}'",
                        name
                    )));
                }
                group
            } else {
                Group {
                    id: Uuid::new_v4(),
                    org_id,
                    name: name.to_string(),
                    name_ar: Some(name_ar.to_string()),
                    description: Some(format!("Default permissions for the {} role", role_id)),
                    is_system: true,
                    status: "active".to_string(),
                    created_by: None,
                    updated_by: None,
                    created_at: now,
                    updated_at: now,
                }
            };

            group.name_ar = Some(name_ar.to_string());
            group.description = Some(format!(
                "System-managed default permission group for {}",
                role_id
            ));
            group.status = "active".to_string();
            group.updated_at = now;
            let permissions: Vec<String> = if role_id == "org_admin" {
                default_org_admin_group_permissions()
            } else {
                configured_permissions
                    .into_iter()
                    .map(str::to_string)
                    .collect()
            };
            self.group_repo
                .save_with_permissions(&bootstrap_org_context(org_id), &group, Some(&permissions))
                .await?;
        }

        Ok(())
    }

    /// Assign all permissions to an admin role.
    /// Idempotent — replaces existing permissions.
    async fn create_admin_permissions(
        &self,
        org_id: Uuid,
        role_id: &str,
    ) -> Result<(), DomainError> {
        let now = Utc::now();

        let mut perms = Vec::new();
        for (resource, action) in all_admin_permission_pairs() {
            perms.push(RolePermission {
                id: Uuid::new_v4(),
                role_id: role_id.to_string(),
                org_id,
                resource: resource.to_string(),
                action: action.to_string(),
                condition: None,
                created_at: now,
            });
        }

        self.role_repo
            .save_role_permissions(org_id, role_id, &perms)
            .await?;

        Ok(())
    }

    // ─────────────────────────────────────────────────────────
    // Internal: Create Administrator
    // ─────────────────────────────────────────────────────────

    async fn create_administrator(
        &self,
        org_id: Uuid,
        req: &BootstrapRequest,
    ) -> Result<(User, Person), DomainError> {
        // Check if admin email already exists (idempotency)
        if let Some(existing_user) = self.user_repo.find_by_email(&req.admin_email).await? {
            if existing_user.org_id != org_id || existing_user.is_deleted {
                return Err(DomainError::Conflict(
                    "Administrator email is already associated with another organization or a deleted account".into(),
                ));
            }
            // Admin already exists — return existing (recovery scenario)
            let person = self
                .person_repo
                .find_by_id(existing_user.person_id)
                .await?
                .ok_or_else(|| {
                    DomainError::Internal("Admin user exists but person record missing".into())
                })?;
            return Ok((existing_user, person));
        }

        let now = Utc::now();
        let person_id = Uuid::new_v4();
        let user_id = Uuid::new_v4();

        // Create Person record
        let person = Person {
            id: person_id,
            org_id: Some(org_id),
            first_name: req.admin_first_name.clone(),
            middle_name: None,
            last_name: req.admin_last_name.clone(),
            first_name_ar: req.admin_first_name_ar.clone(),
            middle_name_ar: None,
            last_name_ar: req.admin_last_name_ar.clone(),
            display_name: None,
            national_id: None,
            passport_number: None,
            gender: None,
            birth_date: None,
            place_of_birth: None,
            nationality: None,
            blood_type: None,
            marital_status: None,
            medical_notes: None,
            special_needs_notes: None,
            phone: req.admin_phone.clone(),
            email: Some(req.admin_email.clone()),
            address: None,
            avatar_url: None,
            created_at: now,
            updated_at: now,
        };
        self.person_repo.save(&person).await?;

        // Hash password
        let password_hash = self.password_hasher.hash(&req.admin_password).await?;

        // Create User record
        let user = User {
            id: user_id,
            person_id,
            org_id,
            email: Some(req.admin_email.clone()),
            is_email_verified: true, // Bootstrap admin is pre-verified
            phone: req.admin_phone.clone(),
            is_phone_verified: false,
            password_hash: Some(password_hash),
            is_mfa_enabled: false,
            status: "active".to_string(),
            login_count: 0,
            failed_login_attempts: 0,
            locked_until: None,
            is_deleted: false,
            created_by: None, // System-created
            updated_by: None,
            created_at: now,
            updated_at: now,
        };
        self.user_repo.save(&user).await?;

        // Create UserIdentity for password authentication
        let identity = UserIdentity {
            id: Uuid::new_v4(),
            user_id,
            provider: IdentityProvider::Password,
            provider_user_id: req.admin_email.clone(),
            email: Some(req.admin_email.clone()),
            is_primary: true,
            profile_data: None,
            connected_at: now,
            last_used_at: None,
        };
        self.user_identity_repo.save(&identity).await?;

        Ok((user, person))
    }

    // ─────────────────────────────────────────────────────────
    // Internal: Assign Admin Role
    // ─────────────────────────────────────────────────────────

    async fn assign_admin_role(&self, org_id: Uuid, user_id: Uuid) -> Result<(), DomainError> {
        let now = Utc::now();

        // Assign super_admin role
        let assignment = UserRoleAssignment {
            id: Uuid::new_v4(),
            user_id,
            role_id: "super_admin".to_string(),
            org_id,
            scope_type: "organization".to_string(),
            scope_id: None,
            assigned_by: Some("system:bootstrap".to_string()),
            created_at: now,
        };
        self.role_repo.assign_role(&assignment).await?;

        // Also assign org_admin role
        let org_admin = UserRoleAssignment {
            id: Uuid::new_v4(),
            user_id,
            role_id: "org_admin".to_string(),
            org_id,
            scope_type: "organization".to_string(),
            scope_id: None,
            assigned_by: Some("system:bootstrap".to_string()),
            created_at: now,
        };
        self.role_repo.assign_role(&org_admin).await?;

        Ok(())
    }

    // ─────────────────────────────────────────────────────────
    // Internal: Verify
    // ─────────────────────────────────────────────────────────

    /// Verify that bootstrap created everything required.
    async fn verify_bootstrap(&self, org_id: Uuid) -> Result<bool, DomainError> {
        let has_org = self.org_repo.find_by_id(org_id).await?.is_some();
        let has_admin = self.system_repo.has_admin().await?;

        // Verify settings exist
        let settings = self.settings_repo.get_settings(org_id).await;
        let has_settings = settings.is_ok();

        // Verify at least one role exists
        let role_count = self.role_repo.count_by_org(org_id).await?;

        Ok(has_org && has_admin && has_settings && role_count > 0)
    }
}

// ═══════════════════════════════════════════════════════════════
// Smart Transliteration & Slugification Helpers
// ═══════════════════════════════════════════════════════════════

/// Transliterates Arabic and English text to a clean URL-safe slug.
pub fn generate_smart_slug(input_en: &str, input_ar: Option<&str>) -> String {
    let base_text = if !input_en.trim().is_empty() {
        input_en.trim().to_string()
    } else if let Some(ar) = input_ar {
        transliterate_arabic(ar)
    } else {
        String::new()
    };

    if base_text.is_empty() {
        return "organization".to_string();
    }

    slugify_string(&base_text)
}

/// Slugify a string into lowercase kebab-case.
pub fn slugify_string(text: &str) -> String {
    let mut result = String::new();
    let mut last_was_dash = false;

    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            result.push(c.to_ascii_lowercase());
            last_was_dash = false;
        } else if c == ' ' || c == '-' || c == '_' || c == '.' || c == '/' {
            if !last_was_dash && !result.is_empty() {
                result.push('-');
                last_was_dash = true;
            }
        }
    }

    while result.ends_with('-') {
        result.pop();
    }

    if result.is_empty() {
        "institution".to_string()
    } else {
        result
    }
}

/// Convert Arabic text into clean English phonetic words.
pub fn transliterate_arabic(text: &str) -> String {
    let mut cleaned = text.to_string();

    let replacements = [
        ("مدارس", "madaris"),
        ("مدرسة", "school"),
        ("أكاديمية", "academy"),
        ("اكاديمية", "academy"),
        ("جامعة", "university"),
        ("كلية", "college"),
        ("معهد", "institute"),
        ("مركز", "center"),
        ("الأهلية", "al-ahliya"),
        ("الاهلية", "al-ahliya"),
        ("العالمية", "international"),
        ("الدولية", "international"),
        ("النموذجية", "model"),
        ("الخاصة", "private"),
        ("المستقبل", "future"),
        ("النور", "al-noor"),
        ("الرواد", "al-ruwwad"),
        ("البيان", "al-bayan"),
        ("المجد", "al-majd"),
        ("الإبداع", "al-ibda"),
        ("التميز", "al-tamayuz"),
        ("الأندلس", "al-andalus"),
        ("النهضة", "al-nahda"),
        ("الأمل", "al-amal"),
        ("الريادة", "al-riyadah"),
        ("الفضيلة", "al-fadeela"),
        ("الصفوة", "al-safwa"),
        ("الحكمة", "al-hikma"),
        ("الفرقان", "al-furqan"),
        ("الرياض", "riyadh"),
        ("جدة", "jeddah"),
        ("عدن", "aden"),
        ("صنعاء", "sanaa"),
        ("دبي", "dubai"),
        ("القاهرة", "cairo"),
    ];

    for (ar_word, en_word) in replacements {
        cleaned = cleaned.replace(ar_word, &format!(" {} ", en_word));
    }

    let mut out = String::new();
    for c in cleaned.chars() {
        match c {
            'ا' | 'أ' | 'إ' | 'آ' | 'ء' | 'ئ' | 'ؤ' => out.push('a'),
            'ب' => out.push('b'),
            'ت' | 'ة' => out.push('t'),
            'ث' => out.push_str("th"),
            'ج' => out.push('j'),
            'ح' => out.push('h'),
            'خ' => out.push_str("kh"),
            'د' => out.push('d'),
            'ذ' => out.push_str("dh"),
            'ر' => out.push('r'),
            'ز' => out.push('z'),
            'س' => out.push('s'),
            'ش' => out.push_str("sh"),
            'ص' => out.push('s'),
            'ض' => out.push('d'),
            'ط' => out.push('t'),
            'ظ' => out.push('z'),
            'ع' => out.push('a'),
            'غ' => out.push_str("gh"),
            'ف' => out.push('f'),
            'ق' => out.push('q'),
            'ك' => out.push('k'),
            'ل' => out.push('l'),
            'م' => out.push('m'),
            'ن' => out.push('n'),
            'ه' => out.push('h'),
            'و' => out.push('w'),
            'ي' | 'ى' => out.push('y'),
            '٠' => out.push('0'),
            '١' => out.push('1'),
            '٢' => out.push('2'),
            '٣' => out.push('3'),
            '٤' => out.push('4'),
            '٥' => out.push('5'),
            '٦' => out.push('6'),
            '٧' => out.push('7'),
            '٨' => out.push('8'),
            '٩' => out.push('9'),
            'َ' | 'ً' | 'ُ' | 'ٌ' | 'ِ' | 'ٍ' | 'ْ' | 'ّ' => {}
            other => out.push(other),
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::{InstitutionBlueprintConfig, default_org_admin_group_permissions};
    use orbis_domain::entities::organization::InstitutionType;
    use orbis_domain::entities::settings::OrganizationSettings;

    #[test]
    fn default_admin_group_excludes_system_bypass() {
        let permissions = default_org_admin_group_permissions();

        assert!(permissions.contains(&"group:assign".to_string()));
        assert!(permissions.contains(&"finance:payment".to_string()));
        assert!(!permissions.contains(&"system:autopilot".to_string()));
    }

    #[test]
    fn bootstrap_blueprints_create_valid_academic_policies() {
        for institution_type in [
            InstitutionType::School,
            InstitutionType::University,
            InstitutionType::Institute,
        ] {
            let mut settings = OrganizationSettings::default();
            InstitutionBlueprintConfig::from_institution_type(&institution_type)
                .apply_to_settings(&mut settings);

            assert!(settings.academic.outcome_policy.is_some());
            assert!(!settings.academic.grade_bands.is_empty());
        }
    }
}
