use chrono::{Datelike, Utc};
use rust_decimal::Decimal;
use uuid::Uuid;

use super::super::academic_period::{PeriodKind, PeriodType};
use super::generic::{default_subjects_for, subj};
use super::{
    CountryCalendarTemplate, CountryGradingPolicy, CountryProfile, EducationLevel, EducationStage,
    RegulatoryAuthority, SupplementaryPeriodDef, standard_arab_grade_bands,
};

/// Compute the approximate current Hijri year from a Gregorian year (for default UI/onboarding).
pub fn current_hijri_year() -> i32 {
    let g_year = Utc::now().year();
    ((g_year as f64 - 622.0) * 33.0 / 32.0).round() as i32
}

fn level(code: &str, name: &str, name_ar: &str, order: u32, track: Option<&str>) -> EducationLevel {
    EducationLevel {
        code: code.to_string(),
        name: name.to_string(),
        name_ar: name_ar.to_string(),
        order,
        track: track.map(str::to_string),
    }
}

/// Official Republic of Yemen (YE) educational, regulatory, and certificate profile.
pub fn build() -> CountryProfile {
    let basic_levels = vec![
        level("G01", "First Grade Basic", "الصف الأول الأساسي", 1, None),
        level("G02", "Second Grade Basic", "الصف الثاني الأساسي", 2, None),
        level("G03", "Third Grade Basic", "الصف الثالث الأساسي", 3, None),
        level("G04", "Fourth Grade Basic", "الصف الرابع الأساسي", 4, None),
        level("G05", "Fifth Grade Basic", "الصف الخامس الأساسي", 5, None),
        level("G06", "Sixth Grade Basic", "الصف السادس الأساسي", 6, None),
        level("G07", "Seventh Grade Basic", "الصف السابع الأساسي", 7, None),
        level("G08", "Eighth Grade Basic", "الصف الثامن الأساسي", 8, None),
        level(
            "G09",
            "Ninth Grade Basic",
            "الصف التاسع الأساسي (الشهادة الأساسية)",
            9,
            None,
        ),
    ];

    let secondary_levels = vec![
        level(
            "G10",
            "First Secondary (General)",
            "الصف الأول الثانوي (عام)",
            10,
            Some("general"),
        ),
        level(
            "G11_SCI",
            "Second Secondary (Scientific)",
            "الصف الثاني الثانوي (علمي)",
            11,
            Some("scientific"),
        ),
        level(
            "G11_LIT",
            "Second Secondary (Literary)",
            "الصف الثاني الثانوي (أدبي)",
            12,
            Some("literary"),
        ),
        level(
            "G12_SCI",
            "Third Secondary (Scientific)",
            "الصف الثالث الثانوي (علمي - الشهادة الثانوية)",
            13,
            Some("scientific"),
        ),
        level(
            "G12_LIT",
            "Third Secondary (Literary)",
            "الصف الثالث الثانوي (أدبي - الشهادة الثانوية)",
            14,
            Some("literary"),
        ),
    ];

    let higher_ed_levels = vec![
        level(
            "UG_Y1",
            "First Academic Year",
            "السنة الجامعية الأولى",
            1,
            None,
        ),
        level(
            "UG_Y2",
            "Second Academic Year",
            "السنة الجامعية الثانية",
            2,
            None,
        ),
        level(
            "UG_Y3",
            "Third Academic Year",
            "السنة الجامعية الثالثة",
            3,
            None,
        ),
        level(
            "UG_Y4",
            "Fourth Academic Year (Graduation)",
            "السنة الجامعية الرابعة (التخرج)",
            4,
            None,
        ),
    ];

    let vocational_levels = vec![
        level(
            "VOC_Y1",
            "First Training Year",
            "السنة التدريبية الأولى",
            1,
            None,
        ),
        level(
            "VOC_Y2",
            "Second Training Year (Diploma)",
            "السنة التدريبية الثانية (دبلوم تقني)",
            2,
            None,
        ),
    ];

    let stages = vec![
        EducationStage {
            code: "BASIC".to_string(),
            name: "Basic Education (Grades 1-9)".to_string(),
            name_ar: "التعليم الأساسي (الصفوف 1-9)".to_string(),
            order: 1,
            levels: basic_levels,
        },
        EducationStage {
            code: "SECONDARY".to_string(),
            name: "Secondary Education (Grades 10-12)".to_string(),
            name_ar: "التعليم الثانوي (الصفوف 10-12)".to_string(),
            order: 2,
            levels: secondary_levels,
        },
        EducationStage {
            code: "HIGHER_ED".to_string(),
            name: "Higher Education / University".to_string(),
            name_ar: "التعليم الجامعي والعالي".to_string(),
            order: 3,
            levels: higher_ed_levels,
        },
        EducationStage {
            code: "VOCATIONAL".to_string(),
            name: "Technical & Vocational Training".to_string(),
            name_ar: "التعليم الفني والتدريب المهني".to_string(),
            order: 4,
            levels: vocational_levels,
        },
    ];

    let authorities = vec![
        RegulatoryAuthority {
            institution_type: "school".to_string(),
            ministry_name: "Ministry of Education".to_string(),
            ministry_name_ar: "وزارة التربية والتعليم".to_string(),
        },
        RegulatoryAuthority {
            institution_type: "university".to_string(),
            ministry_name: "Ministry of Higher Education and Scientific Research".to_string(),
            ministry_name_ar: "وزارة التعليم العالي والبحث العلمي".to_string(),
        },
        RegulatoryAuthority {
            institution_type: "institute".to_string(),
            ministry_name: "Ministry of Technical Education and Vocational Training".to_string(),
            ministry_name_ar: "وزارة التعليم الفني والتدريب المهني".to_string(),
        },
    ];

    let grading_policy = CountryGradingPolicy {
        passing_percentage: Decimal::from(50),
        honors_percentage: Decimal::from(85),
        default_scale: "percentage".to_string(),
        minimum_final_exam_percentage: None,
        grade_bands: standard_arab_grade_bands(50),
    };

    let default_hijri_year = current_hijri_year();
    let calendar_template = CountryCalendarTemplate {
        code: "YE-OFFICIAL-SCHOOL".to_string(),
        name: "Yemen Official School Calendar Template".to_string(),
        name_ar: "قالب التقويم المدرسي الرسمي — الجمهورية اليمنية".to_string(),
        hijri_start_year: default_hijri_year,
        hijri_start_month: 1,
        hijri_start_day: 9,
        gregorian_years: String::new(),
        decision_number: Some("100".to_string()),
        decision_date_hijri: None,
        decision_date_gregorian: None,
        authority: "Ministry of Education and Scientific Research, Republic of Yemen".to_string(),
        authority_ar: "وزارة التربية والتعليم والبحث العلمي".to_string(),
        school_week_days: 5,
        total_calendar_days: 368,
        total_holiday_days: 81,
        preparation_days: 5,
        supplementary_periods: vec![
            SupplementaryPeriodDef {
                code: "YE-ADMIN-OPEN".to_string(),
                name: "School Administration Opening".to_string(),
                name_ar: "افتتاح الإدارات المدرسية وبدء عملية القيد والتسجيل".to_string(),
                period_type: PeriodType::Custom,
                period_kind: PeriodKind::Registration,
                start_offset_days: -32,
                duration_days: 28,
                sort_order: -20,
                parent_term_code: None,
            },
            SupplementaryPeriodDef {
                code: "YE-TEACHER-PREP".to_string(),
                name: "Teaching Staff Preparation".to_string(),
                name_ar: "استئناف دوام هيئة التدريس".to_string(),
                period_type: PeriodType::Custom,
                period_kind: PeriodKind::Preparatory,
                start_offset_days: -4,
                duration_days: 4,
                sort_order: -10,
                parent_term_code: None,
            },
            SupplementaryPeriodDef {
                code: "YE-MIDYEAR-BREAK".to_string(),
                name: "Mid-Year Vacation".to_string(),
                name_ar: "إجازة منتصف العام الدراسي".to_string(),
                period_type: PeriodType::Custom,
                period_kind: PeriodKind::Break,
                start_offset_days: 0,
                duration_days: 14,
                sort_order: 50,
                parent_term_code: None,
            },
            SupplementaryPeriodDef {
                code: "YE-EXAM-SECONDARY".to_string(),
                name: "General Secondary Certificate Examinations (Science & Arts)".to_string(),
                name_ar: "اختبارات الشهادة الثانوية العامة (العلمي والأدبي)".to_string(),
                period_type: PeriodType::Custom,
                period_kind: PeriodKind::Examination,
                start_offset_days: 0,
                duration_days: 14,
                sort_order: 200,
                parent_term_code: None,
            },
            SupplementaryPeriodDef {
                code: "YE-EXAM-BASIC".to_string(),
                name: "Basic General Certificate Examinations (9th Grade)".to_string(),
                name_ar: "اختبارات الشهادة الأساسية العامة (الصف التاسع)".to_string(),
                period_type: PeriodType::Custom,
                period_kind: PeriodKind::Examination,
                start_offset_days: 0,
                duration_days: 14,
                sort_order: 210,
                parent_term_code: None,
            },
        ],
        provenance_metadata: serde_json::json!({
            "source": "ministerial_decision",
            "template_code": "YE-OFFICIAL-SCHOOL",
            "decision_number": "100",
            "authority": "Ministry of Education and Scientific Research, Republic of Yemen",
            "school_week": {
                "days": 5,
                "start_day": "Saturday",
                "end_day": "Wednesday"
            },
            "totals": {
                "calendar_days": 368,
                "holiday_days": 81,
                "preparation_days": 5
            }
        }),
    };

    let mut default_subjects = vec![
        subj("QUR-01", "Holy Qur'an", "القرآن الكريم", true, 4, "school"),
        subj(
            "ISL-01",
            "Islamic Education",
            "التربية الإسلامية",
            true,
            4,
            "school",
        ),
        subj(
            "ARB-01",
            "Arabic Language",
            "اللغة العربية",
            true,
            6,
            "school",
        ),
        subj("MATH-01", "Mathematics", "الرياضيات", true, 5, "school"),
        subj("SCI-01", "Science", "العلوم", true, 4, "school"),
        subj(
            "ENG-01",
            "English Language",
            "اللغة الإنجليزية",
            true,
            4,
            "school",
        ),
        subj("SOC-01", "Social Studies", "الاجتماعيات", true, 3, "school"),
        subj(
            "BEH-01",
            "Behavior & Conduct",
            "السلوك والمواظبة",
            true,
            2,
            "school",
        ),
    ];
    default_subjects.extend(default_subjects_for("university"));
    default_subjects.extend(default_subjects_for("institute"));

    let now = Utc::now();
    CountryProfile {
        id: Uuid::nil(),
        country_code: "YE".to_string(),
        name: "Yemen".to_string(),
        name_ar: "الجمهورية اليمنية".to_string(),
        default_locale: "ar".to_string(),
        default_timezone: "Asia/Aden".to_string(),
        default_currency: "YER".to_string(),
        default_calendar: "gregorian".to_string(),
        is_active: true,
        version: 2,
        stages,
        grading_policy: Some(grading_policy),
        authorities,
        default_subjects,
        calendar_template: Some(calendar_template),
        metadata: serde_json::json!({
            "currency_symbol": "ر.ي",
            "phone_prefix": "+967",
            "default_academic_term_model": "two_semesters",
            "default_calendar_template": "YE-OFFICIAL-SCHOOL",
            "grading_policy_provenance": {
                "status": "incomplete",
                "source_title": "Ministry explanation of the cumulative general-secondary result calculation",
                "source_url": "https://moe-ye.net/22965",
                "issuer": "Ministry of Education, Republic of Yemen (Aden) — information page, not the underlying ministerial decision",
                "reviewed_on": "2026-12-02",
                "coverage_note": "This source describes a 50% cumulative / 50% final-exam formula for general secondary. It does not substantiate every current grade band, institution type, or the configured 50% passing threshold. The defaults remain provisional pending the applicable current ministry decisions."
            },
            "certificate_templates": {
                "school_monthly": "academic.student-term-report-card",
                "school_midterm": "academic.student-term-report-card",
                "school_annual": "academic.student-certificate-yemeni",
                "school_official": "academic.official-transcript"
            }
        }),
        created_at: now,
        updated_at: now,
    }
}

