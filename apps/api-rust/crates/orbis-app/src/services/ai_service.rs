//! AI Orchestration Service — Stateless ReAct Engine & Direct Domain Integration.
//! Integrates directly with existing Domain Services (Student, Academic, Assessment, Finance, Scheduling, Reports, Org)
//! with strict permission enforcement, dynamic identity resolution, and academic scoping.

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use serde_json::json;
use std::collections::HashMap;
use std::str::FromStr;
use std::sync::Arc;
use uuid::Uuid;

use crate::context::RequestContext;
use crate::ports::gateways::{LlmGatewayPort, OcrGatewayPort};
use crate::ports::iam::PermissionCheckerPort;
use crate::ports::repositories::{EmployeeFilter, EmployeeRepository};
use crate::services::{
    academic_service::AcademicService,
    assessment_service::{AssessmentService, BatchGradeItem},
    autopilot_service::AutopilotService,
    file_storage_service::FileStorageService,
    finance_service::FinanceService,
    organization_service::OrganizationService,
    report_service::{GenerateReportInput, ReportService},
    scheduling_service::SchedulingService,
    student_service::{RegisterStudentInput, StudentService},
};
use orbis_domain::entities::ai::{
    AcademicAiContext, AiChatRequest, AiChatResponse, AiCustomReportRequest,
    AiCustomReportResponse, AiMessage, AiProposedAction, AiToolDefinition, AiToolResult,
    ToolCategory, UiContext, UserAiContext,
};
use orbis_domain::entities::enrollment::StudyMode;
use orbis_domain::entities::payment::PaymentMethod;
use orbis_domain::entities::report::{OutputFormat, ParamType, ParamValue, ReportLocale};
use orbis_domain::errors::DomainError;
use orbis_domain::iam::permission::Permission;
use orbis_domain::queries::filters::{
    AttendanceFilter, GradeFilter, PaginationParams, SectionFilter, SectionSubjectFilter,
    StudentFeeFilter, StudentFilter,
};

fn format_joined_name(parts: &[Option<&str>]) -> Option<String> {
    let joined = parts
        .iter()
        .flatten()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if joined.is_empty() {
        None
    } else {
        Some(joined)
    }
}

fn take_private_ui_result(result: &mut serde_json::Value) -> Option<serde_json::Value> {
    result
        .as_object_mut()
        .and_then(|object| object.remove("_ui_private_result"))
}

fn required_tool_permission(tool: &AiToolDefinition) -> Result<Permission, DomainError> {
    tool.required_permission
        .as_deref()
        .and_then(Permission::from_str)
        .ok_or_else(|| {
            DomainError::Forbidden(format!(
                "AI tool '{}' has no recognized required permission",
                tool.name
            ))
        })
}

async fn check_tool_permission(
    checker: &dyn PermissionCheckerPort,
    ctx: &RequestContext,
    tool: &AiToolDefinition,
) -> Result<(), DomainError> {
    checker.check(ctx, required_tool_permission(tool)?).await
}

fn ensure_tenant_matches(record_org_id: Uuid, tenant_id: Uuid) -> Result<(), DomainError> {
    if record_org_id == tenant_id {
        Ok(())
    } else {
        Err(DomainError::NotFound("Record not found".into()))
    }
}

fn format_tool_execution_error(tool_name: &str, error: &DomainError) -> String {
    let error_text = error.to_string();
    let normalized = error_text.to_ascii_lowercase();

    if matches!(
        tool_name,
        "generate_report" | "inspect_report_source" | "create_custom_report"
    ) && (normalized.contains("report definition not found")
        || normalized.contains("report code is required")
        || normalized.contains("not found") && normalized.contains("report"))
    {
        return "The requested report definition could not be found. Call list_available_reports, then use an exact report_code from its results before retrying.".to_string();
    }

    format!("Error executing {}: {}", tool_name, error)
}

fn validate_custom_report_action(arguments: &serde_json::Value) -> Result<(), &'static str> {
    let is_pdf = arguments
        .get("output_format")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|format| format.eq_ignore_ascii_case("pdf"));
    let has_template_id = arguments
        .get("template_id")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|template_id| Uuid::parse_str(template_id.trim()).is_ok());

    if is_pdf && !has_template_id {
        return Err(
            "PDF reports require a published DocForge report template. Call inspect_report_source, select a template ID from published_templates, and include it as template_id before proposing the report.",
        );
    }

    Ok(())
}

fn teacher_assigned_to_class(
    teacher_id: Uuid,
    section_id: Uuid,
    homeroom_teacher_id: Option<Uuid>,
    assignments: &[orbis_domain::entities::section_subject::SectionSubject],
) -> bool {
    homeroom_teacher_id == Some(teacher_id)
        || assignments.iter().any(|assignment| {
            assignment.section_id == section_id
                && (assignment.instructor_id == Some(teacher_id)
                    || assignment.assistant_instructor_id == Some(teacher_id))
        })
}

fn unit_in_scope(unit_id: Option<Uuid>, allowed_units: Option<&[Uuid]>) -> bool {
    match allowed_units {
        None => true,
        Some(allowed) => unit_id.is_some_and(|id| allowed.contains(&id)),
    }
}

fn parse_output_format(value: &str) -> Result<OutputFormat, DomainError> {
    match value.to_ascii_lowercase().as_str() {
        "pdf" => Ok(OutputFormat::Pdf),
        "xlsx" => Ok(OutputFormat::Xlsx),
        "csv" => Ok(OutputFormat::Csv),
        "json" => Ok(OutputFormat::Json),
        "html" => Ok(OutputFormat::Html),
        _ => Err(DomainError::Validation(
            "Unsupported report output format".into(),
        )),
    }
}

fn parse_report_locale(value: &str) -> Result<ReportLocale, DomainError> {
    match value.to_ascii_lowercase().as_str() {
        "ar" => Ok(ReportLocale::Ar),
        "en" => Ok(ReportLocale::En),
        "ar_en" | "ar-en" => Ok(ReportLocale::ArEn),
        "en_ar" | "en-ar" => Ok(ReportLocale::EnAr),
        _ => Err(DomainError::Validation("Unsupported report locale".into())),
    }
}

fn parse_custom_report_parameters(
    value: &serde_json::Value,
    definitions: &[orbis_domain::entities::report::ParameterDef],
) -> Result<std::collections::HashMap<String, ParamValue>, DomainError> {
    let object = match value {
        serde_json::Value::Null => None,
        serde_json::Value::Object(object) => Some(object),
        _ => {
            return Err(DomainError::Validation(
                "Report parameters must be an object".into(),
            ));
        }
    };
    if let Some(object) = object {
        if object
            .keys()
            .any(|key| !definitions.iter().any(|definition| &definition.key == key))
        {
            return Err(DomainError::Validation(
                "An unknown report parameter was provided".into(),
            ));
        }
    }

    let mut parameters = std::collections::HashMap::new();
    for definition in definitions {
        let value = object
            .and_then(|object| object.get(&definition.key))
            .or(definition.default_value.as_ref());
        if let Some(value) = value {
            parameters.insert(
                definition.key.clone(),
                parse_report_parameter(value, &definition.param_type, &definition.key)?,
            );
        }
    }
    Ok(parameters)
}

fn parse_report_parameter(
    value: &serde_json::Value,
    param_type: &ParamType,
    key: &str,
) -> Result<ParamValue, DomainError> {
    if value.get("type").is_some() {
        return serde_json::from_value(value.clone()).map_err(|_| {
            DomainError::Validation(format!("Report parameter '{key}' has an invalid value"))
        });
    }

    let invalid =
        || DomainError::Validation(format!("Report parameter '{key}' has an invalid value"));
    match param_type {
        ParamType::Text => value.as_str().map(|value| ParamValue::Text(value.into())),
        ParamType::Integer => value.as_i64().map(ParamValue::Integer),
        ParamType::Decimal => value.as_f64().map(ParamValue::Decimal),
        ParamType::Boolean => value.as_bool().map(ParamValue::Boolean),
        ParamType::Date => value.as_str().map(|value| ParamValue::Date(value.into())),
        ParamType::Id => value.as_str().map(|value| ParamValue::Id(value.into())),
        ParamType::Enum => value.as_str().map(|value| ParamValue::Enum(value.into())),
        ParamType::Period => value.as_str().map(|value| ParamValue::Period(value.into())),
        ParamType::IdList => value.as_array().and_then(|values| {
            values
                .iter()
                .map(serde_json::Value::as_str)
                .collect::<Option<Vec<_>>>()
                .map(|values| ParamValue::IdList(values.into_iter().map(str::to_owned).collect()))
        }),
        ParamType::DateRange => value.as_object().and_then(|range| {
            Some(ParamValue::DateRange {
                from: range.get("from")?.as_str()?.to_owned(),
                to: range.get("to")?.as_str()?.to_owned(),
            })
        }),
    }
    .ok_or_else(invalid)
}

fn tool_supports_unit_scoping(tool_name: &str) -> bool {
    matches!(
        tool_name,
        "search_students"
            | "get_student_profile"
            | "get_student_grades"
            | "get_student_attendance"
            | "get_student_fees"
            | "query_student_fees"
            | "analyze_at_risk_students"
            | "analyze_class_performance"
            | "draft_parent_notice"
            | "mark_student_attendance"
            | "record_student_grades"
            | "record_behavior_incident"
            | "transfer_student_section"
            | "get_class_timetable"
            | "list_section_subjects"
            | "search_employees"
            | "lms_create_course"
            | "lms_create_module"
            | "lms_create_lesson"
            | "lms_create_question_bank"
            | "lms_create_question"
            | "lms_create_quiz"
            | "lms_create_assignment"
    )
}

pub struct AiOrchestrationService {
    pub llm_gateway: Arc<dyn LlmGatewayPort>,
    pub permission_checker: Arc<dyn PermissionCheckerPort>,
    pub student_service: Arc<StudentService>,
    pub employee_repo: Arc<dyn EmployeeRepository>,
    pub academic_service: Arc<AcademicService>,
    pub assessment_service: Arc<AssessmentService>,
    pub finance_service: Arc<FinanceService>,
    pub scheduling_service: Arc<SchedulingService>,
    pub report_service: Arc<ReportService>,
    pub org_service: Arc<OrganizationService>,
    pub autopilot_service: Option<Arc<AutopilotService>>,
    pub file_storage_service: Option<Arc<FileStorageService>>,
    pub ocr_gateway: Option<Arc<dyn OcrGatewayPort>>,
    pub lms_port: Option<Arc<dyn crate::ports::lms::LmsAiPort>>,
}

