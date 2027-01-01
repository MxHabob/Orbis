//! Orbis Server — Axum router with full OpenAPI documentation.

pub mod api;
#[cfg(feature = "learning")]
pub mod lms_ai_adapter;
pub mod state;

/// Build the compile-time registry of Orbis modules enabled via Cargo features.
pub fn compiled_module_registry() -> orbis_entitlements::ModuleRegistry {
    #[allow(unused_mut)]
    let mut registry = orbis_entitlements::ModuleRegistry::new();

    #[cfg(feature = "autopilot")]
    registry.register(orbis_entitlements::ModuleDescriptor {
        id: orbis_entitlements::ModuleId::Autopilot,
        display_name: "Orbis Autopilot",
        route_prefix: "/api/v1/autopilot",
        mandatory: false,
    });

    #[cfg(feature = "learning")]
    registry.register(orbis_learning::descriptor());

    #[cfg(feature = "live")]
    registry.register(orbis_live::descriptor());

    registry
}

use axum::{
    Router,
    body::Body,
    extract::{FromRequestParts, MatchedPath, State},
    http::Request,
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use sea_orm::ConnectionTrait;
use std::{
    sync::OnceLock,
    time::{Duration, Instant},
};
use utoipa::OpenApi;

use api::{
    academic_routes, ai_routes, assessment_routes, autopilot_routes, bootstrap_routes,
    calendar_routes, document_routes, employee_routes, entitlement_routes, exam_routes,
    finance_routes, folder_routes, group_routes, iam_routes, integration_routes,
    ministry_sync_routes, mulverse_routes, notification_routes, onboarding_routes, org_routes,
    override_routes, person_routes, progression_routes, report_routes, scheduling_routes,
    storage_routes, student_routes,
};

// ── OpenAPI Spec ────────────────────────────────────────────────

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Orbis API",
        version = "1.0.0",
        description = "Orbis Education Platform — Unified REST API",
    ),
    tags(
        (name = "Auth", description = "Authentication & session management"),
        (name = "IAM", description = "Users, roles, permissions"),
        (name = "Organization", description = "Organization CRUD, settings, dashboard"),
        (name = "OrgUnits", description = "Organizational units / branches"),
        (name = "Calendar", description = "Academic years, periods, templates"),
        (name = "Academic", description = "Subjects, classes, class-subject assignments"),
        (name = "Student", description = "Enrollments, guardians"),
        (name = "Override", description = "Academic & Financial override requests and approval workflow"),
        (name = "Scheduling", description = "Rooms, time slots, scheduled lessons"),
        (name = "Assessment", description = "Assessment schemes, grades, attendance"),
        (name = "Exam", description = "Exam sessions, schedules, seating, proctors"),
        (name = "Finance", description = "Accounts, fee templates, student fees, payments"),
        (name = "Document", description = "Document management"),
        (name = "Storage", description = "Physical file storage, upload, download, presigned URLs, archive"),
        (name = "Folder", description = "Hierarchical folders, student folders, and AI curriculum knowledge base"),
        (name = "Integration", description = "Third-party app integrations"),
        (name = "Notification", description = "Notification center, preferences, and unread counts"),
        (name = "Report", description = "Report definitions, templates, generation"),
        (name = "Autopilot", description = "Autonomous lifecycle, finance & reporting automation engine"),
        (name = "Bootstrap", description = "First-time organization initialization"),
        (name = "Onboarding", description = "Post-bootstrap institution configuration & readiness DAG"),
        (name = "Learning", description = "Orbis Learning LMS endpoints"),
        (name = "Live", description = "Orbis Live virtual classroom endpoints"),
    ),
    paths(
        // Auth & MFA & Devices
        api::iam_routes::login,
        api::iam_routes::get_session,
        api::iam_routes::refresh_session,
        api::iam_routes::heartbeat_session,
        api::iam_routes::logout_session,
        api::iam_routes::list_sessions,
        api::iam_routes::revoke_session,
        api::iam_routes::revoke_other_sessions,
        api::iam_routes::mfa_enroll,
        api::iam_routes::mfa_verify_enrollment,
        api::iam_routes::mfa_challenge,
        api::iam_routes::list_public_identity_providers,
        api::iam_routes::list_my_identities,
        api::iam_routes::unlink_my_identity,
        api::iam_routes::authorize_identity_provider,
        api::iam_routes::link_identity_provider,
        api::iam_routes::login_identity_provider,
        api::iam_routes::google_link,
        api::iam_routes::google_login,
        api::iam_routes::list_devices,
        api::iam_routes::revoke_device,
        api::iam_routes::register_user,
        api::iam_routes::provision_user,
        api::iam_routes::list_users,
        api::iam_routes::get_user,
        api::iam_routes::update_user,
        api::iam_routes::reset_user_password,
        api::iam_routes::unlock_user,
        api::iam_routes::list_user_sessions,
        api::iam_routes::revoke_user_session,
        api::iam_routes::revoke_user_sessions,
        api::iam_routes::list_roles,
        api::iam_routes::save_role,
        api::iam_routes::delete_role,
        api::iam_routes::list_permissions,
        api::iam_routes::save_permissions,
        // Organization & System
        api::org_routes::get_current_org,
        api::org_routes::update_current_org,
        api::org_routes::get_system_readiness_endpoint,
        api::org_routes::get_system_has_org_endpoint,
        api::org_routes::get_settings,
        api::org_routes::update_settings,
        api::org_routes::get_dashboard,
        api::org_routes::get_dashboard_access,
        api::org_routes::create_org_unit,
        api::org_routes::list_org_units,
        api::org_routes::get_org_unit,
        api::org_routes::update_org_unit,
        api::org_routes::delete_org_unit,
        // Calendar
        api::calendar_routes::create_year,
        api::calendar_routes::list_years,
        api::calendar_routes::get_current_context,
        api::calendar_routes::get_year,
        api::calendar_routes::delete_year,
        api::calendar_routes::update_year,
        api::calendar_routes::activate_year,
        api::calendar_routes::close_year_handler,
        api::calendar_routes::archive_year_handler,
        api::calendar_routes::create_period,
        api::calendar_routes::list_periods,
        api::calendar_routes::list_period_types,
        api::calendar_routes::get_period,
        api::calendar_routes::update_period,
        api::calendar_routes::delete_period_handler,
        api::calendar_routes::lock_period,
        api::calendar_routes::unlock_period,
        api::calendar_routes::close_period,
        api::calendar_routes::open_grade_entry_window,
        api::calendar_routes::close_grade_entry_window,
        api::calendar_routes::open_enrollment_window,
        api::calendar_routes::close_enrollment_window,
        api::calendar_routes::transition_period_state,
        // Academic
        api::academic_routes::create_subject,
        api::academic_routes::update_subject,
        api::academic_routes::list_subjects,
        api::academic_routes::get_subject,
        api::academic_routes::create_section,
        api::academic_routes::update_section,
        api::academic_routes::list_sections,
        api::academic_routes::get_sections_summary,
        api::academic_routes::get_academic_intelligence,
        api::academic_routes::get_section,
        api::academic_routes::delete_section,
        api::academic_routes::assign_section_subject,
        api::academic_routes::get_section_subject,
        api::academic_routes::update_section_subject,
        api::academic_routes::delete_section_subject,
        api::academic_routes::batch_update_section_subjects,
        api::academic_routes::copy_period_section_subjects,
        api::academic_routes::list_section_subjects,
        // Student
        api::student_routes::register_student,
        api::student_routes::check_duplicate,
        api::student_routes::list_students,
        api::student_routes::get_my_student,
        api::student_routes::get_student,
        api::student_routes::update_student_status,
        api::student_routes::update_student_profile,
        api::student_routes::delete_student,
        api::student_routes::restore_student,
        api::student_routes::bulk_register_students,
        api::student_routes::enroll_student,
        api::student_routes::list_enrollments,
        api::student_routes::get_enrollment,
        api::student_routes::assess_enrollment_fees,
        api::student_routes::enrollment_billing_status,
        api::student_routes::change_study_mode,
        api::student_routes::transfer_class,
        api::student_routes::bulk_transfer_classes,
        api::student_routes::assign_guardian,
        api::student_routes::list_guardians,
        api::student_routes::remove_guardian,
        // Employee Affairs
        api::employee_routes::register_employee,
        api::employee_routes::bulk_register_employees,
        api::employee_routes::list_employees,
        api::employee_routes::get_employee,
        api::employee_routes::get_employee_stats,
        api::employee_routes::update_employee,
        api::employee_routes::update_employee_status,
        api::employee_routes::delete_employee,
        api::employee_routes::restore_employee,
        api::employee_routes::provision_account,
        api::employee_routes::assign_groups,
        // Persons
        api::person_routes::get_person,
        api::person_routes::update_person,
        // User Groups
        api::group_routes::create_group,
        api::group_routes::list_groups,
        api::group_routes::get_group,
        api::group_routes::update_group,
        api::group_routes::delete_group,
        api::group_routes::get_group_members,
        api::group_routes::add_group_member,
        api::group_routes::remove_group_member,
        api::group_routes::bulk_assign_group,
        api::group_routes::set_group_permissions,
        // Override & Workflow
        api::override_routes::submit_override,
        api::override_routes::list_overrides,
        api::override_routes::get_override,
        api::override_routes::approve_override,
        api::override_routes::reject_override,
        // Progression
        api::progression_routes::evaluate_cohort,
        api::progression_routes::promote_cohort,
        api::progression_routes::list_jobs,
        api::progression_routes::get_job,
        api::progression_routes::get_job_details,
        api::progression_routes::retry_target_fee_assessment,
        api::progression_routes::rollback_job,
        // Scheduling
        api::scheduling_routes::create_room,
        api::scheduling_routes::list_rooms,
        api::scheduling_routes::get_room,
        api::scheduling_routes::update_room,
        api::scheduling_routes::delete_room,
        api::scheduling_routes::create_time_slot,
        api::scheduling_routes::batch_create_time_slots,
        api::scheduling_routes::list_time_slots,
        api::scheduling_routes::get_time_slot,
        api::scheduling_routes::update_time_slot,
        api::scheduling_routes::delete_time_slot,
        api::scheduling_routes::schedule_lesson,
        api::scheduling_routes::update_lesson,
        api::scheduling_routes::bulk_schedule_lessons,
        api::scheduling_routes::list_lessons,
        api::scheduling_routes::delete_lesson,
        // Assessment
        api::assessment_routes::create_scheme,
        api::assessment_routes::list_schemes,
        api::assessment_routes::get_scheme,
        api::assessment_routes::update_scheme,
        api::assessment_routes::delete_scheme,
        api::assessment_routes::get_current_academic_policy,
        api::assessment_routes::preview_academic_result,
        api::assessment_routes::record_grade,
        api::assessment_routes::batch_record_grades,
        api::assessment_routes::bulk_record_grades,
        api::assessment_routes::preview_grade_import,
        api::assessment_routes::preview_secret_grade_import_file,
        api::assessment_routes::get_grade_import,
        api::assessment_routes::approve_secret_grade_import,
        api::assessment_routes::commit_grade_import,
        api::assessment_routes::record_secret_grade,
        api::assessment_routes::batch_record_secret_grades,
        api::assessment_routes::delete_grade,
        api::assessment_routes::list_grades,
        api::assessment_routes::calculate_grades,
        api::assessment_routes::calculate_gpa,
        api::assessment_routes::calculate_rankings,
        api::assessment_routes::mark_attendance,
        api::assessment_routes::batch_mark_attendance,
        api::assessment_routes::delete_attendance,
        api::assessment_routes::list_attendance,
        api::assessment_routes::list_student_attendance,
        api::assessment_routes::record_behavior,
        api::assessment_routes::delete_behavior,
        api::assessment_routes::list_all_behavior,
        api::assessment_routes::list_student_behavior,
        // Exam & Control
        api::exam_routes::create_session,
        api::exam_routes::list_sessions,
        api::exam_routes::get_session,
        api::exam_routes::update_session,
        api::exam_routes::delete_session,
        api::exam_routes::lock_seating,
        api::exam_routes::lock_secrets,
        api::exam_routes::get_reconciliation,
        api::exam_routes::approve_session_grades,
        api::exam_routes::schedule_exam,
        api::exam_routes::schedule_exams_bulk,
        api::exam_routes::list_schedules,
        api::exam_routes::delete_schedule,
        api::exam_routes::preview_seating,
        api::exam_routes::list_seating,
        api::exam_routes::delete_seating,
        api::exam_routes::generate_seating,
        api::exam_routes::preview_secrets,
        api::exam_routes::list_secrets,
        api::exam_routes::generate_secrets,
        api::exam_routes::mark_secrets_delivered,
        api::exam_routes::create_committee,
        api::exam_routes::list_committees,
        api::exam_routes::delete_committee,
        api::exam_routes::preview_committee_distribution,
        api::exam_routes::distribute_committees,
        api::exam_routes::record_attendance,
        api::exam_routes::list_attendance,
        api::exam_routes::record_custody,
        api::exam_routes::list_custody,
        api::exam_routes::assign_proctor,
        api::exam_routes::list_proctors,
        api::exam_routes::delete_proctor,
        // Finance
        api::finance_routes::create_account,
        api::finance_routes::list_accounts,
        api::finance_routes::get_account,
        api::finance_routes::update_account,
        api::finance_routes::delete_account,
        api::finance_routes::create_fee_template,
        api::finance_routes::list_fee_templates,
        api::finance_routes::get_fee_template,
        api::finance_routes::update_fee_template,
        api::finance_routes::delete_fee_template,
        api::finance_routes::create_discount_template,
        api::finance_routes::list_discount_templates,
        api::finance_routes::delete_discount_template,
        api::finance_routes::generate_fee,
        api::finance_routes::bulk_fee,
        api::finance_routes::bulk_fee_sections,
        api::finance_routes::list_fees,
        api::finance_routes::summarize_student_fees,
        api::finance_routes::get_finance_overview,
        api::finance_routes::delete_student_fee,
        api::finance_routes::process_payment,
        api::finance_routes::gateway_payment_status,
        api::finance_routes::list_payments,
        api::finance_routes::delete_payment,
        api::finance_routes::update_payment,
        api::finance_routes::list_currencies,
        api::finance_routes::create_currency,
        api::finance_routes::list_mobile_payment_methods,
        api::finance_routes::get_mobile_student_statement,
        api::finance_routes::create_mobile_checkout,
        api::finance_routes::update_currency,
        api::finance_routes::list_journal_entries,
        api::finance_routes::get_journal_entry,
        api::finance_routes::create_journal_entry,
        api::finance_routes::reverse_journal_entry,
        api::finance_routes::delete_journal_entry,
        api::finance_routes::split_fee,
        api::finance_routes::refund_fee,
        api::finance_routes::preview_payroll,
        api::finance_routes::post_payroll_accrual,
        api::finance_routes::disburse_payroll_handler,
        // Document
        api::document_routes::upload_document,
        api::document_routes::list_documents,
        api::document_routes::get_document,
        api::document_routes::update_document,
        api::document_routes::delete_document,
        api::document_routes::create_document_requirement,
        api::document_routes::list_document_requirements,
        api::document_routes::get_document_requirement,
        api::document_routes::update_document_requirement,
        api::document_routes::delete_document_requirement,
        api::document_routes::evaluate_student_requirements,
        // Storage & File Upload
        api::storage_routes::upload_file,
        api::storage_routes::download_file,
        api::storage_routes::get_access_url,
        api::storage_routes::archive_document,
        api::storage_routes::restore_document,
        api::storage_routes::trash_document,
        api::storage_routes::purge_document,
        api::storage_routes::list_archived_documents,
        api::storage_routes::list_trash_documents,
        // Folder & Hierarchy & AI Curriculum
        api::folder_routes::create_folder,
        api::folder_routes::list_folders,
        api::folder_routes::get_folder,
        api::folder_routes::get_folder_contents,
        api::folder_routes::get_or_create_student_folder,
        api::folder_routes::list_curriculum_folders,
        api::folder_routes::get_or_create_curriculum_folder,
        api::folder_routes::update_folder,
        api::folder_routes::delete_folder,
        // Integration
        api::integration_routes::connect_app,
        api::integration_routes::list_integrations,
        api::integration_routes::list_notification_integrations,
        api::integration_routes::get_integration_status,
        api::integration_routes::disconnect_app,
        api::integration_routes::toggle_integration,
        // Notification
        api::notification_routes::list_notifications,
        api::notification_routes::get_unread_count,
        api::notification_routes::mark_read,
        api::notification_routes::mark_all_read,
        api::notification_routes::dismiss_notification,
        api::notification_routes::dismiss_all_notifications,
        api::notification_routes::get_preferences,
        api::notification_routes::update_preferences,
        api::notification_routes::notification_stream,
        api::mulverse_routes::get_status,
        api::mulverse_routes::connect,
        api::mulverse_routes::disconnect,
        api::mulverse_routes::list_deployments,
        api::mulverse_routes::create_deployment,
        api::mulverse_routes::update_deployment,
        api::mulverse_routes::list_endpoints,
        api::mulverse_routes::create_endpoint,
        api::mulverse_routes::update_endpoint,
        // Report & Templates
        api::report_routes::list_templates,
        api::report_routes::create_template,
        api::report_routes::get_template,
        api::report_routes::update_template,
        api::report_routes::delete_template,
        api::report_routes::publish_template,
        api::report_routes::archive_template,
        api::report_routes::get_template_versions,
        api::report_routes::revert_template_version,
        api::report_routes::preview_template,
        api::report_routes::validate_template,
        api::report_routes::list_report_definitions,
        api::report_routes::get_report_definition,
        api::report_routes::list_template_bindings,
        api::report_routes::create_template_binding,
        api::report_routes::generate_report,
        api::report_routes::create_custom_report,
        api::report_routes::get_report_job_status,
        api::report_routes::cancel_report_job,
        api::report_routes::download_report_file,
        api::report_routes::batch_print,
        api::report_routes::get_provider_schema,
        api::report_routes::list_audit_events,
        // AI Platform
        api::ai_routes::chat,
        api::ai_routes::list_tools,
        api::entitlement_routes::list_compiled_modules,
        api::entitlement_routes::get_my_entitlements,
        api::entitlement_routes::update_my_entitlement,
        // Autopilot
        api::autopilot_routes::list_tasks,
        api::autopilot_routes::run_tick,
        api::autopilot_routes::get_task,
        api::autopilot_routes::execute_task,
        api::autopilot_routes::retry_task,
        api::autopilot_routes::dismiss_task,
        api::autopilot_routes::get_diagnostics,
        // Bootstrap
        api::bootstrap_routes::get_bootstrap_status,
        api::bootstrap_routes::execute_bootstrap,
        // Onboarding
        api::onboarding_routes::get_onboarding_state,
        api::onboarding_routes::provision_blueprint_defaults,
        // Learning & Live
        api::learning_live_openapi::list_learning_courses,
        api::learning_live_openapi::get_learning_course_tree,
        api::learning_live_openapi::list_learning_assignments,
        api::learning_live_openapi::list_learning_quizzes,
        api::learning_live_openapi::list_learning_discussions,
        api::learning_live_openapi::create_learning_discussion,
        api::learning_live_openapi::create_learning_discussion_post,
        api::learning_live_openapi::upsert_learning_lesson_progress,
        api::learning_live_openapi::submit_learning_assignment,
        api::learning_live_openapi::start_learning_quiz_attempt,
        api::learning_live_openapi::submit_learning_quiz_attempt,
        api::learning_live_openapi::list_live_sessions,
        api::learning_live_openapi::create_live_session,
        api::learning_live_openapi::update_live_session,
        api::learning_live_openapi::request_live_join_token,
        api::learning_live_openapi::start_live_session,
        api::learning_live_openapi::end_live_session,
        api::learning_live_openapi::cancel_live_session,
        api::learning_live_openapi::delete_live_session,
    ),
    components(
        schemas(
            // Shared
            api::OrbisErrorBody,
            api::student_routes::StudentPageResponse,
            api::student_routes::StudentPage,
            api::finance_routes::StudentFeePageResponse,
            api::finance_routes::StudentFeePage,
            api::finance_routes::PaymentPageResponse,
            api::finance_routes::PaymentPage,
            // IAM & MFA & Devices
            api::iam_routes::LoginRequest,
            api::iam_routes::LoginResponse,
            api::iam_routes::SessionMetadataDto,
            api::iam_routes::RefreshTokenRequest,
            api::iam_routes::RefreshTokenResponse,
            api::iam_routes::LogoutRequest,
            api::iam_routes::ActiveSessionDto,
            api::iam_routes::RevokeSessionsResponse,
            orbis_domain::entities::session::ClientPlatform,
            api::iam_routes::RegisterUserRequest,
            api::iam_routes::ProvisionUserRequest,
            api::iam_routes::UpdateUserRequest,
            api::iam_routes::UserDto,
            api::iam_routes::SessionResponse,
            api::iam_routes::MfaEnrollRequest,
            api::iam_routes::MfaEnrollResponse,
            api::iam_routes::MfaVerifyEnrollmentRequest,
            api::iam_routes::MfaChallengeRequest,
            api::iam_routes::GoogleAuthRequest,
            api::iam_routes::ExternalIdentityAuthRequest,
            api::iam_routes::AuthorizeIdentityRequest,
            api::iam_routes::AuthorizeIdentityResponse,
            api::iam_routes::PublicIdentityProviderDto,
            api::iam_routes::UserDeviceDto,
            api::iam_routes::UserIdentityDto,
            api::iam_routes::RoleDto,
            api::iam_routes::SaveRoleRequest,
            api::iam_routes::PermissionRuleDto,
            api::iam_routes::EffectiveContextDto,
            api::iam_routes::LinkedDependentDto,
            api::iam_routes::TeachingClassDto,
            // Org
            api::org_routes::UpdateOrgRequest,
            api::org_routes::OrgDto,
            api::org_routes::CreateOrgUnitRequest,
            api::org_routes::UpdateOrgUnitRequest,
            api::org_routes::OrgUnitDto,
            api::org_routes::OrganizationSettingsDto,
            api::org_routes::StudentSortSettingsDto,
            orbis_domain::entities::settings::StudentSortCriterion,
            orbis_domain::entities::settings::StudentSortField,
            orbis_domain::entities::settings::StudentSortDirection,
            api::org_routes::AiSettingsDto,
            api::org_routes::AcademicSettingsDto,
            api::org_routes::EnrollmentSettingsDto,
            api::org_routes::AdmissionConfigurationDto,
            api::org_routes::NumberingSchemaDto,
            api::org_routes::AdmissionPolicyDto,
            api::org_routes::FormFieldConfigDto,
            api::org_routes::FinanceSettingsDto,
            api::org_routes::NotificationSettingsDto,
            api::org_routes::AutopilotSettingsDto,
            orbis_domain::entities::settings::SecuritySettings,
            orbis_domain::entities::settings::PlatformSessionPolicy,
            orbis_domain::entities::settings::SessionConcurrencyStrategy,
            api::org_routes::DashboardCountsDto,
            api::org_routes::DashboardAccessDto,
            api::org_routes::DashboardBranchDto,
            // Calendar
            api::calendar_routes::AcademicCalendarDto,
            api::calendar_routes::AcademicPeriodDto,
            orbis_domain::entities::academic_period::PeriodKind,
            orbis_domain::entities::academic_period::PeriodType,
            orbis_domain::entities::academic_period::AcademicPeriodState,
            api::calendar_routes::AcademicContextResponse,
            api::calendar_routes::CreateYearRequest,
            api::calendar_routes::UpdateYearRequest,
            api::calendar_routes::CreatePeriodRequest,
            api::calendar_routes::UpdatePeriodRequest,
            api::calendar_routes::TransitionPeriodStateRequest,
            api::calendar_routes::PeriodTypeDto,
            // Academic
            api::academic_routes::SubjectDto,
            api::academic_routes::CreateSubjectRequest,
            api::academic_routes::UpdateSubjectRequest,
            api::academic_routes::SectionDto,
            api::academic_routes::SectionSummaryItemDto,
            api::academic_routes::SectionsSummaryDto,
            api::academic_routes::CreateSectionRequest,
            api::academic_routes::UpdateSectionRequest,
            api::academic_routes::SectionSubjectDto,
            api::academic_routes::AssignSectionSubjectRequest,
            api::academic_routes::UpdateSectionSubjectRequest,
            api::academic_routes::BatchUpdateSectionSubjectsRequest,
            api::academic_routes::CopyPeriodSectionSubjectsRequest,
            api::academic_routes::CopyPeriodSectionSubjectsResponse,
            // Student
            api::student_routes::StudentDto,
            api::student_routes::RegisterStudentRequest,
            api::student_routes::UpdateStudentProfileRequest,
            api::student_routes::DuplicateCheckRequest,
            api::student_routes::DuplicateMatchDto,
            api::student_routes::DuplicateCheckResponse,
            api::student_routes::EnrollmentDto,
            api::student_routes::EnrollStudentRequest,
            api::student_routes::ChangeStudyModeRequest,
            api::student_routes::TransferClassRequest,
            api::student_routes::UpdateStudentStatusRequest,
            api::student_routes::GuardianDto,
            api::student_routes::AssignGuardianRequest,
            api::student_routes::BulkRegisterStudentItem,
            api::student_routes::BulkRegisterStudentsRequest,
            api::student_routes::BulkRegisterItemResultDto,
            api::student_routes::BulkRegisterStudentsResponse,
            api::student_routes::PeriodOverrideTargetDto,
            api::student_routes::BulkTransferClassItem,
            api::student_routes::BulkTransferClassesRequest,
            api::student_routes::BulkTransferClassItemResult,
            api::student_routes::BulkTransferClassesResponse,
            // Override & Workflow
            api::override_routes::OverrideRequestDto,
            api::override_routes::PaginatedOverrideRequestsDto,
            api::override_routes::SubmitOverrideRequest,
            api::override_routes::ResolveOverrideRequest,
            api::override_routes::ApprovalStepDto,
            // Scheduling
            api::scheduling_routes::RoomDto,
            api::scheduling_routes::CreateRoomRequest,
            api::scheduling_routes::UpdateRoomRequest,
            api::scheduling_routes::TimeSlotDto,
            api::scheduling_routes::CreateTimeSlotRequest,
            api::scheduling_routes::CreateTimeSlotItemRequest,
            api::scheduling_routes::BatchCreateTimeSlotsRequest,
            api::scheduling_routes::UpdateTimeSlotRequest,
            api::scheduling_routes::ScheduledLessonDto,
            api::scheduling_routes::ScheduleLessonRequest,
            api::scheduling_routes::BulkScheduleLessonsRequest,
            // Assessment
            api::assessment_routes::AssessmentSchemeDto,
            orbis_domain::entities::assessment_scheme::AssessmentLevel,
            orbis_domain::entities::assessment_scheme::AssessmentComponent,
            orbis_domain::entities::assessment_scheme::AssessmentComponentKind,
            orbis_domain::entities::assessment_scheme::InstitutionScope,
            orbis_domain::entities::academic_policy::PolicyGradeBand,
            orbis_domain::entities::academic_policy::RankingScope,
            orbis_domain::entities::academic_policy::RoundingMode,
            orbis_domain::entities::academic_policy::TiePolicy,
            orbis_domain::entities::academic_calculation::OutcomePolicy,
            orbis_domain::entities::academic_calculation::CalculationUnit,
            orbis_domain::entities::academic_calculation::GradeBand,
            orbis_domain::entities::academic_calculation::CalculationPlan,
            orbis_domain::entities::academic_calculation::CalculationInput,
            orbis_domain::entities::academic_calculation::CalculationOutput,
            orbis_domain::entities::academic_calculation::AstNode,
            orbis_domain::entities::academic_calculation::WeightedItem,
            orbis_domain::entities::academic_calculation::RoundingRule,
            orbis_domain::entities::settings::PromotionSettings,
            orbis_domain::entities::settings::FinancialClearanceMode,
            orbis_domain::entities::entity_profile::EntityProfile,
            orbis_domain::entities::entity_profile::CalendarProfileConfig,
            orbis_domain::entities::entity_profile::TermWeightConfig,
            orbis_domain::entities::entity_profile::GradingProfileConfig,
            orbis_domain::entities::entity_profile::AcademicPolicyProfileConfig,
            orbis_domain::entities::entity_profile::SubjectPolicyOverride,
            orbis_domain::entities::entity_profile::ExamProfileConfig,
            orbis_domain::entities::entity_profile::DocForgeProfileConfig,
            orbis_domain::entities::entity_profile::TerminologyConfig,
            api::notification_routes::NotificationListResponse,
            api::notification_routes::UnreadCountResponse,
            api::notification_routes::MarkAllReadResponse,
            api::notification_routes::NotificationPreferencesResponse,
            orbis_domain::entities::docforge_schema::DocForgeCategory,
            orbis_domain::entities::docforge_schema::DocForgeFieldDef,
            orbis_domain::entities::docforge_schema::DocForgeTableDef,
            api::assessment_routes::AcademicPolicyDto,
            api::assessment_routes::AcademicResultViewDto,
            api::assessment_routes::AcademicResultPreviewRequest,
            api::assessment_routes::CreateSchemeRequest,
            api::assessment_routes::UpdateSchemeRequest,
            api::assessment_routes::GradeDto,
            api::assessment_routes::RecordGradeRequest,
            api::assessment_routes::RecordGradeItemRequest,
            api::assessment_routes::BatchRecordGradesRequest,
            api::assessment_routes::BatchRecordGradesResponseDto,
            api::assessment_routes::BulkGradeCountDto,
            api::assessment_routes::GradeImportRowRequest,
            api::assessment_routes::GradeImportPreviewRequest,
            api::assessment_routes::SecretGradeImportFileRequest,
            api::assessment_routes::GradeImportJobDto,
            api::assessment_routes::GradeImportRowDto,
            api::assessment_routes::GradeImportDto,
            api::assessment_routes::GradeImportCommitDto,
            api::assessment_routes::SecretGradeRequest,
            api::assessment_routes::SecretGradeReceiptDto,
            api::assessment_routes::SecretGradeBatchItemRequest,
            api::assessment_routes::SecretGradeBatchRequest,
            api::assessment_routes::SecretGradeBatchReceiptDto,
            api::assessment_routes::CalculateGpaRequest,
            api::assessment_routes::CumulativeGpaRecordDto,
            api::assessment_routes::AttendanceDto,
            api::assessment_routes::MarkAttendanceRequest,
            api::assessment_routes::MarkAttendanceItemRequest,
            api::assessment_routes::BatchMarkAttendanceRequest,
            api::assessment_routes::BatchMarkAttendanceResponseDto,
            api::assessment_routes::CalculateGradesRequest,
            api::assessment_routes::CalculationResultDto,
            api::assessment_routes::CalculateRankingsRequest,
            api::assessment_routes::ScoreItemRequest,
            api::assessment_routes::RankingItemDto,
            api::assessment_routes::BehaviorRecordDto,
            api::assessment_routes::RecordBehaviorRequest,
            // Exam & Control
            api::exam_routes::ControlPolicyDto,
            api::exam_routes::ControlPolicyInput,
            api::exam_routes::ExamSessionDto,
            api::exam_routes::CreateExamSessionRequest,
            api::exam_routes::UpdateExamSessionRequest,
            api::exam_routes::LockToggleRequest,
            api::exam_routes::ExamScheduleDto,
            api::exam_routes::ScheduleExamRequest,
            api::exam_routes::ScheduleExamBulkItem,
            api::exam_routes::ScheduleExamsBulkRequest,
            api::exam_routes::SeatingDto,
            api::exam_routes::GenerateSeatingRequest,
            api::exam_routes::SeatingPreviewItemDto,
            api::exam_routes::SeatingPreviewDto,
            api::exam_routes::SecretDto,
            api::exam_routes::GenerateSecretsRequest,
            api::exam_routes::SecretPreviewItemDto,
            api::exam_routes::SecretPreviewDto,
            api::exam_routes::MarkSecretsDeliveredRequest,
            api::exam_routes::CommitteeDto,
            api::exam_routes::CreateCommitteeRequest,
            api::exam_routes::CommitteeRuleInput,
            api::exam_routes::DistributeCommitteesRequest,
            api::exam_routes::CommitteeSubgroupDto,
            api::exam_routes::CommitteePreviewSummaryDto,
            api::exam_routes::CommitteeDistributionPreviewDto,
            api::exam_routes::ExamAttendanceEntryInput,
            api::exam_routes::RecordExamAttendanceRequest,
            api::exam_routes::ExamAttendanceDto,
            api::exam_routes::RecordCustodyLogRequest,
            api::exam_routes::ExamCustodyLogDto,
            api::exam_routes::ReconciliationScheduleDto,
            api::exam_routes::ReconciliationSummaryDto,
            api::exam_routes::ApproveGradesRequest,
            api::exam_routes::ProctorDto,
            api::exam_routes::AssignProctorRequest,
            // Finance
            api::finance_routes::AccountDto,
            api::finance_routes::CreateAccountRequest,
            api::finance_routes::UpdateAccountRequest,
            api::finance_routes::FeeTemplateDto,
            api::finance_routes::CreateFeeTemplateRequest,
            api::finance_routes::UpdateFeeTemplateRequest,
            api::finance_routes::DiscountTemplateDto,
            api::finance_routes::CreateDiscountTemplateRequest,
            api::finance_routes::StudentFeeDto,
            api::finance_routes::StudentFeeSummaryDto,
            api::finance_routes::FinanceCurrencyOverviewDto,
            api::finance_routes::BranchReceivableOverviewDto,
            api::finance_routes::OverdueDebtorOverviewDto,
            api::finance_routes::FinanceOverviewDto,
            orbis_domain::entities::student_fee::TreasuryCurrencyOverview,
            orbis_domain::entities::student_fee::TreasuryPeriod,
            orbis_domain::entities::student_fee::TreasuryMovement,
            api::finance_routes::GenerateFeeRequest,
            api::finance_routes::PayrollItemDto,
            api::finance_routes::PostPayrollRequest,
            api::finance_routes::DisbursePayrollRequest,
            api::finance_routes::PaymentDto,
            api::finance_routes::ProcessPaymentRequest,
            api::finance_routes::ReceiptAllocationRequest,
            api::finance_routes::CurrencyDto,
            api::finance_routes::CurrencyInput,
            api::finance_routes::JournalEntryDto,
            api::finance_routes::JournalEntryLineDto,
            api::finance_routes::CreateJournalEntryRequest,
            api::finance_routes::CreateJournalEntryLineRequest,
            api::finance_routes::ReverseJournalRequest,
            api::finance_routes::SplitFeeRequest,
            api::finance_routes::RefundStudentFeeRequest,
            api::finance_routes::UpdatePaymentRequest,
            api::finance_routes::BulkFeeSection,
            api::finance_routes::BulkFeeRequest,
            api::finance_routes::BulkFeeResponse,
            api::finance_routes::MobilePaymentMethodDto,
            api::finance_routes::MobileStudentFeeItemDto,
            api::finance_routes::MobileStudentPaymentDto,
            api::finance_routes::MobileStudentStatementDto,
            api::finance_routes::MobileCheckoutRequest,
            orbis_domain::entities::integration_pipeline::CheckoutLinkResult,
            api::academic_routes::AcademicIntelligenceDto,
            orbis_domain::entities::ai::AiAttachment,
            orbis_domain::entities::enrollment::StudyMode,
            orbis_domain::entities::settings::WorkflowApprovalSettings,
            orbis_domain::entities::academic_policy::ResitPolicy,
            orbis_domain::entities::academic_policy::GraceMarksPolicy,
            orbis_domain::entities::academic_policy::TermAggregationStrategy,
            orbis_domain::entities::solver::TimetableRulesSettings,
            // Document
            api::document_routes::DocumentDto,
            api::document_routes::UploadDocumentRequest,
            api::document_routes::UpdateDocumentRequest,
            api::document_routes::DocumentRequirementDto,
            api::document_routes::CreateDocumentRequirementRequest,
            api::document_routes::UpdateDocumentRequirementRequest,
            api::document_routes::StudentDocumentFulfillmentDto,
            // Storage
            api::storage_routes::PresignedUrlResponseDto,
            api::storage_routes::PresignRequest,
            api::storage_routes::ArchiveRequest,
            // Folder
            api::folder_routes::FolderDto,
            api::folder_routes::FolderContentsDto,
            api::folder_routes::CreateFolderRequest,
            api::folder_routes::UpdateFolderRequest,
            api::folder_routes::CreateCurriculumFolderRequest,
            // Integration
            api::integration_routes::IntegrationDto,
            api::integration_routes::IntegrationStatusDto,
            api::integration_routes::ConnectAppRequest,
            api::integration_routes::ToggleIntegrationRequest,
            api::integration_routes::NotificationIntegrationQuery,
            api::integration_routes::NotificationIntegrationCheckDto,
            // Notification
            api::notification_routes::NotificationDto,
            api::notification_routes::UnreadCountDto,
            api::notification_routes::MarkAllReadDto,
            api::notification_routes::ListNotificationsQuery,
            api::notification_routes::NotificationPreferenceDto,
            api::notification_routes::NotificationPreferenceResponseDto,
            api::notification_routes::UpdatePreferencesRequest,
            api::mulverse_routes::MulverseConnectionDto,
            api::mulverse_routes::ConnectMulverseRequest,
            api::mulverse_routes::DeploymentDto,
            api::mulverse_routes::EndpointDto,
            api::mulverse_routes::CreateDeploymentRequest,
            api::mulverse_routes::UpdateDeploymentRequest,
            api::mulverse_routes::CreateEndpointRequest,
            api::mulverse_routes::UpdateEndpointRequest,
            // Report & Template
            api::report_routes::TemplateDto,
            api::report_routes::CreateTemplateRequest,
            api::report_routes::UpdateTemplateRequest,
            api::report_routes::TemplateVersionDto,
            api::report_routes::TemplateBindingDto,
            api::report_routes::CreateTemplateBindingRequest,
            api::report_routes::GenerateReportRequest,
            api::report_routes::GenerateReportResponse,
            orbis_domain::entities::ai::AiCustomReportRequest,
            orbis_domain::entities::ai::AiCustomReportResponse,
            api::report_routes::ReportJobStatusResponse,
            api::report_routes::CancelReportResponse,
            api::report_routes::BatchPrintRequest,
            orbis_domain::entities::report::ExtractionScope,
            api::report_routes::PreviewTemplateRequest,
            api::report_routes::ValidateTemplateRequest,
            api::report_routes::ValidationResultDto,
            api::report_routes::ValidationIssueDto,
            api::report_routes::ReportDefinitionDto,
            api::report_routes::ReportParameterDto,
            api::report_routes::RevertVersionRequest,
            api::report_routes::ProviderSchemaResponse,
            api::report_routes::ProviderSchemaField,
            api::report_routes::AuditEventDto,
            // AI Platform
            orbis_domain::entities::ai::AiToolCall,
            orbis_domain::entities::ai::AiToolResult,
            orbis_domain::entities::ai::AiMessage,
            orbis_domain::entities::ai::ToolCategory,
            orbis_domain::entities::ai::TeachingAssignmentInfo,
            orbis_domain::entities::ai::UserAiContext,
            orbis_domain::entities::ai::AcademicAiContext,
            orbis_domain::entities::ai::UiContext,
            orbis_domain::entities::ai::AiToolDefinition,
            orbis_domain::entities::ai::AiProposedAction,
            orbis_domain::entities::ai::AiChatRequest,
            orbis_domain::entities::ai::AiChatResponse,
            orbis_domain::entities::ai::AiStoredMessage,
            orbis_domain::entities::ai::AiStoredSession,
            // System & Entitlements
            api::entitlement_routes::CompiledModuleDto,
            api::entitlement_routes::OrganizationEntitlementsDto,
            api::entitlement_routes::UpdateModuleEntitlementRequest,
            // Autopilot
            api::autopilot_routes::AutopilotTaskDto,
            api::autopilot_routes::AutopilotDiagnosticsDto,
            api::autopilot_routes::RunTickRequest,
            api::autopilot_routes::ListTasksResponse,
            // Progression
            api::progression_routes::ProgressionJobDto,
            api::progression_routes::ProgressionDetailDto,
            api::progression_routes::ProgressionFeeAssessmentSummaryDto,
            api::progression_routes::StudentProgressionItemInput,
            api::progression_routes::PromoteCohortRequest,
            api::progression_routes::EvaluateCohortRequest,
            // Employee Affairs
            api::employee_routes::EmployeeDetailDto,
            orbis_domain::entities::employee::EmployeeCompensation,
            api::employee_routes::AccountProvisioningResultDto,
            api::employee_routes::AccountProvisioningConfigRequest,
            api::employee_routes::RegisterEmployeeResponseDto,
            api::employee_routes::RegisterEmployeeRequest,
            api::employee_routes::BulkRegisterEmployeeItemRequest,
            api::employee_routes::BulkRegisterEmployeesRequest,
            api::employee_routes::BulkRegisterEmployeeItemResultDto,
            api::employee_routes::BulkRegisterEmployeesResponseDto,
            api::employee_routes::UpdateEmployeeRequest,
            api::employee_routes::UpdateEmployeeStatusRequest,
            api::employee_routes::ProvisionEmployeeAccountRequest,
            api::employee_routes::AssignEmployeeGroupsRequest,
            api::employee_routes::PaginatedEmployeesDto,
            api::person_routes::PersonDto,
            api::person_routes::UpdatePersonRequest,
            // User Groups
            api::group_routes::GroupDetailDto,
            api::group_routes::GroupMemberInfoDto,
            api::group_routes::CreateGroupRequest,
            api::group_routes::UpdateGroupRequest,
            api::group_routes::AddGroupMemberRequest,
            api::group_routes::BulkAssignGroupRequest,
            api::group_routes::SetGroupPermissionsRequest,
            // Bootstrap
            api::bootstrap_routes::BootstrapRequest,
            api::bootstrap_routes::BootstrapResultDto,
            api::bootstrap_routes::BootstrapStatusDto,
            // Onboarding
            api::onboarding_routes::SetupTaskDto,
            api::onboarding_routes::CategoryProgressDto,
            api::onboarding_routes::OnboardingStateDto,
            api::onboarding_routes::ProvisionDefaultsReqDto,
            api::onboarding_routes::ProvisionDefaultsResultDto,
        )
    ),
    modifiers(),
    security(
        ("bearer" = [])
    )
)]
pub struct ApiDoc;

