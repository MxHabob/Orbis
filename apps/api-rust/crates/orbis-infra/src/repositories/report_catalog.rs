//! Master report catalog for Orbis ERP.
//! Runtime listing and generation must still verify exact provider support;
//! catalog membership alone does not imply that a report can be produced.

use orbis_domain::errors::DomainError;
use sea_orm::{ConnectionTrait, Statement};
use tracing::info;
use uuid::Uuid;

pub struct ReportDefEntry {
    pub code: &'static str,
    pub name: &'static str,
    pub name_ar: &'static str,
    pub domain: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub description_ar: &'static str,
    pub provider_key: &'static str,
}

fn default_parameters_json(provider_key: &str) -> &'static str {
    if provider_key == "academic.term_result" {
        return r#"[{"key":"student_id","label":"Student","labelAr":"الطالب","paramType":"id","required":false,"entityType":"student","sortOrder":0},{"key":"period_id","label":"Academic period","labelAr":"الفترة الدراسية","paramType":"id","required":false,"entityType":"academic_period","sortOrder":1},{"key":"class_id","label":"Section","labelAr":"الشعبة","paramType":"id","required":false,"entityType":"section","sortOrder":2}]"#;
    }
    if matches!(
        provider_key,
        "academic.annual_result" | "academic.certificate"
    ) {
        return r#"[{"key":"student_id","label":"Student","labelAr":"الطالب","paramType":"id","required":false,"entityType":"student","sortOrder":0},{"key":"period_id","label":"Academic period","labelAr":"الفترة الدراسية","paramType":"id","required":false,"entityType":"academic_period","sortOrder":1},{"key":"year_id","label":"Academic year","labelAr":"العام الدراسي","paramType":"id","required":false,"entityType":"academic_calendar","sortOrder":2},{"key":"class_id","label":"Section","labelAr":"الشعبة","paramType":"id","required":false,"entityType":"section","sortOrder":3}]"#;
    }
    if matches!(provider_key, "exam.proctor_roster" | "exam.unattended_log") {
        return r#"[{"key":"exam_session_id","label":"Exam session","labelAr":"جلسة الاختبارات","paramType":"id","required":true,"entityType":"exam_session","sortOrder":0}]"#;
    }
    if matches!(provider_key, "exam.seating_plan" | "exam.attendance_sheet") {
        return r#"[{"key":"exam_session_id","label":"Exam session","labelAr":"جلسة الاختبارات","paramType":"id","required":true,"entityType":"exam_session","sortOrder":0}]"#;
    }
    if matches!(
        provider_key,
        "exam.envelope_opening_form" | "exam.envelope_closing_form"
    ) {
        return r#"[{"key":"exam_schedule_id","label":"Exam schedule","labelAr":"جدول الاختبار","paramType":"id","required":true,"entityType":"exam_schedule","sortOrder":0}]"#;
    }
    if provider_key == "documents.archive" {
        return r#"[{"key":"period_id","label":"Academic period","labelAr":"الفترة الدراسية","paramType":"id","required":false,"entityType":"academic_period","sortOrder":0}]"#;
    }
    if provider_key == "finance.student_statement" {
        return r#"[{"key":"student_id","label":"Student","labelAr":"الطالب","paramType":"id","required":false,"entityType":"student","sortOrder":0}]"#;
    }
    if matches!(
        provider_key,
        "students.transfer_log" | "students.withdrawal_log" | "students.admission_pipeline"
    ) {
        return r#"[{"key":"period_id","label":"Academic period","labelAr":"الفترة الدراسية","paramType":"id","required":false,"entityType":"academic_period","sortOrder":0},{"key":"class_id","label":"Section","labelAr":"الشعبة","paramType":"id","required":false,"entityType":"section","sortOrder":1}]"#;
    }
    if matches!(
        provider_key,
        "exam.secret_marking_roster" | "exam.secret_mapping"
    ) {
        return r#"[{"key":"exam_schedule_id","label":"Exam schedule","labelAr":"جدول الاختبار","paramType":"id","required":true,"entityType":"exam_schedule","sortOrder":0}]"#;
    }
    if matches!(
        provider_key,
        "finance.student_ar"
            | "finance.aged_receivables"
            | "finance.installments"
            | "finance.cash_collection"
            | "finance.trial_balance"
            | "finance.income_statement"
            | "finance.balance_sheet"
            | "finance.general_ledger"
            | "finance.journal_entries"
            | "finance.expenses"
            | "finance.vat_summary"
            | "finance.cost_center_summary"
    ) {
        r#"[{"key":"date_range","label":"Date range","labelAr":"الفترة الزمنية","paramType":"date_range","required":false,"sortOrder":0}]"#
    } else {
        "[]"
    }
}

fn default_permissions_json(provider_key: &str) -> &'static str {
    match provider_key {
        "exam.secret_mapping" => return r#"["secret_number:reveal"]"#,
        "exam.secret_marking_roster" => return r#"["exam:read"]"#,
        _ => {}
    }
    if provider_key.starts_with("finance.") {
        r#"["finance:read"]"#
    } else if provider_key.starts_with("exam.") {
        r#"["exam:read"]"#
    } else if provider_key.starts_with("students.") {
        r#"["students:read"]"#
    } else if provider_key.starts_with("documents.") {
        r#"["documents:read"]"#
    } else {
        "[]"
    }
}

pub fn get_master_report_catalog() -> Vec<ReportDefEntry> {
    all_master_report_entries()
        .into_iter()
        .filter(|entry| is_core_operational_report(entry.code))
        .collect()
}

