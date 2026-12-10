//! Unified report execution & sheet export handlers backed by `orbis_infra::reporting`.

use axum::Json;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use chrono::{Datelike, NaiveDate, Utc};
use docforge_engine::layout::engine::LayoutEngine;
use docforge_engine::model::document::TemplateDocument;
use docforge_engine::render::font_cache::FontCache;
use docforge_engine::render::pdf_renderer::{PdfRenderConfig, render_to_pdf};
use orbis_app::ports::reporting::{ResolvedScope, ScopeResolverPort};
use orbis_domain::entities::report::{
    BatchSpec, BundleMode, DeliveryMode, ExtractionScope, OutputFormat, ParamValue, ReportLocale,
    UnifiedReportRequest,
};
use orbis_domain::iam::permission::Permission;
use orbis_infra::reporting::extractors::{ScopedStudentRow, load_students_batch};
use orbis_infra::reporting::render_pipeline::package_zip;
use orbis_infra::reporting::{
    DbScopeResolver, RenderedOutput, SheetArtifact, render_artifacts, sanitize_path_segment,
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
        tpl.document_json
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
    let resolved = DbScopeResolver::new(state.db.clone())
        .resolve_scope(&auth.0, &scope)
        .await?;

    let is_ar = req.locale == ReportLocale::Ar;
    let locale_str = if is_ar { "ar" } else { "en" }.to_string();

    if req.delivery == DeliveryMode::Async {
        let mut params = req.parameters.clone();
        match &resolved.scope {
            ExtractionScope::Student { student_id } => {
                params.insert("student_id".into(), ParamValue::Id(student_id.to_string()));
            }
            ExtractionScope::Section { section_id } => {
                params.insert("class_id".into(), ParamValue::Id(section_id.to_string()));
            }
            _ => {}
        }
        let (job, _) = state
            .report_service
            .generate_report(
                &auth.0,
                orbis_app::services::GenerateReportInput {
                    report_code: req.report_code,
                    parameters: params,
                    output_format: req.format,
                    locale: req.locale,
                    title: None,
                    selected_columns: None,
                    template_id: req.template_id,
                },
            )
            .await?;
        return Ok((StatusCode::ACCEPTED, ApiResponse::ok(job)).into_response());
    }

    match req.report_code.as_str() {
        "rep.academic.teacher-manual-grade-sheet" => {
            let period_id = req
                .parameters
                .get("period_id")
                .and_then(ParamValue::as_str)
                .and_then(|s| Uuid::parse_str(s.trim()).ok())
                .ok_or_else(|| ApiError::bad_request("period_id is required"))?;
            let subject_id = req
                .parameters
                .get("subject_id")
                .and_then(ParamValue::as_str)
                .and_then(|s| Uuid::parse_str(s.trim()).ok());
            let group_by = req
                .parameters
                .get("group_by")
                .and_then(ParamValue::as_str)
                .map(String::from);
            execute_teacher_grade_sheets_for_scope(
                &state,
                &auth,
                &resolved,
                period_id,
                subject_id,
                group_by.as_deref(),
                req.format,
                req.bundle,
                req.template_id,
                is_ar,
            )
            .await
        }
        "rep.attendance.manual-register" => {
            let period_id = req
                .parameters
                .get("period_id")
                .and_then(ParamValue::as_str)
                .and_then(|s| Uuid::parse_str(s.trim()).ok());
            let cadence = req
                .parameters
                .get("cadence")
                .and_then(ParamValue::as_str)
                .map(String::from);
            let month = req
                .parameters
                .get("month")
                .and_then(ParamValue::as_str)
                .map(String::from);
            let week_start = req
                .parameters
                .get("week_start")
                .and_then(ParamValue::as_str)
                .map(String::from);
            execute_attendance_sheets_for_scope(
                &state,
                &auth,
                &resolved,
                period_id,
                cadence.as_deref(),
                month.as_deref(),
                week_start.as_deref(),
                req.format,
                req.bundle,
                req.template_id,
                is_ar,
            )
            .await
        }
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
            let definition = state
                .report_definition_repo
                .find_by_code(auth.tenant_id, &req.report_code)
                .await
                .map_err(|e| ApiError::internal(e.to_string()))?
                .ok_or_else(|| ApiError::not_found("Report definition not found"))?;
            let org_context = state
                .report_org_context_resolver
                .resolve(auth.tenant_id)
                .await
                .map_err(|e| ApiError::internal(e.to_string()))?;
            let provider = state
                .report_provider_registry
                .get_provider(&definition.data_provider_key)
                .ok_or_else(|| {
                    ApiError::bad_request(format!(
                        "No data provider for key: {}",
                        definition.data_provider_key
                    ))
                })?;

            let mut params = req.parameters.clone();
            if let Some(sec_id) = resolved.section_ids.first() {
                params
                    .entry("class_id".into())
                    .or_insert_with(|| ParamValue::Id(sec_id.to_string()));
            }
            if let Some(st_id) = resolved.student_ids.first() {
                params
                    .entry("student_id".into())
                    .or_insert_with(|| ParamValue::Id(st_id.to_string()));
            }

            let dataset = provider
                .fetch_data(auth.tenant_id, &org_context, &params, &req.locale)
                .await?;
            let renderer = state
                .report_renderer_registry
                .get_renderer(&req.format)
                .ok_or_else(|| ApiError::bad_request("Unsupported output format"))?;
            let exported = renderer.render(&dataset, &req.locale, None, None).await?;
            let mime = match req.format {
                OutputFormat::Pdf => "application/pdf",
                OutputFormat::Xlsx => {
                    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
                }
                OutputFormat::Csv => "text/csv; charset=utf-8",
                OutputFormat::Html => "text/html; charset=utf-8",
                OutputFormat::Json | OutputFormat::DataOnly => "application/json; charset=utf-8",
            };
            Ok((
                [
                    (header::CONTENT_TYPE, mime.to_string()),
                    (
                        header::CONTENT_DISPOSITION,
                        format!(
                            "attachment; filename=\"{}.{}\"",
                            sanitize_path_segment(&req.report_code, "report"),
                            locale_str
                        ),
                    ),
                ],
                exported.data,
            )
                .into_response())
        }
    }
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
    let resolved = DbScopeResolver::new(state.db.clone())
        .resolve_scope(&auth.0, &scope)
        .await?;
    let is_ar = req.locale.as_deref().unwrap_or("ar") == "ar";
    execute_teacher_grade_sheets_for_scope(
        &state,
        &auth,
        &resolved,
        req.period_id,
        req.subject_id,
        req.group_by.as_deref(),
        parse_output_format(req.format.as_deref()),
        parse_bundle_mode(req.bundle.as_deref()),
        None,
        is_ar,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn execute_teacher_grade_sheets_for_scope(
    state: &AppState,
    auth: &AuthContext,
    resolved: &ResolvedScope,
    period_id: Uuid,
    subject_id: Option<Uuid>,
    group_by: Option<&str>,
    format: OutputFormat,
    bundle: BundleMode,
    template_id: Option<Uuid>,
    is_ar: bool,
) -> Result<Response, ApiError> {
    state
        .permission_checker
        .check(&auth.0, Permission::GradeRead)
        .await?;

    use rust_decimal::prelude::ToPrimitive;

    let org_id = resolved.org_id;
    let group_by_section = group_by == Some("section");

    let org = state
        .org_repo
        .find_by_id(org_id)
        .await?
        .ok_or_else(|| ApiError::not_found("Organization not found"))?;
    let period = state
        .period_repo
        .find_by_id(period_id)
        .await?
        .ok_or_else(|| ApiError::not_found("Academic period not found"))?;
    let year = state.year_repo.find_by_id(period.year_id).await?;

    let allowed_sections: std::collections::HashSet<Uuid> =
        resolved.section_ids.iter().copied().collect();
    let sections = state.section_repo.find_by_org(org_id).await?;
    let section_by_id: HashMap<Uuid, _> = sections
        .into_iter()
        .filter(|s| allowed_sections.is_empty() || allowed_sections.contains(&s.id))
        .map(|s| (s.id, s))
        .collect();

    let subjects = state.subject_repo.find_by_org(org_id).await?;
    let subject_by_id: HashMap<Uuid, _> = subjects.into_iter().map(|s| (s.id, s)).collect();
    let schemes = state.assessment_scheme_repo.find_by_org(org_id).await?;
    let scheme_by_id: HashMap<Uuid, _> = schemes.iter().map(|s| (s.id, s.clone())).collect();
    let default_scheme = schemes.iter().find(|s| s.is_default).cloned();

    let mut offerings = state.section_subject_repo.find_by_period(period_id).await?;
    offerings.retain(|o| {
        o.is_active
            && section_by_id.contains_key(&o.section_id)
            && subject_id.is_none_or(|sid| o.subject_id == sid)
    });

    if offerings.is_empty() {
        return Err(ApiError::bad_request(
            "No active subject assignments found for the selected scope/period",
        ));
    }

    let org_name_ar = org.name_ar.clone().unwrap_or_else(|| org.name.clone());
    let year_name = year
        .as_ref()
        .map(|y| {
            if is_ar {
                y.name_ar.clone().unwrap_or_else(|| y.name.clone())
            } else {
                y.name.clone()
            }
        })
        .unwrap_or_default();
    let period_name = if is_ar {
        period
            .name_ar
            .clone()
            .unwrap_or_else(|| period.name.clone())
    } else {
        period.name.clone()
    };

    let mut teacher_names: HashMap<Uuid, String> = HashMap::new();
    let mut section_students_cache: HashMap<Uuid, Vec<ScopedStudentRow>> = HashMap::new();
    let mut artifacts = Vec::with_capacity(offerings.len());
    let batch = BatchSpec::default();

    for offering in offerings {
        let Some(section) = section_by_id.get(&offering.section_id) else {
            continue;
        };
        let section_name = if is_ar {
            section
                .name_ar
                .clone()
                .unwrap_or_else(|| section.name.clone())
        } else {
            section.name.clone()
        };
        let subject_name = subject_by_id
            .get(&offering.subject_id)
            .map(|s| {
                if is_ar {
                    s.name_ar.clone().unwrap_or_else(|| s.name.clone())
                } else {
                    s.name.clone()
                }
            })
            .unwrap_or_else(|| offering.subject_id.to_string());

        let teacher_name = if let Some(tid) = offering.instructor_id {
            if let Some(cached) = teacher_names.get(&tid) {
                cached.clone()
            } else {
                let resolved_name = match state.employee_repo.find_detail_by_id(tid).await {
                    Ok(Some(emp)) => {
                        if is_ar {
                            emp.person
                                .full_name_ar()
                                .unwrap_or_else(|| emp.person.full_name().to_string())
                        } else {
                            emp.person.full_name().to_string()
                        }
                    }
                    _ => String::new(),
                };
                teacher_names.insert(tid, resolved_name.clone());
                resolved_name
            }
        } else {
            String::new()
        };

        if !section_students_cache.contains_key(&section.id) {
            let sec_scope = ResolvedScope {
                org_id,
                org_unit_path_prefix: resolved.org_unit_path_prefix.clone(),
                scope: ExtractionScope::Section {
                    section_id: section.id,
                },
                section_ids: vec![section.id],
                student_ids: vec![],
            };
            let loaded =
                load_students_batch(&state.db, &sec_scope, Some(period_id), &batch, is_ar).await?;
            section_students_cache.insert(section.id, loaded);
        }
        let students = &section_students_cache[&section.id];

        let scheme = offering
            .scheme_id
            .and_then(|sid| scheme_by_id.get(&sid))
            .or(default_scheme.as_ref());
        let comps: Vec<_> = scheme
            .map(|s| s.components.iter().collect())
            .unwrap_or_default();

        let mut table_columns = vec![
            serde_json::json!({ "header": "#", "headerAr": "م", "field": "index", "width": "5%", "alignment": "center" }),
            serde_json::json!({ "header": "Student Name", "headerAr": "اسم الطالب", "field": "studentName", "width": "24%", "alignment": "start" }),
            serde_json::json!({ "header": "Student No.", "headerAr": "الرقم الأكاديمي", "field": "studentNumber", "width": "11%", "alignment": "center" }),
        ];
        let mut xlsx_headers = vec![
            "#".to_string(),
            if is_ar {
                "اسم الطالب"
            } else {
                "Student Name"
            }
            .to_string(),
            if is_ar {
                "الرقم الأكاديمي"
            } else {
                "Student No."
            }
            .to_string(),
        ];

        let mut total_max: f64 = 0.0;
        let comp_width = if comps.is_empty() {
            "10%".to_string()
        } else {
            format!("{:.0}%", (40.0 / comps.len() as f64).clamp(6.0, 14.0))
        };
        for comp in &comps {
            let max_num = comp.max_score.to_f64().unwrap_or(0.0);
            total_max += max_num;
            let label = if is_ar {
                comp.name_ar.clone().unwrap_or_else(|| comp.name.clone())
            } else {
                comp.name.clone()
            };
            let header_text = format!("{label} ({max_num})");
            table_columns.push(serde_json::json!({
                "header": header_text,
                "headerAr": header_text,
                "field": format!("comp_{}", comp.code),
                "width": comp_width,
                "alignment": "center"
            }));
            xlsx_headers.push(header_text);
        }

        let total_header = if total_max > 0.0 {
            format!("{} ({total_max})", if is_ar { "المجموع" } else { "Total" })
        } else if is_ar {
            "المجموع".to_string()
        } else {
            "Total".to_string()
        };
        table_columns.push(serde_json::json!({
            "header": total_header,
            "headerAr": total_header,
            "field": "total",
            "width": "9%",
            "alignment": "center"
        }));
        table_columns.push(serde_json::json!({
            "header": "Notes",
            "headerAr": "الملاحظات",
            "field": "notes",
            "width": "11%",
            "alignment": "start"
        }));
        xlsx_headers.push(total_header);
        xlsx_headers.push(if is_ar { "الملاحظات" } else { "Notes" }.to_string());

        let doc_rows: Vec<serde_json::Value> = students
            .iter()
            .map(|s| {
                serde_json::json!({
                    "index": s.index,
                    "studentName": s.full_name,
                    "studentNumber": s.student_number,
                    "total": "",
                    "notes": ""
                })
            })
            .collect();
        let xlsx_rows: Vec<Vec<String>> = students
            .iter()
            .map(|s| {
                let mut r = vec![
                    s.index.to_string(),
                    s.full_name.clone(),
                    s.student_number.clone(),
                ];
                r.resize(xlsx_headers.len(), String::new());
                r
            })
            .collect();

        let teacher_display = if teacher_name.is_empty() {
            "—".to_string()
        } else {
            teacher_name.clone()
        };
        let teacher_dir = sanitize_path_segment(
            if teacher_name.is_empty() {
                if is_ar {
                    "بدون_معلم"
                } else {
                    "Unassigned"
                }
            } else {
                &teacher_name
            },
            "teacher",
        );
        let sec_seg = sanitize_path_segment(&section_name, "section");
        let sub_seg = sanitize_path_segment(&subject_name, "subject");
        let (folder, filename_stem) = if group_by_section {
            (sec_seg, format!("{sub_seg} - {teacher_dir}"))
        } else {
            (teacher_dir, format!("{sec_seg} - {sub_seg}"))
        };

        artifacts.push(SheetArtifact {
            folder,
            filename_stem,
            title: format!("{section_name} - {subject_name}"),
            subtitle: if is_ar {
                format!("الفترة: {period_name} | الأستاذ: {teacher_display}")
            } else {
                format!("Period: {period_name} | Teacher: {teacher_display}")
            },
            headers: xlsx_headers,
            rows: xlsx_rows,
            context_data: serde_json::json!({
                "$org": { "name": org.name, "name_ar": org_name_ar, "logo_url": org.logo, "logo": org.logo },
                "AcademicCalendar": { "name": year_name },
                "report": { "periodName": period_name },
                "sheet": {
                    "sectionName": section_name,
                    "subjectName": subject_name,
                    "teacherName": teacher_display,
                },
                "tableColumns": table_columns,
                "rows": doc_rows,
            }),
        });
    }

    let base_doc = if format == OutputFormat::Pdf {
        let fallback =
            orbis_infra::repositories::template_catalog::default_teacher_manual_grade_sheet_template().7;
        Some(
            resolve_template_doc(
                state,
                auth,
                template_id,
                "academic.teacher-manual-grade-sheet",
                fallback,
            )
            .await?,
        )
    } else {
        None
    };

    let output = render_artifacts(
        &artifacts,
        format,
        bundle,
        base_doc.as_ref(),
        "teacher-grade-sheets.zip",
        is_ar,
    )?;
    Ok(into_file_response(output))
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
    let resolved = DbScopeResolver::new(state.db.clone())
        .resolve_scope(&auth.0, &scope)
        .await?;
    let is_ar = req.locale.as_deref().unwrap_or("ar") == "ar";
    execute_attendance_sheets_for_scope(
        &state,
        &auth,
        &resolved,
        req.period_id,
        req.cadence.as_deref(),
        req.month.as_deref(),
        req.week_start.as_deref(),
        parse_output_format(req.format.as_deref()),
        parse_bundle_mode(req.bundle.as_deref()),
        None,
        is_ar,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn execute_attendance_sheets_for_scope(
    state: &AppState,
    auth: &AuthContext,
    resolved: &ResolvedScope,
    period_id: Option<Uuid>,
    cadence: Option<&str>,
    month: Option<&str>,
    week_start: Option<&str>,
    format: OutputFormat,
    bundle: BundleMode,
    template_id: Option<Uuid>,
    is_ar: bool,
) -> Result<Response, ApiError> {
    state
        .permission_checker
        .check(&auth.0, Permission::AttendanceRead)
        .await?;

    let org_id = resolved.org_id;
    let is_monthly = cadence == Some("monthly");

    let org = state
        .org_repo
        .find_by_id(org_id)
        .await?
        .ok_or_else(|| ApiError::not_found("Organization not found"))?;
    let period = if let Some(pid) = period_id {
        state.period_repo.find_by_id(pid).await?
    } else {
        None
    };
    let year = if let Some(p) = &period {
        state.year_repo.find_by_id(p.year_id).await?
    } else {
        None
    };

    let allowed_sections: std::collections::HashSet<Uuid> =
        resolved.section_ids.iter().copied().collect();
    let mut sections = state.section_repo.find_by_org(org_id).await?;
    sections.retain(|s| {
        s.is_active
            && !s.is_deleted
            && (allowed_sections.is_empty() || allowed_sections.contains(&s.id))
    });

    if sections.is_empty() {
        return Err(ApiError::bad_request("No active sections found"));
    }

    let org_name_ar = org.name_ar.clone().unwrap_or_else(|| org.name.clone());
    let year_name = year
        .as_ref()
        .map(|y| {
            if is_ar {
                y.name_ar.clone().unwrap_or_else(|| y.name.clone())
            } else {
                y.name.clone()
            }
        })
        .unwrap_or_default();

    let today = Utc::now().date_naive();
    let (cadence_label, range_label, day_headers): (String, String, Vec<String>) = if is_monthly {
        let (yr, mo) = month
            .and_then(|m| {
                let parts: Vec<&str> = m.split('-').collect();
                if parts.len() == 2 {
                    Some((parts[0].parse::<i32>().ok()?, parts[1].parse::<u32>().ok()?))
                } else {
                    None
                }
            })
            .unwrap_or((today.year(), today.month()));
        let days_in_month = if mo == 12 {
            NaiveDate::from_ymd_opt(yr + 1, 1, 1)
        } else {
            NaiveDate::from_ymd_opt(yr, mo + 1, 1)
        }
        .and_then(|d| d.pred_opt())
        .map(|d| d.day())
        .unwrap_or(30);
        let headers = (1..=days_in_month).map(|d| d.to_string()).collect();
        (
            if is_ar {
                "سجل التحضير الشهري"
            } else {
                "Monthly Attendance Register"
            }
            .to_string(),
            format!("{yr:04}-{mo:02}"),
            headers,
        )
    } else {
        let start = week_start
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
            .unwrap_or(today);
        let end = start + chrono::Duration::days(4);
        let day_names = if is_ar {
            vec!["السبت", "الأحد", "الاثنين", "الثلاثاء", "الأربعاء", "الخميس"]
        } else {
            vec!["Sat", "Sun", "Mon", "Tue", "Wed", "Thu"]
        };
        (
            if is_ar {
                "سجل التحضير الأسبوعي"
            } else {
                "Weekly Attendance Register"
            }
            .to_string(),
            format!("{} .. {}", start.format("%Y-%m-%d"), end.format("%Y-%m-%d")),
            day_names.into_iter().map(String::from).collect(),
        )
    };

    let mut table_columns = vec![
        serde_json::json!({ "header": "#", "headerAr": "م", "field": "index", "width": "4%", "alignment": "center" }),
        serde_json::json!({ "header": "Student Name", "headerAr": "اسم الطالب", "field": "studentName", "width": if is_monthly { "19%" } else { "26%" }, "alignment": "start" }),
    ];
    let mut xlsx_headers = vec![
        "#".to_string(),
        if is_ar {
            "اسم الطالب"
        } else {
            "Student Name"
        }
        .to_string(),
    ];

    let day_col_width = if is_monthly {
        format!("{:.1}%", 61.0 / day_headers.len().max(1) as f64)
    } else {
        "9%".to_string()
    };

    for (idx, dh) in day_headers.iter().enumerate() {
        table_columns.push(serde_json::json!({
            "header": dh,
            "headerAr": dh,
            "field": format!("d_{idx}"),
            "width": day_col_width,
            "alignment": "center"
        }));
        xlsx_headers.push(dh.clone());
    }

    let summary_cols: Vec<(&str, &str)> = if is_monthly {
        vec![
            ("ح", "P"),
            ("غ", "A"),
            ("م", "E"),
            ("ت", "L"),
            ("ملاحظات", "Notes"),
        ]
    } else {
        vec![("ملاحظات", "Notes")]
    };
    let sum_width = if is_monthly { "3.2%" } else { "16%" };
    for (i, (ar_h, en_h)) in summary_cols.iter().enumerate() {
        let lbl = if is_ar { *ar_h } else { *en_h };
        table_columns.push(serde_json::json!({
            "header": en_h,
            "headerAr": ar_h,
            "field": format!("sum_{i}"),
            "width": if i == summary_cols.len() - 1 && is_monthly { "5%" } else { sum_width },
            "alignment": "center"
        }));
        xlsx_headers.push(lbl.to_string());
    }

    let mut artifacts = Vec::with_capacity(sections.len());
    let batch = BatchSpec::default();
    for section in sections {
        let section_name = if is_ar {
            section
                .name_ar
                .clone()
                .unwrap_or_else(|| section.name.clone())
        } else {
            section.name.clone()
        };
        let sec_scope = ResolvedScope {
            org_id,
            org_unit_path_prefix: resolved.org_unit_path_prefix.clone(),
            scope: ExtractionScope::Section {
                section_id: section.id,
            },
            section_ids: vec![section.id],
            student_ids: vec![],
        };
        let students = load_students_batch(&state.db, &sec_scope, period_id, &batch, is_ar).await?;
        let student_count = students.len();

        let doc_rows: Vec<serde_json::Value> = students
            .iter()
            .map(|s| {
                serde_json::json!({
                    "index": s.index,
                    "studentName": s.full_name,
                })
            })
            .collect();
        let xlsx_rows: Vec<Vec<String>> = students
            .iter()
            .map(|s| {
                let mut r = vec![s.index.to_string(), s.full_name.clone()];
                r.resize(xlsx_headers.len(), String::new());
                r
            })
            .collect();

        artifacts.push(SheetArtifact {
            folder: String::new(),
            filename_stem: sanitize_path_segment(&section_name, "section"),
            title: format!("{cadence_label} - {section_name}"),
            subtitle: format!(
                "{range_label} | {}: {student_count}",
                if is_ar { "الطلاب" } else { "Students" }
            ),
            headers: xlsx_headers.clone(),
            rows: xlsx_rows,
            context_data: serde_json::json!({
                "$org": { "name": org.name, "name_ar": org_name_ar, "logo_url": org.logo, "logo": org.logo },
                "AcademicCalendar": { "name": year_name },
                "sheet": {
                    "sectionName": section_name,
                    "cadenceLabel": cadence_label,
                    "rangeLabel": range_label,
                    "advisorName": "—",
                    "studentCount": student_count,
                },
                "tableColumns": table_columns,
                "rows": doc_rows,
            }),
        });
    }

    let base_doc = if format == OutputFormat::Pdf {
        let fallback =
            orbis_infra::repositories::template_catalog::default_student_manual_attendance_sheet_template().7;
        Some(
            resolve_template_doc(
                state,
                auth,
                template_id,
                "academic.student-manual-attendance-sheet",
                fallback,
            )
            .await?,
        )
    } else {
        None
    };

    let output = render_artifacts(
        &artifacts,
        format,
        bundle,
        base_doc.as_ref(),
        "attendance-sheets.zip",
        is_ar,
    )?;
    Ok(into_file_response(output))
}

/// Multi-print ZIP export of student certificates/report cards across one or all sections.
pub async fn export_certificates_zip(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CertificatesZipRequest>,
) -> Result<Response, ApiError> {
    let scope = match req.section_id {
        Some(section_id) => ExtractionScope::Section { section_id },
        None => ExtractionScope::Organization,
    };
    let resolved = DbScopeResolver::new(state.db.clone())
        .resolve_scope(&auth.0, &scope)
        .await?;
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

    use orbis_domain::entities::report::ReportLocale;

    let org_id = resolved.org_id;
    let locale_key = if is_ar { "ar" } else { "en" };
    let locale = ReportLocale::from_str(locale_key);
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
    let provider = state
        .report_provider_registry
        .get_provider(&definition.data_provider_key)
        .ok_or_else(|| {
            ApiError::bad_request(format!(
                "No data provider for key: {}",
                definition.data_provider_key
            ))
        })?;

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
    sections.retain(|s| {
        s.is_active
            && !s.is_deleted
            && (allowed_sections.is_empty() || allowed_sections.contains(&s.id))
    });

    if sections.is_empty() {
        return Err(ApiError::bad_request("No active sections found"));
    }

    let fonts = FontCache::with_system_fonts();
    let engine = LayoutEngine::new(&fonts);
    let mut zip_entries: Vec<(String, Vec<u8>)> = Vec::new();

    for section in sections {
        let mut params: HashMap<String, ParamValue> = HashMap::new();
        params.insert("class_id".into(), ParamValue::Id(section.id.to_string()));
        if let Some(pid) = period_id {
            params.insert("period_id".into(), ParamValue::Id(pid.to_string()));
        }
        if let Some(yid) = year_id {
            params.insert("year_id".into(), ParamValue::Id(yid.to_string()));
        }

        let dataset = provider
            .fetch_data(org_id, &org_context, &params, &locale)
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?;
        if dataset.rows.is_empty() {
            continue;
        }

        let mut rows_contexts: Vec<serde_json::Value> = dataset
            .rows
            .into_iter()
            .map(|row| {
                let mut context = row.as_object().cloned().unwrap_or_default();
                context.insert("row".into(), row);
                serde_json::Value::Object(context)
            })
            .collect();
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
