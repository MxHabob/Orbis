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
            preprinted_a4,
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
            .find(|template| template.0 == "academic.monthly-report-card")
            .expect("monthly certificate template")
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