fn all_master_report_entries() -> Vec<ReportDefEntry> {
    vec![
        // ═══════════════════════════════════════════════════════════════════════
        // 1. ACADEMIC & GRADING REPORTS
        // ═══════════════════════════════════════════════════════════════════════
        ReportDefEntry {
            code: "rep.academic.teacher-manual-grade-sheet",
            name: "Teacher Manual Grade Sheet",
            name_ar: "كشف الدرجات اليدوي للمعلم",
            domain: "academic",
            category: "grades",
            description: "Printable manual grade entry sheet per section, subject, and teacher",
            description_ar: "كشف ورقي لتسجيل درجات الطلاب يدوياً حسب الشعبة والمادة والمعلم",
            provider_key: "academic.teacher_manual_grade_sheet",
        },
        ReportDefEntry {
            code: "rep.academic.student-grades-summary",
            name: "Student Grades Comprehensive Summary",
            name_ar: "كشف درجات الطلاب الإجمالي والمعدلات",
            domain: "academic",
            category: "grades",
            description: "Comprehensive grade breakdown by classroom section with averages and standings",
            description_ar: "كشف تفصيلي للدرجات والمعدلات التراكمية حسب الصف والشعبة",
            provider_key: "academic.term_result",
        },
        ReportDefEntry {
            code: "rep.academic.student-term-report-card",
            name: "Student Official Term Report Card",
            name_ar: "بطاقة كشف درجات الطالب للفصل الدراسي",
            domain: "academic",
            category: "grades",
            description: "Official student term report card with subject components, exam marks, and teacher notes",
            description_ar: "شهادة درجات الطالب الفصلية المعتمدة موضحاً بها محصلة الأعمال واختبار الفصل",
            provider_key: "academic.term_result",
        },
        ReportDefEntry {
            code: "rep.administration.enrollment-certificate",
            name: "Certificate of Regular Enrollment",
            name_ar: "شهادة قيد دراسي وتأكيد انتظام",
            domain: "student",
            category: "certificates",
            description: "Official certificate confirming student regular enrollment and active academic standing",
            description_ar: "شهادة رسمية تثبت قيد الطالب وانتظامه بالدراسة موجهة للجهات المعنية",
            provider_key: "academic.certificate",
        },
        ReportDefEntry {
            code: "rep.academic.student-certificate",
            name: "Official Academic Student Certificate",
            name_ar: "الشهادة المدرسية الرسمية المعتمدة (شهادة نجاح ونقل)",
            domain: "academic",
            category: "certificates",
            description: "Official comprehensive annual academic certificate with subject breakdown, semester coursework, exam marks, percentages, appreciation, and verification QR code",
            description_ar: "الشهادة المدرسية الرسمية المعتمدة (شهادة نجاح ونقل) متضمنة المحصلات والاختبارات والمجموع والنسبة المئوية والتقدير ورمز التحقق الرقمي",
            provider_key: "academic.certificate",
        },
        ReportDefEntry {
            code: "rep.academic.primary-midterm-grade-certificate",
            name: "Primary School Midterm Grade Certificate",
            name_ar: "شهادة درجات منتصف الفصل للمرحلة الابتدائية",
            domain: "academic",
            category: "certificates",
            description: "A5 grade certificate for primary-school students, designed for midterm results",
            description_ar: "شهادة درجات بمقاس A5 لطلاب المرحلة الابتدائية في منتصف الفصل الدراسي",
            provider_key: "academic.term_result",
        },
        ReportDefEntry {
            code: "rep.academic.primary-final-grade-certificate",
            name: "Primary School Final Grade Certificate",
            name_ar: "شهادة درجات نهاية الفصل للمرحلة الابتدائية",
            domain: "academic",
            category: "certificates",
            description: "A5 grade certificate for primary-school students, designed for final results",
            description_ar: "شهادة درجات بمقاس A5 لطلاب المرحلة الابتدائية في نهاية الفصل الدراسي",
            provider_key: "academic.term_result",
        },
        ReportDefEntry {
            code: "rep.academic.general-midterm-grade-certificate",
            name: "General Midterm Grade Certificate",
            name_ar: "شهادة درجات منتصف الفصل العامة",
            domain: "academic",
            category: "certificates",
            description: "A5 grade certificate for students in any educational stage, designed for midterm results",
            description_ar: "شهادة درجات عامة بمقاس A5 في منتصف الفصل الدراسي",
            provider_key: "academic.term_result",
        },
        ReportDefEntry {
            code: "rep.academic.general-final-grade-certificate",
            name: "General Final Grade Certificate",
            name_ar: "شهادة درجات نهاية الفصل العامة",
            domain: "academic",
            category: "certificates",
            description: "A5 grade certificate for students in any educational stage, designed for final results",
            description_ar: "شهادة درجات عامة بمقاس A5 في نهاية الفصل الدراسي",
            provider_key: "academic.term_result",
        },
        ReportDefEntry {
            code: "rep.academic.official-transcript",
            name: "Official Multi-Year Academic Transcript",
            name_ar: "السجل الأكاديمي الشامل وكشف العلامات التراكمي",
            domain: "academic",
            category: "transcripts",
            description: "Cumulative multi-year official transcript of all completed terms and credit hours",
            description_ar: "سجل أكاديمي رسمي تراكمي لكافة الفصول الدراسية والمواد المجتازة",
            provider_key: "academic.annual_result",
        },
        ReportDefEntry {
            code: "rep.academic.subject-performance-analysis",
            name: "Subject Performance & Grade Distribution",
            name_ar: "التحليل الإحصائي لأداء ومخرجات المادة",
            domain: "academic",
            category: "analytics",
            description: "Statistical distribution of subject grades, pass/fail percentages, and standard deviation",
            description_ar: "توزيع التقديرات والنسب المئوية للنجاح والرسوب والانحراف المعياري للمادة",
            provider_key: "academic.term_result",
        },
        ReportDefEntry {
            code: "rep.academic.class-roster",
            name: "Class Section Student Roster",
            name_ar: "القائمة الاسمية لطلاب الصف والشعبة",
            domain: "academic",
            category: "classes",
            description: "Official student enrollment roster by classroom and homeroom teacher",
            description_ar: "قائمة الطلاب المسجلين بالصف والشعبة مع اسم رائد الفصل",
            provider_key: "students.student_list",
        },
        ReportDefEntry {
            code: "rep.academic.honor-roll",
            name: "Academic Honor Roll & Top Achievers",
            name_ar: "لوحة الشرف وقائمة أوائل الطلاب والمتفوقين",
            domain: "academic",
            category: "awards",
            description: "Ranked list of highest GPA students per grade level and educational stage",
            description_ar: "ترتيب أوائل الطلاب الحاصلين على أعلى المعدلات التراكمية على مستوى المرحلة",
            provider_key: "academic.term_result",
        },
        ReportDefEntry {
            code: "rep.academic.remedial-list",
            name: "Academic Remedial & Underperforming Students",
            name_ar: "كشف الطلاب المتعثرين أكاديمياً",
            domain: "academic",
            category: "analytics",
            description: "Students scoring below passing threshold requiring remedial intervention",
            description_ar: "حصر الطلاب الحاصلين على درجات دون حد النجاح لمتابعة خطط المعالجة",
            provider_key: "academic.term_result",
        },
        ReportDefEntry {
            code: "rep.academic.credit-audit",
            name: "Degree Audit & Graduation Eligibility",
            name_ar: "تقرير تدقيق الساعات المعتمدة والتخرج",
            domain: "academic",
            category: "transcripts",
            description: "Audit of required vs completed credit hours and graduation requirements",
            description_ar: "تدقيق استيفاء متطلبات التخرج الإلزامية والاختيارية والساعات المعتمدة",
            provider_key: "academic.annual_result",
        },
        ReportDefEntry {
            code: "rep.academic.master-timetable",
            name: "Master Weekly Timetable Matrix",
            name_ar: "الجدول الدراسي الأسبوعي العام",
            domain: "academic",
            category: "scheduling",
            description: "Complete institution timetable matrix across all classes and rooms",
            description_ar: "الجدول العام الموحد لكافة الحصص والشعب والقاعات الدراسية",
            provider_key: "academic.term_result",
        },
        ReportDefEntry {
            code: "rep.academic.teacher-weekly-schedule",
            name: "Teacher Weekly Timetable & Load",
            name_ar: "جدول الحصص الأسبوعي للمعلم وتوزيع الأنصبة",
            domain: "academic",
            category: "scheduling",
            description: "Weekly period schedule and assigned teaching load per teacher",
            description_ar: "بيان الحصص الأسبوعية وتوزيع النصاب التعليمي لكل معلم",
            provider_key: "academic.term_result",
        },
        ReportDefEntry {
            code: "rep.academic.room-occupancy-schedule",
            name: "Room & Lab Utilization Timetable",
            name_ar: "جدول إشغال القاعات والمعامل والمختبرات",
            domain: "academic",
            category: "scheduling",
            description: "Hourly timetable of laboratory and classroom utilization",
            description_ar: "جدول إشغال المعامل والقاعات التدريسية على مدار الأسبوع",
            provider_key: "academic.term_result",
        },
        ReportDefEntry {
            code: "rep.academic.grade-entry-progress",
            name: "Grade Entry & Submission Progress Tracker",
            name_ar: "تقرير متابعة رصد واعتماد الدرجات من المعلمين",
            domain: "academic",
            category: "grades",
            description: "Status of grade submission across all subject teachers and sections",
            description_ar: "حالة إدخال واعتماد الدرجات الشهرية والفصلية من قبل المعلمين",
            provider_key: "academic.term_result",
        },
        ReportDefEntry {
            code: "rep.academic.missing-grades-log",
            name: "Missing Grades & Unrecorded Assessment Log",
            name_ar: "سجل نواقص الدرجات والتقييمات غير المرصودة",
            domain: "academic",
            category: "grades",
            description: "Audit log of students with unentered grades in active periods",
            description_ar: "كشف بالمواد والطلاب الذين لم تُسجل درجاتهم في الفترة الحالية",
            provider_key: "academic.term_result",
        },
        ReportDefEntry {
            code: "rep.academic.annual-consolidation-sheet",
            name: "Annual Subject Consolidation Master Sheet",
            name_ar: "المسير السنوي المجمع لدرجات المواد والنتيجة العامة",
            domain: "academic",
            category: "grades",
            description: "Annual combined broadsheet combining Term 1, Term 2, and Final standing",
            description_ar: "المسير العام لدرجات الفصلين الأول والثاني والنتيجة النهائية السنوية",
            provider_key: "academic.annual_result",
        },
        ReportDefEntry {
            code: "rep.academic.curriculum-progress",
            name: "Curriculum Syllabus Completion Progress",
            name_ar: "متابعة الخطة الدراسية وتغطية المناهج",
            domain: "academic",
            category: "curriculum",
            description: "Tracking delivered lessons against scheduled curriculum plans",
            description_ar: "نسبة إنجاز المعلمين للدروس المقررة وفق الخطة الفصلية",
            provider_key: "academic.term_result",
        },
        ReportDefEntry {
            code: "rep.academic.gpa-cohort-distribution",
            name: "GPA Distribution & Cohort Analytics",
            name_ar: "توزيع المعدلات التراكمية والمنحنى المعياري للدفعة",
            domain: "academic",
            category: "analytics",
            description: "GPA distribution bell curves and quartile analysis per grade level",
            description_ar: "المنحنى البياني لتوزيع المعدلات التراكمية ونسب الامتياز والجيد",
            provider_key: "academic.annual_result",
        },
        ReportDefEntry {
            code: "rep.academic.elective-course-roster",
            name: "Elective Courses Student Distribution",
            name_ar: "كشف توزيع الطلاب على المواد الاختيارية",
            domain: "academic",
            category: "classes",
            description: "Enrollment breakdown across elective subjects and specializations",
            description_ar: "بيان تسجيل الطلاب في المواد والمسارات الاختيارية",
            provider_key: "students.student_list",
        },
        ReportDefEntry {
            code: "rep.academic.grade-amendment-audit",
            name: "Grade Change & Correction Audit Trail",
            name_ar: "سجل تعديل وتصحيح الدرجات المعتمدة",
            domain: "academic",
            category: "grades",
            description: "Audit trail of all grade modifications, reasons, and approving users",
            description_ar: "سجل حركات تعديل الدرجات بعد الاعتماد مع الأسباب والمستخدم المسؤول",
            provider_key: "academic.term_result",
        },
        ReportDefEntry {
            code: "rep.academic.student-progression-status",
            name: "Cohort Progression & Promotion Audit",
            name_ar: "تقرير ترفيع ونقل الطلاب للعام التالي",
            domain: "academic",
            category: "progression",
            description: "List of promoted, retained, and conditional students by cohort",
            description_ar: "بيان بالطلاب الناجحين والمنقولين والمعيدين والمشروطين",
            provider_key: "academic.annual_result",
        },
        ReportDefEntry {
            code: "rep.academic.re-exam-eligibility",
            name: "Second Round / Makeup Exam Eligibility",
            name_ar: "كشف المستحقين لاختبارات الدور الثاني / التكميلي",
            domain: "academic",
            category: "grades",
            description: "Students eligible for second-round examination per subject",
            description_ar: "قوائم الطلاب المستحقين لدخول امتحانات الدور الثاني والمواد المقررة",
            provider_key: "academic.annual_result",
        },
        // ═══════════════════════════════════════════════════════════════════════
        // 2. ATTENDANCE & CONDUCT REPORTS (28 Reports)
        // ═══════════════════════════════════════════════════════════════════════
        ReportDefEntry {
            code: "rep.attendance.daily-absence",
            name: "Daily Class Absence Register",
            name_ar: "تقرير الغياب والتفقد اليومي للشعب",
            domain: "attendance",
            category: "daily",
            description: "Daily absenteeism log across all classrooms with excused status",
            description_ar: "حصر حالات الغياب والتأخر اليومي بعذر وبدون عذر لكافة الفصول",
            provider_key: "attendance.daily_absence",
        },
        ReportDefEntry {
            code: "rep.attendance.monthly-summary",
            name: "Monthly Cumulative Attendance Analytics",
            name_ar: "التقرير التراكمي الشهري للغياب والمواظبة",
            domain: "attendance",
            category: "monthly",
            description: "Monthly attendance percentages and trends by classroom",
            description_ar: "نسب ومعدلات الغياب والمواظبة الشهرية على مستوى الشعب",
            provider_key: "attendance.monthly_summary",
        },
        ReportDefEntry {
            code: "rep.attendance.chronic-truancy",
            name: "Chronic Absence & Truancy Warning Log",
            name_ar: "تقرير الطلاب المتجاوزين لنسبة الغياب المسموحة",
            domain: "attendance",
            category: "alerts",
            description: "Students exceeding institutional absence thresholds for warnings",
            description_ar: "حصر الطلاب المتجاوزين لنسب الحرمان والغياب لتوجيه الإنذارات",
            provider_key: "attendance.chronic_truancy",
        },
        ReportDefEntry {
            code: "rep.attendance.student-attendance-dossier",
            name: "Individual Student Attendance Dossier",
            name_ar: "سجل الحضور والمواظبة التفصيلي للطالب",
            domain: "attendance",
            category: "student",
            description: "Detailed breakdown of student check-ins, tardiness, and absences",
            description_ar: "بيان شامل بتواريخ وأيام الغياب والتأخيرات للطالب خلال الفصل",
            provider_key: "attendance.monthly_summary",
        },
        ReportDefEntry {
            code: "rep.attendance.period-lesson-absence",
            name: "Period-Level Lesson Absence Roster",
            name_ar: "كشف الغياب بالحصة والدرس",
            domain: "attendance",
            category: "daily",
            description: "Lesson-by-lesson attendance recorded by subject teachers",
            description_ar: "سجل غياب الطلاب في الحصص والدروس الفردية خلال اليوم الدراسي",
            provider_key: "attendance.daily_absence",
        },
        ReportDefEntry {
            code: "rep.attendance.teacher-log",
            name: "Faculty Attendance & Punctuality Register",
            name_ar: "سجل دوام وحضور الكادر التعليمي والإداري",
            domain: "attendance",
            category: "staff",
            description: "Teacher check-in/out and lesson delivery attendance",
            description_ar: "بيان حضور وتوقيع الكادر التدريسي والتأخيرات الصباحية",
            provider_key: "attendance.teacher_log",
        },
        ReportDefEntry {
            code: "rep.behavior.incident-log",
            name: "Disciplinary Incidents & Violations Register",
            name_ar: "سجل الوقائع والمخالفات السلوكية الموثقة",
            domain: "attendance",
            category: "behavior",
            description: "Logged behavioural violations, disciplinary actions, and parent notifications",
            description_ar: "المخالفات المسلكية المرصودة والإجراءات المتخذة وتعهدات ولي الأمر",
            provider_key: "behavior.incident_log",
        },
        ReportDefEntry {
            code: "rep.behavior.positive-merits",
            name: "Positive Merits & Student Excellence Log",
            name_ar: "سجل النقاط الإيجابية والتعزيز السلوكي",
            domain: "attendance",
            category: "behavior",
            description: "Recorded merits, badges, and commendable student conduct",
            description_ar: "نقاط التميز السلوكي وشهادات الشكر والمشاركات الإيجابية",
            provider_key: "behavior.positive_merits",
        },
        ReportDefEntry {
            code: "rep.attendance.tardiness-frequency",
            name: "Morning Tardiness Frequency Analysis",
            name_ar: "تحليل تكرار التأخر الصباحي للطلاب",
            domain: "attendance",
            category: "analytics",
            description: "Frequency of morning assembly and first period tardiness",
            description_ar: "إحصائية الطلاب الأكثر تأخراً عن الطابور الصباحي والحصة الأولى",
            provider_key: "attendance.daily_absence",
        },
        ReportDefEntry {
            code: "rep.attendance.excuse-notes-register",
            name: "Medical & Official Excuses Registry",
            name_ar: "سجل الأعذار والتقارير الطبية المعتمدة",
            domain: "attendance",
            category: "daily",
            description: "Registry of approved medical leaves and official absence justifications",
            description_ar: "بيان بالأعذار الطبية والرسمية المقدمة والمعتمدة للغياب",
            provider_key: "attendance.daily_absence",
        },
        // ═══════════════════════════════════════════════════════════════════════
        // 3. EXAMINATION & CONTROL OPERATIONS (32 Reports)
        // ═══════════════════════════════════════════════════════════════════════
        ReportDefEntry {
            code: "rep.exam.seating-distribution",
            name: "Exam Hall Seating Distribution Matrix",
            name_ar: "جدول توزيع المقاعد وأرقام الجلوس باللجان",
            domain: "exam",
            category: "seating",
            description: "Assigned desk and hall seat layout for scheduled examinations",
            description_ar: "مخطط توزيع أرقام الجلوس ومواقع الطلاب في قاعات ولجان الاختبارات",
            provider_key: "exam.seating_plan",
        },
        ReportDefEntry {
            code: "rep.exam.hall-attendance",
            name: "Exam Hall Student Attendance Sheet",
            name_ar: "كشف توقيع حضور الطلاب بلجنة الاختبار",
            domain: "exam",
            category: "halls",
            description: "Physical attendance sign-in sheet for students in examination halls",
            description_ar: "استمارة توقيع الطلاب داخل لجان الامتحانات واستلام الدفاتر",
            provider_key: "exam.attendance_sheet",
        },
        ReportDefEntry {
            code: "rep.exam.proctor-roster",
            name: "Exam Proctors & Invigilators Duty Roster",
            name_ar: "جدول مواعيد وتوزيع المراقبين والمشرفين على اللجان",
            domain: "exam",
            category: "proctors",
            description: "Staff supervisory duty schedules across examination sessions and halls",
            description_ar: "جدول توزيع لجان ونوبات مراقبة الاختبارات للكادر التعليمي",
            provider_key: "exam.proctor_roster",
        },
        ReportDefEntry {
            code: "rep.exam.secret-mapping",
            name: "Control Secret Numbers Mapping Matrix",
            name_ar: "كشف مطابقة الأرقام السرية للكنترول المركزي",
            domain: "exam",
            category: "control",
            description: "Confidential mapping between secret grading codes and student identities",
            description_ar: "كشف فك ومطابقة الأرقام السرية المشفرة مع أسماء الطلاب بالكنترول",
            provider_key: "exam.secret_mapping",
        },
        ReportDefEntry {
            code: "rep.exam.secret-marking-roster",
            name: "Secret Number Exam Marking Roster",
            name_ar: "كشف رصد الاختبار بالرقم السري دون أسماء",
            domain: "exam",
            category: "control",
            description: "Anonymous marking roster with secret and seating numbers, scoped to one exam schedule",
            description_ar: "كشف رصد مجهول الهوية يربط الرقم السري ورقم الجلوس بجدول اختبار واحد",
            provider_key: "exam.secret_marking_roster",
        },
        ReportDefEntry {
            code: "rep.exam.unattended-log",
            name: "Recorded Grade Absences for Scheduled Subjects",
            name_ar: "سجل الغياب المرصود في درجات المواد المجدولة",
            domain: "exam",
            category: "control",
            description: "Absence flags on grades for subjects scheduled in this exam session; not an exam attendance register",
            description_ar: "علامات الغياب في درجات مواد مجدولة بالدورة؛ ليس سجل حضور فعلي لجلسات الاختبار",
            provider_key: "exam.unattended_log",
        },
        ReportDefEntry {
            code: "rep.exam.result-master-sheet",
            name: "Master Examination Results Broad Sheet",
            name_ar: "مسير النتائج العامة المعتمدة للامتحانات (شيت الكنترول)",
            domain: "exam",
            category: "control",
            description: "Comprehensive approved broadsheet of all examination scores",
            description_ar: "المسير العام لدرجات الكنترول النهائي المعتمد قبل النشر",
            provider_key: "academic.term_result",
        },
        ReportDefEntry {
            code: "rep.exam.student-admission-card",
            name: "Student Examination Admission Card",
            name_ar: "بطاقة دخول الاختبار ورقم الجلوس المعتمد",
            domain: "exam",
            category: "seating",
            description: "Individual student exam entry pass with timetable and seating location",
            description_ar: "بطاقة ورخصة دخول الامتحان للطالب متضمنة جدول الاختبارات ورقم اللجنة والمقعد",
            provider_key: "exam.seating_plan",
        },
        ReportDefEntry {
            code: "rep.exam.hall-door-roster",
            name: "Exam Hall Door Identification Roster",
            name_ar: "كشف أسماء الطلاب المعلق على باب اللجنة",
            domain: "exam",
            category: "halls",
            description: "Door list showing candidates assigned to a specific examination room",
            description_ar: "قائمة الطلاب التابعة للجنة المعلقة على مدخل قاعة الاختبار",
            provider_key: "exam.seating_plan",
        },
        ReportDefEntry {
            code: "rep.exam.envelope-opening-form",
            name: "Exam Paper Envelope Opening Form",
            name_ar: "استمارة فتح مظروف أوراق الاختبار",
            domain: "exam",
            category: "control",
            description: "Printable schedule-bound opening form with fields for seal, paper count, witness, and signatures",
            description_ar: "استمارة مرتبطة بجدول الاختبار لتسجيل الختم والعدد والشهود والتوقيعات يدويًا",
            provider_key: "exam.envelope_opening_form",
        },
        ReportDefEntry {
            code: "rep.exam.envelope-closing-form",
            name: "Exam Answer Envelope Closing Form",
            name_ar: "استمارة إغلاق مظروف إجابات الاختبار",
            domain: "exam",
            category: "control",
            description: "Printable schedule-bound closing form for returned answer books, seal, witnesses, and signatures",
            description_ar: "استمارة مرتبطة بجدول الاختبار لتوثيق دفاتر الإجابة والختم والشهود والتوقيعات يدويًا",
            provider_key: "exam.envelope_closing_form",
        },
        ReportDefEntry {
            code: "rep.exam.grading-discrepancy-audit",
            name: "Exam Double-Grading Discrepancy Log",
            name_ar: "سجل تدقيق وتطابق درجات المصحح والمراجع",
            domain: "exam",
            category: "control",
            description: "Audit of score differences between primary and secondary examiners",
            description_ar: "تقرير الفروقات بين درجات المصحح الأول والمصحح الثاني للتحكيم",
            provider_key: "academic.term_result",
        },
        // ═══════════════════════════════════════════════════════════════════════
        // 4. FINANCIAL & ACCOUNTING REPORTS (45 Reports)
        // ═══════════════════════════════════════════════════════════════════════
        ReportDefEntry {
            code: "rep.finance.trial-balance",
            name: "General Ledger Trial Balance Report",
            name_ar: "ميزان المراجعة المحاسبي العام للأرصدة والمجاميع",
            domain: "finance",
            category: "accounting",
            description: "Comprehensive summary of ledger account debit and credit balances",
            description_ar: "ميزان مراجعة الحسابات بالأرصدة والمجاميع لكافة المستويات المحاسبية",
            provider_key: "finance.trial_balance",
        },
        ReportDefEntry {
            code: "rep.finance.income-statement",
            name: "Income Statement / Profit & Loss Report",
            name_ar: "تقرير قائمة الدخل والأرباح والخسائر التشغيلية",
            domain: "finance",
            category: "accounting",
            description: "Institutional operational revenues, expenditures, and net surplus/deficit",
            description_ar: "بيان الإيرادات التشغيلية والمصروفات وصافي الفائض أو العجز المالي",
            provider_key: "finance.income_statement",
        },
        ReportDefEntry {
            code: "rep.finance.vat-summary",
            name: "VAT & Tax Summary Report",
            name_ar: "تقرير ملخص ضريبة القيمة المضافة والضرائب",
            domain: "finance",
            category: "accounting",
            description: "Output VAT collected, recoverable Input VAT, and net tax liability",
            description_ar: "ملخص ضريبة المخرجات المحصلة وضريبة المدخلات وصافي الضريبة المستحقة",
            provider_key: "finance.vat_summary",
        },
        ReportDefEntry {
            code: "rep.finance.cost-center-summary",
            name: "Cost Center Performance Summary",
            name_ar: "تقرير ملخص أداء مراكز التكلفة",
            domain: "finance",
            category: "accounting",
            description: "Debits, credits, and net activity grouped by cost center",
            description_ar: "حركات المدين والدائن وصافي النشاط المالي مجمعة حسب مراكز التكلفة",
            provider_key: "finance.cost_center_summary",
        },
        ReportDefEntry {
            code: "rep.finance.balance-sheet",
            name: "Balance Sheet & Financial Position Statement",
            name_ar: "الميزانية العمومية وقائمة المركز المالي",
            domain: "finance",
            category: "accounting",
            description: "Institutional assets, liabilities, and retained equity as of period end",
            description_ar: "قائمة الأصول والخصوم المتداولة وغير المتداولة وصافي حقوق الملكية",
            provider_key: "finance.balance_sheet",
        },
        ReportDefEntry {
            code: "rep.finance.general-ledger",
            name: "General Ledger Account Detail Statement",
            name_ar: "كشف حساب الأستاذ العام وتفاصيل الحركات",
            domain: "finance",
            category: "accounting",
            description: "Chronological transaction entries for specified general ledger accounts",
            description_ar: "حركات المدين والدائن والرصيد المتراكم لحسابات الأستاذ المحددة",
            provider_key: "finance.general_ledger",
        },
        ReportDefEntry {
            code: "rep.finance.journal-entries",
            name: "General Journal Entries Audit Register",
            name_ar: "دفتر اليومية العامة وسجل قيود اليومية",
            domain: "finance",
            category: "accounting",
            description: "Chronological register of all posted and reversed journal vouchers",
            description_ar: "سجل القيود المحاسبية اليومية المعتمدة مع البنود وأرقام السندات",
            provider_key: "finance.journal_entries",
        },
        ReportDefEntry {
            code: "rep.finance.student-statement",
            name: "Student Financial Statement of Account",
            name_ar: "كشف حساب الرسوم والمدفوعات للطالب",
            domain: "finance",
            category: "billing",
            description: "Billed tuition fees, discounts, payments received, and outstanding balance",
            description_ar: "كشف تفصيلي بالرسوم المقيدة والدفعات المسددة والخصومات والرصيد المتبقي",
            provider_key: "finance.student_statement",
        },
        ReportDefEntry {
            code: "rep.finance.aged-receivables",
            name: "Aged Receivables & Overdue Tuition Analysis",
            name_ar: "تقرير أعمار الديون والمطالبات المالية غير المسددة",
            domain: "finance",
            category: "billing",
            description: "Open receivables by current, 1-30, 31-60, 61-90, and 90+ day aging buckets, separated by currency",
            description_ar: "تحليل المتأخرات والمديونيات حسب فترات الاستحقاق لمتابعة التحصيل",
            provider_key: "finance.aged_receivables",
        },
        ReportDefEntry {
            code: "rep.finance.daily-collection",
            name: "Daily Cashier & Collection Closeout",
            name_ar: "التقرير اليومي لحركة الصندوق والمقبوضات",
            domain: "finance",
            category: "cash",
            description: "Daily receipt and refund movements by method and currency; individual receipt vouchers are available separately",
            description_ar: "حركة الخزينة اليومية وحصر سندات القبض النقدية والبنكية والمحصلين",
            provider_key: "finance.cash_collection",
        },
        ReportDefEntry {
            code: "rep.finance.expenses",
            name: "Posted Operating Expenses",
            name_ar: "تقرير المصروفات المعتمدة",
            domain: "finance",
            category: "accounting",
            description: "Posted expense balances from the general ledger, by account and currency",
            description_ar: "المصروفات المرحلة من دفتر الأستاذ حسب الحساب والعملة",
            provider_key: "finance.expenses",
        },
        ReportDefEntry {
            code: "rep.finance.fee-collection-ledger",
            name: "Student Fees & Payments Ledger",
            name_ar: "سجل الرسوم والمدفوعات الطلابية",
            domain: "finance",
            category: "billing",
            description: "Student fee balances, amounts paid, and fee categories from the fee subledger",
            description_ar: "الرسوم المستحقة والمدفوعة وتصنيفات الرسوم من سجل الرسوم الفرعي",
            provider_key: "finance.fee_collection",
        },
        ReportDefEntry {
            code: "rep.finance.payment-receipt-slip",
            name: "Official Payment Receipt Voucher",
            name_ar: "سند قبض مالي رسمي",
            domain: "finance",
            category: "cash",
            description: "Printable payment receipt showing the transaction amount, currency, and payment details",
            description_ar: "سند قبض قابل للطباعة يعرض مبلغ العملية وعملتها وتفاصيل الدفع",
            provider_key: "finance.payment_receipt",
        },
        ReportDefEntry {
            code: "rep.finance.fee-installment-schedules",
            name: "Tuition Installment Maturity Schedule",
            name_ar: "جدول استحقاق ومواعيد أقساط الرسوم الدراسية",
            domain: "finance",
            category: "billing",
            description: "Upcoming tuition installment payment due dates by cohort",
            description_ar: "بيان مواعيد استحقاق الأقساط الدراسية القادمة للطلاب حسب المراحل",
            provider_key: "finance.installments",
        },
        ReportDefEntry {
            code: "rep.finance.unpaid-students-roster",
            name: "Overdue Tuition Students Notification List",
            name_ar: "قائمة الطلاب المتأخرين عن سداد الرسوم",
            domain: "finance",
            category: "billing",
            description: "List of students with overdue fees for payment reminder generation",
            description_ar: "كشف بأسماء الطلاب المتخلفين عن السداد لإصدار إشعارات المطالبة",
            provider_key: "finance.student_ar",
        },
        // ═══════════════════════════════════════════════════════════════════════
        // 5. ADMISSIONS, STUDENTS & CAPACITY (36 Reports)
        // ═══════════════════════════════════════════════════════════════════════
        ReportDefEntry {
            code: "rep.admission.enrolled-students",
            name: "Enrolled Students Comprehensive Roster",
            name_ar: "كشف الطلاب المقيدين والمستجدين بالمؤسسة",
            domain: "student",
            category: "admissions",
            description: "Official roster of all active and enrolled students by stage and grade",
            description_ar: "القائمة الرسمية الشاملة لكافة الطلاب المنتظمين والمقيدين بالمؤسسة",
            provider_key: "students.student_list",
        },
        ReportDefEntry {
            code: "rep.admission.capacity-utilization",
            name: "Classroom Capacity Utilization Analysis",
            name_ar: "تقرير الطاقة الاستيعابية للشعب والفصول",
            domain: "student",
            category: "capacity",
            description: "Classroom student density, available seats, and utilization percentage",
            description_ar: "نسب إشغال الفصول والمقاعد المتاحة وشواغر التسجيل لكل مرحلة",
            provider_key: "students.student_list",
        },
        ReportDefEntry {
            code: "rep.admission.transfers-log",
            name: "Recorded Student Transfer Enrollments",
            name_ar: "سجل تسجيلات النقل المحفوظة",
            domain: "student",
            category: "transfers",
            description: "Student enrollments explicitly recorded with transfer type; does not imply historical section-change auditing",
            description_ar: "التسجيلات المصنفة صراحةً كنوع نقل؛ لا تمثل سجلًا تاريخيًا لتغييرات الشعبة",
            provider_key: "students.transfer_log",
        },
        ReportDefEntry {
            code: "rep.admission.documents-compliance",
            name: "Student Documents & Archival Compliance",
            name_ar: "تقرير استيفاء ونواقص الوثائق للطلاب",
            domain: "student",
            category: "documents",
            description: "Missing required admissions documents and identification files checklist",
            description_ar: "حالة تسليم الوثائق الرسمية والمستندات الثبوتية الناقصة لكل طالب",
            provider_key: "students.student_list",
        },
        ReportDefEntry {
            code: "rep.admission.guardians-directory",
            name: "Guardians Contact & Emergency Directory",
            name_ar: "دليل بيانات وهواتف أولياء الأمور وجهات الطوارئ",
            domain: "student",
            category: "guardians",
            description: "Parent contact directory, mobile numbers, and emergency authorized pickups",
            description_ar: "بيانات التواصل مع أولياء الأمور وأرقام الطوارئ والأشخاص المصرح لهم بالاستلام",
            provider_key: "students.student_list",
        },
        ReportDefEntry {
            code: "rep.admission.demographics-analysis",
            name: "Student Demographics & Nationality Breakdown",
            name_ar: "التحليل الديموغرافي للطلاب والجنسيات والفئات العمرية",
            domain: "student",
            category: "analytics",
            description: "Statistical analysis of enrolled students by nationality, gender, and age",
            description_ar: "إحصائية الطلاب المصنفة حسب الجنسية والنوع والفئات العمرية والمناطق",
            provider_key: "students.student_list",
        },
        ReportDefEntry {
            code: "rep.admission.siblings-registry",
            name: "Registered Siblings & Family Groups Roster",
            name_ar: "سجل الأخوة والمجموعات الأسرية بالمؤسسة",
            domain: "student",
            category: "guardians",
            description: "Mapping of sibling groups enrolled across educational stages",
            description_ar: "حصر الأسر والأخوة المسجلين في المؤسسة لمتابعة شؤونهم والخصومات المستحقة",
            provider_key: "students.student_list",
        },
        ReportDefEntry {
            code: "rep.admission.medical-alerts-dossier",
            name: "Medical Alerts & Chronic Conditions Roster",
            name_ar: "سجل الحالات الصحية والتنبيهات الطبية للطلاب",
            domain: "student",
            category: "health",
            description: "Confidential register of student allergies, chronic conditions, and emergency protocols",
            description_ar: "بيان الحالات الصحية الخاصة والحساسية والأمراض المزمنة للعيادة المدرسية",
            provider_key: "students.student_list",
        },
        ReportDefEntry {
            code: "rep.admission.withdrawal-clearance-log",
            name: "Student Withdrawal Register",
            name_ar: "سجل انسحاب الطلاب",
            domain: "student",
            category: "admissions",
            description: "Recorded withdrawn enrollments and their stored withdrawal reasons; clearance approvals are not represented",
            description_ar: "التسجيلات المنسحبة وأسباب الانسحاب المحفوظة؛ لا يتضمن موافقات إخلاء الطرف",
            provider_key: "students.withdrawal_log",
        },
        ReportDefEntry {
            code: "rep.admission.new-applicants-pipeline",
            name: "Draft Registrations & Pending Enrollment Approvals",
            name_ar: "مسودات تسجيل الطلاب والتسجيلات بانتظار الاعتماد",
            domain: "student",
            category: "admissions",
            description: "Existing inactive student drafts and enrollment records awaiting approval; interview outcomes are not stored by this system",
            description_ar: "مسودات الطلاب غير النشطة وطلبات التسجيل التي تنتظر الاعتماد؛ لا يتضمن مقابلات غير مسجلة في النظام",
            provider_key: "students.admission_pipeline",
        },
        ReportDefEntry {
            code: "rep.archive.documents-register",
            name: "Archived Documents Register",
            name_ar: "سجل الوثائق المؤرشفة",
            domain: "archive",
            category: "documents",
            description: "Metadata register of archived documents, legal holds, and archive reasons; storage paths are never exposed",
            description_ar: "سجل بيانات الوثائق المؤرشفة والحجز القانوني وأسباب الأرشفة دون كشف مسارات الملفات",
            provider_key: "documents.archive",
        },
        // ═══════════════════════════════════════════════════════════════════════
        // 6. HR & FACULTY AFFAIRS (24 Reports)
        // ═══════════════════════════════════════════════════════════════════════
        ReportDefEntry {
            code: "rep.hr.faculty-directory",
            name: "Institutional Faculty & Staff Directory",
            name_ar: "الدليل الشامل للكادر التعليمي والإداري",
            domain: "hr",
            category: "staff",
            description: "Comprehensive employee roster, job titles, qualifications, and departments",
            description_ar: "دليل الكادر الوظيفي متضمناً المسميات الوظيفية والمؤهلات والأقسام",
            provider_key: "hr.faculty_list",
        },
        ReportDefEntry {
            code: "rep.hr.teaching-load",
            name: "Faculty Teaching Quota & Load Allocation",
            name_ar: "تقرير توزيع الأنصبة والحصص التدريسية للكادر",
            domain: "hr",
            category: "workload",
            description: "Weekly teaching load and credit hours assigned to each instructor",
            description_ar: "بيان أنصبة المعلمين من الحصص الأسبوعية والمواد المكلفين بتدريسها",
            provider_key: "academic.term_result",
        },
        ReportDefEntry {
            code: "rep.hr.payroll-summary",
            name: "Monthly Payroll & Salary Disbursement Sheet",
            name_ar: "مسير الرواتب والمستحقات الشهرية للكادر",
            domain: "hr",
            category: "payroll",
            description: "Monthly salary payroll register, basic pay, allowances, and deductions",
            description_ar: "مسير الرواتب والبدلات والاستقطاعات وصافي المستحقات الشهرية للموظفين",
            provider_key: "hr.payroll",
        },
        ReportDefEntry {
            code: "rep.hr.contracts-expiration",
            name: "Employee Contracts Expiration & Renewals",
            name_ar: "تقرير مواعيد تجديد العقود والإقامات الوظيفية",
            domain: "hr",
            category: "contracts",
            description: "Upcoming contract renewals, probation expirations, and work permit dates",
            description_ar: "كشف بمواعيد انتهاء عقود العمل والإقامات وفترات التجربة للمتابعة",
            provider_key: "hr.contracts",
        },
        ReportDefEntry {
            code: "rep.hr.leaves-balance-ledger",
            name: "Employee Leaves & Vacation Balance Ledger",
            name_ar: "سجل أرصدة الإجازات السنوية والمرضية للكادر",
            domain: "hr",
            category: "leaves",
            description: "Cumulative leave balances, taken days, and remaining entitlement",
            description_ar: "بيان بأرصدة الإجازات السنوية والمستهلك والمتبقي لكل موظف",
            provider_key: "hr.leave_balance",
        },
        ReportDefEntry {
            code: "rep.hr.teacher-substitutions-log",
            name: "Teacher Substitution & Cover Lessons Log",
            name_ar: "سجل حصص الاحتياط والتغطية للمعلمين",
            domain: "hr",
            category: "workload",
            description: "Log of covered lessons for absent faculty members",
            description_ar: "بيان بحصص الاحتياط والانتظار المسندة للمعلمين لتعويض غياب الزملاء",
            provider_key: "academic.term_result",
        },
        // ═══════════════════════════════════════════════════════════════════════
        // 7. ORGANIZATION, ADMINISTRATION & AUDIT (18 Reports)
        // ═══════════════════════════════════════════════════════════════════════
        ReportDefEntry {
            code: "rep.admin.facility-rooms-inventory",
            name: "Institutional Facilities & Space Inventory",
            name_ar: "حصر المرافق والمباني والقاعات التدريسية",
            domain: "administration",
            category: "facilities",
            description: "Inventory of buildings, floors, classrooms, and laboratory equipment",
            description_ar: "بيان شامل بالمباني والمختبرات والمرافق التدريسية ومساحاتها وسعاتها",
            provider_key: "admin.facilities",
        },
        ReportDefEntry {
            code: "rep.admin.audit-trail-log",
            name: "System Security & User Activity Audit Log",
            name_ar: "سجل الرقابة والأمان وتتبع حركات النظام",
            domain: "system",
            category: "security",
            description: "Recorded report activity and persistent audit events for system changes",
            description_ar: "سجل عمليات التقارير وأحداث التدقيق الدائمة لتغييرات النظام المسجلة",
            provider_key: "system.audit_trail",
        },
        ReportDefEntry {
            code: "rep.admin.user-permission-matrix",
            name: "User Roles & Permissions Assignment Matrix",
            name_ar: "مصفوفة صلاحيات وأدوار المستخدمين بالنظام",
            domain: "system",
            category: "security",
            description: "Effective permissions and role assignments across all system operators",
            description_ar: "بيان الصلاحيات الممنوحة للمستخدمين والأدوار الوظيفية المسندة إليهم",
            provider_key: "system.permissions",
        },
        ReportDefEntry {
            code: "rep.admin.autopilot-execution-log",
            name: "Orbis Autopilot Engine Execution Audit",
            name_ar: "سجل مهام الطيار الآلي والعمليات المؤتمتة",
            domain: "system",
            category: "autopilot",
            description: "Log of automated tasks, background schedules, and risk detections",
            description_ar: "سجل المهام التلقائية والفحوصات الدورية المنفذة عبر محرك الأتمتة",
            provider_key: "system.autopilot_log",
        },
        ReportDefEntry {
            code: "rep.attendance.manual-register",
            name: "Student Manual Attendance Register",
            name_ar: "كشف التحضير اليدوي للطلاب",
            domain: "attendance",
            category: "registers",
            description: "Printable weekly or monthly manual attendance register per section",
            description_ar: "كشف تحضير ورقي أسبوعي أو شهري لتسجيل الحضور والغياب يدوياً حسب الشعبة",
            provider_key: "attendance.manual_register",
        },
    ]
}