// ── App Router ──────────────────────────────────────────────────

fn browser_cors() -> tower_http::cors::CorsLayer {
    use axum::http::{HeaderValue, Method, Uri, header};
    use tower_http::cors::{AllowOrigin, CorsLayer};

    let mut origins = vec![
        HeaderValue::from_static("tauri://localhost"),
        HeaderValue::from_static("http://tauri.localhost"),
        HeaderValue::from_static("https://tauri.localhost"),
        HeaderValue::from_static("http://127.0.0.1:4173"),
        HeaderValue::from_static("http://localhost:4173"),
    ];
    for origin in std::env::var("ORBIS_WEB_ORIGINS")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|origin| !origin.is_empty())
    {
        let valid = origin.parse::<Uri>().is_ok_and(|uri| {
            matches!(uri.scheme_str(), Some("https" | "http"))
                && uri
                    .authority()
                    .is_some_and(|authority| !authority.as_str().contains('@'))
                && uri.query().is_none()
                && uri.path() == "/"
                && !origin.ends_with('/')
        });
        if valid {
            if let Ok(value) = HeaderValue::from_str(origin) {
                origins.push(value);
            }
        } else {
            tracing::warn!("Ignoring an invalid ORBIS_WEB_ORIGINS entry");
        }
    }
    CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods([
            Method::GET,
            Method::HEAD,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            header::ACCEPT,
            header::HeaderName::from_static("x-orbis-client"),
            header::HeaderName::from_static("x-orbis-device-id"),
            header::HeaderName::from_static("x-orbis-device-name"),
            header::HeaderName::from_static("x-orbis-device-os"),
            header::HeaderName::from_static("x-orbis-device-browser"),
            header::HeaderName::from_static("x-orbis-passive"),
        ])
        .max_age(Duration::from_secs(600))
}

