//! Unified report execution & sheet export handlers backed by `orbis_infra::reporting`.

use axum::Json;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use docforge_engine::layout::engine::LayoutEngine;
use docforge_engine::layout::multi_up::MultiUpConfig;
use docforge_engine::model::document::{Orientation, PageSize, TemplateDocument};
use docforge_engine::render::font_cache::FontCache;
use docforge_engine::render::pdf_renderer::{PdfRenderConfig, render_to_pdf};
use docforge_engine::render::types::LayoutResult;
use orbis_app::ports::reporting::{ResolvedScope, ScopeResolverPort};
use orbis_domain::entities::docforge_schema::{ROSTER_SOURCES, RosterSource};
use orbis_domain::entities::report::{
    BundleMode, DeliveryMode, ExtractionScope, OutputFormat, ParamValue, ReportLocale,
    UnifiedReportRequest,
};
use orbis_domain::iam::permission::Permission;
use orbis_infra::reporting::render_pipeline::package_zip;
use orbis_infra::reporting::{
    DbScopeResolver, RenderedOutput, render_artifacts, sanitize_path_segment,
};
use serde::Deserialize;
use std::collections::HashMap;
use uuid::Uuid;

use crate::api::extractors::AuthContext;
use crate::api::{ApiError, ApiResponse};
use crate::state::AppState;

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct TeacherGradeSheetsExportRequest {
    pub period_id: Uuid,
    pub section_id: Option<Uuid>,
    pub subject_id: Option<Uuid>,
    pub teacher_id: Option<Uuid>,
    pub group_by: Option<String>,
    pub format: Option<String>,
    pub bundle: Option<String>,
    pub locale: Option<String>,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct AttendanceSheetsExportRequest {
    pub period_id: Option<Uuid>,
    pub section_id: Option<Uuid>,
    pub cadence: Option<String>,
    pub month: Option<String>,
    pub week_start: Option<String>,
    pub format: Option<String>,
    pub bundle: Option<String>,
    pub locale: Option<String>,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct CertificatesZipRequest {
    pub period_id: Option<Uuid>,
    pub year_id: Option<Uuid>,
    pub section_id: Option<Uuid>,
    pub mode: Option<String>,
    pub report_code: Option<String>,
    pub locale: Option<String>,
}

fn into_file_response(out: RenderedOutput) -> Response {
    (
        [
            (header::CONTENT_TYPE, out.content_type.to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{}\"", out.filename),
            ),
        ],
        out.bytes,
    )
        .into_response()
}

#[derive(Default)]
struct SheetPaper {
    size: Option<PageSize>,
    orientation: Option<Orientation>,
    custom_dimensions: Option<(f64, f64)>,
}

impl SheetPaper {
    fn from_parameters(params: &HashMap<String, ParamValue>) -> Result<Self, ApiError> {
        let value = |key| params.get(key).and_then(ParamValue::as_str);
        let size = value("paper_size")
            .map(|size| serde_json::from_value::<PageSize>(size.into()))
            .transpose()
            .map_err(|_| ApiError::bad_request("Unsupported paper size"))?;
        let orientation = value("paper_orientation")
            .map(|orientation| serde_json::from_value::<Orientation>(orientation.into()))
            .transpose()
            .map_err(|_| ApiError::bad_request("Unsupported paper orientation"))?;
        let custom_dimensions = if matches!(size, Some(PageSize::Custom)) {
            match (value("paper_width_mm"), value("paper_height_mm")) {
                (None, None) => None,
                (width, height) => {
                    let positive = |value: Option<&str>| {
                        value
                            .and_then(|value| value.parse::<f64>().ok())
                            .filter(|value| value.is_finite() && *value > 0.0)
                    };
                    Some(positive(width).zip(positive(height)).ok_or_else(|| {
                        ApiError::bad_request(
                            "Custom paper width and height must be positive numbers",
                        )
                    })?)
                }
            }
        } else {
            None
        };
        Ok(Self {
            size,
            orientation,
            custom_dimensions,
        })
    }

    fn apply(self, document: &mut TemplateDocument) {
        if let Some(size) = self.size {
            let setup = &mut document.meta.page_setup;
            if let Some((width, height)) = self.custom_dimensions {
                setup.width = Some(width);
                setup.height = Some(height);
            } else if !matches!(size, PageSize::Custom) || !matches!(setup.size, PageSize::Custom) {
                setup.width = None;
                setup.height = None;
            }
            setup.size = size;
        }
        if let Some(orientation) = self.orientation {
            document.meta.page_setup.orientation = orientation;
        }
    }
}

async fn resolve_template_doc(
    state: &AppState,
    auth: &AuthContext,
    template_id: Option<Uuid>,
    template_code: &str,
    fallback_json: serde_json::Value,
) -> Result<TemplateDocument, ApiError> {
    let raw_doc_json = if let Some(tid) = template_id {
        let tpl = state
            .report_template_repo
            .find_by_id(tid)
            .await?
            .filter(|t| t.org_id == auth.tenant_id)
            .ok_or_else(|| ApiError::not_found("Selected report template not found"))?;
        super::report_routes::validate_batch_template(&tpl, auth.tenant_id)?;
        super::report_routes::published_template_document(state, &tpl).await?
    } else if let Some(tpl) = state
        .report_template_repo
        .list_by_org(auth.tenant_id, Some("published"), None, None)
        .await?
        .into_iter()
        .find(|t| t.code.as_deref() == Some(template_code))
    {
        tpl.document_json
    } else {
        fallback_json.to_string()
    };
    let mut base_doc: TemplateDocument = serde_json::from_str(&raw_doc_json)
        .map_err(|e| ApiError::internal(format!("Invalid sheet template JSON: {e}")))?;
    orbis_infra::adapters::report_adapter::resolve_template_image_assets(
        &auth.0,
        &state.file_storage_service,
        &mut base_doc,
    )
    .await;
    Ok(base_doc)
}

fn parse_output_format(raw: Option<&str>) -> OutputFormat {
    match raw.map(str::trim).map(str::to_ascii_lowercase).as_deref() {
        Some("xlsx") | Some("excel") => OutputFormat::Xlsx,
        Some("csv") => OutputFormat::Csv,
        Some("json") => OutputFormat::Json,
        _ => OutputFormat::Pdf,
    }
}

fn parse_bundle_mode(raw: Option<&str>) -> BundleMode {
    if raw == Some("zip") {
        BundleMode::Zip
    } else {
        BundleMode::Auto
    }
}

/// Canonical unified report execution endpoint (`POST /api/v1/reports/execute`).
/// Supports all `ExtractionScope`s (`student`, `student_group`, `section`, `grade`,
/// `organization`, `org_unit`), `BatchSpec`, `DeliveryMode`, and `BundleMode`.
pub async fn execute_unified_report(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<UnifiedReportRequest>,
) -> Result<Response, ApiError> {
    if req.report_code == "rep.exam.control-package" {
        return execute_control_package(&state, &auth, &req).await;
    }
    let scope = req
        .scope
        .clone()
        .unwrap_or_else(|| ExtractionScope::from_legacy_params(&req.parameters));
    let resolved = resolve_print_scope(&state, &auth, &scope).await?;
    let is_ar = req.locale == ReportLocale::Ar;
    let roster = ROSTER_SOURCES
        .iter()
        .find(|source| source.report_code == req.report_code);
    let certificate_archive = (req.bundle == BundleMode::Zip && req.format == OutputFormat::Pdf)
        .then(|| certificate_report_mode(&req.report_code))
        .flatten();
    let specialized_report = roster.is_some() || certificate_archive.is_some();
    if req.delivery == DeliveryMode::Async && specialized_report {
        return Err(ApiError::bad_request(
            "This report requires synchronous execution",
        ));
    }
    if !specialized_report {
        super::report_routes::check_report_permissions(&state, &auth.0, &req.report_code).await?;
    }

    if let Some(source) = roster {
        return execute_manual_documents(&state, &auth, &resolved, &req, source).await;
    }
    match certificate_archive {
        Some(mode) => {
            let period_id = req
                .parameters
                .get("period_id")
                .and_then(ParamValue::as_str)
                .and_then(|s| Uuid::parse_str(s.trim()).ok());
            let year_id = req
                .parameters
                .get("year_id")
                .and_then(ParamValue::as_str)
                .and_then(|s| Uuid::parse_str(s.trim()).ok());
            let print_layout = req
                .parameters
                .get("print_layout")
                .map(|value| {
                    let json = value
                        .as_str()
                        .ok_or_else(|| ApiError::bad_request("Invalid certificate print layout"))?;
                    serde_json::from_str::<MultiUpConfig>(json).map_err(|error| {
                        ApiError::bad_request(format!("Invalid certificate print layout: {error}"))
                    })
                })
                .transpose()?;
            execute_certificates_zip_for_scope(
                &state,
                &auth,
                &resolved,
                period_id,
                year_id,
                Some(mode),
                Some(&req.report_code),
                req.template_id,
                is_ar,
                req.parameters
                    .get("certificate_grouping")
                    .and_then(ParamValue::as_str)
                    == Some("section"),
                print_layout,
            )
            .await
        }
        _ => {
            let mut params = req.parameters.clone();
            match resolved.scope {
                ExtractionScope::Organization => {}
                ExtractionScope::Section { section_id }
                    if resolved.section_ids.contains(&section_id) =>
                {
                    params.insert("class_id".into(), ParamValue::Id(section_id.to_string()));
                }
                ExtractionScope::Student { student_id } => {
                    params.insert("student_id".into(), ParamValue::Id(student_id.to_string()));
                }
                _ => {
                    return Err(ApiError::bad_request(
                        "This report does not support the requested scope",
                    ));
                }
            }

            let input = orbis_app::services::GenerateReportInput {
                report_code: req.report_code,
                parameters: params,
                output_format: req.format,
                locale: req.locale,
                title: None,
                selected_columns: None,
                template_id: req.template_id,
            };
            if req.delivery == DeliveryMode::Async {
                let job = state.report_service.enqueue_report(&auth.0, input).await?;
                return Ok((StatusCode::ACCEPTED, ApiResponse::ok(job)).into_response());
            }
            let (_, exported) = state.report_service.generate_report(&auth.0, input).await?;
            let filename = sanitize_path_segment(&exported.filename, "report");
            Ok((
                [
                    (header::CONTENT_TYPE, exported.mime_type),
                    (
                        header::CONTENT_DISPOSITION,
                        format!("attachment; filename=\"{filename}\""),
                    ),
                ],
                exported.data,
            )
                .into_response())
        }
    }
}

/// Explicit allow-list: a client cannot add an arbitrary report or override its scope.
struct ControlDocument {
    code: &'static str,
    folder: String,
    parameters: HashMap<String, ParamValue>,
    excel: bool,
}

impl ControlDocument {
    fn for_session(
        session_id: Uuid,
        code: &'static str,
        folder: &str,
        filter: Option<(&str, Uuid)>,
        excel: bool,
    ) -> Self {
        let mut parameters = HashMap::from([(
            "exam_session_id".into(),
            ParamValue::Id(session_id.to_string()),
        )]);
        if let Some((key, id)) = filter {
            parameters.insert(key.to_owned(), ParamValue::Id(id.to_string()));
            if code == "rep.exam.schedule-sheet" {
                parameters.insert("schedule_view".into(), ParamValue::Text("detailed".into()));
            }
        }
        ControlDocument {
            code,
            folder: folder.into(),
            parameters,
            excel,
        }
    }

    fn for_teacher_subject(session: Uuid, folder: &str, teacher: Uuid, subject: Uuid) -> Self {
        let mut document = Self::for_session(
            session,
            "rep.exam.schedule-sheet",
            folder,
            Some(("teacher_id", teacher)),
            true,
        );
        document
            .parameters
            .insert("subject_id".into(), ParamValue::Id(subject.to_string()));
        document
    }
}

fn control_segment(label: &str, id: Uuid) -> String {
    let name = sanitize_path_segment(label, "-")
        .chars()
        .take(42)
        .collect::<String>();
    format!("{} - {}", name.trim(), &id.simple().to_string()[..12])
}

fn check_package_request(req: &UnifiedReportRequest) -> Result<Uuid, ApiError> {
    if req.bundle != BundleMode::Zip
        || req.delivery == DeliveryMode::Async
        || req.template_id.is_some()
        || req.batch.is_some()
        || req.format != OutputFormat::Pdf
        || !matches!(req.scope, None | Some(ExtractionScope::Organization))
        || req.parameters.keys().any(|k| {
            !matches!(
                k.as_str(),
                "exam_session_id" | "package_group" | "include_restricted"
            )
        })
    {
        return Err(ApiError::bad_request("Invalid control package options"));
    }
    req.parameters
        .get("exam_session_id")
        .and_then(ParamValue::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| ApiError::bad_request("exam_session_id is required"))
}

async fn execute_control_package(
    state: &AppState,
    auth: &AuthContext,
    req: &UnifiedReportRequest,
) -> Result<Response, ApiError> {
    use std::collections::{BTreeMap, BTreeSet};
    let session_id = check_package_request(req)?;
    static EXPORT_SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    let _permit = EXPORT_SLOTS.try_acquire().map_err(|_| {
        ApiError::bad_request(if req.locale.is_rtl() {
            "يجري تجهيز حزمتين حاليًا، حاول بعد قليل"
        } else {
            "Two archives are being prepared. Try again shortly."
        })
    })?;
    let group = match req.parameters.get("package_group") {
        None => "all",
        Some(ParamValue::Text(group)) => group.as_str(),
        _ => return Err(ApiError::bad_request("Invalid package group")),
    };
    if !matches!(group, "all" | "school" | "committees" | "staff" | "control") {
        return Err(ApiError::bad_request("Unknown control package group"));
    }
    let restricted = match req.parameters.get("include_restricted") {
        None => false,
        Some(ParamValue::Text(flag)) if flag == "yes" || flag == "no" => flag == "yes",
        _ => return Err(ApiError::bad_request("Invalid restricted export option")),
    };
    let includes = |key: &str| group == "all" || group == key;
    if restricted && !includes("control") {
        return Err(ApiError::bad_request(
            "Restricted documents require the control group",
        ));
    }
    let ctx = &auth.0;
    super::report_routes::check_report_permissions(state, ctx, "rep.exam.schedule-sheet").await?;
    let session = state.control_service.get_session(ctx, session_id).await?;
    let mut schedules = state
        .control_service
        .list_schedules(ctx, session_id)
        .await?;
    let ar = req.locale.is_rtl();
    let label = |ar_label: &str, en_label: &str| {
        if ar {
            ar_label.to_owned()
        } else {
            en_label.to_owned()
        }
    };
    if schedules.iter().any(|s| {
        s.exam_session_id != session_id || s.org_id.is_some_and(|org| org != ctx.tenant_id)
    }) {
        return Err(ApiError::forbidden(
            "Schedule outside this organization or exam session",
        ));
    }
    if schedules.is_empty() {
        return Err(ApiError::bad_request(label(
            "أضف مواعيد الاختبارات أولًا",
            "No exam schedules for this session",
        )));
    }
    let seats = if session.control_policy.use_seating_numbers {
        state
            .control_service
            .list_seating_numbers(ctx, session_id)
            .await?
    } else {
        Vec::new()
    };
    if session.control_policy.use_seating_numbers && seats.is_empty() {
        return Err(ApiError::bad_request(label(
            "ولّد أرقام الجلوس أولًا",
            "Generate seating numbers first",
        )));
    }
    if restricted {
        state
            .permission_checker
            .check(ctx, Permission::GradeRead)
            .await?;
        state
            .permission_checker
            .check(ctx, Permission::SecretNumberReveal)
            .await?;
        if session.control_policy.use_secret_numbers {
            state
                .permission_checker
                .check(ctx, Permission::GradeWrite)
                .await?;
            if state
                .control_service
                .list_secret_numbers(ctx, session_id, None)
                .await?
                .is_empty()
            {
                return Err(ApiError::bad_request(label(
                    "ولّد الأرقام السرية أولًا",
                    "Generate secret numbers first",
                )));
            }
        }
    }
    let mut items = Vec::new();
    let add = |items: &mut Vec<ControlDocument>, code, folder: &str, filter, excel| {
        items.push(ControlDocument::for_session(
            session_id, code, folder, filter, excel,
        ));
    };
    let general = label("01 المدرسة", "01 School");
    let sections_folder = label("02 الشعب", "02 Sections");
    let committees = label("03 اللجان", "03 Committees");
    let staff = label("04 المعلمون والمراقبون", "04 Staff");
    let control = label("05 الكنترول", "05 Control");
    let confidential = label("06 سري - للكنترول فقط", "06 Restricted");
    if includes("school") {
        add(&mut items, "rep.exam.schedule-sheet", &general, None, true);
        if session.control_policy.use_seating_numbers {
            for code in [
                "rep.exam.seating-distribution",
                "rep.exam.seating-numbers",
                "rep.exam.hall-attendance",
                "rep.exam.student-exam-card",
            ] {
                add(
                    &mut items,
                    code,
                    &general,
                    None,
                    code != "rep.exam.student-exam-card",
                );
            }
        }
    }
    if includes("committees") && session.control_policy.use_committees {
        let mut groups = state
            .control_service
            .list_committees(ctx, session_id)
            .await?;
        groups.sort_by_key(|c| (c.sort_order, c.id));
        add(
            &mut items,
            "rep.exam.committee-distribution",
            &committees,
            None,
            true,
        );
        for committee in groups {
            let name = if ar {
                committee.name_ar.as_deref().unwrap_or(&committee.name)
            } else {
                &committee.name
            };
            let dir = format!(
                "{committees}/{}",
                control_segment(&format!("{} {name}", committee.code), committee.id)
            );
            for code in [
                "rep.exam.committee-door-sign",
                "rep.exam.committee-door-roster",
                "rep.exam.committee-distribution",
                "rep.exam.hall-attendance",
                "rep.exam.seating-distribution",
            ] {
                add(
                    &mut items,
                    code,
                    &dir,
                    Some(("committee_id", committee.id)),
                    !matches!(
                        code,
                        "rep.exam.committee-door-sign" | "rep.exam.committee-door-roster"
                    ),
                );
            }
        }
    }
    let mut sections = BTreeSet::new();
    let mut instructors = BTreeSet::new();
    let mut proctors = BTreeSet::new();
    let mut offerings = BTreeMap::new();
    let mut subjects = BTreeMap::new();
    let mut instructor_subjects: BTreeMap<Uuid, BTreeSet<Uuid>> = BTreeMap::new();
    if includes("control") || includes("school") || includes("staff") {
        if includes("staff") {
            state
                .permission_checker
                .check(ctx, Permission::ProctorRead)
                .await?;
        }
        schedules.sort_by_key(|s| (s.exam_date, s.start_time, s.id));
        for (index, sch) in schedules.iter().enumerate() {
            if let Some(id) = sch.section_subject_id {
                if let std::collections::btree_map::Entry::Vacant(entry) = offerings.entry(id) {
                    let offering = state
                        .section_subject_repo
                        .find_by_id(id)
                        .await?
                        .filter(|o| o.org_id == ctx.tenant_id);
                    entry.insert(offering);
                }
            }
            let offering = sch
                .section_subject_id
                .and_then(|id| offerings.get(&id))
                .and_then(Option::as_ref);
            let section = sch.section_id.or_else(|| offering.map(|o| o.section_id));
            sections.extend(section);
            if let Some(offering) = offering {
                instructors.extend(offering.instructor_id);
            }
            if includes("staff") {
                proctors.extend(
                    state
                        .exam_proctor_repo
                        .find_by_schedule(sch.id)
                        .await?
                        .into_iter()
                        .map(|p| p.teacher_id),
                );
            }
            if !includes("control") && !includes("staff") {
                continue;
            }
            let subject = sch.subject_id.or_else(|| offering.map(|o| o.subject_id));
            if let Some(id) = subject {
                if let std::collections::btree_map::Entry::Vacant(entry) = subjects.entry(id) {
                    let course = state
                        .subject_repo
                        .find_by_id(id)
                        .await?
                        .filter(|s| s.org_id == ctx.tenant_id);
                    entry.insert(
                        course
                            .map(|s| {
                                if ar {
                                    s.name_ar.unwrap_or(s.name)
                                } else {
                                    s.name
                                }
                            })
                            .unwrap_or_default(),
                    );
                }
            }
            let title = subject
                .and_then(|id| subjects.get(&id))
                .map(String::as_str)
                .unwrap_or("");
            if let (Some(teacher_id), Some(subject_id)) =
                (offering.and_then(|o| o.instructor_id), subject)
            {
                instructor_subjects
                    .entry(teacher_id)
                    .or_default()
                    .insert(subject_id);
            }
            if !includes("control") {
                continue;
            }
            let dir = control_segment(
                &format!(
                    "{:03} {} {} {title}",
                    index + 1,
                    sch.exam_date,
                    sch.start_time.format("%H-%M")
                ),
                sch.id,
            );
            let filter = Some(("exam_schedule_id", sch.id));
            for code in [
                "rep.exam.envelope-opening-form",
                "rep.exam.envelope-closing-form",
            ] {
                add(&mut items, code, &format!("{control}/{dir}"), filter, false);
            }
            if restricted {
                add(
                    &mut items,
                    "rep.exam.control-grade-sheet",
                    &format!("{confidential}/{dir}"),
                    filter,
                    true,
                );
                if session.control_policy.use_secret_numbers {
                    for code in [
                        "rep.exam.secret-mapping",
                        "rep.exam.secret-marking-roster",
                        "rep.exam.secret-grade-sheet",
                    ] {
                        add(
                            &mut items,
                            code,
                            &format!("{confidential}/{dir}"),
                            filter,
                            true,
                        );
                    }
                }
            }
        }
    }
    if includes("school") {
        for id in sections {
            if let Some(sec) = state
                .section_repo
                .find_by_id(id)
                .await?
                .filter(|s| s.org_id == ctx.tenant_id)
            {
                let name = if ar {
                    sec.name_ar.unwrap_or(sec.name)
                } else {
                    sec.name
                };
                add(
                    &mut items,
                    "rep.exam.schedule-sheet",
                    &format!("{sections_folder}/{}", control_segment(&name, id)),
                    Some(("section_id", id)),
                    true,
                );
            }
        }
    }
    if includes("staff") {
        if !proctors.is_empty() {
            add(&mut items, "rep.exam.proctor-roster", &staff, None, true);
        }
        for id in instructors.union(&proctors).copied() {
            let Some(employee) = state
                .employee_repo
                .find_by_id(id)
                .await?
                .filter(|e| e.org_id == ctx.tenant_id)
            else {
                continue;
            };
            let person = state
                .person_repo
                .find_by_id(employee.person_id)
                .await?
                .filter(|p| p.org_id.is_none_or(|org| org == ctx.tenant_id));
            let name = person
                .map(|p| {
                    if ar {
                        p.full_name_ar().unwrap_or_else(|| p.full_name())
                    } else {
                        p.full_name()
                    }
                })
                .filter(|name| !name.trim().is_empty())
                .unwrap_or(employee.employee_number);
            let dir = format!("{staff}/{}", control_segment(&name, id));
            let filter = Some(("teacher_id", id));
            if instructors.contains(&id) {
                add(&mut items, "rep.exam.schedule-sheet", &dir, filter, true);
                if let Some(courses) = instructor_subjects
                    .get(&id)
                    .filter(|courses| courses.len() > 1)
                {
                    for subject in courses {
                        let title = subjects.get(subject).map(String::as_str).unwrap_or("");
                        let folder = format!("{dir}/{}", control_segment(title, *subject));
                        items.push(ControlDocument::for_teacher_subject(
                            session_id, &folder, id, *subject,
                        ));
                    }
                }
            }
            if proctors.contains(&id) {
                add(&mut items, "rep.exam.proctor-roster", &dir, filter, true);
            }
        }
    }
    if restricted {
        for code in ["rep.exam.reconciliation-audit", "rep.exam.unattended-log"] {
            add(&mut items, code, &confidential, None, true);
        }
        if session.control_policy.use_secret_numbers {
            add(
                &mut items,
                "rep.exam.secret-handover",
                &confidential,
                None,
                true,
            );
        }
    }
    if items.is_empty() {
        return Err(ApiError::bad_request(label(
            "لا توجد بيانات لهذا القسم في الجلسة",
            "No matching data for this group",
        )));
    }
    // Avoid starting a PDF run that cannot fit in the bounded in-memory archive.
    let planned_files: usize = items.iter().map(|doc| if doc.excel { 2 } else { 1 }).sum();
    if planned_files + 2 > 2000 {
        return Err(ApiError::bad_request(label(
            "الحزمة كبيرة، صدّر كل قسم على حدة",
            "Export the groups separately",
        )));
    }
    let mut definitions = HashMap::new();
    for item in &items {
        if definitions.contains_key(item.code) {
            continue;
        }
        super::report_routes::check_report_permissions(state, ctx, item.code).await?;
        let def = state
            .report_service
            .get_report_by_code(ctx.tenant_id, item.code)
            .await?
            .ok_or_else(|| ApiError::not_found(item.code))?;
        definitions.insert(item.code, if ar { def.name_ar } else { def.name });
    }
    let mut archive = ControlArchive::default();
    let name = if ar {
        session.name_ar.as_deref().unwrap_or(&session.name)
    } else {
        &session.name
    };
    let mut index = vec![
        format!("{name} | {session_id}"),
        format!("{} — {}", session.start_date, session.end_date),
    ];
    let mut register = Vec::new();
    if restricted {
        index.push(label(
            "سري • يتضمن بيانات شخصية ودرجات",
            "Restricted • Includes personal data and grades",
        ));
    }
    let session_version = session.updated_at;
    let mut current_folder = String::new();
    for item in items {
        let title = sanitize_path_segment(&definitions[item.code], item.code);
        let path = format!("{}/{}", item.folder, title);
        let input = orbis_app::services::GenerateReportInput {
            report_code: item.code.into(),
            parameters: item.parameters,
            output_format: OutputFormat::Pdf,
            locale: req.locale.clone(),
            title: None,
            selected_columns: None,
            template_id: None,
        };
        let files = state
            .report_service
            .render_exam_archive_member(ctx, input, item.excel)
            .await?;
        // A large session may contain many PDFs; give other requests a turn between reports.
        tokio::task::yield_now().await;
        if current_folder != item.folder {
            current_folder = item.folder.clone();
            index.push(format!("\r\n[{current_folder}]"));
        }
        let mut formats = Vec::new();
        for file in files {
            let extension = file.format.extension();
            let name = format!("{path}.{extension}");
            index.push(format!("{title}.{extension}"));
            formats.push(extension.to_uppercase());
            archive.append(name, file.data)?;
        }
        let status = if formats.is_empty() {
            index.push(format!("{}  {title}", label("لا توجد سجلات", "No records")));
            label("لا توجد سجلات", "No records")
        } else {
            formats.join(" + ")
        };
        register.push(vec![item.folder, title, status]);
    }
    if archive.entries.is_empty() {
        return Err(ApiError::bad_request(label(
            "لا توجد كشوف متاحة في هذه الجلسة",
            "No documents for this session",
        )));
    }
    // A status transition, approval, or policy change invalidates the export plan.
    let current = state.control_service.get_session(ctx, session_id).await?;
    if current.updated_at != session_version {
        return Err(ApiError::bad_request(label(
            "تغيّرت بيانات الدورة أثناء التصدير، أعد المحاولة",
            "The session changed during export. Try again.",
        )));
    }
    let headers = vec![
        label("المجلد", "Folder"),
        label("الكشف", "Report"),
        label("الصيغ المتوفرة", "Available formats"),
    ];
    let summary = orbis_infra::reporting::render_pipeline::build_rtl_xlsx(
        &label("دليل حزمة الكنترول", "Control package index"),
        name,
        &headers,
        &register,
        ar,
    )?;
    archive.append(label("00 الفهرس.xlsx", "00 Index.xlsx"), summary)?;
    archive.append(
        label("00 الفهرس.txt", "00 Index.txt"),
        index.join("\r\n").into_bytes(),
    )?;
    let count = archive.entries.len();
    let bytes = tokio::task::spawn_blocking(move || package_zip(archive.entries))
        .await
        .map_err(|_| ApiError::internal("Could not package exam reports"))??;
    state.audit_event_repo.save(&orbis_domain::entities::audit::AuditEvent{
        id:Uuid::new_v4(),org_id:ctx.tenant_id,actor_id:ctx.actor.id(),actor_type:"user".into(),
        action:"exam.control_package.exported".into(),entity_type:"exam_session".into(),entity_id:session_id,
        org_unit_id:None,request_id:None,source:"reports".into(),changes:None,
        metadata:Some(serde_json::json!({"group":group,"restricted":restricted,"files":count,"bytes":bytes.len()})),
        created_at:chrono::Utc::now(),
    }).await?;
    let tag = if restricted { "restricted" } else { "standard" };
    let mut response = into_file_response(RenderedOutput {
        bytes,
        content_type: "application/zip",
        filename: format!("control-{session_id}-{group}-{tag}.zip"),
    });
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("private, no-store"),
    );
    Ok(response)
}