/// Returns true only for practical, real-world operational reports that should exist
/// in the active catalog. Non-core reports are excluded and deleted rather than archived.
pub fn is_core_operational_report(code: &str) -> bool {
    matches!(
        code,
        "rep.academic.teacher-manual-grade-sheet"
            | "rep.academic.student-grades-summary"
            | "rep.academic.student-term-report-card"
            | "rep.administration.enrollment-certificate"
            | "rep.academic.student-certificate"
            | "rep.academic.official-transcript"
            | "rep.academic.class-roster"
            | "rep.academic.honor-roll"
            | "rep.academic.remedial-list"
            | "rep.academic.master-timetable"
            | "rep.academic.teacher-weekly-schedule"
            | "rep.academic.room-occupancy-schedule"
            | "rep.attendance.manual-register"
            | "rep.attendance.daily-absence"
            | "rep.attendance.monthly-summary"
            | "rep.attendance.chronic-truancy"
            | "rep.attendance.teacher-log"
            | "rep.behavior.incident-log"
            | "rep.behavior.positive-merits"
            | "rep.exam.seating-distribution"
            | "rep.exam.hall-attendance"
            | "rep.exam.proctor-roster"
            | "rep.exam.unattended-log"
            | "rep.exam.secret-mapping"
            | "rep.exam.secret-marking-roster"
            | "rep.admission.enrolled-students"
            | "rep.admission.transfers-log"
            | "rep.admission.withdrawal-clearance-log"
            | "rep.finance.student-statement"
            | "rep.finance.student-ar"
            | "rep.finance.aged-receivables"
            | "rep.finance.installments"
            | "rep.finance.cash-collection"
            | "rep.finance.trial-balance"
            | "rep.finance.income-statement"
            | "rep.finance.balance-sheet"
            | "rep.finance.general-ledger"
            | "rep.finance.journal-entries"
            | "rep.finance.expenses"
            | "rep.hr.payroll"
            | "rep.hr.contracts"
            | "rep.hr.leave-balance"
    )
}