#[cfg(test)]
mod cors_tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test]
    async fn cors_preflight_allows_tauri_origin_without_authentication() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let router = Router::new()
            .route(
                "/protected",
                get(|| async { axum::http::StatusCode::UNAUTHORIZED }),
            )
            .layer(browser_cors());
        let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

        async fn preflight(address: std::net::SocketAddr, origin: &str) -> String {
            tokio::time::timeout(Duration::from_secs(3), async {
                let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
                stream
                    .write_all(format!(
                        "OPTIONS /protected HTTP/1.1\r\nHost: {address}\r\nOrigin: {origin}\r\nAccess-Control-Request-Method: GET\r\nAccess-Control-Request-Headers: authorization\r\nConnection: close\r\n\r\n"
                    ).as_bytes())
                    .await
                    .unwrap();
                let mut response = String::new();
                stream.read_to_string(&mut response).await.unwrap();
                response.to_ascii_lowercase()
            }).await.unwrap()
        }

        let allowed = preflight(address, "http://tauri.localhost").await;
        assert!(allowed.starts_with("http/1.1 200"));
        assert!(allowed.contains("access-control-allow-origin: http://tauri.localhost"));
        assert!(
            !preflight(address, "null")
                .await
                .contains("access-control-allow-origin:")
        );
        server.abort();
    }
}