#[derive(Default)]
struct ControlArchive {
    entries: Vec<(String, Vec<u8>)>,
    bytes: usize,
}

impl ControlArchive {
    fn append(&mut self, path: String, data: Vec<u8>) -> Result<(), ApiError> {
        const MAX_BYTES: usize = 192 * 1024 * 1024;
        if self.entries.len() >= 2000 || data.len() > MAX_BYTES - self.bytes {
            return Err(ApiError::bad_request(
                "Archive too large. Export each group separately.",
            ));
        }
        self.bytes += data.len();
        self.entries.push((path, data));
        Ok(())
    }
}

async fn execute_manual_documents(
    state: &AppState,
    auth: &AuthContext,
    scope: &ResolvedScope,
    req: &UnifiedReportRequest,
    source: &RosterSource,
) -> Result<Response, ApiError> {
    state
        .permission_checker
        .check(&auth.0, source.permission.clone())
        .await?;
    let provider = state
        .report_provider_registry
        .get_provider(source.key)
        .ok_or_else(|| ApiError::internal(format!("Missing document provider {}", source.key)))?;
    let org = state
        .report_org_context_resolver
        .resolve(auth.tenant_id)
        .await?;
    let mut documents = provider
        .fetch_documents(&auth.0, scope, &org, &req.parameters, &req.locale)
        .await?;
    let mut template = None;
    if req.format == OutputFormat::Pdf {
        let definition = state
            .report_definition_repo
            .find_by_code(auth.tenant_id, source.report_code)
            .await?;
        let bound = if req.template_id.is_none() {
            if let Some(definition) = definition {
                state
                    .report_template_repo
                    .find_binding(definition.id, req.locale.primary_lang(), &OutputFormat::Pdf)
                    .await?
                    .map(|binding| binding.template_id)
            } else {
                None
            }
        } else {
            None
        };
        let fallback =
            orbis_infra::repositories::template_catalog::stock_roster_layout(source.template_code)
                .ok_or_else(|| ApiError::internal("Missing default roster template"))?;
        let mut doc = resolve_template_doc(
            state,
            auth,
            req.template_id.or(bound),
            source.template_code,
            fallback,
        )
        .await?;
        if !doc
            .meta
            .document_type
            .eq_ignore_ascii_case(source.document_type)
            || ROSTER_SOURCES
                .iter()
                .any(|other| other.key != source.key && doc.meta.entity_type == other.key)
        {
            return Err(ApiError::bad_request(
                "Template is incompatible with the selected data source",
            ));
        }
        SheetPaper::from_parameters(&req.parameters)?.apply(&mut doc);
        let mut contexts: Vec<_> = documents
            .iter_mut()
            .map(|document| std::mem::take(&mut document.context_data))
            .collect();
        orbis_infra::adapters::report_adapter::resolve_context_image_urls(
            &auth.0,
            &state.file_storage_service,
            &mut contexts,
        )
        .await;
        for (document, context) in documents.iter_mut().zip(contexts) {
            document.context_data = context;
        }
        template = Some(doc);
    }
    let filename = format!("{}.zip", source.report_code.trim_start_matches("rep."));
    Ok(into_file_response(render_artifacts(
        &documents,
        req.format.clone(),
        req.bundle,
        template.as_ref(),
        &filename,
        req.locale.is_rtl(),
    )?))
}