async fn delete_non_catalog_system_reports<C: ConnectionTrait>(
    db: &C,
    org_id: Uuid,
    catalog: &[ReportDefEntry],
) -> Result<(), DomainError> {
    let backend = db.get_database_backend();
    let active_codes: std::collections::HashSet<&'static str> =
        catalog.iter().map(|e| e.code).collect();
    let existing_system = db
        .query_all(Statement::from_sql_and_values(
            backend,
            "SELECT id, code FROM report_definitions WHERE org_id = $1 AND is_system = TRUE",
            vec![org_id.into()],
        ))
        .await
        .map_err(|error| {
            DomainError::Internal(format!(
                "Failed to list system reports for cleanup: {error}"
            ))
        })?;
    for row in existing_system {
        let id: Uuid = row
            .try_get("", "id")
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let code: String = row.try_get("", "code").unwrap_or_default();
        if !active_codes.contains(code.as_str()) {
            let _ = db
                .execute(Statement::from_sql_and_values(
                    backend,
                    "DELETE FROM report_definitions WHERE id = $1 AND org_id = $2",
                    vec![id.into(), org_id.into()],
                ))
                .await;
        }
    }
    Ok(())
}

/// Provisions the complete master report catalog into the database.
pub async fn provision_master_report_definitions<C: ConnectionTrait>(
    db: &C,
    org_id: Uuid,
    now: &str,
) -> Result<(), DomainError> {
    let catalog = get_master_report_catalog();
    info!(
        "Provisioning master business report catalog ({} reports) for org_id={}",
        catalog.len(),
        org_id
    );

    delete_non_catalog_system_reports(db, org_id, &catalog).await?;

    for (idx, entry) in catalog.into_iter().enumerate() {
        let rid = Uuid::new_v4();
        let active = is_core_operational_report(entry.code);
        db.execute(Statement::from_sql_and_values(
            db.get_database_backend(),
            "INSERT INTO report_definitions (id, org_id, code, name, name_ar, domain, category, description, description_ar, parameters_json, required_permissions, supported_formats, data_provider_key, is_system, is_active, sort_order, version, created_at, updated_at) \
             SELECT $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, '[\"pdf\",\"csv\",\"xlsx\",\"html\"]', $12, 1, $13, $14, 1, $15, $16 \
             WHERE NOT EXISTS (SELECT 1 FROM report_definitions WHERE org_id = $2 AND code = $3)",
            vec![
                rid.into(), org_id.into(), entry.code.into(),
                entry.name.into(), entry.name_ar.into(), entry.domain.into(), entry.category.into(),
                entry.description.into(), entry.description_ar.into(),
                default_parameters_json(entry.provider_key).into(),
                default_permissions_json(entry.provider_key).into(),
                entry.provider_key.into(), active.into(), (idx as i32).into(),
                now.to_string().into(), now.to_string().into()
            ]
        )).await.map_err(|error| {
            DomainError::Internal(format!("Failed to provision report {}: {error}", entry.code))
        })?;
    }

    Ok(())
}