/// Returns `true` when running in production mode.
///
/// Defaults to `true` in release builds (`!cfg!(debug_assertions)`) unless
/// `ORBIS_ENV` / `APP_ENV` / `RUST_ENV` is explicitly set to `development`, `dev`, or `local`.
pub fn is_production_env() -> bool {
    for key in ["ORBIS_ENV", "APP_ENV", "RUST_ENV"] {
        if let Ok(val) = std::env::var(key) {
            let v = val.trim().to_ascii_lowercase();
            if matches!(v.as_str(), "production" | "prod") {
                return true;
            }
            if matches!(v.as_str(), "development" | "dev" | "local" | "test") {
                return false;
            }
        }
    }
    !cfg!(debug_assertions)
}

pub fn app_router(state: state::AppState) -> Router {
    let router = Router::new()
        .route(
            "/",
            get(|| async {
                axum::Json(serde_json::json!({
                    "service": "Orbis API",
                    "status": "ok"
                }))
            }),
        )
        .route("/api/v1/health", get(api_health))
        .route(
            "/api/v1/health/live",
            get(|| async { axum::http::StatusCode::NO_CONTENT }),
        )
        .merge(iam_routes::routes())
        .merge(org_routes::routes())
        .merge(calendar_routes::routes())
        .merge(academic_routes::routes())
        .merge(student_routes::routes())
        .merge(employee_routes::routes())
        .merge(person_routes::routes())
        .merge(group_routes::routes())
        .merge(override_routes::routes())
        .merge(progression_routes::routes())
        .merge(scheduling_routes::routes())
        .merge(assessment_routes::routes())
        .merge(exam_routes::routes())
        .merge(finance_routes::routes())
        .merge(document_routes::routes())
        .merge(storage_routes::routes())
        .merge(folder_routes::folder_routes())
        .merge(integration_routes::routes())
        .merge(mulverse_routes::routes())
        .merge(report_routes::routes())
        .merge(ministry_sync_routes::routes())
        .merge(ai_routes::routes())
        .merge(entitlement_routes::routes())
        .merge(autopilot_routes::routes())
        .merge(bootstrap_routes::routes())
        .merge(notification_routes::routes())
        .merge(onboarding_routes::routes())
        .route("/api/v1/events/stream", get(events_stream));

    let router = if !is_production_env() {
        router.route(
            "/api-docs/openapi.json",
            get(|| async { axum::Json(ApiDoc::openapi()) }),
        )
    } else {
        router
    };

    let router = router
        .layer(middleware::from_fn_with_state(
            state.clone(),
            enforce_api_license,
        ))
        .with_state(state.clone());

    #[cfg(feature = "learning")]
    let router = router.merge(
        orbis_learning::routes(orbis_learning::api::LearningState {
            db: state.db.clone(),
        })
        .layer(middleware::from_fn_with_state(
            state.clone(),
            |ctx: api::extractors::AuthContext,
             State(st): State<state::AppState>,
             req: Request<Body>,
             next: Next| async move {
                entitlement_routes::enforce_module_entitlement(
                    ctx,
                    st,
                    req,
                    next,
                    orbis_entitlements::ModuleId::Learning,
                )
                .await
            },
        )),
    );

    #[cfg(feature = "live")]
    let router = router
        .merge(
            orbis_live::routes(orbis_live::api::LiveState {
                db: state.db.clone(),
            })
            .layer(middleware::from_fn_with_state(
                state.clone(),
                |ctx: api::extractors::AuthContext,
                 State(st): State<state::AppState>,
                 req: Request<Body>,
                 next: Next| async move {
                    entitlement_routes::enforce_module_entitlement(
                        ctx,
                        st,
                        req,
                        next,
                        orbis_entitlements::ModuleId::Live,
                    )
                    .await
                },
            )),
        )
        .merge(orbis_live::webhook_routes(orbis_live::api::LiveState {
            db: state.db.clone(),
        }));

    router
        .layer(axum::extract::DefaultBodyLimit::max(16 * 1024 * 1024))
        .layer(middleware::from_fn(auth_rate_limit))
        .layer(middleware::from_fn(security_headers))
        .layer(browser_cors())
        .layer(middleware::from_fn(log_request_performance))
}