pub(super) async fn resolve_print_scope(
    state: &AppState,
    auth: &AuthContext,
    scope: &ExtractionScope,
) -> Result<ResolvedScope, ApiError> {
    let resolver = DbScopeResolver::new(state.db.clone());
    let mut resolved = resolver.resolve_scope(&auth.0, scope).await?;
    if let Some(actor_id) = auth.0.actor.id()
        && let Some(units) = state
            .permission_checker
            .get_org_unit_scope(actor_id, auth.tenant_id)
            .await?
    {
        let allowed = resolver.sections_in_units(auth.tenant_id, &units).await?;
        resolved
            .section_ids
            .retain(|section| allowed.contains(section));
    }
    Ok(resolved)
}

/// Unified smart endpoint for Teacher Manual Grade Sheets (single PDF/XLSX or bulk ZIP).
pub async fn export_teacher_grade_sheets(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<TeacherGradeSheetsExportRequest>,
) -> Result<Response, ApiError> {
    let scope = match req.section_id {
        Some(section_id) => ExtractionScope::Section { section_id },
        None => ExtractionScope::Organization,
    };
    let mut parameters: HashMap<_, _> = [
        ("period_id", Some(req.period_id)),
        ("subject_id", req.subject_id),
        ("teacher_id", req.teacher_id),
    ]
    .into_iter()
    .filter_map(|(key, value)| value.map(|id| (key.to_owned(), ParamValue::Id(id.to_string()))))
    .collect();
    parameters.extend(
        [("group_by", req.group_by)]
            .into_iter()
            .filter_map(|(key, value)| value.map(|val| (key.to_owned(), ParamValue::Text(val)))),
    );
    execute_unified_report(
        State(state),
        auth,
        Json(UnifiedReportRequest {
            report_code: "rep.academic.teacher-manual-grade-sheet".into(),
            scope: Some(scope),
            parameters,
            format: parse_output_format(req.format.as_deref()),
            delivery: DeliveryMode::Sync,
            bundle: parse_bundle_mode(req.bundle.as_deref()),
            template_id: None,
            locale: ReportLocale::from_str(req.locale.as_deref().unwrap_or("ar")),
            batch: None,
        }),
    )
    .await
}