/// Official Yemeni school & institution approval workflow defaults ("Ready from Day One").
pub fn default_workflow_policies(
    institution_type: &str,
) -> super::super::settings::WorkflowApprovalSettings {
    use super::super::settings::{WorkflowApprovalPolicyRule, WorkflowApprovalSettings};
    let mut policies = std::collections::BTreeMap::new();

    let is_school = institution_type.eq_ignore_ascii_case("school")
        || institution_type.eq_ignore_ascii_case("k12")
        || institution_type.eq_ignore_ascii_case("k12_school");

    policies.insert(
        "admission_approval".into(),
        WorkflowApprovalPolicyRule {
            unit_roles: vec!["principal".into()],
            org_roles: vec!["org_admin".into()],
            expires_days: Some(14),
        },
    );
    policies.insert(
        "capacity_override".into(),
        WorkflowApprovalPolicyRule {
            unit_roles: vec!["principal".into()],
            org_roles: vec!["org_admin".into()],
            expires_days: Some(7),
        },
    );
    policies.insert(
        "grade_change".into(),
        WorkflowApprovalPolicyRule {
            unit_roles: if is_school {
                vec!["principal".into(), "org_admin".into()]
            } else {
                vec!["org_admin".into()]
            },
            org_roles: vec!["org_admin".into(), "super_admin".into()],
            expires_days: Some(7),
        },
    );
    policies.insert(
        "discount_override".into(),
        WorkflowApprovalPolicyRule {
            unit_roles: vec!["principal".into(), "org_admin".into()],
            org_roles: vec!["org_admin".into(), "super_admin".into()],
            expires_days: Some(7),
        },
    );
    policies.insert(
        "late_enrollment".into(),
        WorkflowApprovalPolicyRule {
            unit_roles: vec!["principal".into()],
            org_roles: vec!["org_admin".into()],
            expires_days: Some(14),
        },
    );
    policies.insert(
        "prerequisite_bypass".into(),
        WorkflowApprovalPolicyRule {
            unit_roles: vec!["principal".into()],
            org_roles: vec!["org_admin".into()],
            expires_days: Some(7),
        },
    );
    policies.insert(
        "password_recovery".into(),
        WorkflowApprovalPolicyRule {
            unit_roles: vec!["org_admin".into()],
            org_roles: vec!["org_admin".into()],
            expires_days: Some(1),
        },
    );

    WorkflowApprovalSettings { policies }
}