/// Repairs missing, inactive, or drifted system report definitions from the master catalog.
/// Custom non-system definitions (where `is_system = 0` and `is_active = 1`) are left untouched.
pub async fn repair_master_report_definitions<C: ConnectionTrait>(
    db: &C,
    org_id: Uuid,
    now: &str,
    report_code: Option<&str>,
) -> Result<orbis_app::ports::reporting::ReportRepairSummary, DomainError> {
    let target_code = report_code.map(str::trim).filter(|s| !s.is_empty());
    let catalog: Vec<ReportDefEntry> = get_master_report_catalog()
        .into_iter()
        .filter(|entry| target_code.is_none_or(|code| entry.code == code))
        .collect();

    if let Some(code) = target_code {
        if catalog.is_empty() {
            return Err(DomainError::NotFound(format!(
                "Report code '{}' does not exist in the master report catalog",
                code
            )));
        }
    }

    let mut summary = orbis_app::ports::reporting::ReportRepairSummary::default();
    if target_code.is_none() {
        delete_non_catalog_system_reports(db, org_id, &catalog).await?;
    }
    let backend = db.get_database_backend();
    let expected_formats = "[\"pdf\",\"csv\",\"xlsx\",\"html\"]";

    if target_code.is_none() {
        let active_codes: std::collections::HashSet<&'static str> =
            catalog.iter().map(|e| e.code).collect();
        let existing_system = db
            .query_all(Statement::from_sql_and_values(
                backend,
                "SELECT id, code FROM report_definitions WHERE org_id = $1 AND is_system = TRUE",
                vec![org_id.into()],
            ))
            .await
            .map_err(|error| {
                DomainError::Internal(format!(
                    "Failed to list system reports for cleanup: {error}"
                ))
            })?;
        for row in existing_system {
            let id: Uuid = row
                .try_get("", "id")
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            let code: String = row.try_get("", "code").unwrap_or_default();
            if !active_codes.contains(code.as_str()) {
                let _ = db
                    .execute(Statement::from_sql_and_values(
                        backend,
                        "DELETE FROM report_definitions WHERE id = $1 AND org_id = $2",
                        vec![id.into(), org_id.into()],
                    ))
                    .await;
            }
        }
    }

    for (idx, entry) in catalog.into_iter().enumerate() {
        let existing = db
            .query_one(Statement::from_sql_and_values(
                backend,
                "SELECT id, is_active, is_system, data_provider_key, parameters_json, required_permissions, supported_formats \
                 FROM report_definitions WHERE org_id = $1 AND code = $2",
                vec![org_id.into(), entry.code.into()],
            ))
            .await
            .map_err(|error| {
                DomainError::Internal(format!("Failed to inspect report {}: {error}", entry.code))
            })?;

        let expected_params = default_parameters_json(entry.provider_key);
        let expected_perms = default_permissions_json(entry.provider_key);

        if let Some(row) = existing {
            let id: Uuid = row
                .try_get("", "id")
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            let is_active: bool = row
                .try_get::<bool>("", "is_active")
                .or_else(|_| row.try_get::<i32>("", "is_active").map(|v| v != 0))
                .unwrap_or(false);
            let is_system: bool = row
                .try_get::<bool>("", "is_system")
                .or_else(|_| row.try_get::<i32>("", "is_system").map(|v| v != 0))
                .unwrap_or(true);
            let current_provider: String = row.try_get("", "data_provider_key").unwrap_or_default();
            let current_params: String = row.try_get("", "parameters_json").unwrap_or_default();
            let current_perms: String = row.try_get("", "required_permissions").unwrap_or_default();
            let current_formats: String = row.try_get("", "supported_formats").unwrap_or_default();

            let expected_active = is_core_operational_report(entry.code);
            let needs_repair = (is_system || !is_active)
                && (is_active != expected_active
                    || current_provider != entry.provider_key
                    || current_params != expected_params
                    || current_perms != expected_perms
                    || current_formats != expected_formats);

            if needs_repair {
                db.execute(Statement::from_sql_and_values(
                    backend,
                    "UPDATE report_definitions \
                     SET name = $1, name_ar = $2, domain = $3, category = $4, description = $5, description_ar = $6, \
                         parameters_json = $7, required_permissions = $8, supported_formats = $9, data_provider_key = $10, \
                         is_system = TRUE, is_active = $11, updated_at = $12 \
                     WHERE id = $13 AND org_id = $14",
                    vec![
                        entry.name.into(),
                        entry.name_ar.into(),
                        entry.domain.into(),
                        entry.category.into(),
                        entry.description.into(),
                        entry.description_ar.into(),
                        expected_params.into(),
                        expected_perms.into(),
                        expected_formats.into(),
                        entry.provider_key.into(),
                        expected_active.into(),
                        now.to_string().into(),
                        id.into(),
                        org_id.into(),
                    ],
                ))
                .await
                .map_err(|error| {
                    DomainError::Internal(format!("Failed to repair report {}: {error}", entry.code))
                })?;
                summary.repaired_codes.push(entry.code.to_string());
            } else {
                summary.already_healthy_count += 1;
            }
        } else {
            let rid = Uuid::new_v4();
            let expected_active = is_core_operational_report(entry.code);
            db.execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO report_definitions (id, org_id, code, name, name_ar, domain, category, description, description_ar, parameters_json, required_permissions, supported_formats, data_provider_key, is_system, is_active, sort_order, version, created_at, updated_at) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, TRUE, $14, $15, 1, $16, $17)",
                vec![
                    rid.into(),
                    org_id.into(),
                    entry.code.into(),
                    entry.name.into(),
                    entry.name_ar.into(),
                    entry.domain.into(),
                    entry.category.into(),
                    entry.description.into(),
                    entry.description_ar.into(),
                    expected_params.into(),
                    expected_perms.into(),
                    expected_formats.into(),
                    entry.provider_key.into(),
                    expected_active.into(),
                    (idx as i32).into(),
                    now.to_string().into(),
                    now.to_string().into(),
                ],
            ))
            .await
            .map_err(|error| {
                DomainError::Internal(format!("Failed to insert report {}: {error}", entry.code))
            })?;
            summary.inserted_codes.push(entry.code.to_string());
        }
    }

    Ok(summary)
}

