//! Unified report execution & sheet export handlers backed by `orbis_infra::reporting`.

use axum::Json;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use docforge_engine::layout::engine::LayoutEngine;
use docforge_engine::model::document::{Orientation, PageSize, TemplateDocument};
use docforge_engine::render::font_cache::FontCache;
use docforge_engine::render::pdf_renderer::{PdfRenderConfig, render_to_pdf};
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
        Ok(Self { size, orientation })
    }

    fn apply(self, document: &mut TemplateDocument) {
        if let Some(size) = self.size {
            document.meta.page_setup.size = size;
            document.meta.page_setup.width = None;
            document.meta.page_setup.height = None;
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
    let scope = req
        .scope
        .clone()
        .unwrap_or_else(|| ExtractionScope::from_legacy_params(&req.parameters));
    let resolved = resolve_print_scope(&state, &auth, &scope).await?;
    let is_ar = req.locale == ReportLocale::Ar;
    let roster = ROSTER_SOURCES
        .iter()
        .find(|source| source.report_code == req.report_code);
    let specialized_report = roster.is_some()
        || (req.bundle == BundleMode::Zip
            && matches!(
                req.report_code.as_str(),
                "rep.academic.student-certificate" | "rep.academic.student-term-report-card"
            ));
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
    match req.report_code.as_str() {
        "rep.academic.student-certificate" | "rep.academic.student-term-report-card"
            if req.bundle == BundleMode::Zip =>
        {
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
            let mode = if req.report_code == "rep.academic.student-certificate" {
                Some("annual")
            } else {
                Some("period")
            };
            execute_certificates_zip_for_scope(
                &state,
                &auth,
                &resolved,
                period_id,
                year_id,
                mode,
                Some(&req.report_code),
                req.template_id,
                is_ar,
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

async fn resolve_print_scope(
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
    )
    .await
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
    let raw_doc_json = if let Some(tid) = template_id {
        let tpl = state
            .report_template_repo
            .find_by_id(tid)
            .await?
            .filter(|t| t.org_id == org_id)
            .ok_or_else(|| ApiError::not_found("Selected certificate template not found"))?;
        tpl.document_json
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

    let allowed_sections: std::collections::HashSet<Uuid> =
        resolved.section_ids.iter().copied().collect();
    let mut sections = state.section_repo.find_by_org(org_id).await?;
    sections.retain(|s| s.is_active && !s.is_deleted && (allowed_sections.contains(&s.id)));

    if sections.is_empty() {
        return Err(ApiError::bad_request("No active sections found"));
    }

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

        let sec_name = if is_ar {
            section
                .name_ar
                .clone()
                .unwrap_or_else(|| section.name.clone())
        } else {
            section.name.clone()
        };
        let sec_dir = sanitize_path_segment(&sec_name, "section");

        for (idx, ctx_val) in rows_contexts.into_iter().enumerate() {
            let student_name = ctx_val
                .get("studentName")
                .or_else(|| ctx_val.get("student_name"))
                .or_else(|| ctx_val.get("student").and_then(|s| s.get("name")))
                .and_then(|v| v.as_str())
                .unwrap_or("student");
            let student_seg = sanitize_path_segment(student_name, "student");

            let layout = engine
                .layout(&base_doc, &ctx_val)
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