async fn auth_rate_limit(request: Request<Body>, next: Next) -> Response {
    use std::collections::HashMap;
    use std::net::SocketAddr;
    use std::sync::Mutex;
    use std::time::Instant;

    const WINDOW: Duration = Duration::from_secs(60);
    const MAX_REQUESTS: u32 = 30;
    const MAX_TRACKED_IPS: usize = 4096;

    static BUCKETS: OnceLock<Mutex<HashMap<String, (Instant, u32)>>> = OnceLock::new();

    let path = request.uri().path();
    let is_rate_limited_path = request.method() == axum::http::Method::POST
        && matches!(
            path,
            "/api/v1/auth/login"
                | "/api/v1/auth/mfa/challenge"
                | "/api/v1/auth/password-recovery/request"
                | "/api/v1/auth/refresh"
                | "/api/v1/auth/identities/google/login"
        );

    if !is_rate_limited_path {
        return next.run(request).await;
    }

    let client_ip = request
        .headers()
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            request
                .headers()
                .get("x-forwarded-for")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.split(',').next())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        })
        .or_else(|| {
            request
                .extensions()
                .get::<axum::extract::ConnectInfo<SocketAddr>>()
                .map(|ci| ci.0.ip().to_string())
        });

    let Some(ip_key) = client_ip else {
        // In-process IPC or unit-test oneshot without network peer info
        return next.run(request).await;
    };

    let now = Instant::now();
    let buckets = BUCKETS.get_or_init(|| Mutex::new(HashMap::new()));
    let limited = {
        let mut guard = buckets.lock().unwrap_or_else(|e| e.into_inner());
        if guard.len() >= MAX_TRACKED_IPS {
            guard.retain(|_, (started, _)| now.duration_since(*started) < WINDOW);
        }
        let entry = guard.entry(ip_key).or_insert((now, 0));
        if now.duration_since(entry.0) >= WINDOW {
            *entry = (now, 1);
            false
        } else {
            entry.1 += 1;
            entry.1 > MAX_REQUESTS
        }
    };

    if limited {
        let mut response = (
            axum::http::StatusCode::TOO_MANY_REQUESTS,
            axum::Json(serde_json::json!({
                "code": "RATE_LIMITED",
                "message": "Too many authentication requests. Please wait a minute and try again."
            })),
        )
            .into_response();
        response.headers_mut().insert(
            axum::http::header::RETRY_AFTER,
            axum::http::HeaderValue::from_static("60"),
        );
        return response;
    }

    next.run(request).await
}