/// Returns the canonical DocForge template code bound to a report code, if any.
pub fn default_template_code_for_report(code: &str) -> Option<&'static str> {
    match code {
        "rep.academic.teacher-manual-grade-sheet" => Some("academic.teacher-manual-grade-sheet"),
        "rep.attendance.manual-register" => Some("academic.student-manual-attendance-sheet"),
        "rep.academic.student-term-report-card" => Some("academic.student-term-report-card"),
        "rep.academic.student-certificate" => Some("academic.student-certificate-yemeni"),
        "rep.academic.official-transcript" => Some("academic.official-transcript"),
        "rep.administration.enrollment-certificate" => {
            Some("administration.enrollment-certificate")
        }
        "rep.academic.master-timetable" | "rep.academic.teacher-weekly-schedule" => {
            Some("academic.class-schedule")
        }
        "rep.exam.hall-attendance" => Some("examinations.hall-register"),
        "rep.finance.student-statement" => Some("finance.account-statement"),
        "rep.finance.trial-balance"
        | "rep.finance.income-statement"
        | "rep.finance.balance-sheet"
        | "rep.finance.general-ledger" => Some("finance.accounting-report"),
        _ => None,
    }
}

/// Returns the supported `ExtractionScope` kinds for a report code.
pub fn supported_scopes_for_report(code: &str) -> &'static [&'static str] {
    if code.starts_with("rep.academic.") || code.starts_with("rep.attendance.") {
        &[
            "student",
            "student_group",
            "section",
            "grade",
            "organization",
            "org_unit",
        ]
    } else if code.starts_with("rep.finance.student") {
        &[
            "student",
            "student_group",
            "section",
            "grade",
            "organization",
        ]
    } else {
        &["organization", "org_unit"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn master_catalog_has_unique_codes_and_valid_template_bindings() {
        let catalog = get_master_report_catalog();
        assert!(!catalog.is_empty());

        let templates = crate::repositories::template_catalog::get_master_template_definitions();
        let template_codes: HashSet<&str> = templates.iter().map(|t| t.0).collect();

        let mut seen = HashSet::new();
        for entry in &catalog {
            assert!(
                seen.insert(entry.code),
                "Duplicate report code in catalog: {}",
                entry.code
            );
            assert!(
                !supported_scopes_for_report(entry.code).is_empty(),
                "Report {} must declare supported scopes",
                entry.code
            );
            if let Some(tpl_code) = default_template_code_for_report(entry.code) {
                assert!(
                    template_codes.contains(tpl_code),
                    "Report {} references missing template {}",
                    entry.code,
                    tpl_code
                );
            }
        }
    }
}