/// Apply Day-1 operational defaults (registration rules, student sorting, academic/enrollment
/// flags, finance, notifications, autopilot, and workflow policies) tailored to Yemeni schools
/// and institutions.
pub fn apply_operational_defaults(
    default_currency: &str,
    settings: &mut super::super::settings::OrganizationSettings,
    institution_type: &str,
    currency_override: Option<&str>,
) {
    use super::super::admission::{AdmissionPolicy, FormFieldConfig, NumberingSchema, YearFormat};
    use super::super::settings::{
        StudentSortCriterion, StudentSortDirection, StudentSortField, StudentSortSettings,
    };

    let normalized = institution_type.trim().to_ascii_lowercase();
    let is_school = matches!(normalized.as_str(), "school" | "k12" | "k12_school");
    let is_university = matches!(
        normalized.as_str(),
        "university" | "college" | "higher_education"
    );
    let is_institute = matches!(
        normalized.as_str(),
        "institute" | "training_center" | "vocational_institute" | "language_center"
    );

    // 1. Academic Policies & Evaluation Defaults
    settings.academic.enrollment_auto_close = true;
    settings.academic.late_enrollment_approval = true;
    settings.academic.grade_entry_auto_close = true;
    settings.academic.allow_grade_edit_after_close = false;
    settings.academic.grade_edit_approval = true;
    settings.academic.auto_graduate_final_level = false;
    settings.academic.exclude_withdrawn = true;

    // 2. Enrollment Policies
    settings.enrollment.registration_enabled = true;
    settings.enrollment.require_admin_approval = true;
    settings.enrollment.allow_waitlist = true;
    settings.enrollment.sibling_priority_enabled = is_school;

    // 3. Student Sorting Defaults (alphabetical by name, tie-broken by student number)
    settings.student_sort = StudentSortSettings {
        field: StudentSortField::Name,
        direction: StudentSortDirection::Asc,
        then_by: vec![StudentSortCriterion {
            field: StudentSortField::StudentNumber,
            direction: StudentSortDirection::Asc,
        }],
    };

    // 4. Admission Configuration (Numbering, Policy, and Form Fields)
    let prefix = if is_university {
        "UNI"
    } else if is_institute {
        "INS"
    } else if normalized == "general" {
        "GEN"
    } else {
        "STD"
    };
    settings.admission.numbering = NumberingSchema {
        prefix: prefix.to_string(),
        year_format: YearFormat::Full,
        sequence_digits: 4,
        separator: "-".to_string(),
    };
    settings.admission.policy = AdmissionPolicy {
        requires_approval: true,
        allow_no_guardian: !is_school,
        allow_duplicate_national_id: false,
        prevent_duplicate_full_name: true,
        auto_assign_fees: true,
        max_class_capacity: settings.enrollment.max_class_size_default,
        allow_late_enrollment: settings.enrollment.allow_late_enrollment,
        allow_waitlist: true,
        sibling_priority_enabled: is_school,
    };
    settings.admission.fields = vec![
        FormFieldConfig {
            key: "national_id".into(),
            name_ar: "رقم الهوية / الإقامة".into(),
            name_en: "National ID / Iqama".into(),
            is_active: true,
            is_required: !is_school,
            prevent_duplicate: true,
            supports_duplicate: true,
        },
        FormFieldConfig {
            key: "phone".into(),
            name_ar: "رقم الهاتف".into(),
            name_en: "Phone Number".into(),
            is_active: true,
            is_required: true,
            prevent_duplicate: false,
            supports_duplicate: true,
        },
        FormFieldConfig {
            key: "email".into(),
            name_ar: "البريد الإلكتروني".into(),
            name_en: "Email Address".into(),
            is_active: true,
            is_required: false,
            prevent_duplicate: false,
            supports_duplicate: true,
        },
        FormFieldConfig {
            key: "birth_date".into(),
            name_ar: "تاريخ الميلاد".into(),
            name_en: "Date of Birth".into(),
            is_active: true,
            is_required: true,
            prevent_duplicate: false,
            supports_duplicate: false,
        },
        FormFieldConfig {
            key: "sex".into(),
            name_ar: "الجنس".into(),
            name_en: "Gender".into(),
            is_active: true,
            is_required: true,
            prevent_duplicate: false,
            supports_duplicate: false,
        },
        FormFieldConfig {
            key: "nationality".into(),
            name_ar: "الجنسية".into(),
            name_en: "Nationality".into(),
            is_active: true,
            is_required: true,
            prevent_duplicate: false,
            supports_duplicate: false,
        },
        FormFieldConfig {
            key: "address".into(),
            name_ar: "العنوان السكني".into(),
            name_en: "Residential Address".into(),
            is_active: true,
            is_required: false,
            prevent_duplicate: false,
            supports_duplicate: false,
        },
        FormFieldConfig {
            key: "place_of_birth".into(),
            name_ar: "مكان الميلاد".into(),
            name_en: "Place of Birth".into(),
            is_active: true,
            is_required: false,
            prevent_duplicate: false,
            supports_duplicate: false,
        },
        FormFieldConfig {
            key: "blood_type".into(),
            name_ar: "فصيلة الدم".into(),
            name_en: "Blood Type".into(),
            is_active: true,
            is_required: false,
            prevent_duplicate: false,
            supports_duplicate: false,
        },
        FormFieldConfig {
            key: "emergency_contact".into(),
            name_ar: "رقم الطوارئ".into(),
            name_en: "Emergency Contact".into(),
            is_active: true,
            is_required: true,
            prevent_duplicate: false,
            supports_duplicate: false,
        },
        FormFieldConfig {
            key: "medical_notes".into(),
            name_ar: "ملاحظات طبية".into(),
            name_en: "Medical Notes".into(),
            is_active: true,
            is_required: false,
            prevent_duplicate: false,
            supports_duplicate: false,
        },
        FormFieldConfig {
            key: "previous_school".into(),
            name_ar: "المدرسة / الجهة السابقة".into(),
            name_en: "Previous School / Institution".into(),
            is_active: true,
            is_required: false,
            prevent_duplicate: false,
            supports_duplicate: false,
        },
    ];

    // 5. Financial Policies
    settings.finance.currency = currency_override.unwrap_or(default_currency).to_uppercase();
    settings.finance.tax_rate = 0.0;
    settings.finance.invoice_due_days = 14;
    settings.finance.late_fee_type = "fixed".to_string();
    settings.finance.late_fee_value = 0.0;
    settings.finance.allow_partial_payments = true;

    // 6. Notifications
    settings.notifications.notify_parents_on_absence = true;
    settings.notifications.notify_parents_on_grade_publish = true;
    settings.notifications.finance_reminder_days = vec![7];

    // 7. Autopilot Defaults
    settings.autopilot.enabled = false;
    settings.autopilot.mode = "assisted".to_string();
    settings.autopilot.grace_days = 3;
    settings.autopilot.notify_before_deadline_hours = 48;
    settings.autopilot.max_retries = 3;

    // 8. Approval Workflow Policies
    settings.workflow = default_workflow_policies(institution_type);

    // 9. Timetable Scheduler Rules (institution-type defaults)
    if settings.timetable_rules.employment_type_rules.is_empty() {
        settings.timetable_rules.employment_type_rules =
            super::super::solver::EmploymentTypeRuleDto::defaults_for_institution(institution_type);
    }
    if settings.timetable_rules.solver_preferences.is_none() {
        settings.timetable_rules.solver_preferences = Some(
            super::super::solver::SolverPreferencesDto::defaults_for_institution(institution_type),
        );
    }
    if settings.timetable_rules.exam_solver_preferences.is_none() {
        settings.timetable_rules.exam_solver_preferences = Some(
            super::super::solver::ExamSolverPreferencesDto::defaults_for_institution(
                institution_type,
            ),
        );
    }
}