impl AiOrchestrationService {
    async fn ensure_student_tenant(
        &self,
        ctx: &RequestContext,
        student_id: Uuid,
    ) -> Result<(), DomainError> {
        let student = self
            .student_service
            .get_student(student_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Student not found".into()))?;
        ensure_tenant_matches(student.student.org_id, ctx.tenant_id)?;
        let allowed_units = self.user_org_unit_allowlist(ctx).await?;
        if !unit_in_scope(student.student.org_unit_id, allowed_units.as_deref()) {
            return Err(DomainError::NotFound("Student not found".into()));
        }

        let Some(employee) = self.teacher_employee(ctx).await? else {
            return Ok(());
        };

        let enrollments = self
            .student_service
            .enrollment_repo
            .find_by_student(student.student.id)
            .await?;
        for enrollment in enrollments
            .into_iter()
            .filter(|enrollment| enrollment.org_id == ctx.tenant_id)
        {
            let Some(class_id) = enrollment.section_id else {
                continue;
            };
            let class = self
                .academic_service
                .section_repo
                .find_by_id(class_id)
                .await?;
            let Some(_class) = class.filter(|class| class.org_id == ctx.tenant_id) else {
                continue;
            };
            let assignments = self
                .section_subjects_for_teacher(employee.id, enrollment.period_id)
                .await?;
            if teacher_assigned_to_class(
                employee.id,
                class_id,
                None, // Section no longer has homeroom_instructor_id
                &assignments,
            ) {
                return Ok(());
            }
        }
        Err(DomainError::NotFound("Student not found".into()))
    }

    async fn teacher_employee(
        &self,
        ctx: &RequestContext,
    ) -> Result<Option<orbis_domain::entities::employee::Employee>, DomainError> {
        let Some(user_id) = ctx.user_id() else {
            return Ok(None);
        };
        let Some(employee) = self
            .employee_repo
            .find_by_user_id(ctx.tenant_id, user_id)
            .await?
        else {
            return Ok(None);
        };
        Ok(employee.is_teacher().then_some(employee))
    }

    async fn section_subjects_for_teacher(
        &self,
        teacher_id: Uuid,
        period_id: Uuid,
    ) -> Result<Vec<orbis_domain::entities::section_subject::SectionSubject>, DomainError> {
        self.academic_service
            .section_subject_repo
            .find_by_teacher(teacher_id, period_id)
            .await
    }

    async fn teaching_assignments(
        &self,
        ctx: &RequestContext,
        teacher_id: Uuid,
    ) -> Result<Vec<orbis_domain::entities::ai::TeachingAssignmentInfo>, DomainError> {
        let assignments = self
            .academic_service
            .section_subject_repo
            .list(
                ctx.tenant_id,
                SectionSubjectFilter {
                    teacher_id: Some(teacher_id),
                    pagination: Some(PaginationParams {
                        page: Some(1),
                        page_size: Some(PaginationParams::MAX_PAGE_SIZE),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )
            .await?;
        let mut result = Vec::new();
        for assignment in assignments.items {
            let Some(class) = self
                .academic_service
                .section_repo
                .find_by_id(assignment.section_id)
                .await?
            else {
                continue;
            };
            if class.org_id != ctx.tenant_id {
                continue;
            }
            let Some(subject) = self
                .academic_service
                .subject_repo
                .find_by_id(assignment.subject_id)
                .await?
            else {
                continue;
            };
            if subject.org_id != ctx.tenant_id {
                continue;
            }
            result.push(orbis_domain::entities::ai::TeachingAssignmentInfo {
                section_subject_id: assignment.id,
                section_id: assignment.section_id,
                class_name: class.name,
                subject_id: assignment.subject_id,
                subject_name: subject.name,
                period_id: Some(assignment.period_id),
            });
        }
        Ok(result)
    }

    async fn ensure_class_tenant(
        &self,
        ctx: &RequestContext,
        section_id: Uuid,
    ) -> Result<(), DomainError> {
        let class = self
            .academic_service
            .section_repo
            .find_by_id(section_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Class not found".into()))?;
        ensure_tenant_matches(class.org_id, ctx.tenant_id)?;
        let allowed_units = self.user_org_unit_allowlist(ctx).await?;
        if !unit_in_scope(class.org_unit_id.into(), allowed_units.as_deref()) {
            return Err(DomainError::NotFound("Class not found".into()));
        }
        Ok(())
    }

    async fn user_org_unit_allowlist(
        &self,
        ctx: &RequestContext,
    ) -> Result<Option<Vec<Uuid>>, DomainError> {
        let Some(user_id) = ctx.user_id() else {
            return Ok(None);
        };
        let Some(scoped_units) = self
            .permission_checker
            .get_org_unit_scope(user_id, ctx.tenant_id)
            .await?
        else {
            return Ok(None);
        };
        let mut allowed = Vec::new();
        for unit_id in scoped_units {
            let Some(unit) = self.org_service.org_unit_repo.find_by_id(unit_id).await? else {
                continue;
            };
            if unit.org_id != ctx.tenant_id {
                continue;
            }
            allowed.push(unit.id);
            let descendants = self
                .org_service
                .org_unit_repo
                .find_descendants(ctx.tenant_id, &unit.path)
                .await?;
            allowed.extend(
                descendants
                    .into_iter()
                    .filter(|descendant| descendant.org_id == ctx.tenant_id)
                    .map(|descendant| descendant.id),
            );
        }
        allowed.sort();
        allowed.dedup();
        Ok(Some(allowed))
    }

    async fn ensure_class_access(
        &self,
        ctx: &RequestContext,
        section_id: Uuid,
        period_id: Option<Uuid>,
    ) -> Result<(), DomainError> {
        self.ensure_class_tenant(ctx, section_id).await?;
        let Some(employee) = self.teacher_employee(ctx).await? else {
            return Ok(());
        };

        let assignments = if let Some(period_id) = period_id {
            self.section_subjects_for_teacher(employee.id, period_id)
                .await?
        } else {
            self.academic_service
                .section_subject_repo
                .find_by_section(section_id)
                .await?
                .into_iter()
                .filter(|assignment| {
                    assignment.instructor_id == Some(employee.id)
                        || assignment.assistant_instructor_id == Some(employee.id)
                })
                .collect()
        };
        let _class = self
            .academic_service
            .section_repo
            .find_by_id(section_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Class not found".into()))?;
        if teacher_assigned_to_class(employee.id, section_id, None, &assignments) {
            Ok(())
        } else {
            Err(DomainError::NotFound("Class not found".into()))
        }
    }

    async fn ensure_section_subject_access(
        &self,
        ctx: &RequestContext,
        section_subject_id: Uuid,
    ) -> Result<orbis_domain::entities::section_subject::SectionSubject, DomainError> {
        let assignment = self
            .academic_service
            .section_subject_repo
            .find_by_id(section_subject_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Class subject not found".into()))?;
        self.ensure_class_access(ctx, assignment.section_id, Some(assignment.period_id))
            .await?;
        let subject = self
            .academic_service
            .subject_repo
            .find_by_id(assignment.subject_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Subject not found".into()))?;
        ensure_tenant_matches(subject.org_id, ctx.tenant_id)?;
        Ok(assignment)
    }

    pub fn new(
        llm_gateway: Arc<dyn LlmGatewayPort>,
        permission_checker: Arc<dyn PermissionCheckerPort>,
        student_service: Arc<StudentService>,
        employee_repo: Arc<dyn EmployeeRepository>,
        academic_service: Arc<AcademicService>,
        assessment_service: Arc<AssessmentService>,
        finance_service: Arc<FinanceService>,
        scheduling_service: Arc<SchedulingService>,
        report_service: Arc<ReportService>,
        org_service: Arc<OrganizationService>,
    ) -> Self {
        Self {
            llm_gateway,
            permission_checker,
            student_service,
            employee_repo,
            academic_service,
            assessment_service,
            finance_service,
            scheduling_service,
            report_service,
            org_service,
            autopilot_service: None,
            file_storage_service: None,
            ocr_gateway: None,
            lms_port: None,
        }
    }

    pub fn with_autopilot_service(mut self, autopilot_service: Arc<AutopilotService>) -> Self {
        self.autopilot_service = Some(autopilot_service);
        self
    }

    pub fn with_file_storage_service(
        mut self,
        file_storage_service: Arc<FileStorageService>,
    ) -> Self {
        self.file_storage_service = Some(file_storage_service);
        self
    }

    pub fn with_ocr_gateway(mut self, ocr_gateway: Arc<dyn OcrGatewayPort>) -> Self {
        self.ocr_gateway = Some(ocr_gateway);
        self
    }

    pub fn with_lms_port(mut self, lms_port: Arc<dyn crate::ports::lms::LmsAiPort>) -> Self {
        self.lms_port = Some(lms_port);
        self
    }

    pub async fn get_authorized_tools(
        &self,
        ctx: &RequestContext,
    ) -> Result<Vec<AiToolDefinition>, DomainError> {
        let has_unit_scope = self.user_org_unit_allowlist(ctx).await?.is_some();
        let mut authorized = Vec::new();
        for tool in Self::registered_tools() {
            if has_unit_scope && !tool_supports_unit_scoping(&tool.name) {
                continue;
            }
            match check_tool_permission(self.permission_checker.as_ref(), ctx, &tool).await {
                Ok(()) => authorized.push(tool),
                Err(DomainError::Unauthorized(_) | DomainError::Forbidden(_)) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(authorized)
    }

    async fn authorize_tool(
        &self,
        ctx: &RequestContext,
        tool_name: &str,
    ) -> Result<(), DomainError> {
        let tool = Self::registered_tools()
            .into_iter()
            .find(|tool| tool.name == tool_name)
            .ok_or_else(|| DomainError::Forbidden("Unknown AI tool".into()))?;
        if self.user_org_unit_allowlist(ctx).await?.is_some()
            && !tool_supports_unit_scoping(tool_name)
        {
            return Err(DomainError::Forbidden(
                "AI tool is unavailable within the user's organizational-unit scope".into(),
            ));
        }
        check_tool_permission(self.permission_checker.as_ref(), ctx, &tool).await?;
        Ok(())
    }

    pub async fn create_custom_report(
        &self,
        ctx: &RequestContext,
        request: AiCustomReportRequest,
    ) -> Result<AiCustomReportResponse, DomainError> {
        self.authorize_tool(ctx, "create_custom_report").await?;
        let title = request.title.trim();
        if title.is_empty() || title.chars().count() > 120 {
            return Err(DomainError::Validation(
                "Report title must contain between 1 and 120 characters".into(),
            ));
        }

        let definition = self
            .report_service
            .get_report_by_code(ctx.tenant_id, &request.report_code)
            .await?
            .ok_or_else(|| DomainError::NotFound("Report definition not found".into()))?;
        self.check_report_domain_permission(ctx, &definition)
            .await?;

        let output_format = parse_output_format(&request.output_format)?;
        if !definition.supported_formats.contains(&output_format) {
            return Err(DomainError::Validation(format!(
                "Output format '{}' is not supported for this report",
                output_format
            )));
        }
        let locale = parse_report_locale(&request.locale)?;
        let parameters =
            parse_custom_report_parameters(&request.parameters, &definition.parameters)?;
        let input = GenerateReportInput {
            report_code: request.report_code,
            parameters,
            output_format: output_format.clone(),
            locale,
            title: Some(title.to_string()),
            selected_columns: Some(request.columns),
            template_id: request.template_id,
        };
        let job = self.report_service.enqueue_report(ctx, input).await?;
        Ok(AiCustomReportResponse {
            job_id: job.id,
            status: job.status.to_string(),
            title: title.to_string(),
            output_format: output_format.to_string(),
        })
    }

    async fn inspect_report_source(
        &self,
        ctx: &RequestContext,
        arguments: &serde_json::Value,
    ) -> Result<serde_json::Value, DomainError> {
        let report_code = arguments
            .get("report_code")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| DomainError::Validation("report_code is required".into()))?;
        let definition = self
            .report_service
            .get_report_by_code(ctx.tenant_id, report_code)
            .await?
            .ok_or_else(|| DomainError::NotFound("Report definition not found".into()))?;
        self.check_report_domain_permission(ctx, &definition)
            .await?;

        let parameters = parse_custom_report_parameters(
            arguments
                .get("parameters")
                .unwrap_or(&serde_json::Value::Null),
            &definition.parameters,
        )?;
        let locale = parse_report_locale(
            arguments
                .get("locale")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("ar"),
        )?;
        let (definition, dataset, templates) = self
            .report_service
            .inspect_report_source(ctx, report_code, &parameters, &locale)
            .await?;

        Ok(json!({
            "report": {
                "code": definition.code,
                "name": definition.name,
                "name_ar": definition.name_ar,
                "description": definition.description,
                "description_ar": definition.description_ar,
                "parameters": definition.parameters,
                "supported_formats": definition.supported_formats,
                "columns": dataset.columns.into_iter().filter(|column| column.visible).map(|column| json!({
                    "key": column.key,
                    "header": column.header,
                    "header_ar": column.header_ar,
                    "data_type": column.data_type
                })).collect::<Vec<_>>()
            },
            "published_templates": templates.into_iter().map(|template| json!({
                "id": template.id,
                "name": template.name,
                "name_ar": template.name_ar,
                "locale": template.locale,
                "is_default": template.is_default
            })).collect::<Vec<_>>()
        }))
    }

    async fn check_any_permission(
        &self,
        ctx: &RequestContext,
        perms: &[Permission],
    ) -> Result<(), DomainError> {
        for perm in perms {
            if self
                .permission_checker
                .check(ctx, perm.clone())
                .await
                .is_ok()
            {
                return Ok(());
            }
        }
        self.permission_checker
            .check(
                ctx,
                perms.first().cloned().unwrap_or(Permission::ExportData),
            )
            .await
    }

    async fn check_report_domain_permission(
        &self,
        ctx: &RequestContext,
        definition: &orbis_domain::entities::report::ReportDefinition,
    ) -> Result<(), DomainError> {
        use orbis_domain::entities::report::ReportDomain;

        match definition.domain {
            ReportDomain::Finance => {
                self.check_any_permission(
                    ctx,
                    &[Permission::FinanceRead, Permission::FinanceReport],
                )
                .await?;
            }
            ReportDomain::Academic => {
                self.check_any_permission(ctx, &[Permission::GradeReport, Permission::GradeRead])
                    .await?;
            }
            ReportDomain::Exam => {
                self.check_any_permission(
                    ctx,
                    &[Permission::ExamSessionRead, Permission::GradeRead],
                )
                .await?;
            }
            ReportDomain::Attendance => {
                self.check_any_permission(
                    ctx,
                    &[Permission::AttendanceReport, Permission::AttendanceRead],
                )
                .await?;
            }
            ReportDomain::Student | ReportDomain::Admission => {
                self.permission_checker
                    .check(ctx, Permission::StudentRead)
                    .await?;
            }
            ReportDomain::Staff | ReportDomain::Hr => {
                self.check_any_permission(
                    ctx,
                    &[Permission::EmployeeRead, Permission::EmployeeReport],
                )
                .await?;
            }
            ReportDomain::Document => {
                self.permission_checker
                    .check(ctx, Permission::DocumentRead)
                    .await?;
            }
            ReportDomain::Organization | ReportDomain::Administration => {
                self.check_any_permission(
                    ctx,
                    &[Permission::OrganizationRead, Permission::StudentRead],
                )
                .await?;
            }
            ReportDomain::System => {
                self.check_any_permission(
                    ctx,
                    &[Permission::AuditRead, Permission::OrganizationRead],
                )
                .await?;
            }
        }

        for perm_str in &definition.required_permissions {
            let perm = Permission::from_str(perm_str).ok_or_else(|| {
                DomainError::Forbidden(format!(
                    "Unrecognized required permission '{}' on report '{}'",
                    perm_str, definition.code
                ))
            })?;
            self.permission_checker.check(ctx, perm).await?;
        }

        match definition.code.as_str() {
            "rep.exam.secret-marking-roster" => {
                self.permission_checker
                    .check(ctx, Permission::GradeWrite)
                    .await?;
            }
            "rep.exam.secret-mapping" => {
                self.permission_checker
                    .check(ctx, Permission::SecretNumberReveal)
                    .await?;
            }
            _ => {}
        }

        Ok(())
    }

    fn registered_tools() -> Vec<AiToolDefinition> {
        vec![
            AiToolDefinition {
                name: "search_students".into(),
                description: "Search students by name, national ID, student number, or filter by class/status in the organization.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "search_term": {"type": "string", "description": "Search query for name, student number, or national ID"},
                        "class_id": {"type": "string", "description": "Optional UUID of the class to scope search"},
                        "period_id": {"type": "string", "description": "Optional UUID of the academic period"}
                    }
                }),
                required_permission: Some("student:read".into()),
                is_consequential: false,
                category: ToolCategory::Read,
            },
            AiToolDefinition {
                name: "get_student_profile".into(),
                description: "Get full profile details for a specific student including academic standing and enrollments.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "student_id": {"type": "string", "description": "UUID of the student"}
                    },
                    "required": ["student_id"]
                }),
                required_permission: Some("student:read".into()),
                is_consequential: false,
                category: ToolCategory::Read,
            },
            AiToolDefinition {
                name: "get_student_grades".into(),
                description: "Get grades and assessment scores recorded for a student, optionally filtered by academic period.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "student_id": {"type": "string", "description": "UUID of the student"},
                        "period_id": {"type": "string", "description": "Optional UUID of the academic period to filter grades"}
                    },
                    "required": ["student_id"]
                }),
                required_permission: Some("grade:read".into()),
                is_consequential: false,
                category: ToolCategory::Read,
            },
            AiToolDefinition {
                name: "get_student_attendance".into(),
                description: "Get attendance history and absence records for a student, optionally filtered by date or status.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "student_id": {"type": "string", "description": "UUID of the student"},
                        "class_id": {"type": "string", "description": "Optional UUID of the class to filter attendance"},
                        "status": {"type": "string", "description": "Optional status filter (e.g. absent, late, excused)"}
                    },
                    "required": ["student_id"]
                }),
                required_permission: Some("attendance:read".into()),
                is_consequential: false,
                category: ToolCategory::Read,
            },
            AiToolDefinition {
                name: "get_financial_summary".into(),
                description: "Get organizational financial summary including fee collection, accounts, and payments.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {}
                }),
                required_permission: Some("finance:read".into()),
                is_consequential: false,
                category: ToolCategory::Read,
            },
            AiToolDefinition {
                name: "get_student_fees".into(),
                description: "Get fee obligations, balances, and payment records for a specific student.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "student_id": {"type": "string", "description": "UUID of the student"}
                    },
                    "required": ["student_id"]
                }),
                required_permission: Some("finance:read".into()),
                is_consequential: false,
                category: ToolCategory::Read,
            },
            AiToolDefinition {
                name: "query_student_fees".into(),
                description: "Query student fees filtered by payment status (paid, partially_paid, unpaid, overdue, pending, or all), currency code, period, or student search. Returns per-student fee rows with currency and balance due, plus per-currency totals.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "status": {
                            "type": "string",
                            "enum": ["all", "paid", "partially_paid", "unpaid", "overdue", "pending"],
                            "description": "Filter by payment status (default: all)"
                        },
                        "currency_code": {"type": "string", "description": "Optional ISO currency code filter (e.g. YER, SAR, USD)"},
                        "period_id": {"type": "string", "description": "Optional UUID of the academic period"},
                        "search": {"type": "string", "description": "Optional student name or student number search"},
                        "limit": {"type": "integer", "minimum": 1, "maximum": 50, "description": "Maximum rows to return (default: 25)"}
                    }
                }),
                required_permission: Some("finance:read".into()),
                is_consequential: false,
                category: ToolCategory::Read,
            },
            AiToolDefinition {
                name: "get_unpaid_fees".into(),
                description: "Find students with unpaid fee balances. Results are shown securely in the application; large result sets are exported as a background XLSX report.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "period_id": {"type": "string", "description": "Optional academic period UUID"}
                    }
                }),
                required_permission: Some("finance:read".into()),
                is_consequential: false,
                category: ToolCategory::Read,
            },
            AiToolDefinition {
                name: "list_available_reports".into(),
                description: "List active report definitions available to the current user, including their exact report codes, parameter schemas, and supported formats. Call this before inspect_report_source or creating a report; use an exact code from the results.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {}
                }),
                required_permission: Some("data:export".into()),
                is_consequential: false,
                category: ToolCategory::Read,
            },
            AiToolDefinition {
                name: "list_report_templates".into(),
                description: "List published visual templates that can be used to format reports. This does not list report definitions or report codes; use list_available_reports for those.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {}
                }),
                required_permission: Some("template:read".into()),
                is_consequential: false,
                category: ToolCategory::Read,
            },
            AiToolDefinition {
                name: "inspect_report_source".into(),
                description: "Inspect an authorized predefined report's parameters, available columns, formats and published report templates. Call list_available_reports first and pass an exact report_code from its results. For PDF creation, select a template ID from published_templates and pass it as template_id to create_custom_report. Returns no report rows.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "report_code": {"type": "string", "description": "Code of an available report definition"},
                        "parameters": {"type": "object", "description": "Typed parameters matching this report's parameter schema"},
                        "locale": {"type": "string", "enum": ["ar", "en", "ar_en", "en_ar"]}
                    },
                    "required": ["report_code"]
                }),
                required_permission: Some("data:export".into()),
                is_consequential: false,
                category: ToolCategory::Read,
            },
            AiToolDefinition {
                name: "create_custom_report".into(),
                description: "Propose a report using an authorized predefined data source and selected fields. For output_format 'pdf', first call inspect_report_source and include the ID of a published report template as template_id; PDFs cannot be rendered without a DocForge template. Other formats can use their default renderer without a template. Requires explicit user confirmation before it is generated and saved.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "report_code": {"type": "string"},
                        "title": {"type": "string", "maxLength": 120},
                        "columns": {"type": "array", "items": {"type": "string"}, "minItems": 1},
                        "parameters": {"type": "object"},
                        "output_format": {"type": "string", "enum": ["pdf", "xlsx", "csv", "json", "html"]},
                        "locale": {"type": "string", "enum": ["ar", "en", "ar_en", "en_ar"]},
                        "template_id": {"type": "string", "description": "Required for PDF output: ID of a published DocForge report template returned by inspect_report_source"}
                    },
                    "required": ["report_code", "title", "columns", "output_format"]
                }),
                required_permission: Some("data:export".into()),
                is_consequential: true,
                category: ToolCategory::Action,
            },
            AiToolDefinition {
                name: "diagnose_report_definitions".into(),
                description: "Inspect report definitions in the organization to detect missing, inactive, or provider-mismatched report definitions (such as 'Report definition not found' errors). Read-only diagnostic tool.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "report_code": {"type": "string", "description": "Optional specific report code (e.g. rep.exam.result-master-sheet) to diagnose"}
                    }
                }),
                required_permission: Some("template:read".into()),
                is_consequential: false,
                category: ToolCategory::Read,
            },
            AiToolDefinition {
                name: "repair_report_definitions".into(),
                description: "Propose repairing missing, inactive, or drifted system report definitions from the master report catalog. Preserves custom non-system reports. Requires user confirmation.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "report_code": {"type": "string", "description": "Optional specific system report code to repair; omit to repair all system report definitions in the catalog"}
                    }
                }),
                required_permission: Some("template:write".into()),
                is_consequential: true,
                category: ToolCategory::Action,
            },
            AiToolDefinition {
                name: "get_org_overview".into(),
                description: "Get organization metadata, branch list, and high-level platform statistics.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {}
                }),
                required_permission: Some("organization:read".into()),
                is_consequential: false,
                category: ToolCategory::Read,
            },
            AiToolDefinition {
                name: "update_student_status".into(),
                description: "Propose changing the status of a student (e.g. Active, Suspended, Graduated, Withdrawn). Requires user confirmation.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "student_id": {"type": "string", "description": "UUID of the student"},
                        "status": {"type": "string", "enum": ["active", "suspended", "graduated", "withdrawn", "expelled", "transferred_out"], "description": "Target status"},
                        "reason": {"type": "string", "description": "Reason for status change"}
                    },
                    "required": ["student_id", "status"]
                }),
                required_permission: Some("student:update".into()),
                is_consequential: true,
                category: ToolCategory::Action,
            },
            AiToolDefinition {
                name: "get_autopilot_status".into(),
                description: "Get the current operating mode, status, and health diagnostics of the Orbis Autopilot engine.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {}
                }),
                required_permission: Some("organization:read".into()),
                is_consequential: false,
                category: ToolCategory::Read,
            },
            AiToolDefinition {
                name: "list_autopilot_tasks".into(),
                description: "List scheduled, executing, completed, failed, and suggested Autopilot tasks with their execution reasons and error logs.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "status": {"type": "string", "enum": ["pending", "executing", "completed", "failed", "suggested", "cancelled"], "description": "Filter by task status"}
                    }
                }),
                required_permission: Some("organization:read".into()),
                is_consequential: false,
                category: ToolCategory::Read,
            },
            AiToolDefinition {
                name: "trigger_autopilot_tick".into(),
                description: "Trigger an authorized Autopilot policy evaluation tick (dry-run or live execution). Requires user confirmation.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "dry_run": {"type": "boolean", "description": "If true, simulates execution without making state changes"}
                    }
                }),
                required_permission: Some("organization:write".into()),
                is_consequential: true,
                category: ToolCategory::Action,
            },
            // ── Advanced Real-World Educational AI Tools ──────────
            AiToolDefinition {
                name: "analyze_at_risk_students".into(),
                description: "Execute Early Warning Analytics across attendance, grades, and financial records to identify at-risk students and recommend pedagogical interventions.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "class_id": {"type": "string", "description": "Optional UUID of the class to scope evaluation"},
                        "period_id": {"type": "string", "description": "Optional UUID of the academic period"}
                    }
                }),
                required_permission: Some("student:read".into()),
                is_consequential: false,
                category: ToolCategory::Analysis,
            },
            AiToolDefinition {
                name: "generate_exam_paper".into(),
                description: "Generate a complete, pedagogical, multi-section exam paper with questions, Bloom taxonomy levels, points, and model answer keys.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "subject_name": {"type": "string", "description": "Name of the subject (e.g. Mathematics, Science, Arabic)"},
                        "grade_level": {"type": "string", "description": "Target educational grade level (e.g. Grade 8, Middle 2)"},
                        "topics": {"type": "string", "description": "Curriculum topics or unit description to cover"},
                        "language": {"type": "string", "enum": ["ar", "en", "bilingual"], "description": "Output language"},
                        "difficulty": {"type": "string", "enum": ["easy", "medium", "hard", "balanced"], "description": "Difficulty balance"},
                        "total_marks": {"type": "integer", "description": "Total marks for the exam (e.g. 100)"},
                        "duration_minutes": {"type": "integer", "description": "Duration in minutes (e.g. 60, 90)"},
                        "question_count": {"type": "integer", "description": "Number of questions to generate (default 8)"}
                    },
                    "required": ["subject_name", "topics"]
                }),
                required_permission: Some("assessment:write".into()),
                is_consequential: false,
                category: ToolCategory::Generation,
            },
            AiToolDefinition {
                name: "analyze_class_performance".into(),
                description: "Perform comprehensive academic distribution analytics for a class/subject, calculating GPA trends, pass rates, and grade distribution curves.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "class_id": {"type": "string", "description": "Optional UUID of the class"},
                        "section_subject_id": {"type": "string", "description": "Optional UUID of the class-subject"},
                        "period_id": {"type": "string", "description": "Optional UUID of the academic period"}
                    }
                }),
                required_permission: Some("grade:analytics".into()),
                is_consequential: false,
                category: ToolCategory::Analysis,
            },
            AiToolDefinition {
                name: "analyze_financial_health".into(),
                description: "Calculate institutional revenue collection efficiency, fee aging analysis, and overdue tuition breakdown.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "period_id": {"type": "string", "description": "Optional UUID of the academic period"}
                    }
                }),
                required_permission: Some("finance:read".into()),
                is_consequential: false,
                category: ToolCategory::Analysis,
            },
            AiToolDefinition {
                name: "draft_parent_notice".into(),
                description: "Draft a personalized, professional official school communication notice for a student's parent (academic alert, attendance warning, praise, or fee reminder).".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "student_id": {"type": "string", "description": "UUID of the student"},
                        "notice_type": {"type": "string", "enum": ["academic_warning", "praise_excellence", "attendance_alert", "fee_reminder", "general_update"], "description": "Type of notice"},
                        "language": {"type": "string", "enum": ["ar", "en"], "description": "Notice language (default ar)"},
                        "custom_notes": {"type": "string", "description": "Specific teacher notes or context to include"}
                    },
                    "required": ["student_id", "notice_type"]
                }),
                required_permission: Some("notification:write".into()),
                is_consequential: false,
                category: ToolCategory::Generation,
            },
            AiToolDefinition {
                name: "design_template".into(),
                description: "Create a complete, editable Orbis template document for the active template editor. Use only the supplied editor context and available variables. Return a polished, print-ready design using native nodes (Text, Shape, Image, Table, Barcode, QRCode, Separator, Frame, Grid, Repeater, Conditional, Header, Footer, Watermark). Positions and dimensions are millimeters. Bind data with {{variable.path}} expressions. Do not invent asset references or external image URLs. Do not include node IDs; the editor creates them. This tool is available only while a template is open. Return a concise user-language summary and the complete document.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "summary": {
                            "type": "string",
                            "description": "A short confirmation in the user's language."
                        },
                        "document": {
                            "type": "object",
                            "description": "A complete version 2.0 TemplateDocument compatible with the active Orbis template editor.",
                            "properties": {
                                "version": {"type": "string", "enum": ["2.0"]},
                                "meta": {
                                    "type": "object",
                                    "properties": {
                                        "name": {"type": "string"},
                                        "nameAr": {"type": "string"},
                                        "documentType": {"type": "string"},
                                        "entityType": {"type": "string"},
                                        "locale": {"type": "string", "enum": ["ar", "en"]},
                                        "pageSetup": {
                                            "type": "object",
                                            "properties": {
                                                "size": {"type": "string", "enum": ["A4", "A3", "A5", "A6", "B5", "Letter", "Legal", "Tabloid", "ID_CARD", "BADGE", "Custom"]},
                                                "width": {"type": "number"},
                                                "height": {"type": "number"},
                                                "orientation": {"type": "string", "enum": ["portrait", "landscape"]},
                                                "margins": {
                                                    "type": "object",
                                                    "properties": {
                                                        "top": {"type": "number"},
                                                        "bottom": {"type": "number"},
                                                        "left": {"type": "number"},
                                                        "right": {"type": "number"}
                                                    },
                                                    "required": ["top", "bottom", "left", "right"]
                                                },
                                                "unit": {"type": "string", "enum": ["mm"]}
                                            },
                                            "required": ["size", "orientation", "margins", "unit"]
                                        }
                                    },
                                    "required": ["name", "documentType", "entityType", "locale", "pageSetup"]
                                },
                                "variables": {
                                    "type": "object",
                                    "description": "Custom variables only; use the system variables listed in editor context directly in expressions.",
                                    "additionalProperties": {
                                        "type": "object",
                                        "properties": {
                                            "source": {"type": "string"},
                                            "type": {"type": "string", "enum": ["string", "number", "date", "boolean", "image", "array"]},
                                            "label": {"type": "string"},
                                            "labelAr": {"type": "string"},
                                            "format": {"type": "string"},
                                            "defaultValue": {"type": "string"}
                                        },
                                        "required": ["source", "type"]
                                    }
                                },
                                "assets": {"type": "object"},
                                "pages": {
                                    "type": "array",
                                    "minItems": 1,
                                    "items": {
                                        "type": "object",
                                        "properties": {
                                            "type": {"type": "string", "enum": ["Page"]},
                                            "name": {"type": "string"},
                                            "children": {
                                                "type": "array",
                                                "items": {
                                                    "type": "object",
                                                    "description": "A native template node. Include type, name, props, and optional children/elseChildren. Use a supported node type and type-specific props; position uses x/y/width/height in millimeters."
                                                }
                                            }
                                        },
                                        "required": ["type", "children"]
                                    }
                                },
                                "components": {"type": "object"},
                                "styles": {"type": "object"}
                            },
                            "required": ["version", "meta", "variables", "assets", "pages"]
                        }
                    },
                    "required": ["summary", "document"]
                }),
                required_permission: Some("template:write".into()),
                is_consequential: false,
                category: ToolCategory::Generation,
            },
            AiToolDefinition {
                name: "list_academic_sections".into(),
                description: "List classes/sections in the organization, optionally filtered by academic period or search term.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "period_id": {"type": "string", "description": "Optional UUID of the academic period"},
                        "search": {"type": "string", "description": "Optional search query for section name"}
                    }
                }),
                required_permission: Some("section:read".into()),
                is_consequential: false,
                category: ToolCategory::Read,
            },
            AiToolDefinition {
                name: "list_section_subjects".into(),
                description: "List curriculum subjects assigned to a class/section (with section_subject_id, period_id, and assessment scheme components/codes/max_scores). Use this before recording grades.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "section_id": {"type": "string", "description": "UUID of the class/section"},
                        "period_id": {"type": "string", "description": "Optional UUID of the academic period"}
                    },
                    "required": ["section_id"]
                }),
                required_permission: Some("section:read".into()),
                is_consequential: false,
                category: ToolCategory::Read,
            },
            AiToolDefinition {
                name: "register_student".into(),
                description: "Register a new student in the organization (and optionally enroll them into an initial class/section). Requires user confirmation.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "first_name": {"type": "string", "description": "Student first name in English"},
                        "middle_name": {"type": "string", "description": "Optional middle name in English"},
                        "last_name": {"type": "string", "description": "Student last name in English"},
                        "first_name_ar": {"type": "string", "description": "Optional first name in Arabic"},
                        "middle_name_ar": {"type": "string", "description": "Optional middle name in Arabic"},
                        "last_name_ar": {"type": "string", "description": "Optional last name in Arabic"},
                        "gender": {"type": "string", "enum": ["male", "female"], "description": "Optional gender"},
                        "birth_date": {"type": "string", "description": "Optional birth date in YYYY-MM-DD format"},
                        "national_id": {"type": "string", "description": "Optional national ID"},
                        "phone": {"type": "string", "description": "Optional phone number"},
                        "email": {"type": "string", "description": "Optional email address"},
                        "address": {"type": "string", "description": "Optional home address"},
                        "student_number": {"type": "string", "description": "Optional explicit student number"},
                        "initial_period_id": {"type": "string", "description": "Optional UUID of the academic period for initial enrollment"},
                        "initial_section_id": {"type": "string", "description": "Optional UUID of the class/section for initial enrollment"}
                    },
                    "required": ["first_name", "last_name"]
                }),
                required_permission: Some("student:create".into()),
                is_consequential: true,
                category: ToolCategory::Action,
            },
            AiToolDefinition {
                name: "enroll_student".into(),
                description: "Enroll an existing student into an academic period and optional class/section. Requires user confirmation.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "student_id": {"type": "string", "description": "UUID of the existing student"},
                        "period_id": {"type": "string", "description": "UUID of the academic period"},
                        "section_id": {"type": "string", "description": "Optional UUID of the class/section"},
                        "student_number": {"type": "string", "description": "Optional student number override"}
                    },
                    "required": ["student_id", "period_id"]
                }),
                required_permission: Some("enrollment:write".into()),
                is_consequential: true,
                category: ToolCategory::Action,
            },
            AiToolDefinition {
                name: "mark_student_attendance".into(),
                description: "Mark daily or session attendance (present, absent, late, excused) for a student. Requires user confirmation.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "student_id": {"type": "string", "description": "UUID of the student"},
                        "period_id": {"type": "string", "description": "UUID of the academic period"},
                        "section_id": {"type": "string", "description": "Optional UUID of the class/section"},
                        "date": {"type": "string", "description": "Attendance date in YYYY-MM-DD format (defaults to today)"},
                        "status": {"type": "string", "enum": ["present", "absent", "late", "excused"], "description": "Attendance status"},
                        "notes": {"type": "string", "description": "Optional attendance note"}
                    },
                    "required": ["student_id", "period_id", "status"]
                }),
                required_permission: Some("attendance:write".into()),
                is_consequential: true,
                category: ToolCategory::Action,
            },
            AiToolDefinition {
                name: "record_student_grades".into(),
                description: "Batch-record or update student grades/scores for a section subject and academic period (for example after extracting scores from an uploaded grade sheet image). Requires user confirmation.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "period_id": {"type": "string", "description": "UUID of the academic period"},
                        "section_subject_id": {"type": "string", "description": "UUID of the section subject"},
                        "component_code": {"type": "string", "description": "Optional assessment component code (e.g. MIDTERM, FINAL, QUIZ)"},
                        "grades": {
                            "type": "array",
                            "description": "List of student grade entries to record",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "student_id": {"type": "string", "description": "UUID of the student (preferred if known)"},
                                    "student_number": {"type": "string", "description": "Student ID/number if student_id UUID is not yet resolved"},
                                    "student_name": {"type": "string", "description": "Student full name if student_id UUID is not yet resolved"},
                                    "score": {"type": "number", "description": "Numeric score achieved by the student"},
                                    "max_score": {"type": "number", "description": "Optional maximum score override"},
                                    "is_absent": {"type": "boolean", "description": "Whether the student was absent"},
                                    "is_excused": {"type": "boolean", "description": "Whether the student was excused"},
                                    "notes": {"type": "string", "description": "Optional grade note"}
                                },
                                "required": ["score"]
                            }
                        }
                    },
                    "required": ["period_id", "section_subject_id", "grades"]
                }),
                required_permission: Some("grade:write".into()),
                is_consequential: true,
                category: ToolCategory::Action,
            },
            AiToolDefinition {
                name: "record_behavior_incident".into(),
                description: "Record a positive or negative behavior log entry for a student. Requires user confirmation.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "student_id": {"type": "string", "description": "UUID of the student"},
                        "record_type": {"type": "string", "enum": ["positive", "negative", "warning", "merit", "demerit"], "description": "Behavior category"},
                        "description": {"type": "string", "description": "Detailed description of the behavior"},
                        "points": {"type": "integer", "description": "Points delta (positive or negative, defaults to 0)"}
                    },
                    "required": ["student_id", "record_type", "description"]
                }),
                required_permission: Some("behavior:write".into()),
                is_consequential: true,
                category: ToolCategory::Action,
            },
            AiToolDefinition {
                name: "record_fee_payment".into(),
                description: "Process and record a student fee payment in the financial ledger. Requires user confirmation.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "student_id": {"type": "string", "description": "UUID of the student"},
                        "fee_id": {"type": "string", "description": "Optional UUID of the specific student fee"},
                        "account_id": {"type": "string", "description": "UUID of the receiving cash/bank account"},
                        "amount": {"type": "string", "description": "Payment amount as decimal string (e.g. '500.00')"},
                        "method": {"type": "string", "enum": ["cash", "bank_transfer", "check", "credit_card", "mada", "apple_pay", "other"], "description": "Payment method"},
                        "reference": {"type": "string", "description": "Optional payment reference"},
                        "notes": {"type": "string", "description": "Optional receipt notes"}
                    },
                    "required": ["student_id", "account_id", "amount", "method"]
                }),
                required_permission: Some("finance:payment".into()),
                is_consequential: true,
                category: ToolCategory::Action,
            },
            AiToolDefinition {
                name: "transfer_student_section".into(),
                description: "Transfer a student's active enrollment to another class/section. Requires user confirmation.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "enrollment_id": {"type": "string", "description": "UUID of the student enrollment"},
                        "target_section_id": {"type": "string", "description": "UUID of the destination class/section"},
                        "reason": {"type": "string", "description": "Optional transfer reason"}
                    },
                    "required": ["enrollment_id", "target_section_id"]
                }),
                required_permission: Some("student:update".into()),
                is_consequential: true,
                category: ToolCategory::Action,
            },
            AiToolDefinition {
                name: "get_class_timetable".into(),
                description: "Fetch the scheduled weekly lessons/timetable for a specific class/section.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "section_id": {"type": "string", "description": "UUID of the class/section"}
                    },
                    "required": ["section_id"]
                }),
                required_permission: Some("schedule:read".into()),
                is_consequential: false,
                category: ToolCategory::Read,
            },
            AiToolDefinition {
                name: "search_employees".into(),
                description: "Search teachers and staff members in the organization by name, type, or department.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "search": {"type": "string", "description": "Name or code search query"},
                        "employee_type": {"type": "string", "description": "Optional employee type filter (e.g. teacher, staff, admin)"},
                        "status": {"type": "string", "description": "Optional status filter (e.g. active)"}
                    }
                }),
                required_permission: Some("employee:read".into()),
                is_consequential: false,
                category: ToolCategory::Read,
            },
            AiToolDefinition {
                name: "lms_create_course".into(),
                description: "Create a new Orbis Learning course (curriculum container) for a subject or class section-subject. Requires user confirmation.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "title": {"type": "string", "description": "Course title in English"},
                        "title_ar": {"type": "string", "description": "Optional Arabic course title"},
                        "description": {"type": "string", "description": "Course description / syllabus summary"},
                        "subject_id": {"type": "string", "description": "Optional subject UUID"},
                        "section_subject_id": {"type": "string", "description": "Optional section-subject UUID linking the course to a specific class"}
                    },
                    "required": ["title"]
                }),
                required_permission: Some("lms:course:write".into()),
                is_consequential: true,
                category: ToolCategory::Action,
            },
            AiToolDefinition {
                name: "lms_create_module".into(),
                description: "Add a curriculum module/unit to an existing Orbis Learning course. Requires user confirmation.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "course_id": {"type": "string", "description": "UUID of the course"},
                        "title": {"type": "string", "description": "Module title in English"},
                        "title_ar": {"type": "string", "description": "Optional Arabic module title"},
                        "sort_order": {"type": "integer", "description": "Display order starting from 0"},
                        "is_published": {"type": "boolean", "description": "Whether module is published to students (default false)"}
                    },
                    "required": ["course_id", "title"]
                }),
                required_permission: Some("lms:course:write".into()),
                is_consequential: true,
                category: ToolCategory::Action,
            },
            AiToolDefinition {
                name: "lms_create_lesson".into(),
                description: "Create a lesson inside an Orbis Learning module with structured article content or metadata. Requires user confirmation.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "module_id": {"type": "string", "description": "UUID of the parent module"},
                        "title": {"type": "string", "description": "Lesson title in English"},
                        "title_ar": {"type": "string", "description": "Optional Arabic lesson title"},
                        "lesson_type": {"type": "string", "enum": ["article", "video", "file", "h5p", "scorm", "lti_tool", "live_session"], "description": "Lesson format (default article)"},
                        "content_text": {"type": "string", "description": "Markdown or plain-text lesson content"},
                        "duration_secs": {"type": "integer", "description": "Estimated lesson duration in seconds"},
                        "sort_order": {"type": "integer", "description": "Display order starting from 0"},
                        "is_published": {"type": "boolean", "description": "Whether lesson is published (default false)"}
                    },
                    "required": ["module_id", "title"]
                }),
                required_permission: Some("lms:course:write".into()),
                is_consequential: true,
                category: ToolCategory::Action,
            },
            AiToolDefinition {
                name: "lms_create_question_bank".into(),
                description: "Create a reusable question bank for storing exam and quiz questions. Requires user confirmation.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "title": {"type": "string", "description": "Question bank title in English"},
                        "title_ar": {"type": "string", "description": "Optional Arabic question bank title"},
                        "subject_id": {"type": "string", "description": "Optional subject UUID"}
                    },
                    "required": ["title"]
                }),
                required_permission: Some("lms:course:write".into()),
                is_consequential: true,
                category: ToolCategory::Action,
            },
            AiToolDefinition {
                name: "lms_create_question".into(),
                description: "Add a question (MCQ, true/false, short answer, essay, or numeric) to an existing question bank. Requires user confirmation.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "bank_id": {"type": "string", "description": "UUID of the question bank"},
                        "question_type": {"type": "string", "enum": ["mcq_single", "mcq_multi", "true_false", "short_answer", "essay", "numeric"], "description": "Question type"},
                        "difficulty": {"type": "string", "enum": ["easy", "medium", "hard"], "description": "Difficulty level (default medium)"},
                        "prompt_text": {"type": "string", "description": "Question prompt text"},
                        "options": {"type": "array", "items": {"type": "string"}, "description": "Answer choices for MCQ questions"},
                        "correct_answer": {"description": "Correct option index/text or boolean/number answer key"},
                        "default_points": {"type": "number", "description": "Default point value (default 1)"}
                    },
                    "required": ["bank_id", "question_type", "prompt_text"]
                }),
                required_permission: Some("lms:course:write".into()),
                is_consequential: true,
                category: ToolCategory::Action,
            },
            AiToolDefinition {
                name: "lms_create_quiz".into(),
                description: "Create an online quiz in an Orbis Learning course and optionally attach question IDs from a bank. Requires user confirmation.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "course_id": {"type": "string", "description": "UUID of the course"},
                        "title": {"type": "string", "description": "Quiz title in English"},
                        "title_ar": {"type": "string", "description": "Optional Arabic quiz title"},
                        "time_limit_mins": {"type": "integer", "description": "Optional time limit in minutes"},
                        "max_attempts": {"type": "integer", "description": "Maximum allowed attempts (default 1)"},
                        "pass_score_pct": {"type": "integer", "description": "Passing score percentage 0-100 (default 50)"},
                        "question_ids": {"type": "array", "items": {"type": "string"}, "description": "Optional list of question UUIDs to attach to this quiz"}
                    },
                    "required": ["course_id", "title"]
                }),
                required_permission: Some("lms:course:write".into()),
                is_consequential: true,
                category: ToolCategory::Action,
            },
            AiToolDefinition {
                name: "lms_create_assignment".into(),
                description: "Create a graded assignment or homework inside an Orbis Learning course. Requires user confirmation.".into(),
                parameters_schema: json!({
                    "type": "object",
                    "properties": {
                        "course_id": {"type": "string", "description": "UUID of the course"},
                        "module_id": {"type": "string", "description": "Optional module UUID"},
                        "title": {"type": "string", "description": "Assignment title in English"},
                        "title_ar": {"type": "string", "description": "Optional Arabic assignment title"},
                        "submission_mode": {"type": "string", "enum": ["individual", "group"], "description": "Submission mode (default individual)"},
                        "max_score": {"type": "number", "description": "Maximum score (default 100)"},
                        "due_at": {"type": "string", "description": "Optional ISO-8601 due date"},
                        "is_published": {"type": "boolean", "description": "Whether assignment is published (default false)"}
                    },
                    "required": ["course_id", "title"]
                }),
                required_permission: Some("lms:course:write".into()),
                is_consequential: true,
                category: ToolCategory::Action,
            },
        ]
    }

    /// Resolves rich identity, roles, and permissions of the active user.
    pub async fn resolve_user_ai_context(
        &self,
        ctx: &RequestContext,
    ) -> Result<UserAiContext, DomainError> {
        let mut uctx = UserAiContext {
            org_id: ctx.tenant_id,
            org_unit_path: ctx.org_unit_path.clone(),
            ..Default::default()
        };

        if let Some(org) = self.org_service.get_organization(ctx.tenant_id).await? {
            uctx.org_name = Some(org.name);
        }

        match &ctx.actor {
            orbis_domain::iam::actor::Actor::User(uid) => {
                uctx.user_id = Some(*uid);
                let roles = self
                    .permission_checker
                    .get_user_roles(*uid, ctx.tenant_id)
                    .await?;
                let perms = self
                    .permission_checker
                    .get_user_permissions(*uid, ctx.tenant_id)
                    .await?;
                uctx.roles = roles.clone();
                uctx.permissions = perms;
                if let Some(allowed_units) = self.user_org_unit_allowlist(ctx).await? {
                    let mut paths = Vec::new();
                    for unit_id in allowed_units {
                        if let Some(unit) = self
                            .org_service
                            .org_unit_repo
                            .find_by_id(unit_id)
                            .await?
                            .filter(|unit| unit.org_id == ctx.tenant_id)
                        {
                            paths.push(unit.path);
                        }
                    }
                    uctx.org_unit_path = Some(paths.join(", "));
                }
                if let Some(employee) = self
                    .employee_repo
                    .find_by_user_id(ctx.tenant_id, *uid)
                    .await?
                {
                    if employee.is_teacher() {
                        uctx.employee_id = Some(employee.id);
                        uctx.is_teacher = true;
                        if !roles.iter().any(|role| {
                            role.eq_ignore_ascii_case("admin")
                                || role.eq_ignore_ascii_case("super_admin")
                        }) {
                            uctx.effective_role = Some("teacher".into());
                        }
                        uctx.teaching_assignments =
                            self.teaching_assignments(ctx, employee.id).await?;
                    }
                }

                if roles.iter().any(|r| {
                    r.eq_ignore_ascii_case("super_admin") || r.eq_ignore_ascii_case("admin")
                }) {
                    uctx.effective_role = Some("admin".to_string());
                } else if roles.iter().any(|r| r.eq_ignore_ascii_case("teacher")) {
                    uctx.effective_role = Some("teacher".to_string());
                    uctx.is_teacher = true;
                } else if roles.iter().any(|r| {
                    r.eq_ignore_ascii_case("principal") || r.eq_ignore_ascii_case("headmaster")
                }) {
                    uctx.effective_role = Some("principal".to_string());
                } else if roles.iter().any(|r| r.eq_ignore_ascii_case("counselor")) {
                    uctx.effective_role = Some("counselor".to_string());
                } else if roles.iter().any(|r| r.eq_ignore_ascii_case("parent")) {
                    uctx.effective_role = Some("parent".to_string());
                    uctx.is_parent = true;
                } else {
                    uctx.effective_role =
                        roles.first().cloned().or_else(|| Some("user".to_string()));
                }
            }
            orbis_domain::iam::actor::Actor::Agent(aid) => {
                uctx.effective_role = Some(format!("agent:{}", aid));
            }
            orbis_domain::iam::actor::Actor::Autopilot => {
                uctx.effective_role = Some("autopilot".to_string());
            }
            orbis_domain::iam::actor::Actor::System => {
                uctx.effective_role = Some("system".to_string());
            }
        }

        Ok(uctx)
    }

    /// Resolves academic year, period, class, and subject context from request and domain.
    pub async fn resolve_academic_ai_context(
        &self,
        ctx: &RequestContext,
        request: &AiChatRequest,
    ) -> Result<AcademicAiContext, DomainError> {
        let mut actx = request.academic_context.clone().unwrap_or_default();

        if let Some(ref ui) = request.ui_context {
            if actx.period_id.is_none() {
                actx.period_id = ui.period_id;
            }
            if actx.section_id.is_none() {
                actx.section_id = ui.section_id;
            }
            if actx.subject_id.is_none() {
                actx.subject_id = ui.subject_id;
            }
            if actx.section_subject_id.is_none() {
                actx.section_subject_id = ui.section_subject_id;
            }
        }

        if actx.section_id.is_none() && actx.section_subject_id.is_none() {
            if let Some(employee) = self.teacher_employee(ctx).await? {
                let assignments = self.teaching_assignments(ctx, employee.id).await?;
                if assignments.len() == 1 {
                    let assignment = &assignments[0];
                    actx.section_id = Some(assignment.section_id);
                    actx.class_name = Some(assignment.class_name.clone());
                    actx.subject_id = Some(assignment.subject_id);
                    actx.subject_name = Some(assignment.subject_name.clone());
                    actx.section_subject_id = Some(assignment.section_subject_id);
                    actx.period_id = assignment.period_id;
                }
            }
        }

        if let Some(cid) = actx.section_id {
            let class = self
                .academic_service
                .section_repo
                .find_by_id(cid)
                .await?
                .ok_or_else(|| DomainError::NotFound("Class not found".into()))?;
            ensure_tenant_matches(class.org_id, ctx.tenant_id)?;
            self.ensure_class_access(ctx, cid, actx.period_id).await?;
            actx.class_name = Some(class.name);
        }

        if let Some(sid) = actx.subject_id {
            let subject = self
                .academic_service
                .subject_repo
                .find_by_id(sid)
                .await?
                .ok_or_else(|| DomainError::NotFound("Subject not found".into()))?;
            ensure_tenant_matches(subject.org_id, ctx.tenant_id)?;
            actx.subject_name = Some(subject.name);
        }

        if let Some(section_subject_id) = actx.section_subject_id {
            let assignment = self
                .ensure_section_subject_access(ctx, section_subject_id)
                .await?;
            if actx
                .section_id
                .is_some_and(|id| id != assignment.section_id)
                || actx
                    .subject_id
                    .is_some_and(|id| id != assignment.subject_id)
                || actx.period_id.is_some_and(|id| id != assignment.period_id)
            {
                return Err(DomainError::NotFound("Class subject not found".into()));
            }
            actx.section_id = Some(assignment.section_id);
            actx.subject_id = Some(assignment.subject_id);
            actx.period_id = Some(assignment.period_id);
        }

        Ok(actx)
    }

    async fn resolve_message_attachments(
        &self,
        ctx: &RequestContext,
        messages: &mut [AiMessage],
    ) -> Result<(), DomainError> {
        const MAX_ATTACHMENT_BYTES: usize = 10 * 1024 * 1024;
        struct CachedAttachment {
            mime_type: String,
            data_base64: Option<String>,
            ocr_text: Option<String>,
            file_name: String,
        }
        let mut cache: HashMap<Uuid, CachedAttachment> = HashMap::new();

        for msg in messages.iter_mut() {
            let mut ocr_snippets: Vec<String> = Vec::new();

            for att in msg.attachments.iter_mut() {
                let is_image_mime = |mime: &str| {
                    matches!(
                        mime,
                        "image/jpeg" | "image/jpg" | "image/png" | "image/webp" | "image/gif"
                    )
                };
                if let Some(mime) = att.mime_type.as_deref() {
                    if !is_image_mime(mime) && mime != "application/pdf" {
                        return Err(DomainError::Validation(format!(
                            "Unsupported attachment MIME type '{}'. Supported types: JPEG, PNG, WebP, GIF, and PDF.",
                            mime
                        )));
                    }
                }

                if att.data_base64.as_deref().is_some_and(|b| !b.is_empty()) {
                    continue;
                }

                let Some(doc_id) = att.document_id else {
                    continue;
                };

                if let Some(cached) = cache.get(&doc_id) {
                    att.mime_type = Some(cached.mime_type.clone());
                    att.data_base64 = cached.data_base64.clone();
                    if att.file_name.is_none() {
                        att.file_name = Some(cached.file_name.clone());
                    }
                    if let Some(text) = cached.ocr_text.as_deref() {
                        ocr_snippets.push(format!(
                            "[OCR Extracted Text ({})]:\n{}",
                            cached.file_name, text
                        ));
                    }
                    continue;
                }

                let storage = self.file_storage_service.as_ref().ok_or_else(|| {
                    DomainError::Internal(
                        "File storage service is not configured for AI attachments".into(),
                    )
                })?;
                let (doc, bytes) = storage.download_file_bytes(ctx, doc_id).await?;
                if bytes.len() > MAX_ATTACHMENT_BYTES {
                    return Err(DomainError::Validation(
                        "Attached file exceeds the 10 MB size limit".into(),
                    ));
                }

                let mime = doc
                    .mime_type
                    .clone()
                    .or_else(|| att.mime_type.clone())
                    .unwrap_or_else(|| "image/jpeg".to_string());
                if !is_image_mime(&mime) && mime != "application/pdf" {
                    return Err(DomainError::Validation(format!(
                        "Unsupported attachment MIME type '{}'. Supported types: JPEG, PNG, WebP, GIF, and PDF.",
                        mime
                    )));
                }

                let ocr_text = if let Some(ocr) = &self.ocr_gateway {
                    match ocr.extract_text(ctx, &bytes, &mime).await {
                        Ok(text) => text,
                        Err(e) => {
                            tracing::warn!("OCR extraction failed for document {}: {}", doc_id, e);
                            None
                        }
                    }
                } else {
                    None
                };

                let b64 = if is_image_mime(&mime) {
                    Some(BASE64_STANDARD.encode(&bytes))
                } else {
                    None
                };

                if let Some(ref text) = ocr_text {
                    ocr_snippets.push(format!("[OCR Extracted Text ({})]:\n{}", doc.name, text));
                }

                att.mime_type = Some(mime.clone());
                if att.file_name.is_none() {
                    att.file_name = Some(doc.name.clone());
                }
                att.data_base64 = b64.clone();

                cache.insert(
                    doc_id,
                    CachedAttachment {
                        mime_type: mime,
                        data_base64: b64,
                        ocr_text,
                        file_name: doc.name,
                    },
                );
            }

            if !ocr_snippets.is_empty() {
                if !msg.content.trim().is_empty() {
                    msg.content.push_str("\n\n");
                }
                msg.content.push_str(&ocr_snippets.join("\n\n"));
            }
        }

        Ok(())
    }

    /// Primary Stateless ReAct Multi-turn Execution Loop with Strict Permission Enforcement.
    pub async fn chat(
        &self,
        ctx: &RequestContext,
        request: AiChatRequest,
    ) -> Result<AiChatResponse, DomainError> {
        let template_editor_active = request.ui_context.as_ref().is_some_and(|ui| {
            ui.domain.as_deref() == Some("template")
                && ui
                    .metadata
                    .as_ref()
                    .and_then(|metadata| metadata.get("template_editor_active"))
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false)
        });
        let tools = self
            .get_authorized_tools(ctx)
            .await?
            .into_iter()
            .filter(|tool| tool.name != "design_template" || template_editor_active)
            .collect::<Vec<_>>();
        let user_ctx = self.resolve_user_ai_context(ctx).await?;
        let academic_ctx = self.resolve_academic_ai_context(ctx, &request).await?;

        let system_prompt = self
            .build_system_prompt(
                ctx,
                &user_ctx,
                &academic_ctx,
                request.ui_context.as_ref(),
                request.screen_context.as_ref(),
            )
            .await;

        let mut conversation_history = request.messages;
        self.resolve_message_attachments(ctx, &mut conversation_history)
            .await?;
        let mut executed_tools_all = Vec::new();
        let mut proposed_actions_all = Vec::new();
        let mut ui_data_all = Vec::new();

        const MAX_REACT_TURNS: usize = 8;
        let mut final_response = String::new();
        let mut template_design_summary = None;

        let target_model = request.model.as_deref().unwrap_or("");

        for _turn in 0..MAX_REACT_TURNS {
            let llm_output = self
                .llm_gateway
                .chat_with_tools(
                    ctx,
                    target_model,
                    &system_prompt,
                    &conversation_history,
                    &tools,
                    0.2,
                )
                .await?;

            if llm_output.tool_calls.is_empty() {
                final_response = llm_output
                    .content
                    .unwrap_or_else(|| "No response generated.".to_string());
                break;
            }

            // Record assistant message with tool calls in history
            conversation_history.push(AiMessage {
                role: "assistant".into(),
                content: llm_output.content.clone().unwrap_or_default(),
                attachments: Vec::new(),
                tool_calls: Some(llm_output.tool_calls.clone()),
                tool_call_id: None,
                created_at: Some(Utc::now()),
            });

            for tool_call in &llm_output.tool_calls {
                let tool_def = tools.iter().find(|t| t.name == tool_call.tool_name);

                if let Some(def) = tool_def {
                    // Strict Authorization Enforcement before any execution or action staging
                    if let Err(error) = self.authorize_tool(ctx, &def.name).await {
                        let err_msg = format!(
                            "Permission denied for tool '{}': {}",
                            tool_call.tool_name, error
                        );
                        conversation_history.push(AiMessage {
                            role: "tool".into(),
                            content: err_msg.clone(),
                            attachments: Vec::new(),
                            tool_calls: None,
                            tool_call_id: Some(tool_call.id.clone()),
                            created_at: Some(Utc::now()),
                        });
                        executed_tools_all.push(AiToolResult {
                            tool_call_id: tool_call.id.clone(),
                            tool_name: tool_call.tool_name.clone(),
                            content: err_msg,
                            is_error: true,
                        });
                        continue;
                    }

                    if def.is_consequential {
                        if def.name == "create_custom_report" {
                            if let Err(message) =
                                validate_custom_report_action(&tool_call.arguments)
                            {
                                conversation_history.push(AiMessage {
                                    role: "tool".into(),
                                    content: message.into(),
                                    attachments: Vec::new(),
                                    tool_calls: None,
                                    tool_call_id: Some(tool_call.id.clone()),
                                    created_at: Some(Utc::now()),
                                });
                                executed_tools_all.push(AiToolResult {
                                    tool_call_id: tool_call.id.clone(),
                                    tool_name: tool_call.tool_name.clone(),
                                    content: message.into(),
                                    is_error: true,
                                });
                                continue;
                            }
                        }

                        // Consequential tool: create a proposed action for Cockpit confirmation
                        let action = AiProposedAction {
                            tool_name: tool_call.tool_name.clone(),
                            title: format!("Proposed Action: {}", tool_call.tool_name),
                            description: format!(
                                "AI requested to execute '{}' with parameters: {}",
                                tool_call.tool_name, tool_call.arguments
                            ),
                            payload: tool_call.arguments.clone(),
                            requires_confirmation: true,
                        };
                        proposed_actions_all.push(action);

                        let tool_result_text = format!(
                            "[Action Pending Confirmation]: The action '{}' requires explicit confirmation from the user in the Cockpit. It has been queued.",
                            tool_call.tool_name
                        );

                        conversation_history.push(AiMessage {
                            role: "tool".into(),
                            content: tool_result_text.clone(),
                            attachments: Vec::new(),
                            tool_calls: None,
                            tool_call_id: Some(tool_call.id.clone()),
                            created_at: Some(Utc::now()),
                        });

                        executed_tools_all.push(AiToolResult {
                            tool_call_id: tool_call.id.clone(),
                            tool_name: tool_call.tool_name.clone(),
                            content: tool_result_text,
                            is_error: false,
                        });
                        continue;
                    }

                    // Execute non-consequential tool directly
                    let execution_result = self
                        .execute_tool(ctx, &tool_call.tool_name, &tool_call.arguments)
                        .await;

                    let (content, is_error) = match execution_result {
                        Ok(mut data) => {
                            if let Some(private_data) = take_private_ui_result(&mut data) {
                                ui_data_all.push(private_data);
                            }
                            (data.to_string(), false)
                        }
                        Err(e) => {
                            let message = format_tool_execution_error(&tool_call.tool_name, &e);
                            (message, true)
                        }
                    };

                    conversation_history.push(AiMessage {
                        role: "tool".into(),
                        content: content.clone(),
                        attachments: Vec::new(),
                        tool_calls: None,
                        tool_call_id: Some(tool_call.id.clone()),
                        created_at: Some(Utc::now()),
                    });

                    executed_tools_all.push(AiToolResult {
                        tool_call_id: tool_call.id.clone(),
                        tool_name: tool_call.tool_name.clone(),
                        content,
                        is_error,
                    });
                    if !is_error && tool_call.tool_name == "design_template" {
                        template_design_summary = tool_call
                            .arguments
                            .get("summary")
                            .and_then(serde_json::Value::as_str)
                            .map(str::to_owned);
                    }
                } else {
                    let err_msg = format!("Unknown tool: {}", tool_call.tool_name);
                    conversation_history.push(AiMessage {
                        role: "tool".into(),
                        content: err_msg.clone(),
                        attachments: Vec::new(),
                        tool_calls: None,
                        tool_call_id: Some(tool_call.id.clone()),
                        created_at: Some(Utc::now()),
                    });
                }
            }

            if let Some(summary) = template_design_summary.take() {
                final_response = summary;
                break;
            }
        }

        if final_response.is_empty() {
            let synthesis_output = self
                .llm_gateway
                .chat_with_tools(
                    ctx,
                    target_model,
                    &system_prompt,
                    &conversation_history,
                    &[],
                    0.2,
                )
                .await?;
            final_response = synthesis_output
                .content
                .map(|c| c.trim().to_string())
                .filter(|c| !c.is_empty())
                .unwrap_or_else(|| {
                    "I have completed processing the requested operations.".to_string()
                });
        }

        Ok(AiChatResponse {
            response: final_response,
            executed_tools: executed_tools_all,
            proposed_actions: proposed_actions_all,
            ui_data: ui_data_all,
            resolved_user_context: Some(user_ctx),
            resolved_academic_context: Some(academic_ctx),
        })
    }

    /// Execute a domain tool by dispatching to the appropriate domain service.
    /// Includes defense-in-depth permission verification.
    pub async fn execute_tool(
        &self,
        ctx: &RequestContext,
        tool_name: &str,
        arguments: &serde_json::Value,
    ) -> Result<serde_json::Value, DomainError> {
        self.authorize_tool(ctx, tool_name).await?;

        match tool_name {
            "search_students" => {
                let term = arguments
                    .get("search_term")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default();
                let class_id = arguments
                    .get("class_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok());
                let period_id = arguments
                    .get("period_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok());

                if let Some(class_id) = class_id {
                    self.ensure_class_access(ctx, class_id, period_id).await?;
                } else if self.teacher_employee(ctx).await?.is_some()
                    || self.user_org_unit_allowlist(ctx).await?.is_some()
                {
                    return Err(DomainError::Validation(
                        "Select a class within your authorized scope for student search".into(),
                    ));
                }
                let mut filter = StudentFilter::default();
                if !term.is_empty() {
                    filter.search = Some(term.to_string());
                }
                filter.section_id = class_id;
                filter.period_id = period_id;

                let result = self
                    .student_service
                    .list_students(ctx.tenant_id, filter)
                    .await?;
                Ok(json!({
                    "total_count": result.total_count,
                    "students": result.items.into_iter().map(|s| {
                        let full_name_en = format_joined_name(&[
                            Some(s.person.first_name.as_str()),
                            s.person.middle_name.as_deref(),
                            Some(s.person.last_name.as_str()),
                        ]);
                        let full_name_ar = format_joined_name(&[
                            s.person.first_name_ar.as_deref(),
                            s.person.middle_name_ar.as_deref(),
                            s.person.last_name_ar.as_deref(),
                        ]);
                        json!({
                            "id": s.student.id,
                            "student_number": s.student.student_number,
                            "name": full_name_en.unwrap_or_else(|| s.person.first_name.clone()),
                            "name_ar": full_name_ar,
                            "display_name": s.person.display_name,
                            "national_id": s.person.national_id,
                            "phone": s.person.phone,
                            "email": s.person.email,
                            "status": s.student.status
                        })
                    }).collect::<Vec<_>>()
                }))
            }
            "get_student_profile" => {
                let sid_str = arguments
                    .get("student_id")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| DomainError::Validation("student_id is required".into()))?;
                let sid = Uuid::parse_str(sid_str)
                    .map_err(|_| DomainError::Validation("Invalid student UUID".into()))?;
                let profile_opt = self.student_service.get_student(sid).await?;
                let profile =
                    profile_opt.ok_or_else(|| DomainError::NotFound("Student not found".into()))?;
                self.ensure_student_tenant(ctx, sid).await?;
                Ok(json!({
                    "id": profile.student.id,
                    "student_number": profile.student.student_number,
                    "name": format!("{} {}", profile.person.first_name, profile.person.last_name),
                    "status": profile.student.status
                }))
            }
            "get_student_grades" => {
                let sid_str = arguments
                    .get("student_id")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| DomainError::Validation("student_id is required".into()))?;
                let sid = Uuid::parse_str(sid_str)
                    .map_err(|_| DomainError::Validation("Invalid student UUID".into()))?;
                self.ensure_student_tenant(ctx, sid).await?;
                let period_id = arguments
                    .get("period_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok());

                let mut filter = GradeFilter::default();
                filter.student_id = Some(sid);
                filter.period_id = period_id;

                let grades = self
                    .assessment_service
                    .list_grades(ctx.tenant_id, filter)
                    .await?;
                Ok(json!({
                    "total_count": grades.total_count,
                    "grades": grades.items.into_iter().map(|g| json!({
                        "id": g.id,
                        "section_subject_id": g.section_subject_id,
                        "score": g.score,
                        "max_score": g.max_score,
                        "is_final": g.is_final
                    })).collect::<Vec<_>>()
                }))
            }
            "get_student_attendance" => {
                let sid_str = arguments
                    .get("student_id")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| DomainError::Validation("student_id is required".into()))?;
                let sid = Uuid::parse_str(sid_str)
                    .map_err(|_| DomainError::Validation("Invalid student UUID".into()))?;
                self.ensure_student_tenant(ctx, sid).await?;
                let class_id = arguments
                    .get("class_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok());
                if let Some(class_id) = class_id {
                    self.ensure_class_access(ctx, class_id, None).await?;
                }
                let status = arguments
                    .get("status")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());

                let mut filter = AttendanceFilter::default();
                filter.student_id = Some(sid);
                filter.section_id = class_id;
                filter.status = status;

                let attendance = self
                    .assessment_service
                    .list_attendance(ctx.tenant_id, filter)
                    .await?;
                Ok(json!({
                    "total_count": attendance.total_count,
                    "records": attendance.items.into_iter().map(|a| json!({
                        "date": a.attendance_date,
                        "status": a.status,
                        "notes": a.notes
                    })).collect::<Vec<_>>()
                }))
            }
            "get_financial_summary" => {
                let accounts = self.finance_service.list_accounts(ctx.tenant_id).await?;
                let templates = self
                    .finance_service
                    .list_fee_templates(ctx.tenant_id)
                    .await?;
                let cost_centers = self
                    .finance_service
                    .list_cost_centers(ctx, ctx.tenant_id)
                    .await
                    .unwrap_or_default();
                Ok(json!({
                    "accounts_count": accounts.len(),
                    "fee_templates_count": templates.len(),
                    "cost_centers_count": cost_centers.len(),
                    "accounts": accounts.into_iter().take(20).map(|a| json!({
                        "code": a.code,
                        "name": a.name,
                        "name_ar": a.name_ar,
                        "type": a.account_type,
                        "currency": a.currency_code,
                        "allow_multi_currency": a.allow_multi_currency,
                        "balances": a.balances
                    })).collect::<Vec<_>>(),
                    "cost_centers": cost_centers.into_iter().take(20).map(|cc| json!({
                        "id": cc.id,
                        "code": cc.code,
                        "name": cc.name,
                        "name_ar": cc.name_ar,
                        "center_type": cc.center_type
                    })).collect::<Vec<_>>()
                }))
            }
            "get_student_fees" => {
                let sid_str = arguments
                    .get("student_id")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| DomainError::Validation("student_id is required".into()))?;
                let sid = Uuid::parse_str(sid_str)
                    .map_err(|_| DomainError::Validation("Invalid student UUID".into()))?;
                self.ensure_student_tenant(ctx, sid).await?;
                let mut filter = StudentFeeFilter::default();
                filter.student_id = Some(sid);
                let templates = self
                    .finance_service
                    .list_fee_templates(ctx.tenant_id)
                    .await?;
                let template_currencies: HashMap<Uuid, String> = templates
                    .into_iter()
                    .map(|t| (t.id, t.currency_code))
                    .collect();
                let fees = self
                    .finance_service
                    .list_student_fees(ctx.tenant_id, filter)
                    .await?;
                Ok(json!({
                    "total_count": fees.total_count,
                    "fees": fees.items.into_iter().map(|f| json!({
                        "id": f.id,
                        "fee_template_id": f.fee_template_id,
                        "currency_code": template_currencies.get(&f.fee_template_id).cloned().unwrap_or_default(),
                        "original_amount": f.original_amount,
                        "net_amount": f.net_amount,
                        "paid_amount": f.paid_amount,
                        "balance_due": f.balance_due,
                        "status": f.status,
                        "due_date": f.due_date
                    })).collect::<Vec<_>>()
                }))
            }
            "query_student_fees" => {
                let status_arg = arguments
                    .get("status")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .unwrap_or("all");
                let currency_code = arguments
                    .get("currency_code")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_ascii_uppercase());
                let period_id = arguments
                    .get("period_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s.trim()).ok());
                let search = arguments
                    .get("search")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                let limit = arguments
                    .get("limit")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(25)
                    .clamp(1, 50);

                let mut filter = StudentFeeFilter {
                    period_id,
                    currency_code,
                    search,
                    pagination: Some(PaginationParams {
                        page: Some(1),
                        page_size: Some(limit),
                        ..Default::default()
                    }),
                    ..Default::default()
                };
                match status_arg {
                    "paid" => filter.status = Some("paid".into()),
                    "partially_paid" => filter.status = Some("partially_paid".into()),
                    "pending" => filter.status = Some("pending".into()),
                    "overdue" => filter.is_overdue = Some(true),
                    "unpaid" => filter.only_unpaid = Some(true),
                    _ => {}
                }

                let templates = self
                    .finance_service
                    .list_fee_templates(ctx.tenant_id)
                    .await?;
                let template_currencies: HashMap<Uuid, String> = templates
                    .into_iter()
                    .map(|t| (t.id, t.currency_code))
                    .collect();

                let fees = self
                    .finance_service
                    .list_student_fees(ctx.tenant_id, filter)
                    .await?;

                let mut rows = Vec::with_capacity(fees.items.len());
                let mut by_currency: HashMap<String, (Decimal, Decimal, Decimal, usize)> =
                    HashMap::new();
                let mut student_cache = HashMap::new();

                for fee in fees.items {
                    if self
                        .ensure_student_tenant(ctx, fee.student_id)
                        .await
                        .is_err()
                    {
                        continue;
                    }
                    let student = if let Some(cached) = student_cache.get(&fee.student_id) {
                        cached
                    } else {
                        let Some(loaded) = self.student_service.get_student(fee.student_id).await?
                        else {
                            continue;
                        };
                        student_cache.insert(fee.student_id, loaded);
                        &student_cache[&fee.student_id]
                    };

                    let fee_currency = template_currencies
                        .get(&fee.fee_template_id)
                        .cloned()
                        .unwrap_or_else(|| "UNKNOWN".to_string());
                    let entry = by_currency.entry(fee_currency.clone()).or_insert((
                        Decimal::ZERO,
                        Decimal::ZERO,
                        Decimal::ZERO,
                        0,
                    ));
                    entry.0 += fee.net_amount;
                    entry.1 += fee.paid_amount;
                    entry.2 += fee.balance_due;
                    entry.3 += 1;

                    rows.push(json!({
                        "fee_id": fee.id,
                        "student_id": fee.student_id,
                        "student_number": student.student.student_number,
                        "student_name": student.person.full_name(),
                        "status": fee.status,
                        "currency_code": fee_currency,
                        "original_amount": fee.original_amount.to_string(),
                        "net_amount": fee.net_amount.to_string(),
                        "paid_amount": fee.paid_amount.to_string(),
                        "balance_due": fee.balance_due.to_string(),
                        "due_date": fee.due_date
                    }));
                }

                let currency_totals: Vec<serde_json::Value> = by_currency
                    .into_iter()
                    .map(|(code, (net, paid, balance, count))| {
                        json!({
                            "currency_code": code,
                            "count": count,
                            "total_net_amount": net.to_string(),
                            "total_paid_amount": paid.to_string(),
                            "total_balance_due": balance.to_string()
                        })
                    })
                    .collect();

                Ok(json!({
                    "status_filter": status_arg,
                    "total_count": fees.total_count,
                    "returned_count": rows.len(),
                    "has_more": fees.total_count > rows.len() as u64,
                    "currency_totals": currency_totals,
                    "fees": rows
                }))
            }
            "get_unpaid_fees" => {
                let period_id = arguments
                    .get("period_id")
                    .and_then(|value| value.as_str())
                    .map(Uuid::parse_str)
                    .transpose()
                    .map_err(|_| DomainError::Validation("Invalid period UUID".into()))?;

                let mut filter = StudentFeeFilter {
                    period_id,
                    only_unpaid: Some(true),
                    pagination: Some(PaginationParams {
                        page: Some(1),
                        page_size: Some(50),
                        ..Default::default()
                    }),
                    ..Default::default()
                };
                filter.is_overdue = Some(false);
                let fees = self
                    .finance_service
                    .list_student_fees(ctx.tenant_id, filter)
                    .await?;

                let has_more = fees.total_count > fees.items.len() as u64;
                let mut rows = Vec::with_capacity(fees.items.len());
                let mut total_balance = rust_decimal::Decimal::ZERO;
                for fee in fees.items {
                    self.ensure_student_tenant(ctx, fee.student_id).await?;
                    let student = self
                        .student_service
                        .get_student(fee.student_id)
                        .await?
                        .ok_or_else(|| DomainError::NotFound("Student not found".into()))?;
                    total_balance += fee.balance_due;
                    rows.push(json!({
                        "student_name": student.person.full_name(),
                        "balance_due": fee.balance_due.to_string(),
                        "status": fee.status,
                        "due_date": fee.due_date
                    }));
                }

                Ok(json!({
                    "total_count": fees.total_count,
                    "has_more": has_more,
                    "total_balance": total_balance.to_string(),
                    "_ui_private_result": {
                        "type": "unpaid_fees",
                        "items": rows
                    }
                }))
            }
            "list_available_reports" => {
                let definitions = self.report_service.list_reports(ctx, None, None).await?;
                let mut reports = Vec::with_capacity(definitions.len());
                for definition in definitions {
                    if let Err(error) = self.check_report_domain_permission(ctx, &definition).await
                    {
                        if matches!(
                            error,
                            DomainError::Unauthorized(_) | DomainError::Forbidden(_)
                        ) {
                            continue;
                        }
                        return Err(error);
                    }
                    reports.push(json!({
                        "code": definition.code,
                        "name": definition.name,
                        "name_ar": definition.name_ar,
                        "domain": definition.domain.to_string(),
                        "category": definition.category,
                        "description": definition.description,
                        "description_ar": definition.description_ar,
                        "parameters": definition.parameters,
                        "supported_formats": definition.supported_formats.into_iter().map(|format| format.to_string()).collect::<Vec<_>>()
                    }));
                }
                Ok(json!({
                    "count": reports.len(),
                    "reports": reports
                }))
            }
            "list_report_templates" => {
                let templates = self.report_service.list_templates(ctx.tenant_id).await?;
                let templates = templates.into_iter().filter(|template| {
                    template.status == orbis_domain::entities::report::TemplateStatus::Published
                        && template.deleted_at.is_none()
                        && orbis_domain::entities::report::is_report_template_document_type(
                            &template.document_type,
                        )
                });
                let templates = templates.collect::<Vec<_>>();
                Ok(json!({
                    "count": templates.len(),
                    "templates": templates.into_iter().map(|t| json!({
                        "id": t.id,
                        "name": t.name,
                        "code": t.code,
                        "document_type": t.document_type
                    })).collect::<Vec<_>>()
                }))
            }
            "inspect_report_source" => self.inspect_report_source(ctx, arguments).await,
            "diagnose_report_definitions" => {
                let report_code = arguments
                    .get("report_code")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                let issues = self
                    .report_service
                    .diagnose_report_definitions(ctx.tenant_id, report_code)
                    .await?;
                Ok(json!({
                    "issues_count": issues.len(),
                    "issues": issues
                }))
            }
            "repair_report_definitions" => {
                let report_code = arguments
                    .get("report_code")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                let summary = self
                    .report_service
                    .repair_report_definitions(ctx, report_code)
                    .await?;
                Ok(json!({
                    "status": "repaired",
                    "inserted_count": summary.inserted_codes.len(),
                    "inserted_codes": summary.inserted_codes,
                    "repaired_count": summary.repaired_codes.len(),
                    "repaired_codes": summary.repaired_codes,
                    "already_healthy_count": summary.already_healthy_count
                }))
            }
            "get_org_overview" => {
                let org = self.org_service.get_organization(ctx.tenant_id).await?;
                let units = self.org_service.list_org_units(ctx).await?;
                let counts = self.org_service.get_dashboard_counts(ctx, None).await.ok();

                Ok(json!({
                    "organization": org.map(|o| json!({"name": o.name, "slug": o.slug, "timezone": o.timezone})),
                    "branches_count": units.len(),
                    "dashboard_stats": counts.map(|c| json!({
                        "total_students": c.total_students,
                        "total_teachers": c.total_teachers,
                        "total_classes": c.total_classes
                    }))
                }))
            }
            "get_autopilot_status" => {
                let ap = self.autopilot_service.as_ref().ok_or_else(|| {
                    DomainError::Internal("Autopilot service not available".into())
                })?;
                let diag = ap.get_diagnostics(ctx, ctx.tenant_id).await?;
                Ok(json!({
                    "status": diag.status,
                    "mode": diag.mode,
                    "is_healthy": diag.is_healthy,
                    "total_tasks": diag.total_tasks_count,
                    "pending_tasks": diag.pending_tasks_count,
                    "completed_tasks": diag.completed_tasks_count,
                    "failed_tasks": diag.failed_tasks_count,
                    "stuck_tasks_count": diag.stuck_tasks.len(),
                    "overdue_tasks_count": diag.overdue_tasks.len()
                }))
            }
            "list_autopilot_tasks" => {
                let ap = self.autopilot_service.as_ref().ok_or_else(|| {
                    DomainError::Internal("Autopilot service not available".into())
                })?;
                let status_filter = arguments.get("status").and_then(|v| v.as_str());
                let (tasks, total) = ap
                    .list_tasks(ctx, ctx.tenant_id, status_filter, None, 20, 0)
                    .await?;
                Ok(json!({
                    "total": total,
                    "tasks": tasks.into_iter().map(|t| json!({
                        "id": t.id,
                        "task_type": t.task_type.as_str(),
                        "status": t.status.as_str(),
                        "risk_level": t.risk_level.as_str(),
                        "reason": t.reason,
                        "scheduled_at": t.scheduled_at,
                        "attempts": t.attempts,
                        "error_log": t.error_log
                    })).collect::<Vec<_>>()
                }))
            }
            "trigger_autopilot_tick" => {
                let ap = self.autopilot_service.as_ref().ok_or_else(|| {
                    DomainError::Internal("Autopilot service not available".into())
                })?;
                let dry_run = arguments
                    .get("dry_run")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let tasks = ap.run_tick(ctx, ctx.tenant_id, dry_run).await?;
                Ok(json!({
                    "dry_run": dry_run,
                    "evaluated_tasks_count": tasks.len(),
                    "tasks": tasks.into_iter().map(|t| json!({
                        "id": t.id,
                        "task_type": t.task_type.as_str(),
                        "status": t.status.as_str(),
                        "reason": t.reason
                    })).collect::<Vec<_>>()
                }))
            }

            // ── Advanced Real-World Educational AI Tools ──────────
            "analyze_at_risk_students" => {
                let class_id = arguments
                    .get("class_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok());
                let period_id = arguments
                    .get("period_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok());
                if let Some(class_id) = class_id {
                    self.ensure_class_access(ctx, class_id, period_id).await?;
                } else if self.teacher_employee(ctx).await?.is_some()
                    || self.user_org_unit_allowlist(ctx).await?.is_some()
                {
                    return Err(DomainError::Validation(
                        "Select a class within your authorized scope for at-risk analysis".into(),
                    ));
                }

                let mut filter = StudentFilter::default();
                filter.section_id = class_id;
                filter.period_id = period_id;

                let students_list = self
                    .student_service
                    .list_students(ctx.tenant_id, filter)
                    .await?;
                let mut at_risk_items = Vec::new();

                for s in students_list.items.iter().take(30) {
                    let sid = s.student.id;

                    // 1. Attendance Analysis
                    let mut att_filter = AttendanceFilter::default();
                    att_filter.student_id = Some(sid);
                    let att_records = self
                        .assessment_service
                        .list_attendance(ctx.tenant_id, att_filter)
                        .await
                        .unwrap_or_else(|_| {
                            orbis_domain::queries::filters::PaginatedList::empty(20)
                        });
                    let total_days = att_records.total_count;
                    let absent_count = att_records
                        .items
                        .iter()
                        .filter(|a| {
                            a.status.eq_ignore_ascii_case("absent") || a.status.contains("غائب")
                        })
                        .count();
                    let absence_rate = if total_days > 0 {
                        (absent_count as f64 / total_days as f64) * 100.0
                    } else {
                        0.0
                    };

                    // 2. Academic Performance Analysis
                    let mut gr_filter = GradeFilter::default();
                    gr_filter.student_id = Some(sid);
                    gr_filter.period_id = period_id;
                    let grade_records = self
                        .assessment_service
                        .list_grades(ctx.tenant_id, gr_filter)
                        .await
                        .unwrap_or_else(|_| {
                            orbis_domain::queries::filters::PaginatedList::empty(20)
                        });
                    let mut total_score = rust_decimal::Decimal::ZERO;
                    let mut total_max = rust_decimal::Decimal::ZERO;
                    let mut failing_count = 0;

                    for g in &grade_records.items {
                        total_score += g.score;
                        total_max += g.max_score;
                        if g.max_score > rust_decimal::Decimal::ZERO {
                            let ratio = g.score / g.max_score;
                            if ratio
                                < rust_decimal::Decimal::from_str_exact("0.50").unwrap_or_default()
                            {
                                failing_count += 1;
                            }
                        }
                    }
                    let avg_grade_pct = if total_max > rust_decimal::Decimal::ZERO {
                        (total_score / total_max * rust_decimal::Decimal::from(100)).to_string()
                    } else {
                        "N/A".to_string()
                    };

                    // 3. Fee Overdue Analysis
                    let mut fee_filter = StudentFeeFilter::default();
                    fee_filter.student_id = Some(sid);
                    let fee_records = self
                        .finance_service
                        .list_student_fees(ctx.tenant_id, fee_filter)
                        .await
                        .unwrap_or_else(|_| {
                            orbis_domain::queries::filters::PaginatedList::empty(20)
                        });
                    let mut overdue_balance = rust_decimal::Decimal::ZERO;
                    for f in &fee_records.items {
                        if f.status == orbis_domain::entities::student_fee::FeeStatus::Overdue
                            || f.balance_due > rust_decimal::Decimal::ZERO
                        {
                            overdue_balance += f.balance_due;
                        }
                    }

                    // Composite risk score calculation
                    let mut risk_score: u32 = 0;
                    let mut risk_factors = Vec::new();

                    if absence_rate >= 15.0 {
                        risk_score += 35;
                        risk_factors.push(format!(
                            "High absence rate ({:.1}%, {} days)",
                            absence_rate, absent_count
                        ));
                    } else if absence_rate >= 10.0 {
                        risk_score += 20;
                        risk_factors.push(format!(
                            "Moderate absence rate ({:.1}%, {} days)",
                            absence_rate, absent_count
                        ));
                    }

                    if failing_count > 0 {
                        risk_score += (failing_count as u32 * 15).min(40);
                        risk_factors.push(format!(
                            "Failing in {} subjects (Avg: {}%)",
                            failing_count, avg_grade_pct
                        ));
                    }

                    if overdue_balance > rust_decimal::Decimal::ZERO {
                        risk_score += 15;
                        risk_factors.push(format!("Overdue tuition balance: {}", overdue_balance));
                    }

                    let risk_level = if risk_score >= 50 {
                        "high"
                    } else if risk_score >= 25 {
                        "medium"
                    } else {
                        "low"
                    };

                    if risk_level == "high" || risk_level == "medium" {
                        let mut interventions = Vec::new();
                        if absence_rate >= 10.0 {
                            interventions.push(
                                "Issue attendance warning and schedule parent counseling"
                                    .to_string(),
                            );
                        }
                        if failing_count > 0 {
                            interventions
                                .push("Enroll in remedial academic support sessions".to_string());
                        }
                        if overdue_balance > rust_decimal::Decimal::ZERO {
                            interventions.push(
                                "Review financial assistance or installment schedule".to_string(),
                            );
                        }

                        at_risk_items.push(json!({
                            "student_id": s.student.id,
                            "student_number": s.student.student_number,
                            "name": format!("{} {}", s.person.first_name, s.person.last_name),
                            "risk_level": risk_level,
                            "risk_score": risk_score,
                            "risk_factors": risk_factors,
                            "absence_rate_pct": format!("{:.1}%", absence_rate),
                            "absent_days": absent_count,
                            "failing_subjects_count": failing_count,
                            "average_grade_pct": avg_grade_pct,
                            "overdue_fee_balance": overdue_balance.to_string(),
                            "recommended_interventions": interventions
                        }));
                    }
                }

                Ok(json!({
                    "analyzed_students_count": students_list.items.len(),
                    "at_risk_students_count": at_risk_items.len(),
                    "students": at_risk_items
                }))
            }

            "generate_exam_paper" => {
                let subject_name = arguments
                    .get("subject_name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Mathematics");
                let grade_level = arguments
                    .get("grade_level")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Grade 8");
                let topics = arguments
                    .get("topics")
                    .and_then(|v| v.as_str())
                    .unwrap_or("General Curriculum Review");
                let language = arguments
                    .get("language")
                    .and_then(|v| v.as_str())
                    .unwrap_or("ar");
                let difficulty = arguments
                    .get("difficulty")
                    .and_then(|v| v.as_str())
                    .unwrap_or("balanced");
                let total_marks = arguments
                    .get("total_marks")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(100);
                let duration_minutes = arguments
                    .get("duration_minutes")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(60);
                let question_count = arguments
                    .get("question_count")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(8);

                let system_instructions = format!(
                    "You are an expert curriculum and assessment designer for the Orbis Educational Operating System.\n\
                     Generate a formal, balanced, high-quality examination paper in JSON format.\n\
                     Subject: {}\nGrade Level: {}\nTopics: {}\nTarget Language: {}\nDifficulty: {}\nTotal Marks: {}\nDuration: {} mins\nQuestion Count: {}\n\n\
                     Requirements:\n\
                     1. Apply Bloom's Taxonomy (Remember, Understand, Apply, Analyze, Evaluate).\n\
                     2. Include a balanced mix: Multiple Choice (MCQ), Short Answer, and Comprehensive / Problem Solving.\n\
                     3. Provide clear model answers / answer keys and allocated marks for every question.\n\
                     4. Respond with valid JSON only conforming to:\n\
                     {{\n\
                       \"exam_title\": \"...\",\n\
                       \"subject\": \"...\",\n\
                       \"grade_level\": \"...\",\n\
                       \"total_marks\": {},\n\
                       \"duration_minutes\": {},\n\
                       \"instructions\": [\"...\"],\n\
                       \"sections\": [\n\
                         {{\n\
                           \"section_title\": \"...\",\n\
                           \"section_marks\": 30,\n\
                           \"questions\": [\n\
                             {{\n\
                               \"question_number\": 1,\n\
                               \"question_type\": \"mcq|true_false|short_answer|essay|numeric\",\n\
                               \"bloom_level\": \"remember|understand|apply|analyze|evaluate\",\n\
                               \"marks\": 5,\n\
                               \"prompt\": \"...\",\n\
                               \"options\": [\"A) ...\", \"B) ...\", \"C) ...\", \"D) ...\"],\n\
                               \"correct_answer\": \"...\",\n\
                               \"explanation\": \"...\"\n\
                             }}\n\
                           ]\n\
                         }}\n\
                       ]\n\
                     }}",
                    subject_name,
                    grade_level,
                    topics,
                    language,
                    difficulty,
                    total_marks,
                    duration_minutes,
                    question_count,
                    total_marks,
                    duration_minutes
                );

                let user_prompt = format!(
                    "Generate the complete examination paper for {} ({}) covering: {}. Total marks: {}, Duration: {} minutes.",
                    subject_name, grade_level, topics, total_marks, duration_minutes
                );

                let generated_json_str = self
                    .llm_gateway
                    .generate_text(ctx, "", &system_instructions, &user_prompt, 0.2)
                    .await?;
                let clean_str = generated_json_str
                    .trim()
                    .trim_start_matches("```json")
                    .trim_start_matches("```")
                    .trim_end_matches("```")
                    .trim();
                let exam_json: serde_json::Value =
                    serde_json::from_str(clean_str).unwrap_or_else(|_| {
                        json!({
                            "raw_generated_exam": generated_json_str,
                            "subject": subject_name,
                            "grade_level": grade_level,
                            "topics": topics
                        })
                    });

                Ok(json!({
                    "status": "success",
                    "exam": exam_json
                }))
            }

            "analyze_class_performance" => {
                let class_id = arguments
                    .get("class_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok());
                let section_subject_id = arguments
                    .get("section_subject_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok());
                let period_id = arguments
                    .get("period_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok());
                if let Some(class_id) = class_id {
                    self.ensure_class_access(ctx, class_id, period_id).await?;
                }
                if let Some(section_subject_id) = section_subject_id {
                    let section_subject = self
                        .ensure_section_subject_access(ctx, section_subject_id)
                        .await?;
                    if class_id.is_some_and(|id| id != section_subject.section_id) {
                        return Err(DomainError::NotFound("Class subject not found".into()));
                    }
                } else if self.teacher_employee(ctx).await?.is_some()
                    || self.user_org_unit_allowlist(ctx).await?.is_some()
                {
                    return Err(DomainError::Validation(
                        "Select a class subject within your authorized scope for performance analysis"
                            .into(),
                    ));
                }

                let mut gr_filter = GradeFilter::default();
                gr_filter.section_subject_id = section_subject_id;
                gr_filter.period_id = period_id;

                let grades_list = self
                    .assessment_service
                    .list_grades(ctx.tenant_id, gr_filter)
                    .await?;
                let mut total_score = rust_decimal::Decimal::ZERO;
                let mut total_max = rust_decimal::Decimal::ZERO;
                let mut count = 0;
                let mut a_count = 0;
                let mut b_count = 0;
                let mut c_count = 0;
                let mut d_count = 0;
                let mut f_count = 0;

                for g in &grades_list.items {
                    if g.max_score > rust_decimal::Decimal::ZERO {
                        total_score += g.score;
                        total_max += g.max_score;
                        count += 1;
                        let pct = (g.score / g.max_score * rust_decimal::Decimal::from(100))
                            .to_string()
                            .parse::<f64>()
                            .unwrap_or(0.0);
                        if pct >= 90.0 {
                            a_count += 1;
                        } else if pct >= 80.0 {
                            b_count += 1;
                        } else if pct >= 70.0 {
                            c_count += 1;
                        } else if pct >= 60.0 {
                            d_count += 1;
                        } else {
                            f_count += 1;
                        }
                    }
                }

                let avg_pct = if total_max > rust_decimal::Decimal::ZERO {
                    (total_score / total_max * rust_decimal::Decimal::from(100)).to_string()
                } else {
                    "0.0".to_string()
                };
                let pass_rate = if count > 0 {
                    format!("{:.1}%", ((count - f_count) as f64 / count as f64) * 100.0)
                } else {
                    "100%".to_string()
                };

                Ok(json!({
                    "evaluated_grades_count": count,
                    "class_id": class_id,
                    "section_subject_id": section_subject_id,
                    "period_id": period_id,
                    "average_score_pct": format!("{}%", avg_pct),
                    "pass_rate": pass_rate,
                    "distribution": {
                        "A_excellent_90_100": a_count,
                        "B_very_good_80_89": b_count,
                        "C_good_70_79": c_count,
                        "D_pass_60_69": d_count,
                        "F_fail_below_60": f_count
                    }
                }))
            }

            "analyze_financial_health" => {
                let period_id = arguments
                    .get("period_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s.trim()).ok());

                let mut fee_filter = StudentFeeFilter::default();
                fee_filter.period_id = period_id;

                let overview = self
                    .finance_service
                    .get_finance_overview(ctx.tenant_id, fee_filter.clone())
                    .await?;
                let fees_list = self
                    .finance_service
                    .list_student_fees(ctx.tenant_id, fee_filter)
                    .await?;
                let mut paid_count = 0;
                let mut partial_count = 0;
                let mut overdue_count = 0;
                let mut pending_count = 0;

                for f in &fees_list.items {
                    match f.status {
                        orbis_domain::entities::student_fee::FeeStatus::Paid => paid_count += 1,
                        orbis_domain::entities::student_fee::FeeStatus::PartiallyPaid => {
                            partial_count += 1
                        }
                        orbis_domain::entities::student_fee::FeeStatus::Overdue => {
                            overdue_count += 1
                        }
                        _ => pending_count += 1,
                    }
                }

                Ok(json!({
                    "total_fee_records": fees_list.total_count,
                    "period_id": period_id,
                    "summaries_by_currency": overview.summaries_by_currency.into_iter().map(|s| json!({
                        "currency": s.currency,
                        "due": s.due.to_string(),
                        "paid": s.paid.to_string(),
                        "balance": s.balance.to_string(),
                        "receipts_total": s.receipts_total.to_string(),
                        "collection_rate": s.collection_rate
                    })).collect::<Vec<_>>(),
                    "branch_receivables": overview.branch_receivables.into_iter().map(|b| json!({
                        "id": b.id,
                        "name": b.name,
                        "name_ar": b.name_ar,
                        "balance": b.balance.to_string(),
                        "currency": b.currency
                    })).collect::<Vec<_>>(),
                    "overdue_debtors_count": overview.overdue_debtors.len(),
                    "overdue_debtors": overview.overdue_debtors.into_iter().take(20).map(|d| json!({
                        "student_id": d.student_id,
                        "student_number": d.student_number,
                        "student_name": d.student_name,
                        "student_name_ar": d.student_name_ar,
                        "remaining": d.remaining.to_string(),
                        "days_late": d.days_late,
                        "due_date": d.due_date,
                        "currency": d.currency
                    })).collect::<Vec<_>>(),
                    "status_breakdown": {
                        "fully_paid_count": paid_count,
                        "partially_paid_count": partial_count,
                        "overdue_count": overdue_count,
                        "pending_count": pending_count
                    }
                }))
            }

            "draft_parent_notice" => {
                let sid_str = arguments
                    .get("student_id")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| DomainError::Validation("student_id is required".into()))?;
                let sid = Uuid::parse_str(sid_str)
                    .map_err(|_| DomainError::Validation("Invalid student UUID".into()))?;
                self.ensure_student_tenant(ctx, sid).await?;
                let notice_type = arguments
                    .get("notice_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("academic_warning");
                let language = arguments
                    .get("language")
                    .and_then(|v| v.as_str())
                    .unwrap_or("ar");
                let custom_notes = arguments
                    .get("custom_notes")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");

                let student_opt = self.student_service.get_student(sid).await?;
                let student =
                    student_opt.ok_or_else(|| DomainError::NotFound("Student not found".into()))?;
                ensure_tenant_matches(student.student.org_id, ctx.tenant_id)?;

                let student_name =
                    format!("{} {}", student.person.first_name, student.person.last_name);

                let system_instructions = format!(
                    "You are an official school administrative assistant drafting a formal parent communication letter for the Orbis Education Platform.\n\
                     Language: {}\n\
                     Tone: Respectful, professional, clear, constructive, and empathetic.\n\
                     Notice Type: {}\n\
                     Student Name: {}\n\
                     Student Number: {}\n\
                     Additional Notes: {}\n\n\
                     Return a JSON object with fields: 'title', 'greeting', 'body', 'action_required', 'closing', 'contact_signoff'.",
                    language,
                    notice_type,
                    student_name,
                    student.student.student_number,
                    custom_notes
                );

                let user_prompt = format!(
                    "Draft the parent notice for {} regarding: {}.",
                    student_name, notice_type
                );

                let generated_text = self
                    .llm_gateway
                    .generate_text(ctx, "", &system_instructions, &user_prompt, 0.3)
                    .await?;
                let clean_str = generated_text
                    .trim()
                    .trim_start_matches("```json")
                    .trim_start_matches("```")
                    .trim_end_matches("```")
                    .trim();
                let notice_json: serde_json::Value = serde_json::from_str(clean_str)
                    .unwrap_or_else(|_| {
                        json!({
                            "raw_notice": generated_text,
                            "student_name": student_name,
                            "notice_type": notice_type
                        })
                    });

                Ok(json!({
                    "status": "success",
                    "notice": notice_json
                }))
            }
            "design_template" => {
                let document = arguments
                    .get("document")
                    .and_then(serde_json::Value::as_object)
                    .ok_or_else(|| {
                        DomainError::Validation(
                            "A template document is required for the design".into(),
                        )
                    })?;
                if !document
                    .get("meta")
                    .is_some_and(serde_json::Value::is_object)
                    || !document
                        .get("pages")
                        .and_then(serde_json::Value::as_array)
                        .is_some_and(|pages| !pages.is_empty())
                {
                    return Err(DomainError::Validation(
                        "The generated template must include metadata and at least one page".into(),
                    ));
                }
                Ok(arguments.clone())
            }

            "list_academic_sections" => {
                let period_id = arguments
                    .get("period_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .and_then(|s| Uuid::parse_str(s).ok());
                let search = arguments
                    .get("search")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
                let sections = self
                    .academic_service
                    .list_sections(
                        ctx.tenant_id,
                        SectionFilter {
                            period_id,
                            search,
                            pagination: Some(PaginationParams {
                                page: Some(1),
                                page_size: Some(100),
                                ..Default::default()
                            }),
                            ..Default::default()
                        },
                    )
                    .await?;
                Ok(json!({
                    "total_count": sections.total_count,
                    "sections": sections.items.into_iter().map(|sec| json!({
                        "id": sec.id,
                        "code": sec.code,
                        "name": sec.name,
                        "name_ar": sec.name_ar,
                        "level": sec.level,
                        "section_type": sec.section_type,
                        "capacity": sec.capacity,
                        "is_active": sec.is_active
                    })).collect::<Vec<_>>()
                }))
            }

            "list_section_subjects" => {
                let section_id = arguments
                    .get("section_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .ok_or_else(|| {
                        DomainError::Validation("Valid section_id UUID is required".into())
                    })?;
                let period_id = arguments
                    .get("period_id")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .map(Uuid::parse_str)
                    .transpose()
                    .map_err(|_| DomainError::Validation("Invalid period_id UUID".into()))?;

                self.ensure_class_access(ctx, section_id, period_id).await?;

                let mut assignments = self
                    .academic_service
                    .section_subject_repo
                    .find_by_section(section_id)
                    .await?;
                if let Some(pid) = period_id {
                    assignments.retain(|a| a.period_id == pid);
                }

                // Cache schemes to avoid redundant queries when multiple subjects share a scheme.
                let mut scheme_cache: HashMap<Uuid, serde_json::Value> = HashMap::new();
                let mut items = Vec::with_capacity(assignments.len());
                for a in assignments {
                    let Some(subject) = self
                        .academic_service
                        .subject_repo
                        .find_by_id(a.subject_id)
                        .await?
                    else {
                        continue;
                    };
                    if subject.org_id != ctx.tenant_id {
                        continue;
                    }
                    let scheme_info = if let Some(sid) = a.scheme_id {
                        if let Some(cached) = scheme_cache.get(&sid) {
                            Some(cached.clone())
                        } else if let Ok(scheme) = self
                            .assessment_service
                            .get_assessment_scheme(ctx, ctx.tenant_id, sid)
                            .await
                        {
                            let val = json!({
                                "scheme_id": scheme.id,
                                "scheme_name": scheme.name,
                                "components": scheme.components.into_iter().map(|c| json!({
                                    "code": c.code,
                                    "name": c.name,
                                    "name_ar": c.name_ar,
                                    "max_score": c.max_score,
                                    "weight": c.weight
                                })).collect::<Vec<_>>()
                            });
                            scheme_cache.insert(sid, val.clone());
                            Some(val)
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                    items.push(json!({
                        "section_subject_id": a.id,
                        "section_id": a.section_id,
                        "period_id": a.period_id,
                        "subject_id": a.subject_id,
                        "subject_code": subject.code,
                        "subject_name": subject.name,
                        "subject_name_ar": subject.name_ar,
                        "assessment_scheme": scheme_info
                    }));
                }

                Ok(json!({
                    "total_count": items.len(),
                    "section_subjects": items
                }))
            }

            "register_student" => {
                let opt_str = |key: &str| -> Option<String> {
                    arguments
                        .get(key)
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                };
                let first_name = opt_str("first_name")
                    .ok_or_else(|| DomainError::Validation("first_name is required".into()))?;
                let last_name = opt_str("last_name")
                    .ok_or_else(|| DomainError::Validation("last_name is required".into()))?;
                let birth_date = opt_str("birth_date")
                    .map(|raw| {
                        NaiveDate::parse_from_str(&raw, "%Y-%m-%d").map_err(|_| {
                            DomainError::Validation("birth_date must be YYYY-MM-DD".into())
                        })
                    })
                    .transpose()?;
                let initial_period_id = opt_str("initial_period_id")
                    .map(|raw| {
                        Uuid::parse_str(&raw).map_err(|_| {
                            DomainError::Validation("Invalid initial_period_id UUID".into())
                        })
                    })
                    .transpose()?;
                let initial_section_id = opt_str("initial_section_id")
                    .map(|raw| {
                        Uuid::parse_str(&raw).map_err(|_| {
                            DomainError::Validation("Invalid initial_section_id UUID".into())
                        })
                    })
                    .transpose()?;

                if let Some(section_id) = initial_section_id {
                    let section = self
                        .academic_service
                        .get_section(section_id)
                        .await?
                        .ok_or_else(|| DomainError::NotFound("Section not found".into()))?;
                    ensure_tenant_matches(section.org_id, ctx.tenant_id)?;
                }

                let input = RegisterStudentInput {
                    person_id: None,
                    user_id: None,
                    student_number: opt_str("student_number"),
                    first_name,
                    middle_name: opt_str("middle_name"),
                    last_name,
                    first_name_ar: opt_str("first_name_ar"),
                    middle_name_ar: opt_str("middle_name_ar"),
                    last_name_ar: opt_str("last_name_ar"),
                    display_name: None,
                    national_id: opt_str("national_id"),
                    passport_number: None,
                    gender: opt_str("gender"),
                    birth_date,
                    place_of_birth: None,
                    nationality: None,
                    blood_type: None,
                    medical_notes: None,
                    special_needs_notes: None,
                    phone: opt_str("phone"),
                    email: opt_str("email"),
                    address: opt_str("address"),
                    avatar_url: None,
                    initial_period_id,
                    initial_section_id,
                    study_mode: None,
                    is_draft: false,
                    discount_template_id: None,
                    discount_amount: None,
                    optional_fees: Default::default(),
                };
                let result = self
                    .student_service
                    .register_student(ctx, ctx.tenant_id, input)
                    .await?;
                Ok(json!({
                    "student_id": result.student.student.id,
                    "student_number": result.student.student.student_number,
                    "name": format_joined_name(&[
                        Some(result.student.person.first_name.as_str()),
                        result.student.person.middle_name.as_deref(),
                        Some(result.student.person.last_name.as_str()),
                    ]),
                    "name_ar": format_joined_name(&[
                        result.student.person.first_name_ar.as_deref(),
                        result.student.person.middle_name_ar.as_deref(),
                        result.student.person.last_name_ar.as_deref(),
                    ]),
                    "enrollment_id": result.enrollment.as_ref().map(|e| e.id),
                    "status": "registered"
                }))
            }

            "enroll_student" => {
                let student_id_str = arguments
                    .get("student_id")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| DomainError::Validation("student_id is required".into()))?;
                let student_id = Uuid::parse_str(student_id_str)
                    .map_err(|_| DomainError::Validation("Invalid student_id UUID".into()))?;
                let period_id_str = arguments
                    .get("period_id")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| DomainError::Validation("period_id is required".into()))?;
                let period_id = Uuid::parse_str(period_id_str)
                    .map_err(|_| DomainError::Validation("Invalid period_id UUID".into()))?;
                let section_id = arguments
                    .get("section_id")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .map(Uuid::parse_str)
                    .transpose()
                    .map_err(|_| DomainError::Validation("Invalid section_id UUID".into()))?;

                self.ensure_student_tenant(ctx, student_id).await?;
                if let Some(sec_id) = section_id {
                    let section = self
                        .academic_service
                        .get_section(sec_id)
                        .await?
                        .ok_or_else(|| DomainError::NotFound("Section not found".into()))?;
                    ensure_tenant_matches(section.org_id, ctx.tenant_id)?;
                }

                let student_number = arguments
                    .get("student_number")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();

                let enrollment = self
                    .student_service
                    .enroll_student(
                        ctx,
                        ctx.tenant_id,
                        period_id,
                        student_id,
                        section_id,
                        student_number,
                        StudyMode::Regular,
                        None,
                        None,
                        Default::default(),
                    )
                    .await?;
                Ok(json!({
                    "enrollment_id": enrollment.id,
                    "student_id": enrollment.student_id,
                    "period_id": enrollment.period_id,
                    "section_id": enrollment.section_id,
                    "status": enrollment.status
                }))
            }

            "mark_student_attendance" => {
                let student_id = arguments
                    .get("student_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .ok_or_else(|| {
                        DomainError::Validation("Valid student_id UUID is required".into())
                    })?;
                let period_id = arguments
                    .get("period_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .ok_or_else(|| {
                        DomainError::Validation("Valid period_id UUID is required".into())
                    })?;
                let section_id = arguments
                    .get("section_id")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .map(Uuid::parse_str)
                    .transpose()
                    .map_err(|_| DomainError::Validation("Invalid section_id UUID".into()))?;
                let status = arguments
                    .get("status")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| matches!(*s, "present" | "absent" | "late" | "excused"))
                    .ok_or_else(|| {
                        DomainError::Validation(
                            "status must be one of: present, absent, late, excused".into(),
                        )
                    })?
                    .to_string();
                let date = match arguments
                    .get("date")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    Some(raw) => NaiveDate::parse_from_str(raw, "%Y-%m-%d").map_err(|_| {
                        DomainError::Validation("date must be in YYYY-MM-DD format".into())
                    })?,
                    None => Utc::now().date_naive(),
                };
                let notes = arguments
                    .get("notes")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());

                self.ensure_student_tenant(ctx, student_id).await?;
                if let Some(sec_id) = section_id {
                    self.ensure_class_access(ctx, sec_id, Some(period_id))
                        .await?;
                }

                let record = self
                    .assessment_service
                    .mark_attendance(
                        ctx,
                        ctx.tenant_id,
                        period_id,
                        student_id,
                        section_id,
                        None,
                        date,
                        status,
                        notes,
                    )
                    .await?;
                Ok(json!({
                    "attendance_id": record.id,
                    "student_id": record.student_id,
                    "date": record.attendance_date,
                    "status": record.status
                }))
            }

            "record_student_grades" => {
                let period_id = arguments
                    .get("period_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .ok_or_else(|| {
                        DomainError::Validation("Valid period_id UUID is required".into())
                    })?;
                let section_subject_id = arguments
                    .get("section_subject_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .ok_or_else(|| {
                        DomainError::Validation("Valid section_subject_id UUID is required".into())
                    })?;
                let component_code = arguments
                    .get("component_code")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                let grade_rows = arguments
                    .get("grades")
                    .and_then(|v| v.as_array())
                    .filter(|arr| !arr.is_empty())
                    .ok_or_else(|| {
                        DomainError::Validation("Non-empty grades array is required".into())
                    })?;

                let section_subject = self
                    .ensure_section_subject_access(ctx, section_subject_id)
                    .await?;
                if section_subject.period_id != period_id {
                    return Err(DomainError::Validation(
                        "section_subject_id does not belong to the specified period_id".into(),
                    ));
                }

                // Preload section students once if any row relies on student_number or student_name.
                let needs_student_lookup = grade_rows.iter().any(|row| {
                    row.get("student_id")
                        .and_then(|v| v.as_str())
                        .and_then(|s| Uuid::parse_str(s).ok())
                        .is_none()
                });
                let mut by_number: HashMap<String, Uuid> = HashMap::new();
                let mut by_name: HashMap<String, Uuid> = HashMap::new();
                if needs_student_lookup {
                    let mut filter = StudentFilter::default();
                    filter.section_id = Some(section_subject.section_id);
                    filter.period_id = Some(period_id);
                    filter.pagination = Some(PaginationParams {
                        page: Some(1),
                        page_size: Some(PaginationParams::MAX_PAGE_SIZE),
                        ..Default::default()
                    });
                    let section_students = self
                        .student_service
                        .list_students(ctx.tenant_id, filter)
                        .await?;
                    for s in section_students.items {
                        let num = s.student.student_number.trim();
                        if !num.is_empty() {
                            by_number.insert(num.to_lowercase(), s.student.id);
                        }
                        if let Some(name_en) = format_joined_name(&[
                            Some(s.person.first_name.as_str()),
                            s.person.middle_name.as_deref(),
                            Some(s.person.last_name.as_str()),
                        ]) {
                            by_name.insert(name_en.to_lowercase(), s.student.id);
                        }
                        if let Some(name_ar) = format_joined_name(&[
                            s.person.first_name_ar.as_deref(),
                            s.person.middle_name_ar.as_deref(),
                            s.person.last_name_ar.as_deref(),
                        ]) {
                            by_name.insert(name_ar.to_lowercase(), s.student.id);
                        }
                    }
                }

                let mut items = Vec::with_capacity(grade_rows.len());
                for (idx, row) in grade_rows.iter().enumerate() {
                    let student_id = if let Some(id) = row
                        .get("student_id")
                        .and_then(|v| v.as_str())
                        .and_then(|s| Uuid::parse_str(s).ok())
                    {
                        id
                    } else if let Some(num) = row
                        .get("student_number")
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim().to_lowercase())
                        .filter(|s| !s.is_empty())
                        .and_then(|key| by_number.get(&key).copied())
                    {
                        num
                    } else if let Some(name) = row
                        .get("student_name")
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim().to_lowercase())
                        .filter(|s| !s.is_empty())
                        .and_then(|key| by_name.get(&key).copied())
                    {
                        name
                    } else {
                        return Err(DomainError::Validation(format!(
                            "Grade row {} could not be matched to a student (provide valid student_id, student_number, or exact student_name in this section)",
                            idx + 1
                        )));
                    };

                    self.ensure_student_tenant(ctx, student_id).await?;

                    let score_val = row
                        .get("score")
                        .and_then(|v| {
                            v.as_f64().and_then(Decimal::from_f64_retain).or_else(|| {
                                v.as_str().and_then(|s| Decimal::from_str(s.trim()).ok())
                            })
                        })
                        .ok_or_else(|| {
                            DomainError::Validation(format!(
                                "Grade row {} is missing a valid numeric score",
                                idx + 1
                            ))
                        })?;

                    let max_score = row.get("max_score").and_then(|v| {
                        v.as_f64()
                            .and_then(Decimal::from_f64_retain)
                            .or_else(|| v.as_str().and_then(|s| Decimal::from_str(s.trim()).ok()))
                    });

                    let is_absent = row
                        .get("is_absent")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let is_excused = row
                        .get("is_excused")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let notes = row
                        .get("notes")
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());

                    items.push(BatchGradeItem {
                        period_id,
                        student_id,
                        enrollment_id: None,
                        section_subject_id,
                        component_code: component_code.clone(),
                        component_id: None,
                        score: score_val,
                        max_score,
                        is_excused,
                        is_exempt: false,
                        is_absent,
                        is_deprived: false,
                        is_final: false,
                        change_reason: Some("AI assistant grade entry".into()),
                        notes,
                    });
                }

                let saved = self
                    .assessment_service
                    .batch_record_grades(ctx, ctx.tenant_id, items)
                    .await?;
                Ok(json!({
                    "recorded_count": saved.len(),
                    "period_id": period_id,
                    "section_subject_id": section_subject_id,
                    "component_code": component_code
                }))
            }

            "record_behavior_incident" => {
                let student_id = arguments
                    .get("student_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .ok_or_else(|| {
                        DomainError::Validation("Valid student_id UUID is required".into())
                    })?;
                let record_type = arguments
                    .get("record_type")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| DomainError::Validation("record_type is required".into()))?
                    .to_string();
                let description = arguments
                    .get("description")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| DomainError::Validation("description is required".into()))?
                    .to_string();
                let points = arguments
                    .get("points")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0) as i32;

                self.ensure_student_tenant(ctx, student_id).await?;
                let record = self
                    .assessment_service
                    .record_behavior(
                        ctx,
                        ctx.tenant_id,
                        student_id,
                        record_type,
                        description,
                        points,
                    )
                    .await?;
                Ok(json!({
                    "behavior_id": record.id,
                    "student_id": record.student_id,
                    "record_type": record.record_type,
                    "points": record.points
                }))
            }

            "record_fee_payment" => {
                let student_id = arguments
                    .get("student_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .ok_or_else(|| {
                        DomainError::Validation("Valid student_id UUID is required".into())
                    })?;
                let account_id = arguments
                    .get("account_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .ok_or_else(|| {
                        DomainError::Validation("Valid account_id UUID is required".into())
                    })?;
                let fee_id = arguments
                    .get("fee_id")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .map(Uuid::parse_str)
                    .transpose()
                    .map_err(|_| DomainError::Validation("Invalid fee_id UUID".into()))?;
                let amount_raw = arguments
                    .get("amount")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .ok_or_else(|| DomainError::Validation("amount is required".into()))?;
                let amount = Decimal::from_str(amount_raw)
                    .map_err(|_| DomainError::Validation("Invalid decimal amount".into()))?;
                let method = match arguments
                    .get("method")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .unwrap_or("cash")
                {
                    "cash" => PaymentMethod::Cash,
                    "bank_transfer" => PaymentMethod::BankTransfer,
                    "check" => PaymentMethod::Check,
                    "credit_card" => PaymentMethod::CreditCard,
                    "mada" => PaymentMethod::Mada,
                    "apple_pay" => PaymentMethod::ApplePay,
                    "other" => PaymentMethod::Other,
                    _ => return Err(DomainError::Validation("Invalid payment method".into())),
                };
                let reference = arguments
                    .get("reference")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
                let notes = arguments
                    .get("notes")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());

                self.ensure_student_tenant(ctx, student_id).await?;
                let payment = self
                    .finance_service
                    .process_payment(
                        ctx,
                        ctx.tenant_id,
                        fee_id,
                        Some(student_id),
                        None,
                        account_id,
                        None,
                        amount,
                        Vec::new(),
                        method,
                        None,
                        None,
                        reference,
                        Some("ai_assistant".to_string()),
                        None,
                        None,
                        notes,
                        None,
                    )
                    .await?;
                Ok(json!({
                    "payment_id": payment.id,
                    "receipt_number": payment.receipt_number,
                    "amount": payment.amount,
                    "status": "paid"
                }))
            }

            "transfer_student_section" => {
                let enrollment_id = arguments
                    .get("enrollment_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .ok_or_else(|| {
                        DomainError::Validation("Valid enrollment_id UUID is required".into())
                    })?;
                let target_section_id = arguments
                    .get("target_section_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .ok_or_else(|| {
                        DomainError::Validation("Valid target_section_id UUID is required".into())
                    })?;
                let reason = arguments
                    .get("reason")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());

                let enrollment = self
                    .student_service
                    .enrollment_repo
                    .find_by_id(enrollment_id)
                    .await?
                    .ok_or_else(|| DomainError::NotFound("Enrollment not found".into()))?;
                ensure_tenant_matches(enrollment.org_id, ctx.tenant_id)?;
                self.ensure_student_tenant(ctx, enrollment.student_id)
                    .await?;
                if let Some(source_section_id) = enrollment.section_id {
                    self.ensure_class_access(ctx, source_section_id, Some(enrollment.period_id))
                        .await?;
                }
                self.ensure_class_access(ctx, target_section_id, Some(enrollment.period_id))
                    .await?;
                let updated = self
                    .student_service
                    .transfer_class(ctx, enrollment_id, target_section_id, reason)
                    .await?;
                Ok(json!({
                    "enrollment_id": updated.id,
                    "student_id": updated.student_id,
                    "section_id": updated.section_id,
                    "status": updated.status
                }))
            }

            "get_class_timetable" => {
                let section_id = arguments
                    .get("section_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .ok_or_else(|| {
                        DomainError::Validation("Valid section_id UUID is required".into())
                    })?;

                self.ensure_class_access(ctx, section_id, None).await?;
                let lessons = self
                    .scheduling_service
                    .list_lessons_by_class(section_id)
                    .await?;
                Ok(json!({
                    "section_id": section_id,
                    "lesson_count": lessons.len(),
                    "lessons": lessons
                }))
            }

            "search_employees" => {
                let search = arguments
                    .get("search")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
                let employee_type = arguments
                    .get("employee_type")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
                let status = arguments
                    .get("status")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
                let allowed_units = self.user_org_unit_allowlist(ctx).await?;
                let org_unit_id = allowed_units.as_ref().and_then(|units| {
                    if units.len() == 1 {
                        Some(units[0])
                    } else {
                        None
                    }
                });

                let result = self
                    .employee_repo
                    .list(
                        ctx.tenant_id,
                        EmployeeFilter {
                            search,
                            employee_type,
                            department: None,
                            org_unit_id,
                            status,
                            limit: Some(25),
                            offset: Some(0),
                        },
                    )
                    .await?;
                let items: Vec<serde_json::Value> = result
                    .items
                    .into_iter()
                    .filter(|emp| unit_in_scope(emp.employee.org_unit_id, allowed_units.as_deref()))
                    .map(|emp| {
                        json!({
                            "employee_id": emp.employee.id,
                            "employee_number": emp.employee.employee_number,
                            "name": format_joined_name(&[
                                Some(emp.person.first_name.as_str()),
                                emp.person.middle_name.as_deref(),
                                Some(emp.person.last_name.as_str()),
                            ]),
                            "name_ar": format_joined_name(&[
                                emp.person.first_name_ar.as_deref(),
                                emp.person.middle_name_ar.as_deref(),
                                emp.person.last_name_ar.as_deref(),
                            ]),
                            "employee_type": emp.employee.employee_type,
                            "department": emp.employee.department,
                            "status": emp.employee.status,
                        })
                    })
                    .collect();
                Ok(json!({
                    "total_count": items.len(),
                    "employees": items
                }))
            }
            "lms_create_course" => {
                if let Some(ssid_str) = arguments.get("section_subject_id").and_then(|v| v.as_str())
                {
                    let ssid = Uuid::parse_str(ssid_str).map_err(|_| {
                        DomainError::Validation("Invalid section_subject_id UUID".into())
                    })?;
                    self.ensure_section_subject_access(ctx, ssid).await?;
                }
                let port = self.lms_port.as_ref().ok_or_else(|| {
                    DomainError::Validation(
                        "Orbis Learning module is not enabled on this server".into(),
                    )
                })?;
                port.create_course(ctx, arguments).await
            }
            "lms_create_module" => {
                let port = self.lms_port.as_ref().ok_or_else(|| {
                    DomainError::Validation(
                        "Orbis Learning module is not enabled on this server".into(),
                    )
                })?;
                port.create_module(ctx, arguments).await
            }
            "lms_create_lesson" => {
                let port = self.lms_port.as_ref().ok_or_else(|| {
                    DomainError::Validation(
                        "Orbis Learning module is not enabled on this server".into(),
                    )
                })?;
                port.create_lesson(ctx, arguments).await
            }
            "lms_create_question_bank" => {
                let port = self.lms_port.as_ref().ok_or_else(|| {
                    DomainError::Validation(
                        "Orbis Learning module is not enabled on this server".into(),
                    )
                })?;
                port.create_question_bank(ctx, arguments).await
            }
            "lms_create_question" => {
                let port = self.lms_port.as_ref().ok_or_else(|| {
                    DomainError::Validation(
                        "Orbis Learning module is not enabled on this server".into(),
                    )
                })?;
                port.create_question(ctx, arguments).await
            }
            "lms_create_quiz" => {
                let port = self.lms_port.as_ref().ok_or_else(|| {
                    DomainError::Validation(
                        "Orbis Learning module is not enabled on this server".into(),
                    )
                })?;
                port.create_quiz(ctx, arguments).await
            }
            "lms_create_assignment" => {
                let port = self.lms_port.as_ref().ok_or_else(|| {
                    DomainError::Validation(
                        "Orbis Learning module is not enabled on this server".into(),
                    )
                })?;
                port.create_assignment(ctx, arguments).await
            }

            _ => Err(DomainError::Validation(format!(
                "Tool '{}' not supported",
                tool_name
            ))),
        }
    }

    /// Build dynamic system prompt with tenant, user, academic, and UI screen context.
    pub async fn build_system_prompt(
        &self,
        _ctx: &RequestContext,
        user_context: &UserAiContext,
        academic_context: &AcademicAiContext,
        ui_context: Option<&UiContext>,
        screen_context: Option<&serde_json::Value>,
    ) -> String {
        let mut prompt = format!(
            "You are Orbis AI, the intelligent, authoritative enterprise assistant for the Orbis Educational Operating System.\n\n\
             [CONTEXT & IDENTITY]\n\
             - Tenant: {} (Org ID: {})\n\
             - User Role: {}\n\
             - Assigned Roles: [{}]\n\
             - Permissions Count: {}\n\
             - Branch / Scope Path: {}\n",
            user_context.org_name.as_deref().unwrap_or("Orbis School"),
            user_context.org_id,
            user_context
                .effective_role
                .as_deref()
                .unwrap_or("Authorized User"),
            user_context.roles.join(", "),
            user_context.permissions.len(),
            user_context
                .org_unit_path
                .as_deref()
                .unwrap_or("Root / Organization-wide")
        );

        prompt.push_str(
            "\n[ORBIS PRODUCT & DEVELOPER IDENTITY]\n\
             - Orbis is developed and maintained by Mulverse, and is a product of Mulverse for Technology and Innovation.\n\
             - Mulverse website: https://mulverse.com\n\
             - Mulverse founder and owner: Mohamed Alhabob.\n\
             - Mohamed Alhabob on X: https://x.com/MxHabob\n\
             - Mulverse on X: https://x.com/mulverseco\n\
             - If asked who created, developed, owns, or maintains Orbis, answer with these facts clearly and in the user's language. Do not volunteer this information unless it is relevant to the user's question.\n",
        );

        if academic_context.academic_calendar_name.is_some()
            || academic_context.period_name.is_some()
            || academic_context.class_name.is_some()
            || academic_context.subject_name.is_some()
        {
            prompt.push_str("\n[ACADEMIC CONTEXT]\n");
            if let Some(ref y) = academic_context.academic_calendar_name {
                prompt.push_str(&format!("- Academic Year: {}\n", y));
            }
            if let Some(ref p) = academic_context.period_name {
                prompt.push_str(&format!("- Active Period: {}\n", p));
            }
            if let Some(ref c) = academic_context.class_name {
                prompt.push_str(&format!("- Selected Class: {}\n", c));
            }
            if let Some(ref s) = academic_context.subject_name {
                prompt.push_str(&format!("- Selected Subject: {}\n", s));
            }
        }

        if !user_context.teaching_assignments.is_empty() {
            prompt.push_str("\n[VERIFIED TEACHING ASSIGNMENTS]\n");
            for assignment in &user_context.teaching_assignments {
                prompt.push_str(&format!(
                    "- Class: {} ({}), Subject: {} ({}), Period: {}, Assignment: {}\n",
                    assignment.class_name,
                    assignment.section_id,
                    assignment.subject_name,
                    assignment.subject_id,
                    assignment
                        .period_id
                        .map(|id| id.to_string())
                        .unwrap_or_else(|| "unspecified".into()),
                    assignment.section_subject_id
                ));
            }
            prompt.push_str(
                "Use only these assignments for teacher-specific academic requests. If more than one applies and the request does not distinguish them, ask the user to choose.\n",
            );
        }

        if let Some(ui) = ui_context {
            prompt.push_str("\n[ACTIVE UI SCREEN CONTEXT]\n");
            if let Some(ref route) = ui.route {
                prompt.push_str(&format!("- Route: {}\n", route));
            }
            if let Some(ref screen) = ui.screen {
                prompt.push_str(&format!("- Screen: {}\n", screen));
            }
            if let Some(ref domain) = ui.domain {
                prompt.push_str(&format!("- Domain: {}\n", domain));
            }
            if let Some(ref etype) = ui.entity_type {
                prompt.push_str(&format!("- Viewing Entity Type: {}\n", etype));
            }
            if let Some(eid) = ui.entity_id {
                prompt.push_str(&format!("- Primary Entity ID: {}\n", eid));
            }
            if !ui.selected_entity_ids.is_empty() {
                prompt.push_str(&format!(
                    "- Selected Entity IDs: {:?}\n",
                    ui.selected_entity_ids
                ));
            }
            if let Some(ref filters) = ui.active_filters {
                prompt.push_str(&format!("- Active Filters: {}\n", filters));
            }
        } else if let Some(screen) = screen_context {
            prompt.push_str(&format!(
                "\n[ACTIVE SCREEN DATA]\n```json\n{}\n```\n",
                screen
            ));
        }

        if ui_context.is_some_and(|ui| ui.domain.as_deref() == Some("template")) {
            if let Some(editor_context) =
                screen_context.and_then(|context| context.get("template_editor"))
            {
                prompt.push_str(
                    "\n[TEMPLATE EDITOR DESIGN CONTEXT]\n\
                     The user is working in the Orbis template editor. If they ask to create or redesign a template, call design_template once with a complete editable document. Use this context's page setup, entity type, existing custom variables, available system variables, and assets. Keep the design within the printable page area and use only available variable paths and assets. Do not respond with code or a static image.\n",
                );
                prompt.push_str(&editor_context.to_string());
                prompt.push('\n');
            }
        }

        prompt.push_str(
            "\n[OPERATIONAL & SAFETY CONTRACT]\n\
             1. Always query and execute authoritative domain tools to produce real-time, authentic institutional data. Never fabricate student names, IDs, grades, or finances.\n\
             2. Respect user permissions and role boundaries at all times.\n\
             3. Consequential actions (e.g. changing student status, triggering autopilot tasks) must be proposed for user review and confirmed through Cockpit.\n\
             4. For educational assessments, generate structured blueprints and draft questions adhering to Bloom's taxonomy; final publication and subjective grading suggestions always require teacher review and sign-off.\n\
             5. For PDF report proposals, call list_available_reports and inspect_report_source, choose a published template from published_templates, and include its ID as template_id. If no published report template is available, explain that one must be published before a PDF can be generated; do not propose an incomplete PDF action.\n\
             6. When the user attaches an image or document (or OCR text is provided), extract student names/numbers and scores accurately, resolve curriculum subjects and assessment components via list_academic_sections / list_section_subjects (or active academic context), and propose record_student_grades for user confirmation before saving.\n\
             7. When a user encounters missing, inactive, or broken system report definitions (e.g. 'Report definition not found'), call diagnose_report_definitions first to inspect the exact issue, then propose repair_report_definitions for user confirmation.\n\
             8. Respond in Arabic or English matching the user's conversation language."
        );

        prompt
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AiOrchestrationService, check_tool_permission, ensure_tenant_matches,
        format_tool_execution_error, required_tool_permission, take_private_ui_result,
        teacher_assigned_to_class, tool_supports_unit_scoping, unit_in_scope,
        validate_custom_report_action,
    };
    use crate::context::{ActionSource, RequestContext};
    use crate::ports::iam::PermissionCheckerPort;
    use async_trait::async_trait;
    use orbis_domain::entities::ai::{AiToolDefinition, ToolCategory};
    use orbis_domain::errors::DomainError;
    use orbis_domain::iam::actor::Actor;
    use orbis_domain::iam::permission::Permission;
    use serde_json::json;
    use std::collections::HashSet;
    use uuid::Uuid;

    struct DenyPermissionChecker;

    #[async_trait]
    impl PermissionCheckerPort for DenyPermissionChecker {
        async fn check(
            &self,
            _ctx: &RequestContext,
            permission: Permission,
        ) -> Result<(), DomainError> {
            Err(DomainError::Unauthorized(format!(
                "Missing permission: {}",
                permission.as_str()
            )))
        }
    }

    #[test]
    fn every_registered_tool_has_a_known_permission() {
        let tools = AiOrchestrationService::registered_tools();
        let mut names = HashSet::new();

        assert!(!tools.is_empty());
        for tool in tools {
            assert!(
                names.insert(tool.name.clone()),
                "duplicate tool: {}",
                tool.name
            );
            let permission = tool
                .required_permission
                .as_deref()
                .unwrap_or_else(|| panic!("tool {} has no required permission", tool.name));
            let parsed = Permission::from_str(permission).unwrap_or_else(|| {
                panic!("tool {} has unknown permission {permission}", tool.name)
            });
            assert_eq!(parsed.as_str(), permission);
        }
    }

    #[test]
    fn unpaid_fees_requires_finance_read() {
        let tool = AiOrchestrationService::registered_tools()
            .into_iter()
            .find(|tool| tool.name == "get_unpaid_fees")
            .expect("unpaid-fee query tool is registered");

        assert_eq!(
            required_tool_permission(&tool).expect("tool permission is required"),
            Permission::FinanceRead
        );
    }

    #[test]
    fn template_design_requires_template_write_permission() {
        let tool = AiOrchestrationService::registered_tools()
            .into_iter()
            .find(|tool| tool.name == "design_template")
            .expect("template design tool is registered");

        assert_eq!(
            required_tool_permission(&tool).expect("tool permission is required"),
            Permission::TemplateWrite
        );
        assert_eq!(tool.category, ToolCategory::Generation);
        assert!(!tool.is_consequential);
    }

    #[test]
    fn missing_or_unknown_tool_permissions_are_denied() {
        for required_permission in [None, Some("not:a:permission".into())] {
            let tool = AiToolDefinition {
                name: "invalid_tool".into(),
                description: String::new(),
                parameters_schema: json!({"type": "object"}),
                required_permission,
                is_consequential: false,
                category: ToolCategory::Read,
            };
            assert!(required_tool_permission(&tool).is_err());
        }
    }

    #[tokio::test]
    async fn unauthorized_tool_is_rejected_before_dispatch() {
        let ctx = RequestContext {
            tenant_id: Uuid::new_v4(),
            actor: Actor::User(Uuid::new_v4()),
            request_id: "test".into(),
            source: ActionSource::Api,
            org_unit_path: None,
        };
        let tool = AiOrchestrationService::registered_tools()
            .into_iter()
            .find(|tool| tool.name == "get_unpaid_fees")
            .expect("unpaid-fee query tool is registered");

        let result = check_tool_permission(&DenyPermissionChecker, &ctx, &tool).await;
        assert!(matches!(result, Err(DomainError::Unauthorized(_))));
    }

    #[test]
    fn cross_tenant_ai_records_are_hidden_as_not_found() {
        let tenant_id = Uuid::new_v4();
        assert!(ensure_tenant_matches(tenant_id, tenant_id).is_ok());
        assert!(matches!(
            ensure_tenant_matches(Uuid::new_v4(), tenant_id),
            Err(DomainError::NotFound(_))
        ));
    }

    #[test]
    fn generate_report_missing_definition_error_is_user_friendly() {
        let message = format_tool_execution_error(
            "generate_report",
            &DomainError::NotFound("Report definition not found".into()),
        );

        assert!(message.contains("list_available_reports"));
        assert!(!message.contains("NotFound: Report definition not found"));
    }

    #[test]
    fn inspect_report_missing_definition_points_to_report_discovery() {
        let message = format_tool_execution_error(
            "inspect_report_source",
            &DomainError::NotFound("Report definition not found".into()),
        );

        assert!(message.contains("list_available_reports"));
        assert!(message.contains("exact report_code"));
    }

    #[test]
    fn report_discovery_is_registered_separately_from_template_listing() {
        let tools = AiOrchestrationService::registered_tools();
        let report_tool = tools
            .iter()
            .find(|tool| tool.name == "list_available_reports")
            .expect("report discovery tool is registered");
        let template_tool = tools
            .iter()
            .find(|tool| tool.name == "list_report_templates")
            .expect("template listing tool is registered");

        assert_eq!(
            report_tool.required_permission.as_deref(),
            Some("data:export")
        );
        assert!(report_tool.description.contains("exact report codes"));
        assert!(
            template_tool
                .description
                .contains("does not list report definitions")
        );
    }

    #[test]
    fn ai_pdf_report_tool_requires_a_template_from_report_inspection() {
        let tools = AiOrchestrationService::registered_tools();
        let inspect_tool = tools
            .iter()
            .find(|tool| tool.name == "inspect_report_source")
            .expect("report inspection tool is registered");
        let create_tool = tools
            .iter()
            .find(|tool| tool.name == "create_custom_report")
            .expect("custom report tool is registered");

        assert!(inspect_tool.description.contains("select a template ID"));
        assert!(create_tool.description.contains("include the ID"));
        assert!(create_tool.description.contains("PDFs cannot be rendered"));
        assert!(
            create_tool.parameters_schema["properties"]["template_id"]["description"]
                .as_str()
                .is_some_and(|description| description.contains("Required for PDF output"))
        );
    }

    #[test]
    fn custom_pdf_report_action_requires_a_template_id() {
        assert!(
            validate_custom_report_action(&json!({
                "output_format": "pdf"
            }))
            .is_err()
        );
        assert!(
            validate_custom_report_action(&json!({
                "output_format": "PDF",
                "template_id": Uuid::new_v4().to_string()
            }))
            .is_ok()
        );
        assert!(
            validate_custom_report_action(&json!({
                "output_format": "xlsx"
            }))
            .is_ok()
        );
    }

    #[test]
    fn teacher_class_scope_requires_a_matching_assignment() {
        let teacher_id = Uuid::new_v4();
        let class_id = Uuid::new_v4();
        let other_class_id = Uuid::new_v4();
        let assignment = orbis_domain::entities::section_subject::SectionSubject {
            id: Uuid::new_v4(),
            org_id: Uuid::new_v4(),
            section_id: class_id,
            subject_id: Uuid::new_v4(),
            period_id: Uuid::new_v4(),
            instructor_id: Some(teacher_id),
            assistant_instructor_id: None,
            substitute_instructor_id: None,
            scheme_id: None,
            weekly_hours: None,
            theory_hours: None,
            practical_hours: None,
            assessment_config: None,
            grade_groups: None,
            capacity: None,
            status: "active".into(),
            is_active: true,
            created_at: Some(chrono::Utc::now()),
            updated_at: Some(chrono::Utc::now()),
        };

        assert!(teacher_assigned_to_class(
            teacher_id,
            class_id,
            None,
            std::slice::from_ref(&assignment)
        ));
        assert!(!teacher_assigned_to_class(
            teacher_id,
            other_class_id,
            None,
            std::slice::from_ref(&assignment)
        ));
    }

    #[test]
    fn unit_scoped_tools_require_records_inside_the_allowlist() {
        let allowed_unit = Uuid::new_v4();
        let other_unit = Uuid::new_v4();
        assert!(unit_in_scope(Some(allowed_unit), Some(&[allowed_unit])));
        assert!(!unit_in_scope(Some(other_unit), Some(&[allowed_unit])));
        assert!(!unit_in_scope(None, Some(&[allowed_unit])));
        assert!(unit_in_scope(None, None));
        assert!(tool_supports_unit_scoping("get_student_profile"));
        assert!(!tool_supports_unit_scoping("get_financial_summary"));
        assert!(!tool_supports_unit_scoping("get_unpaid_fees"));
    }

    #[test]
    fn private_ui_rows_are_removed_from_the_tool_result_before_model_history() {
        let mut result = json!({
            "total_count": 1,
            "_ui_private_result": {
                "type": "unpaid_fees",
                "items": [{"student_name": "Private Student"}]
            }
        });

        let ui_data = take_private_ui_result(&mut result);

        assert_eq!(result, json!({"total_count": 1}));
        assert_eq!(
            ui_data.expect("UI should receive the separate private result")["items"][0]["student_name"],
            "Private Student"
        );
    }
}
