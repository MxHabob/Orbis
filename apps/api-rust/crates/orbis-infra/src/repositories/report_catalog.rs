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
    if provider_key == "academic.teacher_manual_grade_sheet" {
        return r#"[{"key":"period_id","label":"Academic period","labelAr":"الفترة الدراسية","paramType":"id","required":false,"entityType":"academic_period","sortOrder":0},{"key":"section_id","label":"Section","labelAr":"الشعبة","paramType":"id","required":false,"entityType":"section","sortOrder":1},{"key":"subject_id","label":"Subject","labelAr":"المادة","paramType":"id","required":false,"entityType":"subject","sortOrder":2},{"key":"teacher_id","label":"Teacher","labelAr":"المعلم","paramType":"id","required":false,"entityType":"teacher","sortOrder":3}]"#;
    }
    if provider_key == "academic.class_schedule" {
        return r#"[{"key":"period_id","label":"Academic period","labelAr":"الفترة الدراسية","paramType":"id","required":false,"entityType":"academic_period","sortOrder":0},{"key":"section_id","label":"Section","labelAr":"الشعبة","paramType":"id","required":false,"entityType":"section","sortOrder":1},{"key":"teacher_id","label":"Teacher","labelAr":"المعلم","paramType":"id","required":false,"entityType":"teacher","sortOrder":2},{"key":"room_id","label":"Room","labelAr":"القاعة","paramType":"id","required":false,"entityType":"room","sortOrder":3},{"key":"subject_id","label":"Subject","labelAr":"المادة","paramType":"id","required":false,"entityType":"subject","sortOrder":4}]"#;
    }
    if provider_key == "academic.term_result" {
        return r#"[{"key":"student_id","label":"Student","labelAr":"الطالب","paramType":"id","required":false,"entityType":"student","sortOrder":0},{"key":"period_id","label":"Academic period","labelAr":"الفترة الدراسية","paramType":"id","required":false,"entityType":"academic_period","sortOrder":1},{"key":"class_id","label":"Section","labelAr":"الشعبة","paramType":"id","required":false,"entityType":"section","sortOrder":2}]"#;
    }
    if matches!(
        provider_key,
        "academic.annual_result" | "academic.certificate"
    ) {
        return r#"[{"key":"student_id","label":"Student","labelAr":"الطالب","paramType":"id","required":false,"entityType":"student","sortOrder":0},{"key":"period_id","label":"Academic period","labelAr":"الفترة الدراسية","paramType":"id","required":false,"entityType":"academic_period","sortOrder":1},{"key":"year_id","label":"Academic year","labelAr":"العام الدراسي","paramType":"id","required":false,"entityType":"academic_calendar","sortOrder":2},{"key":"class_id","label":"Section","labelAr":"الشعبة","paramType":"id","required":false,"entityType":"section","sortOrder":3}]"#;
    }
    if matches!(provider_key, "control.exam_schedule") {
        return r#"[{"key":"exam_session_id","label":"Exam session","labelAr":"جلسة الاختبارات","paramType":"id","required":true,"sortOrder":0,"entityType":"exam_session"},{"key":"exam_schedule_id","label":"Exam schedule","labelAr":"موعد المادة","paramType":"id","required":false,"sortOrder":1,"entityType":"exam_schedule"},{"key":"section_id","label":"Section","labelAr":"الشعبة","paramType":"id","required":false,"sortOrder":2,"entityType":"section"},{"key":"subject_id","label":"Subject","labelAr":"المادة","paramType":"id","required":false,"sortOrder":3,"entityType":"subject"},{"key":"teacher_id","label":"Teacher","labelAr":"المعلم","paramType":"id","required":false,"sortOrder":4,"entityType":"teacher"},{"key":"date","label":"Exam date","labelAr":"تاريخ الاختبار","paramType":"date","required":false,"sortOrder":5},{"key":"schedule_view","label":"Schedule view","labelAr":"طريقة عرض الجدول","paramType":"text","required":false,"sortOrder":6,"defaultValue":"shared"}]"#;
    }
    if matches!(
        provider_key,
        "control.committee_distribution"
            | "control.committee_door_roster"
            | "control.committee_door_sign"
    ) {
        return r#"[{"key":"exam_session_id","label":"Exam session","labelAr":"جلسة الاختبارات","paramType":"id","required":true,"sortOrder":0,"entityType":"exam_session"},{"key":"committee_id","label":"Committee","labelAr":"اللجنة","paramType":"id","required":false,"sortOrder":1,"entityType":"committee"}]"#;
    }
    if matches!(provider_key, "exam.proctor_roster") {
        return r#"[{"key":"exam_session_id","label":"Exam session","labelAr":"جلسة الاختبارات","paramType":"id","required":true,"sortOrder":0,"entityType":"exam_session"},{"key":"exam_schedule_id","label":"Exam schedule","labelAr":"موعد المادة","paramType":"id","required":false,"sortOrder":1,"entityType":"exam_schedule"},{"key":"teacher_id","label":"Teacher","labelAr":"المعلم","paramType":"id","required":false,"sortOrder":2,"entityType":"teacher"},{"key":"room_id","label":"Room","labelAr":"القاعة","paramType":"id","required":false,"sortOrder":3,"entityType":"room"},{"key":"section_id","label":"Section","labelAr":"الشعبة","paramType":"id","required":false,"sortOrder":4,"entityType":"section"},{"key":"subject_id","label":"Subject","labelAr":"المادة","paramType":"id","required":false,"sortOrder":5,"entityType":"subject"},{"key":"committee_id","label":"Committee","labelAr":"اللجنة","paramType":"id","required":false,"sortOrder":6,"entityType":"committee"},{"key":"date","label":"Exam date","labelAr":"تاريخ الاختبار","paramType":"date","required":false,"sortOrder":7}]"#;
    }
    if matches!(provider_key, "exam.unattended_log") {
        return r#"[{"key":"exam_session_id","label":"Exam session","labelAr":"جلسة الاختبارات","paramType":"id","required":true,"sortOrder":0,"entityType":"exam_session"},{"key":"exam_schedule_id","label":"Exam schedule","labelAr":"موعد المادة","paramType":"id","required":false,"sortOrder":1,"entityType":"exam_schedule"},{"key":"section_id","label":"Section","labelAr":"الشعبة","paramType":"id","required":false,"sortOrder":2,"entityType":"section"},{"key":"subject_id","label":"Subject","labelAr":"المادة","paramType":"id","required":false,"sortOrder":3,"entityType":"subject"}]"#;
    }
    if matches!(
        provider_key,
        "control.secret_grade_sheet" | "control.detailed_grade_sheet"
    ) {
        return r#"[{"key":"exam_session_id","label":"Exam session","labelAr":"جلسة الاختبارات","paramType":"id","required":true,"sortOrder":0,"entityType":"exam_session"},{"key":"exam_schedule_id","label":"Exam schedule","labelAr":"موعد المادة","paramType":"id","required":true,"sortOrder":1,"entityType":"exam_schedule"}]"#;
    }
    if provider_key.starts_with("control.") {
        return r#"[{"key":"exam_session_id","label":"Exam session","labelAr":"جلسة الاختبارات","paramType":"id","required":true,"sortOrder":0,"entityType":"exam_session"}]"#;
    }
    if matches!(provider_key, "exam.seating_plan" | "exam.attendance_sheet") {
        return r#"[{"key":"exam_session_id","label":"Exam session","labelAr":"جلسة الاختبارات","paramType":"id","required":true,"sortOrder":0,"entityType":"exam_session"},{"key":"committee_id","label":"Committee","labelAr":"اللجنة","paramType":"id","required":false,"sortOrder":1,"entityType":"committee"}]"#;
    }
    if matches!(
        provider_key,
        "exam.envelope_opening_form"
            | "exam.envelope_closing_form"
            | "exam.secret_marking_roster"
            | "exam.secret_mapping"
    ) {
        return r#"[{"key":"exam_session_id","label":"Exam session","labelAr":"جلسة الاختبارات","paramType":"id","required":true,"sortOrder":0,"entityType":"exam_session"},{"key":"exam_schedule_id","label":"Exam schedule","labelAr":"موعد المادة","paramType":"id","required":true,"sortOrder":1,"entityType":"exam_schedule"}]"#;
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
        "academic.teacher_manual_grade_sheet" => return r#"["grade:read"]"#,
        "control.detailed_grade_sheet" => {
            return r#"["exam_session:read","grade:read","secret_number:reveal"]"#;
        }
        "control.secret_grade_sheet" | "control.reconciliation_audit" => {
            return r#"["exam_session:read","grade:read"]"#;
        }
        key if key.starts_with("control.") => return r#"["exam_session:read"]"#,
        "exam.secret_mapping" => return r#"["secret_number:reveal"]"#,
        "exam.secret_marking_roster" => return r#"["exam_session:read","grade:write"]"#,
        "exam.unattended_log" => return r#"["exam_session:read","grade:read"]"#,
        _ => {}
    }
    if provider_key.starts_with("finance.") {
        r#"["finance:read"]"#
    } else if provider_key.starts_with("exam.") {
        r#"["exam_session:read"]"#
    } else if provider_key.starts_with("students.") {
        r#"["students:read"]"#
    } else if provider_key.starts_with("documents.") {
        r#"["documents:read"]"#
    } else {
        "[]"
    }
}