async fn security_headers(request: Request<Body>, next: Next) -> Response {
    use axum::http::{HeaderValue, header};
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        header::HeaderName::from_static("x-permitted-cross-domain-policies"),
        HeaderValue::from_static("none"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if matches!(
        std::env::var("TLS_ENABLED").ok().as_deref(),
        Some("1" | "true" | "TRUE" | "yes")
    ) {
        headers.insert(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        );
    }
    response
}

fn slow_request_threshold() -> Duration {
    static THRESHOLD: OnceLock<Duration> = OnceLock::new();

    *THRESHOLD.get_or_init(|| {
        const DEFAULT_THRESHOLD_MS: u64 = 500;

        match std::env::var("ORBIS_SLOW_REQUEST_MS") {
            Ok(value) => match value.parse::<u64>() {
                Ok(milliseconds) if milliseconds > 0 => Duration::from_millis(milliseconds),
                _ => {
                    tracing::warn!(
                        setting = "ORBIS_SLOW_REQUEST_MS",
                        default_ms = DEFAULT_THRESHOLD_MS,
                        "Invalid slow request threshold; using the default"
                    );
                    Duration::from_millis(DEFAULT_THRESHOLD_MS)
                }
            },
            Err(_) => Duration::from_millis(DEFAULT_THRESHOLD_MS),
        }
    })
}

async fn log_request_performance(request: Request<Body>, next: Next) -> Response {
    let method = request.method().clone();
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map(|path| path.as_str().to_owned())
        .unwrap_or_else(|| "unmatched".to_owned());
    let started_at = Instant::now();
    let response = next.run(request).await;
    let duration = started_at.elapsed();
    let duration_ms = duration.as_secs_f64() * 1000.0;
    let status = response.status();

    if duration >= slow_request_threshold() || status.is_server_error() {
        tracing::warn!(
            target: "orbis::performance",
            %method,
            %route,
            status = status.as_u16(),
            duration_ms,
            slow = duration >= slow_request_threshold(),
            "API request completed"
        );
    } else {
        tracing::debug!(
            target: "orbis::performance",
            %method,
            %route,
            status = status.as_u16(),
            duration_ms,
            "API request completed"
        );
    }

    response
}

async fn api_health(State(state): State<state::AppState>) -> Response {
    let database_connected = matches!(
        tokio::time::timeout(
            std::time::Duration::from_secs(2),
            state.db.execute_unprepared("SELECT 1"),
        )
        .await,
        Ok(Ok(_))
    );
    let status = if database_connected {
        axum::http::StatusCode::OK
    } else {
        axum::http::StatusCode::SERVICE_UNAVAILABLE
    };
    (
        status,
        axum::Json(serde_json::json!({
            "status": if database_connected { "ok" } else { "degraded" },
            "version": env!("CARGO_PKG_VERSION"),
            "api_version": "1.0.0",
            "database_connected": database_connected,
        })),
    )
        .into_response()
}

async fn enforce_api_license(
    State(state): State<state::AppState>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let path = request.uri().path().to_owned();
    if path.starts_with("/api/v1/auth/")
        || path.starts_with("/api/v1/bootstrap")
        || path == "/api/v1/system/readiness"
        || path == "/api/v1/system/has-organization"
        || path.starts_with("/api/v1/system/license")
        || path == "/api/v1/health"
        || path == "/api/v1/health/live"
        || path == "/api/v1/live/webhooks/livekit"
        || (!is_production_env()
            && (path.starts_with("/swagger-ui") || path.starts_with("/api-docs")))
    {
        return next.run(request).await;
    }

    let feature = required_feature_for_path(&path);
    let method = request.method().clone();
    let (mut parts, body) = request.into_parts();
    let auth = match api::extractors::AuthContext::from_request_parts(&mut parts, &state).await {
        Ok(auth) => auth,
        Err(error) => return error.into_response(),
    };

    if let Err(error) = state.license_runtime.authorize(auth.tenant_id, feature) {
        return api::ApiError::from(error).into_response();
    }

    let response = next.run(Request::from_parts(parts, body)).await;
    if !method.is_safe() && response.status().is_success() {
        state.emit_invalidation(auth.tenant_id, invalidation_entity_for_path(&path), &path);
    }
    response
}

fn invalidation_entity_for_path(path: &str) -> &'static str {
    let trimmed = path.strip_prefix("/api/v1/").unwrap_or(path);
    let segment = trimmed.split('/').next().unwrap_or("system");
    if segment == "exams" && trimmed.contains("/secret-grades") {
        return "assessment";
    }
    match segment {
        "students" | "enrollments" => "students",
        "employees" => "employees",
        "grades"
        | "academic-results"
        | "assessment-schemes"
        | "attendance"
        | "behavior-records"
        | "academic-calculations" => "assessment",
        "exam-sessions" | "exam-schedules" | "seating-numbers" | "secret-numbers"
        | "exam-proctors" => "exams",
        "accounts" | "journal-entries" | "fee-templates" | "student-fees" | "payments"
        | "discount-templates" | "currencies" => "finance",
        "subjects" | "sections" | "classes" | "section-subjects" | "courses" => "academic",
        "academic-calendars" | "academic-years" | "academic-periods" | "period-types"
        | "calendar" => "calendar",
        "organizations" | "org-units" | "settings" => "organization",
        "rooms" | "time-slots" | "scheduled-lessons" | "timetable" => "scheduling",
        "documents" | "folders" | "storage" | "document-requirements" => "documents",
        "iam" | "groups" | "roles" | "permissions" => "iam",
        "notifications" => "notifications",
        "reports" | "report-definitions" | "report-templates" => "reports",
        "workflows" | "override-requests" => "workflows",
        "jobs" | "bulk-import" => "jobs",
        _ => "system",
    }
}

