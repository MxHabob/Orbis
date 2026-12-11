use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Document domain category in DocForge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum DocForgeCategory {
    Academic,
    Exam,
    Organizational,
    Finance,
}

/// Typed scalar or nested field exposed by a DocForge data source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct DocForgeFieldDef {
    pub key: String,
    pub label: String,
    pub label_ar: String,
    /// Primitive or semantic type: "text", "number", "decimal", "percentage", "currency", "date", "hijri_date", "status", "boolean", "image", "qr".
    pub data_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_ar: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_format: Option<String>,
}

/// Typed dynamic table (array) variable exposed by a DocForge data source (e.g. `جدول الدرجات`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct DocForgeTableDef {
    /// Context key holding the array of rows (e.g. "subjects", "students", "seats", "transactions").
    pub key: String,
    pub label: String,
    pub label_ar: String,
    pub description: String,
    pub description_ar: String,
    /// Typed columns available for visual selection, ordering, grouping, filtering, and totals.
    pub columns: Vec<DocForgeFieldDef>,
    /// Suggested group-by keys for this table.
    #[serde(default)]
    pub groupable_fields: Vec<String>,
    /// Suggested sortable keys for this table.
    #[serde(default)]
    pub sortable_fields: Vec<String>,
    /// Suggested numeric keys supporting sum/avg/min/max totals.
    #[serde(default)]
    pub aggregatable_fields: Vec<String>,
}

/// Complete typed schema for a DocForge data source / document type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct DocForgeDataSourceSchema {
    pub key: String,
    pub category: DocForgeCategory,
    pub document_type: String,
    pub name: String,
    pub name_ar: String,
    pub description: String,
    pub description_ar: String,
    /// Related entity scopes safely joinable with this data source (prevents unsafe cross-domain queries).
    pub allowed_relations: Vec<String>,
    /// Scalar fields & context variables (student, org, year, period, summary, etc.).
    pub fields: Vec<DocForgeFieldDef>,
    /// Dynamic table sources available to drag/bind in the visual editor.
    pub tables: Vec<DocForgeTableDef>,
}

fn field(key: &str, label: &str, label_ar: &str, data_type: &str) -> DocForgeFieldDef {
    DocForgeFieldDef {
        key: key.into(),
        label: label.into(),
        label_ar: label_ar.into(),
        data_type: data_type.into(),
        description: None,
        description_ar: None,
        default_format: None,
    }
}

fn org_and_context_fields() -> Vec<DocForgeFieldDef> {
    vec![
        field(
            "$org.name",
            "Organization Name (EN)",
            "اسم المؤسسة (إنجليزي)",
            "text",
        ),
        field(
            "$org.name_ar",
            "Organization Name (AR)",
            "اسم المؤسسة",
            "text",
        ),
        field("$org.logo", "Organization Logo", "شعار المؤسسة", "image"),
        field(
            "academic_year.name",
            "Academic Year",
            "العام الدراسي",
            "text",
        ),
        field("period.name", "Academic Period", "الفترة الدراسية", "text"),
        field("$system.date", "Print Date", "تاريخ الطباعة", "date"),
    ]
}

fn student_identity_fields() -> Vec<DocForgeFieldDef> {
    vec![
        field("student.full_name", "Student Name", "اسم الطالب", "text"),
        field(
            "student.student_number",
            "Student Number",
            "رقم الطالب",
            "text",
        ),
        field(
            "student.seating_number",
            "Seating Number",
            "رقم الجلوس",
            "text",
        ),
        field("section.name", "Class / Section", "الصف والشعبة", "text"),
        field(
            "grade_level.name",
            "Grade / Level",
            "المرحلة / المستوى",
            "text",
        ),
    ]
}

/// Registered sources whose data consists of independently printable rosters.
pub struct RosterSource {
    pub key: &'static str,
    pub report_code: &'static str,
    pub template_code: &'static str,
    pub document_type: &'static str,
    pub permission: crate::iam::permission::Permission,
}

pub const ROSTER_SOURCES: [RosterSource; 2] = [
    RosterSource {
        key: "academic.teacher_manual_grade_sheet",
        report_code: "rep.academic.teacher-manual-grade-sheet",
        template_code: "academic.teacher-manual-grade-sheet",
        document_type: "GRADE_SHEET",
        permission: crate::iam::permission::Permission::GradeRead,
    },
    RosterSource {
        key: "attendance.manual_register",
        report_code: "rep.attendance.manual-register",
        template_code: "academic.student-manual-attendance-sheet",
        document_type: "REPORT",
        permission: crate::iam::permission::Permission::AttendanceRead,
    },
];