/// Official Yemeni school term & certificate assessment schemes.
pub fn school_assessment_schemes(
    org_id: uuid::Uuid,
) -> Vec<super::super::assessment_scheme::AssessmentScheme> {
    use super::super::assessment_scheme::{
        AssessmentComponent, AssessmentComponentKind, AssessmentLevel, AssessmentScheme,
        InstitutionScope,
    };
    use chrono::Utc;
    use rust_decimal::Decimal;
    use uuid::Uuid;

    let now = Utc::now();
    let term_agg = AssessmentScheme {
        id: Uuid::new_v4(),
        org_id,
        name: "School Term Evaluation (50 pts)".to_string(),
        name_ar: Some("محصلة الفصل الدراسي المدرسي (50 درجة)".to_string()),
        description: Some(
            "Yemeni standard school term: Monthly Coursework Average(20) + Term Exam(30) = 50"
                .to_string(),
        ),
        max_score: Decimal::from(50),
        formula: None,
        level: AssessmentLevel::Term,
        institution_scope: InstitutionScope::School,
        components: vec![
            AssessmentComponent {
                code: "coursework_contribution".to_string(),
                name: "Monthly Coursework Contribution".to_string(),
                name_ar: Some("محصلة الأعمال الشهرية".to_string()),
                max_score: Decimal::from(20),
                weight: Decimal::ONE,
                sort_order: 1,
                is_required: true,
                component_type: Some(AssessmentComponentKind::Coursework),
                min_score: None,
            },
            AssessmentComponent {
                code: "term_exam".to_string(),
                name: "Term Final Examination".to_string(),
                name_ar: Some("اختبار نهاية الفصل".to_string()),
                max_score: Decimal::from(30),
                weight: Decimal::ONE,
                sort_order: 2,
                is_required: true,
                component_type: Some(AssessmentComponentKind::FinalExam),
                min_score: Some(Decimal::from(10)),
            },
        ],
        is_default: true,
        is_system: true,
        source_document: None,
        source_authority: None,
        verification_status: None,
        effective_date: None,
        policy_version: 0,
        min_attendance_ratio: None,
        pass_threshold: None,
        created_at: now,
        updated_at: now,
    };

    let secondary_cert = AssessmentScheme {
        id: Uuid::new_v4(),
        org_id,
        name: "Secondary Certificate (Thanawiya)".to_string(),
        name_ar: Some("الشهادة الثانوية العامة".to_string()),
        description: Some(
            "Yemen secondary certificate: Ministerial Exam(80) + Cumulative Prior-Year Average(20) = 100"
                .to_string(),
        ),
        max_score: Decimal::from(100),
        formula: None,
        level: AssessmentLevel::Certificate,
        institution_scope: InstitutionScope::School,
        components: vec![
            AssessmentComponent {
                code: "ministerial_exam".to_string(),
                name: "Ministerial Examination".to_string(),
                name_ar: Some("الاختبار الوزاري".to_string()),
                max_score: Decimal::from(80),
                weight: Decimal::ONE,
                sort_order: 1,
                is_required: true,
                component_type: Some(AssessmentComponentKind::FinalExam),
                min_score: None,
            },
            AssessmentComponent {
                code: "cumulative_prior_years".to_string(),
                name: "Cumulative Prior-Year Average".to_string(),
                name_ar: Some("الدرجة التراكمية من السنوات السابقة".to_string()),
                max_score: Decimal::from(20),
                weight: Decimal::ONE,
                sort_order: 2,
                is_required: true,
                component_type: Some(AssessmentComponentKind::Coursework),
                min_score: None,
            },
        ],
        is_default: true,
        is_system: true,
        source_document: Some("Yemen MoE Sana'a — Secondary Certificate Examination Regulations".to_string()),
        source_authority: Some("Ministry of Education and Scientific Research, Sana'a".to_string()),
        verification_status: Some("verified".to_string()),
        effective_date: None,
        policy_version: 1,
        min_attendance_ratio: Some(Decimal::new(75, 2)),
        pass_threshold: Some(Decimal::from(50)),
        created_at: now,
        updated_at: now,
    };

    let basic_cert = AssessmentScheme {
        id: Uuid::new_v4(),
        org_id,
        name: "Basic Education Certificate (Grade 9)".to_string(),
        name_ar: Some("شهادة التعليم الأساسي (الصف التاسع)".to_string()),
        description: Some(
            "Yemen basic education certificate examination — centrally administered by MoE Sana'a."
                .to_string(),
        ),
        max_score: Decimal::from(100),
        formula: None,
        level: AssessmentLevel::Certificate,
        institution_scope: InstitutionScope::School,
        components: vec![AssessmentComponent {
            code: "certificate_exam".to_string(),
            name: "Certificate Examination".to_string(),
            name_ar: Some("اختبار الشهادة الأساسية".to_string()),
            max_score: Decimal::from(100),
            weight: Decimal::ONE,
            sort_order: 1,
            is_required: true,
            component_type: Some(AssessmentComponentKind::FinalExam),
            min_score: None,
        }],
        is_default: false,
        is_system: true,
        source_document: Some(
            "Yemen MoE Sana'a — Basic Education Certificate Regulations".to_string(),
        ),
        source_authority: Some("Ministry of Education and Scientific Research, Sana'a".to_string()),
        verification_status: Some("partially_verified".to_string()),
        effective_date: None,
        policy_version: 1,
        min_attendance_ratio: Some(Decimal::new(75, 2)),
        pass_threshold: Some(Decimal::from(50)),
        created_at: now,
        updated_at: now,
    };

    vec![term_agg, secondary_cert, basic_cert]
}