async fn events_stream(
    State(state): State<state::AppState>,
    auth: api::extractors::AuthContext,
) -> axum::response::sse::Sse<
    impl tokio_stream::Stream<Item = Result<axum::response::sse::Event, std::convert::Infallible>>,
> {
    use axum::response::sse::{Event, KeepAlive, Sse};
    use tokio_stream::StreamExt;
    use tokio_stream::wrappers::BroadcastStream;

    let rx = state.invalidation_tx.subscribe();
    let tenant_id = auth.tenant_id;
    let stream = BroadcastStream::new(rx).filter_map(move |msg| match msg {
        Ok(event) if event.tenant_id == tenant_id => {
            let payload = serde_json::json!({
                "entity": event.entity,
                "path": event.path,
            })
            .to_string();
            Some(Ok(Event::default().event("invalidate").data(payload)))
        }
        _ => None,
    });

    Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(25)))
}

fn required_feature_for_path(path: &str) -> Option<&'static str> {
    if path.starts_with("/api/v1/students") {
        Some("students")
    } else if path.starts_with("/api/v1/ai") {
        Some("ai_grading")
    } else if path.starts_with("/api/v1/exam") {
        Some("exam_tools")
    } else if path.starts_with("/api/v1/org-units") {
        Some("multi_branch")
    } else if path.starts_with("/api/v1/reports") || path.starts_with("/api/v1/analytics") {
        Some("campus_analytics")
    } else if path.starts_with("/api/v1/parent") {
        Some("parent_portal")
    } else if path.starts_with("/api/v1/sso") {
        Some("sso")
    } else if path.contains("offline-sync") {
        Some("offline_sync")
    } else {
        None
    }
}