/// Returns the authoritative registry of ALL typed DocForge data sources across
/// Academic, Exams/Control, Organizational, and Financial/Accounting domains.
pub fn list_docforge_data_sources() -> Vec<DocForgeDataSourceSchema> {
    let mut sources = Vec::new();
    for source in &ROSTER_SOURCES {
        let teacher = source.document_type == "GRADE_SHEET";
        let (name, name_ar) = if teacher {
            ("Teacher grade roster", "كشف الرصد اليدوي للمعلم")
        } else {
            ("Manual attendance register", "كشف التحضير اليدوي")
        };
        let mut fields = org_and_context_fields();
        fields.push(field("sheet.sectionName", "Section", "الشعبة", "text"));
        if teacher {
            fields.extend([
                field("sheet.teacherName", "Teacher", "المعلم", "text"),
                field("sheet.subjectName", "Subject", "المادة", "text"),
                field("report.periodName", "Period", "الفترة", "text"),
            ]);
        } else {
            fields.extend([
                field("sheet.cadenceLabel", "Cadence", "دورية الكشف", "text"),
                field("sheet.rangeLabel", "Date range", "نطاق التاريخ", "text"),
                field("sheet.studentCount", "Student count", "عدد الطلاب", "number"),
            ]);
        }
        sources.push(DocForgeDataSourceSchema {
            key: source.key.into(),
            category: DocForgeCategory::Academic,
            document_type: source.document_type.into(),
            name: name.into(),
            name_ar: name_ar.into(),
            description: name.into(),
            description_ar: name_ar.into(),
            allowed_relations: vec!["section".into(), "student".into()],
            fields,
            tables: vec![DocForgeTableDef {
                key: "rows".into(),
                label: "Students".into(),
                label_ar: "الطلاب".into(),
                description: name.into(),
                description_ar: name_ar.into(),
                columns: vec![
                    field("index", "Row", "م", "number"),
                    field("studentName", "Full name", "الاسم الكامل", "text"),
                    field("studentNumber", "Student number", "رقم الطالب", "text"),
                ],
                groupable_fields: Vec::new(),
                sortable_fields: Vec::new(),
                aggregatable_fields: Vec::new(),
            }],
        });
    }

    // ═══════════════════════════════════════════════════════════════
    // 1. ACADEMIC DOCUMENTS
    // ═══════════════════════════════════════════════════════════════

    let mut monthly_fields = org_and_context_fields();
    monthly_fields.extend(student_identity_fields());
    monthly_fields.extend(vec![
        field(
            "summary.total_score",
            "Total Score",
            "المجموع الكلي",
            "decimal",
        ),
        field(
            "summary.max_possible_score",
            "Max Score",
            "الدرجة العظمى",
            "decimal",
        ),
        field(
            "summary.overall_percentage",
            "Percentage",
            "النسبة المئوية",
            "percentage",
        ),
        field(
            "summary.overall_letter_grade_ar",
            "Appreciation",
            "التقدير",
            "text",
        ),
        field(
            "summary.rank_in_class",
            "Class Rank",
            "الترتيب في الفصل",
            "number",
        ),
        field(
            "summary.percentile_in_class",
            "Percentile Rank",
            "الترتيب النسبي %",
            "percentage",
        ),
        field("summary.status", "Academic Status", "النتيجة", "status"),
    ]);

    sources.push(DocForgeDataSourceSchema {
        key: "academic.monthly_kashf".into(),
        category: DocForgeCategory::Academic,
        document_type: "MONTHLY_REPORT".into(),
        name: "Monthly / Period Grade Sheet".into(),
        name_ar: "كشف الدرجات الشهري / شهادة الفترة".into(),
        description: "Student component breakdown (assignments, oral, attendance, written test) for a single monthly or sub-period.".into(),
        description_ar: "كشف درجات مكونات التقييم للطالب في شهر أو فترة دراسية محددة مع المجموع والتقدير والترتيب.".into(),
        allowed_relations: vec!["organization".into(), "academic_year".into(), "period".into(), "section".into(), "student".into(), "subjects".into(), "grades".into()],
        fields: monthly_fields.clone(),
        tables: vec![DocForgeTableDef {
            key: "subjects".into(),
            label: "Grades Table".into(),
            label_ar: "جدول الدرجات".into(),
            description: "Dynamic per-subject component scores for the selected month/period.".into(),
            description_ar: "جدول ديناميكي يعرض المواد ومكونات التقييم والمجموع والتقدير للفترة المحددة.".into(),
            columns: vec![
                field("subject_name_ar", "Subject", "المادة", "text"),
                field("components.assignments", "Assignments", "الواجبات", "decimal"),
                field("components.oral", "Oral", "الشفهي", "decimal"),
                field("components.attendance", "Attendance", "الحضور", "decimal"),
                field("components.written_test", "Written Test", "التحريري", "decimal"),
                field("total", "Total", "المجموع", "decimal"),
                field("total_max", "Max", "العظمى", "decimal"),
                field("percentage", "Percentage", "النسبة %", "percentage"),
                field("letter_grade", "Grade", "التقدير", "text"),
                field("status", "Status", "الحالة", "status"),
            ],
            groupable_fields: vec!["status".into()],
            sortable_fields: vec!["subject_name_ar".into(), "total".into(), "percentage".into()],
            aggregatable_fields: vec!["total".into(), "total_max".into(), "percentage".into()],
        }],
    });

    let mut term_fields = monthly_fields.clone();
    term_fields.push(field("summary.gpa", "Term GPA", "المعدل الفصلي", "decimal"));
    term_fields.push(field(
        "summary.policy_version",
        "Policy Version",
        "إصدار السياسة",
        "number",
    ));

    sources.push(DocForgeDataSourceSchema {
        key: "academic.term_result".into(),
        category: DocForgeCategory::Academic,
        document_type: "TERM_CERTIFICATE".into(),
        name: "Term Certificate".into(),
        name_ar: "شهادة الترم / الفصل الدراسي".into(),
        description: "Student term certificate combining monthly averages, coursework weight, term examination, total, appreciation, and rank.".into(),
        description_ar: "شهادة الفصل الدراسي التي تجمع نتائج الأشهر ومحصلة أعمال السنة والاختبار الفصلي والمجموع النهائي.".into(),
        allowed_relations: vec!["organization".into(), "academic_year".into(), "period".into(), "section".into(), "student".into(), "subjects".into(), "results".into()],
        fields: term_fields,
        tables: vec![DocForgeTableDef {
            key: "subjects".into(),
            label: "Term Grades Table".into(),
            label_ar: "جدول الدرجات".into(),
            description: "Dynamic subjects table with monthly average, coursework contribution, term exam, and final term score.".into(),
            description_ar: "جدول المواد والدرجات للفصل الدراسي مع أعمال السنة والاختبار والمحصلة والتقدير.".into(),
            columns: vec![
                field("subject_name_ar", "Subject", "المادة", "text"),
                field("credit_hours", "Credits", "الساعات المعتمدة", "decimal"),
                field("monthly_average", "Monthly Avg", "متوسط الأشهر", "decimal"),
                field("monthly_contribution", "Coursework", "محصلة أعمال السنة", "decimal"),
                field("term_final_exam", "Term Exam", "اختبار الفصل", "decimal"),
                field("term_total", "Term Total", "مجموع الفصل", "decimal"),
                field("term_max", "Max Score", "الدرجة العظمى", "decimal"),
                field("percentage", "Percentage", "النسبة %", "percentage"),
                field("letter_grade", "Grade", "التقدير", "text"),
                field("status", "Status", "الحالة", "status"),
            ],
            groupable_fields: vec!["status".into()],
            sortable_fields: vec!["subject_name_ar".into(), "term_total".into(), "percentage".into()],
            aggregatable_fields: vec!["credit_hours".into(), "monthly_contribution".into(), "term_final_exam".into(), "term_total".into(), "term_max".into()],
        }],
    });

    let annual_fields = vec![
        field("org.name", "School Name", "اسم المدرسة بالإنجليزية", "text"),
        field("org.name_ar", "School Name (AR)", "اسم المدرسة", "text"),
        field("org.logo_url", "School Logo", "شعار المدرسة", "image"),
        field(
            "AcademicCalendar.name",
            "Academic Year",
            "العام الدراسي",
            "text",
        ),
        field("student.full_name", "Student Name", "اسم الطالب", "text"),
        field("student.name_ar", "Arabic Name", "الاسم بالعربية", "text"),
        field("student.name_en", "English Name", "الاسم بالإنجليزية", "text"),
        field(
            "student.student_number",
            "Academic Number",
            "الرقم الأكاديمي",
            "text",
        ),
        field(
            "student.school_number",
            "School Number",
            "الرقم المدرسي",
            "text",
        ),
        field(
            "student.section_name_ar",
            "Section (AR)",
            "الشعبة بالعربية",
            "text",
        ),
        field(
            "student.section_name_en",
            "Section (EN)",
            "الشعبة بالإنجليزية",
            "text",
        ),
        field("student.grade_level", "Grade Level", "الصف الدراسي", "text"),
        field("student.sex_ar", "Sex (AR)", "الجنس بالعربية", "text"),
        field("student.sex_en", "Sex (EN)", "الجنس بالإنجليزية", "text"),
        field(
            "student.birth_date",
            "Date of Birth",
            "تاريخ الميلاد",
            "date",
        ),
        field("student.birth_place", "Birthplace", "محل الميلاد", "text"),
        field("student.nationality", "Nationality", "الجنسية", "text"),
        field("report.gpa", "Cumulative GPA", "المعدل التراكمي", "decimal"),
        field(
            "report.max_possible_score",
            "Max Score",
            "الدرجة العظمى",
            "decimal",
        ),
        field(
            "report.overall_percentage",
            "Percentage",
            "النسبة المئوية",
            "percentage",
        ),
        field("report.status", "Status", "حالة النتيجة", "status"),
        field(
            "summary.total_score",
            "Annual Total",
            "المجموع السنوي",
            "decimal",
        ),
        field(
            "summary.totalInWords",
            "Total in Words (AR)",
            "المجموع كتابة بالعربية",
            "text",
        ),
        field(
            "summary.totalInWordsEn",
            "Total in Words (EN)",
            "المجموع كتابة بالإنجليزية",
            "text",
        ),
        field(
            "summary.resultText",
            "Result (AR)",
            "النتيجة بالعربية",
            "text",
        ),
        field(
            "summary.resultTextEn",
            "Result (EN)",
            "النتيجة بالإنجليزية",
            "text",
        ),
        field(
            "summary.appreciation",
            "Appreciation (AR)",
            "التقدير بالعربية",
            "text",
        ),
        field(
            "summary.appreciationEn",
            "Appreciation (EN)",
            "التقدير بالإنجليزية",
            "text",
        ),
        field(
            "summary.percentage",
            "Formatted Percentage",
            "النسبة المئوية للطباعة",
            "text",
        ),
        field("summary.rank", "Displayed Rank", "الترتيب الظاهر", "number"),
    ];

    sources.push(DocForgeDataSourceSchema {
        key: "academic.annual_result".into(),
        category: DocForgeCategory::Academic,
        document_type: "ANNUAL_CERTIFICATE".into(),
        name: "Annual Certificate".into(),
        name_ar: "الشهادة السنوية".into(),
        description: "Full academic year certificate combining all configured terms, annual totals, grade, rank, and promotion status.".into(),
        description_ar: "الشهادة السنوية الجامعة لمحصلات الفصول الدراسية والمجموع الكلي والتقدير والرتبة وحالة النجاح والانتقال.".into(),
        allowed_relations: vec!["organization".into(), "academic_year".into(), "section".into(), "student".into(), "subjects".into(), "results".into()],
        fields: annual_fields,
        tables: vec![DocForgeTableDef {
            key: "subjects".into(),
            label: "Annual Grades Table".into(),
            label_ar: "جدول الدرجات السنوية".into(),
            description: "Dynamic annual subject scores across all terms.".into(),
            description_ar: "جدول الدرجات السنوية شامل محصلة كل فصل والمجموع السنوي والتقدير.".into(),
            columns: vec![
                field("subject_id", "Subject ID", "معرّف المادة", "text"),
                field("subject_name", "Localized Subject Name", "اسم المادة حسب اللغة", "text"),
                field("subject_name_ar", "Subject Name (AR)", "اسم المادة بالعربية", "text"),
                field("term1_coursework", "Term 1 Coursework", "أعمال الفصل الأول", "decimal"),
                field("term1_exam", "Term 1 Exam", "اختبار الفصل الأول", "decimal"),
                field("term1_total", "Term 1 Total", "محصلة الفصل الأول", "decimal"),
                field("term2_coursework", "Term 2 Coursework", "أعمال الفصل الثاني", "decimal"),
                field("term2_exam", "Term 2 Exam", "اختبار الفصل الثاني", "decimal"),
                field("term2_total", "Term 2 Total", "محصلة الفصل الثاني", "decimal"),
                field("annual_total", "Annual Total", "المجموع السنوي", "decimal"),
                field("annual_max", "Max Score", "النهاية العظمى", "decimal"),
                field("percentage", "Percentage", "النسبة %", "percentage"),
                field("letter_grade", "Grade", "التقدير", "text"),
                field("status", "Status", "الحالة", "status"),
            ],
            groupable_fields: vec!["status".into()],
            sortable_fields: vec!["subject_name_ar".into(), "annual_total".into(), "percentage".into()],
            aggregatable_fields: vec!["term1_total".into(), "term2_total".into(), "annual_total".into(), "annual_max".into()],
        }],
    });

    sources.push(DocForgeDataSourceSchema {
        key: "academic.class_results".into(),
        category: DocForgeCategory::Academic,
        document_type: "REPORT".into(),
        name: "Class Results & Rankings Sheet".into(),
        name_ar: "كشف نتائج الصفوف والترتيب والأوائل".into(),
        description: "Cohort/class roster with totals, percentages, rankings, percentiles, and pass/fail/resit breakdown.".into(),
        description_ar: "كشف جماعي لنتائج طلاب الفصل أو الصف مع المجاميع والتقديرات والترتيب العددي والنسبي وحالات النجاح والرسوب.".into(),
        allowed_relations: vec!["organization".into(), "academic_year".into(), "period".into(), "section".into(), "students".into(), "results".into()],
        fields: org_and_context_fields(),
        tables: vec![DocForgeTableDef {
            key: "rows".into(),
            label: "Students Results Table".into(),
            label_ar: "جدول نتائج الطلاب".into(),
            description: "Dynamic list of all students in the class/grade with their results.".into(),
            description_ar: "جدول ديناميكي لنتائج الطلاب يدعم التصفية (الناجحين/الراسبين/الأوائل) والتجميع والإجماليات.".into(),
            columns: vec![
                field("rank_in_class", "Rank", "الترتيب", "number"),
                field("student_number", "Student #", "رقم الطالب", "text"),
                field("student_name", "Student Name", "اسم الطالب", "text"),
                field("total_score", "Total", "المجموع", "decimal"),
                field("max_possible_score", "Max", "العظمى", "decimal"),
                field("overall_percentage", "Percentage", "النسبة %", "percentage"),
                field("overall_letter_grade_ar", "Grade", "التقدير", "text"),
                field("percentile_in_class", "Percentile", "الترتيب النسبي", "percentage"),
                field("failed_subjects_count", "Failed Count", "مواد الرسوب", "number"),
                field("status", "Status", "النتيجة", "status"),
            ],
            groupable_fields: vec!["status".into(), "overall_letter_grade_ar".into()],
            sortable_fields: vec!["rank_in_class".into(), "overall_percentage".into(), "student_name".into()],
            aggregatable_fields: vec!["total_score".into(), "overall_percentage".into()],
        }],
    });

    sources.push(DocForgeDataSourceSchema {
        key: "academic.transcript".into(),
        category: DocForgeCategory::Academic,
        document_type: "TRANSCRIPT".into(),
        name: "Academic Transcript".into(),
        name_ar: "السجل الأكاديمي".into(),
        description: "Multi-year/multi-semester cumulative academic transcript with credit hours and GPA.".into(),
        description_ar: "السجل الأكاديمي التراكمي للطالب عبر الفصول والسنوات الدراسية مع الساعات المعتمدة والمعدل التراكمي.".into(),
        allowed_relations: vec!["organization".into(), "student".into(), "academic_years".into(), "courses".into(), "results".into()],
        fields: {
            let mut f = org_and_context_fields();
            f.extend(student_identity_fields());
            f.push(field("summary.cumulative_gpa", "Cumulative GPA", "المعدل التراكمي", "decimal"));
            f.push(field("summary.total_credits_earned", "Earned Credits", "الساعات المكتسبة", "decimal"));
            f
        },
        tables: vec![DocForgeTableDef {
            key: "rows".into(),
            label: "Transcript Courses Table".into(),
            label_ar: "جدول المقررات بالسجل الأكاديمي".into(),
            description: "All completed courses grouped by semester/year.".into(),
            description_ar: "جدول جميع المقررات المكتملة قابل للتجميع حسب الفصل أو السنة الدراسية.".into(),
            columns: vec![
                field("period_name", "Semester / Year", "الفصل / السنة", "text"),
                field("subject_code", "Course Code", "رمز المقرر", "text"),
                field("subject_name_ar", "Course Name", "اسم المقرر", "text"),
                field("credit_hours", "Credits", "الساعات", "decimal"),
                field("score", "Score", "الدرجة", "decimal"),
                field("letter_grade", "Grade", "التقدير", "text"),
                field("grade_points", "Points", "النقاط", "decimal"),
            ],
            groupable_fields: vec!["period_name".into()],
            sortable_fields: vec!["period_name".into(), "subject_code".into()],
            aggregatable_fields: vec!["credit_hours".into(), "grade_points".into()],
        }],
    });

    // ═══════════════════════════════════════════════════════════════
    // 2. EXAMS & CONTROL ROOM DOCUMENTS
    // ═══════════════════════════════════════════════════════════════

    sources.push(DocForgeDataSourceSchema {
        key: "exam.seating_plan".into(),
        category: DocForgeCategory::Exam,
        document_type: "EXAM_REGISTER".into(),
        name: "Exam Seating, Roll-Call & Committee Distribution".into(),
        name_ar: "كشوف المناداة وأرقام الجلوس وتوزيع اللجان والمقاعد".into(),
        description: "Covers roll-call sheets, seating numbers, exam committees, seat assignments, and student-committee distribution.".into(),
        description_ar: "يدعم كشوف المناداة وأرقام الجلوس وتوزيع الطلاب على اللجان والمقاعد.".into(),
        allowed_relations: vec!["organization".into(), "exam_session".into(), "committees".into(), "students".into(), "seating".into()],
        fields: {
            let mut f = org_and_context_fields();
            f.push(field("exam_session.name", "Exam Session", "الدورة الامتحانية", "text"));
            f.push(field("committee.name", "Committee Name", "اسم اللجنة", "text"));
            f.push(field("committee.location", "Committee Location", "موقع اللجنة / القاعة", "text"));
            f.push(field("subject.name", "Exam Subject", "مادة الامتحان", "text"));
            f
        },
        tables: vec![DocForgeTableDef {
            key: "rows".into(),
            label: "Seating & Roll-Call Table".into(),
            label_ar: "جدول أرقام الجلوس والمناداة".into(),
            description: "Students assigned to exam committees and seats.".into(),
            description_ar: "جدول الطلاب الموزعين على اللجان وأرقام الجلوس والمقاعد مع خانات الحضور والتوقيع.".into(),
            columns: vec![
                field("seating_number", "Seating #", "رقم الجلوس", "text"),
                field("seat_code", "Seat", "رقم المقعد", "text"),
                field("student_name", "Student Name", "اسم الطالب", "text"),
                field("class_name", "Class", "الصف", "text"),
                field("committee_name", "Committee", "اللجنة", "text"),
                field("attendance_signature", "Signature", "التوقيع", "text"),
            ],
            groupable_fields: vec!["committee_name".into(), "class_name".into()],
            sortable_fields: vec!["seating_number".into(), "student_name".into()],
            aggregatable_fields: vec![],
        }],
    });

    sources.push(DocForgeDataSourceSchema {
        key: "exam.proctors".into(),
        category: DocForgeCategory::Exam,
        document_type: "EXAM_CONTROL".into(),
        name: "Control Staff, Proctors & Observers Roster".into(),
        name_ar: "كشوف موظفي الكنترول والمراقبين والملاحظين".into(),
        description: "Assignments of exam control staff, proctors, and hall observers across committees and sessions.".into(),
        description_ar: "كشوف توزيع موظفي الكنترول والمراقبين والملاحظين على اللجان الامتحانية.".into(),
        allowed_relations: vec!["organization".into(), "exam_session".into(), "committees".into(), "employees".into()],
        fields: org_and_context_fields(),
        tables: vec![DocForgeTableDef {
            key: "rows".into(),
            label: "Proctors & Control Table".into(),
            label_ar: "جدول المراقبين وموظفي الكنترول".into(),
            description: "Staff members assigned to exam committees and roles.".into(),
            description_ar: "جدول الموظفين المكلفين بالمراقبة والكنترول مع اللجنة والدور والتوقيع.".into(),
            columns: vec![
                field("employee_name", "Staff Name", "اسم الموظف", "text"),
                field("role", "Role", "الصفة / الدور", "text"),
                field("committee_name", "Committee", "اللجنة", "text"),
                field("exam_date", "Date", "التاريخ", "date"),
                field("signature", "Signature", "التوقيع", "text"),
            ],
            groupable_fields: vec!["committee_name".into(), "role".into()],
            sortable_fields: vec!["committee_name".into(), "employee_name".into()],
            aggregatable_fields: vec![],
        }],
    });

    sources.push(DocForgeDataSourceSchema {
        key: "exam.control_sheets".into(),
        category: DocForgeCategory::Exam,
        document_type: "EXAM_CONTROL".into(),
        name: "Secret Signatures, Handover Minutes & Grading Sheets".into(),
        name_ar: "كشوف التوقيع السري ومحاضر التسليم ورصد الدرجات والغياب".into(),
        description: "Secret number sheets, answer paper handover minutes, blind grading entry sheets, approval sheets, and absence/deprivation lists.".into(),
        description_ar: "يدعم كشوف الأرقام السرية ومحاضر تسليم واستلام أوراق الإجابة وكشوف رصد ومراجعة واعتماد الدرجات وتقارير الغياب والحرمان.".into(),
        allowed_relations: vec!["organization".into(), "exam_session".into(), "committees".into(), "secret_numbers".into(), "grades".into()],
        fields: {
            let mut f = org_and_context_fields();
            f.push(field("exam_session.name", "Exam Session", "الدورة الامتحانية", "text"));
            f.push(field("subject.name", "Subject", "المادة", "text"));
            f.push(field("committee.name", "Committee", "اللجنة", "text"));
            f.push(field("summary.present_count", "Present Count", "عدد الحاضرين", "number"));
            f.push(field("summary.absent_count", "Absent Count", "عدد الغائبين", "number"));
            f.push(field("summary.deprived_count", "Deprived Count", "عدد المحرومين", "number"));
            f
        },
        tables: vec![DocForgeTableDef {
            key: "rows".into(),
            label: "Control Sheet Table".into(),
            label_ar: "جدول الكنترول والرصد السري".into(),
            description: "Blind secret-number rows for answer sheet handover, grading, and approval.".into(),
            description_ar: "جدول الأرقام السرية ورصد الدرجات والمراجعة والغياب والحرمان.".into(),
            columns: vec![
                field("secret_number", "Secret #", "الرقم السري", "text"),
                field("seating_number", "Seating #", "رقم الجلوس", "text"),
                field("score", "Score", "الدرجة", "decimal"),
                field("score_in_words", "Score in Words", "الدرجة بالحروف", "text"),
                field("attendance_status", "Status", "الحالة (حاضر/غائب/محروم)", "status"),
                field("reviewer_signature", "Reviewer Sign", "توقيع المراجع", "text"),
            ],
            groupable_fields: vec!["attendance_status".into()],
            sortable_fields: vec!["secret_number".into(), "seating_number".into()],
            aggregatable_fields: vec!["score".into()],
        }],
    });

    // ═══════════════════════════════════════════════════════════════
    // 3. ORGANIZATIONAL DOCUMENTS
    // ═══════════════════════════════════════════════════════════════

    sources.push(DocForgeDataSourceSchema {
        key: "org.door_and_seating_signs".into(),
        category: DocForgeCategory::Organizational,
        document_type: "ORGANIZATIONAL_SIGN".into(),
        name: "Committee Door Signs & Seating Guidance Boards".into(),
        name_ar: "لوحات أسماء اللجان للأبواب وإرشادات أماكن الجلوس".into(),
        description: "Printable door placards displaying committee name, room/building, seat range, and directional guidance.".into(),
        description_ar: "لوحات إرشادية لتعليقها على أبواب اللجان والممرات توضح اسم اللجنة والموقع ونطاق أرقام الجلوس.".into(),
        allowed_relations: vec!["organization".into(), "exam_session".into(), "committees".into(), "rooms".into()],
        fields: {
            let mut f = org_and_context_fields();
            f.push(field("committee.name", "Committee Name", "اسم اللجنة", "text"));
            f.push(field("committee.number", "Committee #", "رقم اللجنة", "text"));
            f.push(field("committee.building", "Building / Floor", "المبنى / الدور", "text"));
            f.push(field("committee.room", "Room", "القاعة", "text"));
            f.push(field("committee.seating_from", "From Seat #", "من رقم جلوس", "text"));
            f.push(field("committee.seating_to", "To Seat #", "إلى رقم جلوس", "text"));
            f.push(field("committee.student_count", "Student Count", "عدد الطلاب", "number"));
            f
        },
        tables: vec![],
    });

    sources.push(DocForgeDataSourceSchema {
        key: "org.id_and_badges".into(),
        category: DocForgeCategory::Organizational,
        document_type: "ID_CARD".into(),
        name: "Student, Seating & Staff/Proctor ID Cards".into(),
        name_ar: "بطاقات الطلاب وأرقام الجلوس وبطاقات الموظفين والمراقبين".into(),
        description: "ID cards and badges with photo, barcode, QR code, seating number, and committee assignment.".into(),
        description_ar: "بطاقات تعريفية للطلاب وأرقام الجلوس وبطاقات الموظفين والمراقبين مع الباركود والرمز السريع.".into(),
        allowed_relations: vec!["organization".into(), "student".into(), "employee".into(), "seating".into()],
        fields: {
            let mut f = org_and_context_fields();
            f.extend(student_identity_fields());
            f.push(field("person.photo", "Photo", "الصورة الشخصية", "image"));
            f.push(field("person.barcode", "Barcode", "الباركود", "text"));
            f.push(field("person.qr_url", "Verification QR", "رمز التحقق QR", "qr"));
            f.push(field("employee.job_title", "Job Title / Role", "المسمى الوظيفي / الصفة", "text"));
            f.push(field("committee.name", "Assigned Committee", "اللجنة المكلف بها", "text"));
            f
        },
        tables: vec![],
    });

    // ═══════════════════════════════════════════════════════════════
    // 4. FINANCIAL & ACCOUNTING DOCUMENTS
    // ═══════════════════════════════════════════════════════════════

    sources.push(DocForgeDataSourceSchema {
        key: "finance.fee_collection".into(),
        category: DocForgeCategory::Finance,
        document_type: "FINANCE_REPORT".into(),
        name: "Tuition Fees, Collection & Arrears Report".into(),
        name_ar: "كشوف الرسوم الدراسية والتحصيل والمتأخرات".into(),
        description: "Student tuition fee schedules, payments collected, discounts, and outstanding balances/arrears.".into(),
        description_ar: "كشوف الرسوم الدراسية والمبالغ المحصلة والخصومات والمتأخرات المالية.".into(),
        allowed_relations: vec!["organization".into(), "academic_year".into(), "students".into(), "fees".into(), "payments".into()],
        fields: {
            let mut f = org_and_context_fields();
            f.push(field("summary.total_billed", "Total Billed", "إجمالي المستحق", "currency"));
            f.push(field("summary.total_paid", "Total Collected", "إجمالي المحصل", "currency"));
            f.push(field("summary.total_balance", "Total Arrears", "إجمالي المتبقي / المتأخرات", "currency"));
            f
        },
        tables: vec![DocForgeTableDef {
            key: "rows".into(),
            label: "Fee Collection Table".into(),
            label_ar: "جدول الرسوم والتحصيل والمتأخرات".into(),
            description: "Dynamic fee and payment rows per student or class.".into(),
            description_ar: "جدول ديناميكي للرسوم والتحصيل والمتبقي مع دعم التجميع حسب الصف والإجماليات.".into(),
            columns: vec![
                field("student_number", "Student #", "رقم الطالب", "text"),
                field("student_name", "Student Name", "اسم الطالب", "text"),
                field("class_name", "Class", "الصف", "text"),
                field("billed_amount", "Billed", "المستحق", "currency"),
                field("discount_amount", "Discount", "الخصم", "currency"),
                field("tax_amount", "Tax", "الضريبة", "currency"),
                field("paid_amount", "Paid", "المدفوع", "currency"),
                field("balance", "Balance", "المتبقي", "currency"),
                field("status", "Status", "الحالة", "status"),
            ],
            groupable_fields: vec!["class_name".into(), "status".into()],
            sortable_fields: vec!["balance".into(), "student_name".into()],
            aggregatable_fields: vec!["billed_amount".into(), "discount_amount".into(), "tax_amount".into(), "paid_amount".into(), "balance".into()],
        }],
    });

    sources.push(DocForgeDataSourceSchema {
        key: "finance.account_statement".into(),
        category: DocForgeCategory::Finance,
        document_type: "STATEMENT".into(),
        name: "Account Statement".into(),
        name_ar: "كشف الحساب المالي".into(),
        description: "Detailed debit/credit ledger statement with running balance for a student, guardian, or general ledger account.".into(),
        description_ar: "كشف حساب تفصيلي بالحركات المدينة والدائنة والرصيد التراكمي.".into(),
        allowed_relations: vec!["organization".into(), "accounts".into(), "journal_entries".into(), "payments".into()],
        fields: {
            let mut f = org_and_context_fields();
            f.push(field("account.code", "Account Code", "رقم الحساب", "text"));
            f.push(field("account.name", "Account Name", "اسم الحساب", "text"));
            f.push(field("summary.opening_balance", "Opening Balance", "الرصيد الافتتاحي", "currency"));
            f.push(field("summary.total_debit", "Total Debit", "إجمالي المدين", "currency"));
            f.push(field("summary.total_credit", "Total Credit", "إجمالي الدائن", "currency"));
            f.push(field("summary.closing_balance", "Closing Balance", "الرصيد الختامي", "currency"));
            f
        },
        tables: vec![DocForgeTableDef {
            key: "rows".into(),
            label: "Statement Transactions Table".into(),
            label_ar: "جدول حركات الحساب".into(),
            description: "Chronological ledger lines with debit, credit, and running balance.".into(),
            description_ar: "جدول حركات كشف الحساب مع التاريخ والبيان والمدين والدائن والرصيد.".into(),
            columns: vec![
                field("date", "Date", "التاريخ", "date"),
                field("reference", "Ref #", "المرجع", "text"),
                field("description", "Description", "البيان", "text"),
                field("debit", "Debit", "مدين", "currency"),
                field("credit", "Credit", "دائن", "currency"),
                field("running_balance", "Balance", "الرصيد", "currency"),
            ],
            groupable_fields: vec![],
            sortable_fields: vec!["date".into()],
            aggregatable_fields: vec!["debit".into(), "credit".into()],
        }],
    });

    sources.push(DocForgeDataSourceSchema {
        key: "finance.payment_receipt".into(),
        category: DocForgeCategory::Finance,
        document_type: "RECEIPT".into(),
        name: "Invoice & Payment Receipt".into(),
        name_ar: "الفاتورة وإيصال الدفع".into(),
        description: "Official payment receipt or tuition invoice with itemized lines, tax/discount, and payment method.".into(),
        description_ar: "فاتورة أو إيصال قبض رسمي يتضمن البنود والمبلغ المدفوع وطريقة الدفع.".into(),
        allowed_relations: vec!["organization".into(), "student".into(), "payment".into(), "invoice".into()],
        fields: {
            let mut f = org_and_context_fields();
            f.extend(student_identity_fields());
            f.push(field("receipt.number", "Receipt / Invoice #", "رقم الإيصال / الفاتورة", "text"));
            f.push(field("receipt.date", "Payment Date", "تاريخ الدفع", "date"));
            f.push(field("receipt.subtotal", "Subtotal", "المبلغ قبل الضريبة", "currency"));
            f.push(field("receipt.tax_rate", "Tax Rate (%)", "نسبة الضريبة (%)", "number"));
            f.push(field("receipt.tax_amount", "Tax Amount", "قيمة الضريبة", "currency"));
            f.push(field("receipt.amount", "Amount Paid", "المبلغ المدفوع", "currency"));
            f.push(field("$org.tax_id", "Organization Tax ID", "الرقم الضريبي للمنشأة", "text"));
            f.push(field("receipt.amount_in_words", "Amount in Words", "المبلغ كتابةً", "text"));
            f.push(field("receipt.payment_method", "Payment Method", "طريقة الدفع", "text"));
            f.push(field("receipt.cashier_name", "Cashier", "أمين الصندوق", "text"));
            f
        },
        tables: vec![DocForgeTableDef {
            key: "rows".into(),
            label: "Invoice Items Table".into(),
            label_ar: "جدول بنود الفاتورة / الإيصال".into(),
            description: "Itemized fee or payment lines.".into(),
            description_ar: "بنود الفاتورة أو الإيصال والمبالغ.".into(),
            columns: vec![
                field("item_name", "Item", "البند", "text"),
                field("quantity", "Qty", "الكمية", "number"),
                field("unit_amount", "Unit Price", "سعر الوحدة", "currency"),
                field("discount", "Discount", "الخصم", "currency"),
                field("tax_amount", "Tax", "الضريبة", "currency"),
                field("total", "Total", "الإجمالي", "currency"),
            ],
            groupable_fields: vec![],
            sortable_fields: vec![],
            aggregatable_fields: vec!["discount".into(), "tax_amount".into(), "total".into()],
        }],
    });

    sources.push(DocForgeDataSourceSchema {
        key: "finance.accounting_report".into(),
        category: DocForgeCategory::Finance,
        document_type: "ACCOUNTING_REPORT".into(),
        name: "Financial & Accounting Reports (Income/Expense, Trial Balance, Balance Sheet)".into(),
        name_ar: "التقارير المالية والمحاسبية (الإيرادات والمصروفات، ميزان المراجعة، الميزانية)".into(),
        description: "Unified accounting statement data source for Trial Balance, Income Statement, Balance Sheet, and Income/Expense reports.".into(),
        description_ar: "مصدر بيانات موحد لكشوف الإيرادات والمصروفات وميزان المراجعة وقائمة الدخل والميزانية العمومية.".into(),
        allowed_relations: vec!["organization".into(), "accounts".into(), "fiscal_period".into(), "journal_entries".into()],
        fields: {
            let mut f = org_and_context_fields();
            f.push(field("report.title", "Report Title", "عنوان التقرير", "text"));
            f.push(field("report.from_date", "From Date", "من تاريخ", "date"));
            f.push(field("report.to_date", "To Date", "إلى تاريخ", "date"));
            f.push(field("summary.total_revenue", "Total Revenue", "إجمالي الإيرادات", "currency"));
            f.push(field("summary.total_expense", "Total Expenses", "إجمالي المصروفات", "currency"));
            f.push(field("summary.net_income", "Net Surplus / Deficit", "صافي الفائض / العجز", "currency"));
            f
        },
        tables: vec![DocForgeTableDef {
            key: "rows".into(),
            label: "Accounting Accounts Table".into(),
            label_ar: "جدول الحسابات المحاسبية".into(),
            description: "Chart of accounts balances grouped by account category.".into(),
            description_ar: "جدول الحسابات وأرصدتها المدينة والدائنة قابل للتجميع حسب نوع الحساب.".into(),
            columns: vec![
                field("account_code", "Code", "رقم الحساب", "text"),
                field("account_name_ar", "Account", "اسم الحساب", "text"),
                field("account_type", "Category", "التصنيف", "text"),
                field("debit", "Debit", "مدين", "currency"),
                field("credit", "Credit", "دائن", "currency"),
                field("balance", "Net Balance", "الرصيد الصافي", "currency"),
            ],
            groupable_fields: vec!["account_type".into()],
            sortable_fields: vec!["account_code".into(), "balance".into()],
            aggregatable_fields: vec!["debit".into(), "credit".into(), "balance".into()],
        }],
    });

    for (key, document_type, category, name, name_ar, fields, table) in [
        (
            "finance.journal_entries",
            "VOUCHER",
            DocForgeCategory::Finance,
            "Journal voucher",
            "سند القيد",
            vec![
                field("voucher.number", "Number", "رقم السند", "text"),
                field(
                    "voucher.primaryName",
                    "Debit account",
                    "الحساب المدين",
                    "text",
                ),
                field(
                    "voucher.secondaryName",
                    "Credit account",
                    "الحساب الدائن",
                    "text",
                ),
                field("voucher.amount", "Amount", "المبلغ", "currency"),
            ],
            None,
        ),
        (
            "academic.class_schedule",
            "SCHEDULE",
            DocForgeCategory::Academic,
            "Timetable",
            "جدول الحصص",
            vec![
                field("schedule.title", "Title", "العنوان", "text"),
                field(
                    "schedule.periodName",
                    "Academic period",
                    "الفترة الدراسية",
                    "text",
                ),
            ],
            Some(DocForgeTableDef {
                key: "matrix".into(),
                label: "Timetable".into(),
                label_ar: "جدول الحصص".into(),
                description: "Lessons by day and time slot".into(),
                description_ar: "الحصص بحسب اليوم والفترة".into(),
                columns: vec![
                    field("slotName", "Slot", "الحصة", "text"),
                    field("timeRange", "Time", "الوقت", "text"),
                ],
                groupable_fields: Vec::new(),
                sortable_fields: Vec::new(),
                aggregatable_fields: Vec::new(),
            }),
        ),
    ] {
        let mut all_fields = org_and_context_fields();
        all_fields.extend(fields);
        sources.push(DocForgeDataSourceSchema {
            key: key.into(),
            category,
            document_type: document_type.into(),
            name: name.into(),
            name_ar: name_ar.into(),
            description: name.into(),
            description_ar: name_ar.into(),
            allowed_relations: Vec::new(),
            fields: all_fields,
            tables: table.into_iter().collect(),
        });
    }

    sources
}

/// Look up a specific typed DocForge data source schema by key.
pub fn find_docforge_data_source(key: &str) -> Option<DocForgeDataSourceSchema> {
    let normalized = key.trim().to_ascii_lowercase();
    list_docforge_data_sources()
        .into_iter()
        .find(|s| s.key.to_ascii_lowercase() == normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_covers_all_four_domains_with_typed_tables() {
        let all = list_docforge_data_sources();
        assert!(all.iter().any(|s| s.category == DocForgeCategory::Academic));
        assert!(all.iter().any(|s| s.category == DocForgeCategory::Exam));
        assert!(
            all.iter()
                .any(|s| s.category == DocForgeCategory::Organizational)
        );
        assert!(all.iter().any(|s| s.category == DocForgeCategory::Finance));

        let term =
            find_docforge_data_source("academic.term_result").expect("term_result must exist");
        assert_eq!(term.tables.len(), 1);
        assert_eq!(term.tables[0].label_ar, "جدول الدرجات");
        assert!(!term.tables[0].columns.is_empty());
        assert!(!term.allowed_relations.is_empty());
    }
}