/// Unified smart endpoint for Student Manual Attendance Registers (weekly/monthly, PDF/XLSX, single or bulk ZIP).
pub async fn export_attendance_sheets(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<AttendanceSheetsExportRequest>,
) -> Result<Response, ApiError> {
    let scope = match req.section_id {
        Some(section_id) => ExtractionScope::Section { section_id },
        None => ExtractionScope::Organization,
    };
    let mut parameters: HashMap<_, _> = [("period_id", req.period_id)]
        .into_iter()
        .filter_map(|(key, value)| value.map(|id| (key.to_owned(), ParamValue::Id(id.to_string()))))
        .collect();
    parameters.extend(
        [
            ("cadence", req.cadence),
            ("month", req.month),
            ("week_start", req.week_start),
        ]
        .into_iter()
        .filter_map(|(key, value)| value.map(|val| (key.to_owned(), ParamValue::Text(val)))),
    );
    execute_unified_report(
        State(state),
        auth,
        Json(UnifiedReportRequest {
            report_code: "rep.attendance.manual-register".into(),
            scope: Some(scope),
            parameters,
            format: parse_output_format(req.format.as_deref()),
            delivery: DeliveryMode::Sync,
            bundle: parse_bundle_mode(req.bundle.as_deref()),
            template_id: None,
            locale: ReportLocale::from_str(req.locale.as_deref().unwrap_or("ar")),
            batch: None,
        }),
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn export_certificates_zip(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CertificatesZipRequest>,
) -> Result<Response, ApiError> {
    let scope = match req.section_id {
        Some(section_id) => ExtractionScope::Section { section_id },
        None => ExtractionScope::Organization,
    };
    let resolved = resolve_print_scope(&state, &auth, &scope).await?;
    let is_ar = req.locale.as_deref().unwrap_or("ar") == "ar";
    execute_certificates_zip_for_scope(
        &state,
        &auth,
        &resolved,
        req.period_id,
        req.year_id,
        req.mode.as_deref(),
        req.report_code.as_deref(),
        None,
        is_ar,
        false,
        None,
    )
    .await
}

pub(super) fn certificate_report_mode(report_code: &str) -> Option<&'static str> {
    match report_code {
        "rep.academic.student-certificate" => Some("annual"),
        "rep.academic.student-term-report-card" => Some("period"),
        _ => None,
    }
}

pub(super) async fn certificate_sections(
    state: &AppState,
    resolved: &ResolvedScope,
) -> Result<Vec<orbis_domain::entities::section::Section>, ApiError> {
    let allowed: std::collections::HashSet<_> = resolved.section_ids.iter().copied().collect();
    let mut sections = state.section_repo.find_by_org(resolved.org_id).await?;
    sections.retain(|section| {
        section.is_active && !section.is_deleted && allowed.contains(&section.id)
    });
    if sections.is_empty() {
        return Err(ApiError::bad_request("No active sections found"));
    }
    Ok(sections)
}

pub(super) fn set_preprinted_a4_layout(config: &mut MultiUpConfig) {
    use docforge_engine::layout::multi_up::{ForcedGrid, SheetMargins, SheetSize};
    config.sheet_size = SheetSize::A4;
    config.sheet_orientation = docforge_engine::model::document::Orientation::Portrait;
    config.sheet_margins = SheetMargins {
        top: 0.0,
        bottom: 0.0,
        left: 0.0,
        right: 0.0,
    };
    config.template_width_mm = 210.0;
    config.template_height_mm = 297.0;
    config.cut_line_width_mm = 0.0;
    config.forced_grid = Some(ForcedGrid {
        columns: 1,
        rows: 1,
    });
    config.center_on_sheet = false;
    config.scale_to_fit = false;
}

fn layout_certificate_file(
    engine: &LayoutEngine<'_>,
    document: &TemplateDocument,
    contexts: &[serde_json::Value],
    print_layout: Option<&MultiUpConfig>,
) -> Result<LayoutResult, docforge_engine::error::DocforgeError> {
    if let Some(config) = print_layout {
        return engine.layout_multi_up(document, contexts, config);
    }
    let mut pages = Vec::new();
    for context in contexts {
        pages.extend(engine.layout(document, context)?.pages);
    }
    Ok(LayoutResult { pages })
}

#[allow(clippy::too_many_arguments)]
async fn execute_certificates_zip_for_scope(
    state: &AppState,
    auth: &AuthContext,
    resolved: &ResolvedScope,
    period_id: Option<Uuid>,
    year_id: Option<Uuid>,
    mode: Option<&str>,
    custom_report_code: Option<&str>,
    template_id: Option<Uuid>,
    is_ar: bool,
    group_by_section: bool,
    mut print_layout: Option<MultiUpConfig>,
) -> Result<Response, ApiError> {
    state
        .permission_checker
        .check(&auth.0, Permission::GradeRead)
        .await?;

    let org_id = resolved.org_id;
    let locale_key = if is_ar { "ar" } else { "en" };
    let is_annual = mode == Some("annual");

    let report_code = custom_report_code.unwrap_or(if is_annual {
        "rep.academic.student-certificate"
    } else {
        "rep.academic.student-term-report-card"
    });

    let definition = state
        .report_definition_repo
        .find_by_code(org_id, report_code)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .ok_or_else(|| ApiError::not_found("Certificate report definition not found"))?;
    let org_context = state
        .report_org_context_resolver
        .resolve(org_id)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let mut preprinted_a4 = false;
    let raw_doc_json = if let Some(tid) = template_id {
        let tpl = state
            .report_template_repo
            .find_by_id(tid)
            .await?
            .filter(|t| t.org_id == org_id)
            .ok_or_else(|| ApiError::not_found("Selected certificate template not found"))?;
        super::report_routes::validate_batch_template(&tpl, org_id)?;
        preprinted_a4 = tpl.code.as_deref()
            == Some(orbis_infra::repositories::template_catalog::YEMEN_PREPRINTED_CERTIFICATE);
        if preprinted_a4 && !is_annual {
            return Err(ApiError::bad_request(
                "Select an annual result for the ministry sheet",
            ));
        }
        super::report_routes::published_template_document(state, &tpl).await?
    } else if let Some(binding) = state
        .report_template_repo
        .find_binding(definition.id, locale_key, &OutputFormat::Pdf)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
    {
        let tpl = state
            .report_template_repo
            .find_by_id(binding.template_id)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?
            .ok_or_else(|| ApiError::not_found("Bound certificate template not found"))?;
        tpl.document_json
    } else if let Some(tpl) = state
        .report_template_repo
        .list_by_org(org_id, Some("published"), None, None)
        .await?
        .into_iter()
        .find(|t| {
            t.code.as_deref()
                == Some(if is_annual {
                    "academic.student-certificate-yemeni"
                } else {
                    "academic.student-term-report-card"
                })
        })
    {
        tpl.document_json
    } else {
        return Err(ApiError::bad_request(
            "No published PDF certificate template is configured",
        ));
    };

    let mut base_doc: TemplateDocument = serde_json::from_str(&raw_doc_json)
        .map_err(|e| ApiError::internal(format!("Invalid certificate template JSON: {e}")))?;
    orbis_infra::adapters::report_adapter::resolve_template_image_assets(
        &auth.0,
        &state.file_storage_service,
        &mut base_doc,
    )
    .await;

    if preprinted_a4 && let Some(config) = print_layout.as_mut() {
        set_preprinted_a4_layout(config);
    }

    let sections = certificate_sections(state, resolved).await?;

    let fonts = FontCache::with_system_fonts();
    let engine = LayoutEngine::new(&fonts);
    let mut zip_entries: Vec<(String, Vec<u8>)> = Vec::new();

    for section in sections {
        let contexts_request = super::assessment_routes::ClassCertificateContextsRequest {
            mode: Some(if is_annual { "annual" } else { "period" }.into()),
            period_id,
            year_id,
            student_ids: (!resolved.student_ids.is_empty()).then(|| resolved.student_ids.clone()),
            locale: Some(locale_key.into()),
        };
        let mut rows_contexts = super::assessment_routes::resolve_class_certificate_contexts(
            state,
            &auth.0,
            section.id,
            contexts_request,
        )
        .await?
        .contexts;
        if rows_contexts.is_empty() {
            continue;
        }
        orbis_infra::adapters::report_adapter::enrich_batch_print_contexts_from_db(
            &state.db,
            &mut rows_contexts,
            &org_context,
        )
        .await
        .map_err(ApiError::bad_request)?;

        if preprinted_a4 {
            orbis_infra::adapters::report_adapter::bind_certificate_rows(
                &base_doc,
                &mut rows_contexts,
            )
            .map_err(ApiError::bad_request)?;
        }

        orbis_infra::adapters::report_adapter::resolve_context_image_urls(
            &auth.0,
            &state.file_storage_service,
            &mut rows_contexts,
        )
        .await;

        let sec_name = if is_ar {
            section
                .name_ar
                .clone()
                .unwrap_or_else(|| section.name.clone())
        } else {
            section.name.clone()
        };
        let sec_dir = sanitize_path_segment(&sec_name, "section");

        if group_by_section {
            let layout =
                layout_certificate_file(&engine, &base_doc, &rows_contexts, print_layout.as_ref())
                    .map_err(|error| {
                        ApiError::internal(format!("Certificate layout error: {error}"))
                    })?;
            let pdf = render_to_pdf(
                &layout,
                &fonts,
                &PdfRenderConfig {
                    title: Some(sec_name.clone()),
                    ..Default::default()
                },
            )
            .map_err(|error| ApiError::internal(format!("Certificate PDF error: {error}")))?;
            zip_entries.push((format!("{sec_dir}.pdf"), pdf.bytes));
            continue;
        }

        for (idx, ctx_val) in rows_contexts.into_iter().enumerate() {
            let student_name = ctx_val
                .get("studentName")
                .or_else(|| ctx_val.get("student_name"))
                .or_else(|| ctx_val.get("student").and_then(|s| s.get("name")))
                .and_then(|v| v.as_str())
                .unwrap_or("student");
            let student_seg = sanitize_path_segment(student_name, "student");

            let layout = layout_certificate_file(
                &engine,
                &base_doc,
                std::slice::from_ref(&ctx_val),
                print_layout.as_ref(),
            )
            .map_err(|e| ApiError::internal(format!("Certificate layout error: {e}")))?;
            let pdf = render_to_pdf(
                &layout,
                &fonts,
                &PdfRenderConfig {
                    title: Some(format!("{sec_name} - {student_name}")),
                    ..Default::default()
                },
            )
            .map_err(|e| ApiError::internal(format!("Certificate PDF error: {e}")))?;

            let rel_path = format!("{sec_dir}/{:03} - {student_seg}.pdf", idx + 1);
            zip_entries.push((rel_path, pdf.bytes));
        }
    }

    if zip_entries.is_empty() {
        return Err(ApiError::bad_request(
            "No student certificates found for the selected period/sections",
        ));
    }

    let zip_bytes = package_zip(zip_entries)?;
    Ok(into_file_response(RenderedOutput {
        bytes: zip_bytes,
        content_type: "application/zip",
        filename: "certificates-bundle.zip".to_string(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use docforge_engine::layout::multi_up::{FillOrder, ForcedGrid, SheetMargins, SheetSize};
    use docforge_engine::render::types::mm_to_pt;
    use serde_json::json;

    #[test]
    fn control_sheets_bind_only_the_requested_session_and_recipient() {
        let session = Uuid::new_v4();
        let teacher = Uuid::new_v4();
        let subject = Uuid::new_v4();
        let committee = Uuid::new_v4();
        let personal = ControlDocument::for_teacher_subject(session, "staff", teacher, subject);
        let hall = ControlDocument::for_session(
            session,
            "rep.exam.hall-attendance",
            "room",
            Some(("committee_id", committee)),
            true,
        );
        let public =
            ControlDocument::for_session(session, "rep.exam.schedule-sheet", "school", None, true);
        let definitions = orbis_infra::repositories::report_catalog::get_master_report_catalog();
        for item in [&personal, &hall, &public] {
            assert_eq!(
                item.parameters["exam_session_id"].as_str(),
                Some(session.to_string().as_str())
            );
            assert!(definitions.iter().any(|d| d.code == item.code));
        }
        assert_eq!(
            personal.parameters["teacher_id"].as_str(),
            Some(teacher.to_string().as_str())
        );
        assert_eq!(
            personal.parameters["subject_id"].as_str(),
            Some(subject.to_string().as_str())
        );
        assert_eq!(
            hall.parameters["committee_id"].as_str(),
            Some(committee.to_string().as_str())
        );
        assert_eq!(
            personal.parameters["schedule_view"].as_str(),
            Some("detailed")
        );
        assert_eq!(public.parameters.len(), 1);
    }

    #[test]
    fn package_only_accepts_a_single_session_and_organization_scope() {
        let id = Uuid::new_v4();
        let mut request:UnifiedReportRequest=serde_json::from_value(json!({
            "reportCode":"rep.exam.control-package","format":"pdf","delivery":"sync","bundle":"zip",
            "scope":{"kind":"organization"},"parameters":{"exam_session_id":{"type":"id","value":id}}
        })).unwrap();
        assert_eq!(check_package_request(&request).ok(), Some(id));
        request.delivery = DeliveryMode::Async;
        assert!(check_package_request(&request).is_err());
        request.delivery = DeliveryMode::Sync;
        request.template_id = Some(Uuid::new_v4());
        assert!(check_package_request(&request).is_err());
        request.template_id = None;
        request.parameters.insert(
            "student_id".into(),
            ParamValue::Id(Uuid::new_v4().to_string()),
        );
        assert!(check_package_request(&request).is_err());
        request.parameters.remove("student_id");
        request.scope = Some(ExtractionScope::Section {
            section_id: Uuid::new_v4(),
        });
        assert!(check_package_request(&request).is_err());
        request.scope = None;
        request.parameters.clear();
        assert!(check_package_request(&request).is_err());
    }

    #[test]
    fn archive_paths_are_scoped_and_size_rejection_does_not_append_partial_data() {
        let a = control_segment("../A/ب", Uuid::new_v4());
        let b = control_segment("../A/ب", Uuid::new_v4());
        assert_ne!(a, b);
        assert!(!a.contains('/') && !a.starts_with('.'));
        let mut archive = ControlArchive::default();
        let workbook = orbis_infra::reporting::render_pipeline::build_rtl_xlsx(
            "فهرس الكنترول",
            "الدورة التجريبية",
            &["القسم".to_owned()],
            &[vec!["اللجنة الأولى".to_owned()]],
            true,
        )
        .unwrap();
        assert!(
            archive
                .append(format!("{a}/table.pdf"), b"%PDF-test".to_vec())
                .is_ok()
        );
        assert!(archive.append(format!("{b}/table.xlsx"), workbook).is_ok());
        let bytes = package_zip(archive.entries).unwrap();
        assert!(bytes.starts_with(b"PK"));
        for folder in [a, b] {
            assert!(bytes.windows(folder.len()).any(|w| w == folder.as_bytes()));
        }
        let mut reader = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
        assert_eq!(reader.len(), 2);
        let mut workbook = Vec::new();
        std::io::Read::read_to_end(&mut reader.by_index(1).unwrap(), &mut workbook).unwrap();
        let mut excel = zip::ZipArchive::new(std::io::Cursor::new(workbook)).unwrap();
        let mut xml = String::new();
        std::io::Read::read_to_string(
            &mut excel.by_name("xl/worksheets/sheet1.xml").unwrap(),
            &mut xml,
        )
        .unwrap();
        assert!(xml.contains("اللجنة الأولى"));
        let mut full = ControlArchive {
            entries: vec![],
            bytes: 192 * 1024 * 1024,
        };
        assert!(full.append("ignored".into(), vec![0]).is_err());
        assert!(full.entries.is_empty());
    }

    #[test]
    fn custom_paper_dimensions_are_applied_to_the_document() {
        let params = HashMap::from([
            ("paper_size".into(), ParamValue::Enum("Custom".into())),
            ("paper_width_mm".into(), ParamValue::Text("120.5".into())),
            ("paper_height_mm".into(), ParamValue::Text("180".into())),
            (
                "paper_orientation".into(),
                ParamValue::Enum("landscape".into()),
            ),
        ]);
        let mut document: TemplateDocument = serde_json::from_value(
            orbis_infra::repositories::template_catalog::default_teacher_manual_grade_sheet_template().7,
        ).unwrap();
        SheetPaper::from_parameters(&params)
            .unwrap_or_else(|_| panic!("valid custom paper settings"))
            .apply(&mut document);
        let setup = &document.meta.page_setup;
        assert!(matches!(setup.size, PageSize::Custom));
        assert!(matches!(setup.orientation, Orientation::Landscape));
        assert_eq!((setup.width, setup.height), (Some(120.5), Some(180.0)));
        let fonts = FontCache::with_system_fonts();
        let layout = LayoutEngine::new(&fonts)
            .layout(&document, &json!({}))
            .unwrap();
        assert_eq!(layout.pages[0].width_pt, mm_to_pt(180.0));
        assert_eq!(layout.pages[0].height_pt, mm_to_pt(120.5));
    }

    #[test]
    fn section_certificate_archive_uses_the_same_four_up_layout_as_preview() {
        let design = orbis_infra::repositories::template_catalog::get_master_template_definitions()
            .into_iter()
            .find(|template| template.0 == "academic.student-term-report-card")
            .expect("term report card template")
            .7;
        let document: TemplateDocument = serde_json::from_value(design).unwrap();
        let config = MultiUpConfig {
            sheet_size: SheetSize::A4,
            sheet_orientation: Orientation::Landscape,
            sheet_margins: SheetMargins {
                top: 5.,
                bottom: 5.,
                left: 5.,
                right: 5.,
            },
            template_width_mm: 210.,
            template_height_mm: 148.,
            gap_horizontal_mm: 3.,
            gap_vertical_mm: 3.,
            fill_order: FillOrder::RightToLeftTopToBottom,
            cut_line_width_mm: 0.5,
            cut_line_color: "#cccccc".into(),
            forced_grid: Some(ForcedGrid {
                columns: 2,
                rows: 2,
            }),
            center_on_sheet: true,
            scale_to_fit: true,
        };
        let contexts: Vec<_> = (1..=102)
            .map(|id| {
                json!({
                    "student": {
                        "name": format!("طالب تجريبي {id}"),
                        "studentNumber": format!("TEST-{id:03}"),
                        "sectionName": "الشعبة التجريبية",
                    },
                    "report": { "periodName": "الفترة التجريبية" },
                    "grades": [{ "subjectName": "مادة تجريبية", "courseworkScore": 45,
                                 "examScore": 45, "totalScore": 90, "gradeLetter": "ممتاز" }],
                    "summary": { "totalScore": 90, "resultText": "ناجح" },
                })
            })
            .collect();
        let fonts = FontCache::with_system_fonts();
        let engine = LayoutEngine::new(&fonts);
        let archive =
            layout_certificate_file(&engine, &document, &contexts, Some(&config)).unwrap();
        let preview = engine
            .layout_multi_up(&document, &contexts, &config)
            .unwrap();
        assert_eq!(archive.pages.len(), 26);
        assert!(archive.pages[0].elements.iter().any(|element| {
            matches!(element, docforge_engine::render::types::PositionedElement::Text(text)
                if text.content == "مادة تجريبية")
        }));
        assert_eq!(archive.pages.len(), preview.pages.len());
        assert_eq!(
            archive.pages[0].elements.len(),
            preview.pages[0].elements.len()
        );
        assert_eq!(archive.pages[0].width_pt, mm_to_pt(297.0));
        assert_eq!(archive.pages[0].height_pt, mm_to_pt(210.0));

        let pdf = render_to_pdf(&archive, &fonts, &PdfRenderConfig::default()).unwrap();
        let zip = package_zip(vec![("section.pdf".into(), pdf.bytes)]).unwrap();
        assert!(zip.starts_with(b"PK"));
        if let Some(path) = std::env::var_os("ORBIS_CERTIFICATE_ZIP_TEST_PATH") {
            std::fs::write(path, zip).unwrap();
        }

        let mut preprinted = config;
        set_preprinted_a4_layout(&mut preprinted);
        assert_eq!(preprinted.compute_layout().items_per_sheet, 1);
        assert!(matches!(
            preprinted.sheet_orientation,
            Orientation::Portrait
        ));
        assert_eq!(preprinted.cut_line_width_mm, 0.0);
    }
}