pub fn get_master_report_catalog() -> Vec<ReportDefEntry> {
    vec![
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
            code: "rep.academic.master-timetable",
            name: "Master Weekly Timetable Matrix",
            name_ar: "الجدول الدراسي الأسبوعي العام",
            domain: "academic",
            category: "scheduling",
            description: "Complete institution timetable matrix across all classes and rooms",
            description_ar: "الجدول العام الموحد لكافة الحصص والشعب والقاعات الدراسية",
            provider_key: "academic.class_schedule",
        },
        ReportDefEntry {
            code: "rep.academic.teacher-weekly-schedule",
            name: "Teacher Weekly Timetable & Load",
            name_ar: "جدول الحصص الأسبوعي للمعلم وتوزيع الأنصبة",
            domain: "academic",
            category: "scheduling",
            description: "Weekly period schedule and assigned teaching load per teacher",
            description_ar: "بيان الحصص الأسبوعية وتوزيع النصاب التعليمي لكل معلم",
            provider_key: "academic.class_schedule",
        },
        ReportDefEntry {
            code: "rep.academic.room-occupancy-schedule",
            name: "Room & Lab Utilization Timetable",
            name_ar: "جدول إشغال القاعات والمعامل والمختبرات",
            domain: "academic",
            category: "scheduling",
            description: "Hourly timetable of laboratory and classroom utilization",
            description_ar: "جدول إشغال المعامل والقاعات التدريسية على مدار الأسبوع",
            provider_key: "academic.class_schedule",
        },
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
            code: "rep.exam.committee-distribution",
            name: "Committee Distribution Master Roster",
            name_ar: "كشف توزيع الطلاب على اللجان",
            domain: "exam",
            category: "halls",
            description: "Complete student-to-committee distribution with capacities and subgroups",
            description_ar: "الكشف العام لتوزيع الطلاب على اللجان المستقلة والمشتركة",
            provider_key: "control.committee_distribution",
        },
        ReportDefEntry {
            code: "rep.exam.committee-door-roster",
            name: "Committee Door Call Sheet",
            name_ar: "كشف المناداة المعلق على باب اللجنة",
            domain: "exam",
            category: "halls",
            description: "Door roster posted on committee entrances with student names, grades, and seating numbers",
            description_ar: "كشف المناداة المعلق على أبواب اللجان متضمناً اسم اللجنة وبيانات الطلاب",
            provider_key: "control.committee_door_roster",
        },
        ReportDefEntry {
            code: "rep.exam.committee-door-sign",
            name: "Committee Door Sign",
            name_ar: "بطاقة باب اللجنة",
            domain: "exam",
            category: "halls",
            description: "Large printable door placard showing committee number, title, and location",
            description_ar: "لوحة باب اللجنة بخط كبير توضح رقم اللجنة وموقعها",
            provider_key: "control.committee_door_sign",
        },
        ReportDefEntry {
            code: "rep.exam.secret-handover",
            name: "Secret Number Handover Report",
            name_ar: "كشف تسليم الأرقام السرية للطلاب",
            domain: "exam",
            category: "control",
            description: "Handover tracking log for issuing secret numbers to students",
            description_ar: "تقرير متابعة وتوقيع تسليم الأرقام السرية للطلاب",
            provider_key: "control.secret_handover",
        },
        ReportDefEntry {
            code: "rep.exam.secret-grade-sheet",
            name: "Control Secret Grade Entry Sheet",
            name_ar: "كشف رصد الدرجات السري للكنترول",
            domain: "exam",
            category: "control",
            description: "Blind secret-number grade entry sheet with paper count and pass/fail summary",
            description_ar: "نموذج رصد الدرجات السري الخاص بالكنترول مع ملخص عدد الأوراق والناجحين والراسبين",
            provider_key: "control.secret_grade_sheet",
        },
        ReportDefEntry {
            code: "rep.exam.control-grade-sheet",
            name: "Detailed Control Grade Sheet",
            name_ar: "كشف درجات الكنترول التفصيلي",
            domain: "exam",
            category: "control",
            description: "Full control sheet linking student name, seating number, committee, secret number, and score",
            description_ar: "كشف الكنترول التفصيلي الجامع لبيانات الطالب ورقم الجلوس واللجنة والرقم السري والدرجة",
            provider_key: "control.detailed_grade_sheet",
        },
        ReportDefEntry {
            code: "rep.exam.schedule-sheet",
            name: "Exam Schedule Sheet",
            name_ar: "جدول الاختبارات",
            domain: "exam",
            category: "seating",
            description: "Official printable exam timetable with dates, times, subjects, and signatures",
            description_ar: "جدول الاختبارات الرسمي القابل للطباعة والتعليق",
            provider_key: "control.exam_schedule",
        },
        ReportDefEntry {
            code: "rep.exam.reconciliation-audit",
            name: "Control Reconciliation & Approval Report",
            name_ar: "تقرير المراجعة والتدقيق واعتماد الدرجات",
            domain: "exam",
            category: "control",
            description: "Audit and 4-eyes approval summary comparing attendance, paper custody, and graded counts",
            description_ar: "تقرير المطابقة والتدقيق واعتماد الدرجات النهائية للكنترول",
            provider_key: "control.reconciliation_audit",
        },
        ReportDefEntry {
            code: "rep.exam.seating-numbers",
            name: "Exam Seating Numbers Roster",
            name_ar: "كشف أرقام الجلوس للطلاب",
            domain: "exam",
            category: "seating",
            description: "Complete list of students with assigned seating numbers ordered by grade, section, and student sort policy",
            description_ar: "كشف شامل بأرقام جلوس الطلاب مرتباً حسب الصف والشعبة وسياسة الترتيب المعتمدة",
            provider_key: "exam.seating_plan",
        },
        ReportDefEntry {
            code: "rep.exam.student-exam-card",
            name: "Student Exam Seating Cards",
            name_ar: "بطاقات أرقام الجلوس للطلاب",
            domain: "exam",
            category: "seating",
            description: "Printable student exam cards showing seating number, committee, and schedule",
            description_ar: "بطاقات دخول الاختبار للطلاب شاملة رقم الجلوس واللجنة وجدول الاختبارات",
            provider_key: "exam.seating_plan",
        },
        ReportDefEntry {
            code: "rep.exam.envelope-opening-form",
            name: "Exam Paper Envelope Opening Form",
            name_ar: "محضر فتح مظروف أوراق الأسئلة",
            domain: "exam",
            category: "halls",
            description: "Official form documenting the opening of exam question paper envelopes",
            description_ar: "محضر رسمي لتوثيق فتح مظاريف أوراق أسئلة الاختبار داخل اللجان",
            provider_key: "exam.envelope_opening_form",
        },
        ReportDefEntry {
            code: "rep.exam.envelope-closing-form",
            name: "Exam Answer Envelope Closing Form",
            name_ar: "محضر إغلاق وتسليم مظروف الإجابات",
            domain: "exam",
            category: "halls",
            description: "Official form documenting the sealing and handover of student answer sheets to control",
            description_ar: "محضر رسمي لتوثيق إغلاق وتسليم مظاريف أوراق الإجابة للكنترول",
            provider_key: "exam.envelope_closing_form",
        },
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
    let now_dt = chrono::DateTime::parse_from_rfc3339(now)
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .unwrap_or_else(|_| chrono::Utc::now());
    let catalog = get_master_report_catalog();
    info!(
        "Provisioning master business report catalog ({} reports) for org_id={}",
        catalog.len(),
        org_id
    );

    delete_non_catalog_system_reports(db, org_id, &catalog).await?;

    for (idx, entry) in catalog.into_iter().enumerate() {
        let rid = Uuid::new_v4();
        db.execute(Statement::from_sql_and_values(
            db.get_database_backend(),
            "INSERT INTO report_definitions (id, org_id, code, name, name_ar, domain, category, description, description_ar, parameters_json, required_permissions, supported_formats, data_provider_key, is_system, is_active, sort_order, version, created_at, updated_at) \
             SELECT $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, '[\"pdf\",\"csv\",\"xlsx\",\"html\"]', $12, TRUE, $13, $14, 1, $15, $16 \
             WHERE NOT EXISTS (SELECT 1 FROM report_definitions WHERE org_id = $2 AND code = $3)",
            vec![
                rid.into(), org_id.into(), entry.code.into(),
                entry.name.into(), entry.name_ar.into(), entry.domain.into(), entry.category.into(),
                entry.description.into(), entry.description_ar.into(),
                default_parameters_json(entry.provider_key).into(),
                default_permissions_json(entry.provider_key).into(),
                entry.provider_key.into(), true.into(), (idx as i32).into(),
                now_dt.into(), now_dt.into()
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
    let now_dt = chrono::DateTime::parse_from_rfc3339(now)
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .unwrap_or_else(|_| chrono::Utc::now());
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

    // Fetch all report definitions for this org in 1 query, deduplicate any duplicate codes, and clean up obsolete system reports.
    let all_defs = db
        .query_all(Statement::from_sql_and_values(
            backend,
            "SELECT id, code, is_active, is_system, data_provider_key, parameters_json, required_permissions, supported_formats \
             FROM report_definitions WHERE org_id = $1 \
             ORDER BY is_system DESC, is_active DESC, created_at ASC",
            vec![org_id.into()],
        ))
        .await
        .map_err(|error| {
            DomainError::Internal(format!("Failed to list report definitions: {error}"))
        })?;

    let active_codes: std::collections::HashSet<&'static str> =
        catalog.iter().map(|e| e.code).collect();
    let mut existing_by_code: std::collections::HashMap<String, sea_orm::QueryResult> =
        std::collections::HashMap::with_capacity(all_defs.len());

    for row in all_defs {
        let id: Uuid = row
            .try_get("", "id")
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let code: String = row.try_get("", "code").unwrap_or_default();
        let is_system: bool = row
            .try_get::<bool>("", "is_system")
            .or_else(|_| row.try_get::<i32>("", "is_system").map(|v| v != 0))
            .unwrap_or(true);

        if target_code.is_none() && is_system && !active_codes.contains(code.as_str()) {
            let _ = db
                .execute(Statement::from_sql_and_values(
                    backend,
                    "DELETE FROM report_definitions WHERE id = $1 AND org_id = $2",
                    vec![id.into(), org_id.into()],
                ))
                .await;
            continue;
        }

        if let Some(canonical) = existing_by_code.get(&code) {
            if let Ok(canonical_id) = canonical.try_get::<Uuid>("", "id") {
                let _ = db
                    .execute(Statement::from_sql_and_values(
                        backend,
                        "UPDATE report_template_bindings SET report_definition_id = $1 WHERE report_definition_id = $2",
                        vec![canonical_id.into(), id.into()],
                    ))
                    .await;
                let _ = db
                    .execute(Statement::from_sql_and_values(
                        backend,
                        "DELETE FROM report_definitions WHERE id = $1 AND org_id = $2",
                        vec![id.into(), org_id.into()],
                    ))
                    .await;
            }
        } else {
            existing_by_code.insert(code, row);
        }
    }

    for (idx, entry) in catalog.into_iter().enumerate() {
        let existing = existing_by_code.get(entry.code);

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

            let expected_active = true;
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
                        now_dt.into(),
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
            let expected_active = true;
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
                    now_dt.into(),
                    now_dt.into(),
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
        exam if exam.starts_with("rep.exam.") => {
            orbis_domain::entities::report::exam_template_code(exam)
        }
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
        assert_eq!(catalog.len(), 48);

        let templates = crate::repositories::template_catalog::get_master_template_definitions();
        use crate::adapters::report_adapter::{
            InMemoryDataProviderRegistry, register_default_providers,
        };
        use orbis_app::ports::reporting::DataProviderRegistry;

        let mut providers = InMemoryDataProviderRegistry::new();
        register_default_providers(&mut providers, sea_orm::DatabaseConnection::Disconnected);
        let missing: Vec<_> = catalog
            .iter()
            .filter(|entry| {
                !providers
                    .get_provider(entry.provider_key)
                    .is_some_and(|provider| provider.supports_report_code(entry.code))
            })
            .map(|entry| entry.code)
            .collect();
        eprintln!(
            "Catalog: {} report definitions, {} stock designs; unavailable through general provider registry: {missing:?}",
            catalog.len(),
            templates.len()
        );
        assert!(
            missing.is_empty(),
            "All catalog reports must be supported by their provider: {missing:?}"
        );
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
            if entry.code.starts_with("rep.exam.") {
                let design =
                    default_template_code_for_report(entry.code).expect("missing exam design");
                assert!(
                    template_codes.contains(design),
                    "{} -> {}",
                    entry.code,
                    design
                );
                let params: Vec<orbis_domain::entities::report::ParameterDef> =
                    serde_json::from_str(default_parameters_json(entry.provider_key)).unwrap();
                assert!(params.iter().any(|p| p.required
                    && matches!(p.key.as_str(), "exam_session_id" | "exam_schedule_id")));
                assert!(
                    !missing.contains(&entry.code),
                    "Missing provider for {}",
                    entry.code
                );
            }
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
