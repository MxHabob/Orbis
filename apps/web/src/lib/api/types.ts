import type {
  EmployeeDetailDto as SdkEmployeeDetailDto,
  RegisterEmployeeRequest as SdkRegisterEmployeeRequest,
  UpdateEmployeeRequest as SdkUpdateEmployeeRequest,
} from "@orbis/sdk";

export interface EmployeeCompensation {
  basic_salary?: number | string;
  housing_allowance?: number | string;
  transport_allowance?: number | string;
  other_allowances?: number | string;
  gosi_deduction?: number | string;
  other_deductions?: number | string;
  bank_name?: string | null;
  bank_iban?: string | null;
  payment_method?: string | null;
}

type WithEmployeeCompensation<T> = Omit<T, "compensation"> & {
  compensation?: EmployeeCompensation | null;
};
export type EmployeeDetailDto = WithEmployeeCompensation<SdkEmployeeDetailDto>;
export type RegisterEmployeeRequest =
  WithEmployeeCompensation<SdkRegisterEmployeeRequest>;
export type UpdateEmployeeRequest =
  WithEmployeeCompensation<SdkUpdateEmployeeRequest>;

/**
 * @module @orbis/desktop-api
 *
 * Strongly-typed API client interfaces for the Orbis Desktop application.
 * Both LocalClient (Tauri IPC) and RemoteClient (HTTP SDK) implement
 * this interface, ensuring transport-agnostic UI code.
 *
 * Canonical DTOs and API models are derived directly from the OpenAPI contract
 * exported via `@orbis/sdk`.
 */

export * from "@orbis/sdk";

import type {
  LoginRequest,
  LoginResponse,
  SessionResponse,
  SessionMetadataDto,
  RefreshTokenRequest,
  RefreshTokenResponse,
  LogoutRequest,
  ActiveSessionDto,
  RevokeSessionsResponse,
  ClientPlatform,
  SecuritySettings,
  PlatformSessionPolicy,
  SessionConcurrencyStrategy,
  MfaEnrollRequest,
  MfaEnrollResponse,
  MfaVerifyEnrollmentRequest,
  MfaChallengeRequest,
  GoogleAuthRequest,
  AuthorizeIdentityRequest,
  AuthorizeIdentityResponse,
  ExternalIdentityAuthRequest,
  PublicIdentityProviderDto,
  UserDeviceDto,
  UserIdentityDto,
  RegisterUserRequest,
  UpdateUserRequest,
  ProvisionUserRequest,
  UserDto,
  RoleDto,
  SaveRoleRequest,
  NotificationDto,
  NotificationPreferenceDto,
  NotificationPreferenceResponseDto,
  PermissionRuleDto,
  OrgDto,
  UpdateOrgRequest,
  OrgUnitDto,
  CreateOrgUnitRequest,
  UpdateOrgUnitRequest,
  OrganizationSettingsDto as SdkOrganizationSettingsDto,
  DashboardCountsDto,
  AcademicCalendarDto,
  AcademicPeriodDto,
  AcademicContextResponse,
  PeriodTypeDto,
  CreateYearRequest,
  UpdateYearRequest,
  CreatePeriodRequest,
  UpdatePeriodRequest,
  SubjectDto,
  SectionDto,
  SectionsSummaryDto,
  SectionSubjectDto,
  CreateSectionRequest,
  UpdateSectionRequest,
  CreateSubjectRequest,
  UpdateSubjectRequest,
  AssignSectionSubjectRequest,
  UpdateSectionSubjectRequest,
  BatchUpdateSectionSubjectsRequest,
  CopyPeriodSectionSubjectsRequest,
  CopyPeriodSectionSubjectsResponse,
  EnrollmentDto,
  StudentDto,
  EnrollStudentRequest,
  GuardianDto,
  AssignGuardianRequest,
  RegisterEmployeeResponseDto,
  BulkRegisterEmployeeItemRequest,
  BulkRegisterEmployeesRequest,
  BulkRegisterEmployeeItemResultDto,
  BulkRegisterEmployeesResponseDto,
  PaginatedEmployeesDto,
  UpdateEmployeeStatusRequest,
  ProvisionEmployeeAccountRequest,
  AssignEmployeeGroupsRequest,
  AccountProvisioningResultDto,
  GroupDetailDto,
  GroupMemberInfoDto,
  CreateGroupRequest,
  UpdateGroupRequest,
  AddGroupMemberRequest,
  BulkAssignGroupRequest,
  SetGroupPermissionsRequest,
  OverrideRequestDto,
  SubmitOverrideRequest,
  ResolveOverrideRequest,
  ApprovalStepDto,
  StudentProgressionItemInput,
  ProgressionJobDto,
  PromoteCohortRequest,
  EvaluateCohortRequest,
  RoomDto,
  TimeSlotDto,
  ScheduledLessonDto,
  CreateRoomRequest,
  UpdateRoomRequest,
  CreateTimeSlotRequest,
  CreateTimeSlotItemRequest,
  BatchCreateTimeSlotsRequest,
  UpdateTimeSlotRequest,
  ScheduleLessonRequest,
  BulkScheduleLessonsRequest,
  AssessmentSchemeDto,
  GradeDto,
  AttendanceDto,
  BehaviorRecordDto,
  CumulativeGpaRecordDto,
  CalculationResultDto,
  CreateSchemeRequest,
  UpdateSchemeRequest,
  RecordGradeRequest,
  RecordGradeItemRequest,
  BatchRecordGradesRequest,
  BatchRecordGradesResponseDto,
  BulkGradeCountDto,
  SecretGradeImportFileRequest,
  SecretGradeBatchItemRequest,
  SecretGradeBatchRequest,
  SecretGradeBatchReceiptDto,
  GradeImportDto,
  GradeImportCommitDto,
  MarkAttendanceRequest,
  MarkAttendanceItemRequest,
  BatchMarkAttendanceRequest,
  BatchMarkAttendanceResponseDto,
  RecordBehaviorRequest,
  CalculateGradesRequest,
  CalculateGpaRequest,
  CalculateRankingsRequest,
  ScoreItemRequest,
  RankingItemDto,
  ExamSessionDto,
  ExamScheduleDto,
  SeatingDto,
  SeatingPreviewDto,
  SecretDto,
  SecretPreviewDto,
  ProctorDto,
  CommitteeDto,
  CommitteeDistributionPreviewDto,
  ExamAttendanceDto,
  ExamCustodyLogDto,
  ReconciliationSummaryDto,
  ControlPolicyDto,
  ControlPolicyInput,
  GenerateSeatingRequest,
  GenerateSecretsRequest,
  CreateExamSessionRequest,
  UpdateExamSessionRequest,
  ScheduleExamRequest,
  ScheduleExamsBulkRequest,
  CreateCommitteeRequest,
  DistributeCommitteesRequest,
  RecordExamAttendanceRequest,
  RecordCustodyLogRequest,
  ApproveGradesRequest,
  AssignProctorRequest,
  AccountDto,
  CreateAccountRequest,
  UpdateAccountRequest,
  FeeTemplateDto,
  CreateFeeTemplateRequest,
  UpdateFeeTemplateRequest,
  DiscountTemplateDto,
  CreateDiscountTemplateRequest,
  StudentFeeDto,
  GenerateFeeRequest,
  PaymentDto,
  ProcessPaymentRequest,
  CurrencyDto,
  CurrencyInput,
  FolderDto,
  FolderContentsDto,
  CreateFolderRequest,
  UpdateFolderRequest,
  CreateCurriculumFolderRequest,
  DocumentDto,
  UploadDocumentRequest,
  UpdateDocumentRequest,
  DocumentRequirementDto,
  CreateDocumentRequirementRequest,
  UpdateDocumentRequirementRequest,
  StudentDocumentFulfillmentDto,
  PresignedUrlResponseDto,
  PresignRequest,
  ArchiveRequest,
  IntegrationDto,
  ConnectAppRequest,
  TemplateDto,
  CreateTemplateRequest,
  UpdateTemplateRequest,
  TemplateVersionDto,
  TemplateBindingDto,
  ValidationResultDto,
  ValidationIssueDto,
  ReportDefinitionDto,
  JournalEntryDto,
  CreateJournalEntryRequest,
  ReverseJournalRequest,
  SplitFeeRequest,
  RefundStudentFeeRequest,
  DuplicateCheckRequest,
  DuplicateCheckResponse,
  AiChatRequest as SdkAiChatRequest,
  AiChatResponse,
  AiMessage as SdkAiMessage,
  AiToolDefinition,
  AiStoredMessage as SdkAiStoredMessage,
  AiStoredSession as SdkAiStoredSession,
  AutopilotTaskDto,
  AutopilotDiagnosticsDto,
  ListTasksResponse,
} from "@orbis/sdk";

// ═══════════════════════════════════════════════════════════════
// SHARED ENVELOPES & ALIASES
// ═══════════════════════════════════════════════════════════════

export type SecretGradeEntryDto = {
  secret_number: string;
  component_code?: string | null;
  score?: number | string | null;
  max_score?: number | string | null;
  is_absent: boolean;
  is_excused: boolean;
  is_exempt: boolean;
  is_deprived: boolean;
  recorded_at?: string | null;
};

export type CostCenterDto = {
  id: string;
  org_id: string;
  parent_id?: string | null;
  path: string;
  depth: number;
  code: string;
  name: string;
  name_ar?: string | null;
  center_type: string;
  org_unit_id?: string | null;
  is_active: boolean;
  created_at: string;
  updated_at: string;
};

export type CreateCostCenterRequest = {
  code: string;
  name: string;
  name_ar?: string | null;
  center_type?: string;
  parent_id?: string | null;
  org_unit_id?: string | null;
};

export type UpdateCostCenterRequest = {
  name?: string;
  name_ar?: string | null;
  center_type?: string;
  org_unit_id?: string | null;
  is_active?: boolean;
};

export type AccountBalanceDto = {
  id: string;
  org_id: string;
  account_id: string;
  calendar_id?: string | null;
  org_unit_id?: string | null;
  cost_center_id?: string | null;
  currency_code: string;
  balance_key: string;
  opening_debit: string;
  opening_credit: string;
  period_debit: string;
  period_credit: string;
  base_opening_debit: string;
  base_opening_credit: string;
  base_period_debit: string;
  base_period_credit: string;
  updated_at: string;
};

export type AccountBalancesQuery = {
  calendar_id?: string;
  org_unit_id?: string;
  cost_center_id?: string;
  currency_code?: string;
};

export type SetOpeningBalanceRequest = {
  account_id: string;
  calendar_id?: string | null;
  org_unit_id?: string | null;
  cost_center_id?: string | null;
  currency_code: string;
  opening_debit: number | string;
  opening_credit: number | string;
};

export type DualCurrencyEntryRequest = {
  debit_account_id: string;
  debit_currency: string;
  debit_amount: number | string;
  credit_account_id: string;
  credit_currency: string;
  credit_amount: number | string;
  accounting_date?: string;
  description: string;
  org_unit_id?: string | null;
  debit_cost_center_id?: string | null;
  credit_cost_center_id?: string | null;
  entity_type?: string | null;
  entity_id?: string | null;
};

export type InterBranchEntryRequest = {
  from_org_unit_id: string;
  to_org_unit_id: string;
  from_account_id: string;
  to_account_id: string;
  currency_code: string;
  amount: number | string;
  accounting_date?: string;
  description: string;
  from_cost_center_id?: string | null;
  to_cost_center_id?: string | null;
};

export type AiAttachment = {
  document_id?: string | null;
  mime_type?: string | null;
  file_name?: string | null;
  data_base64?: string | null;
};

export type AiMessage = SdkAiMessage & {
  attachments?: AiAttachment[];
};

export type AiChatRequest = Omit<SdkAiChatRequest, "messages"> & {
  messages: AiMessage[];
};

export type AiStoredMessage = SdkAiStoredMessage & {
  attachments?: AiAttachment[];
};

export type AiStoredSession = Omit<SdkAiStoredSession, "messages"> & {
  messages: AiStoredMessage[];
};

export type ClassDto = SectionDto;
export type CreateClassRequest = CreateSectionRequest;
export type UpdateClassRequest = UpdateSectionRequest;
export type academicCalendarDto = AcademicCalendarDto;
export type progressionJobDto = ProgressionJobDto;

export interface ApiResponse<T> {
  data: T;
  requestId?: string;
}

export interface PaginatedResponse<T> {
  items: T[];
  count: number;
  nextCursor?: string | null;
  hasMore: boolean;
}

export interface PaginatedList<T> {
  items: T[];
  total_count: number;
  page: number;
  page_size: number;
  total_pages: number;
}

export interface OverrideRequestListParams {
  status?: string;
  role?: string;
  search?: string;
  mine?: boolean;
  page?: number;
  page_size?: number;
}

export type TimetableSolveMode = "full" | "incremental";
export type TimetableSolveStatus =
  | "pending"
  | "running"
  | "completed"
  | "failed"
  | "cancelled";

export interface TeacherConstraintDto {
  teacher_id: string;
  employment_type?: string | null;
  allowed_days?: number[] | null;
  min_slot_number?: number | null;
  max_slot_number?: number | null;
  max_weekly_hours?: number | null;
  min_weekly_hours?: number | null;
  max_daily_hours?: number | null;
  max_consecutive_hours?: number | null;
  preferred_period?: "early" | "late" | "any" | null;
}

export interface EmploymentTypeRuleDto {
  employment_type: string;
  allowed_days?: number[] | null;
  min_slot_number?: number | null;
  max_slot_number?: number | null;
  prefer_last_slots?: boolean;
  max_weekly_hours?: number | null;
  max_daily_hours?: number | null;
  max_consecutive_hours?: number | null;
  preferred_period?: "early" | "late" | "any" | null;
}

export interface SolverPreferencesDto {
  quota_unit?: "periods" | "clock_hours";
  minimize_teacher_gaps: boolean;
  minimize_section_gaps: boolean;
  spread_subject_across_days: boolean;
  max_same_subject_per_day: number;
  enforce_room_type_match: boolean;
  prefer_core_in_morning: boolean;
  enforce_room_capacity: boolean;
  default_max_daily_hours?: number | null;
  default_max_consecutive_hours?: number | null;
}

export interface TimetableProblem {
  job_id: string;
  org_id: string;
  period_id: string;
  mode: TimetableSolveMode;
  time_slots: Array<{
    id: string;
    slot_number: number;
    start_time: string;
    end_time: string;
    is_break: boolean;
    applicable_days: number[] | null;
  }>;
  rooms: Array<{
    id: string;
    name: string;
    capacity: number | null;
    room_type: string;
  }>;
  assignments: Array<{
    id: string;
    section_subject_id: string;
    section_id: string;
    subject_id: string;
    teacher_id: string;
    hour_index: number;
    requires_lab?: boolean | null;
    is_core?: boolean | null;
    student_count?: number | null;
    time_slot_id?: string | null;
    day_of_week?: number | null;
    room_id?: string | null;
  }>;
  pinned_lessons: Array<{
    id: string;
    section_id: string;
    teacher_id: string;
    subject_id: string;
    section_subject_id: string;
    time_slot_id: string;
    day_of_week: number;
    room_id: string | null;
  }>;
  unavailable_slots: Array<{
    teacher_id: string;
    day_of_week: number;
    time_slot_id: string;
  }>;
  teacher_constraints?: TeacherConstraintDto[];
  employment_type_rules?: EmploymentTypeRuleDto[];
  solver_preferences?: SolverPreferencesDto;
}

export interface TimetableSolveStatusDto {
  job_id: string;
  status: TimetableSolveStatus;
  score: string | null;
  best_solution: {
    job_id: string;
    assignments: TimetableProblem["assignments"];
    score: string | null;
  } | null;
  error: string | null;
}

export interface ExamTimeSlotDto {
  id: string;
  date: string;
  period: "morning" | "afternoon" | string;
  start_time?: string | null;
  end_time?: string | null;
}

export interface ExamRoomDto {
  id: string;
  name: string;
  capacity?: number | null;
}

export interface ExamAssignmentDto {
  id: string;
  exam_subject_id: string;
  subject_id: string;
  section_id: string;
  conflict_group_id?: number | null;
  unify_group_id?: string | null;
  is_core?: boolean | null;
  student_count?: number | null;
  pinned?: boolean | null;
  slot_id?: string | null;
}

export interface ExamUnavailableSlotDto {
  date: string;
  period?: string | null;
  section_id?: string | null;
}

export interface ExamProblem {
  job_id: string;
  org_id: string;
  exam_session_id: string;
  slots: ExamTimeSlotDto[];
  rooms?: ExamRoomDto[];
  assignments: ExamAssignmentDto[];
  max_exams_per_day: number;
  unavailable_slots?: ExamUnavailableSlotDto[];
  min_days_between_exams?: number | null;
  prefer_core_in_morning?: boolean;
}

export interface ExamSolveStatusDto {
  job_id: string;
  status: TimetableSolveStatus;
  score: string | null;
  best_solution: {
    job_id: string;
    assignments: ExamAssignmentDto[];
    score: string | null;
  } | null;
  error: string | null;
}

export interface TimetableSolverWireStatusDto {
  job_id: string;
  status: TimetableSolveStatus;
  score: string | null;
  best_solution: {
    job_id: string;
    assignments: Array<
      Omit<
        TimetableProblem["assignments"][number],
        "section_subject_id" | "section_id"
      > & {
        class_subject_id: string;
        class_id: string;
      }
    >;
    score: string | null;
  } | null;
  error: string | null;
}

export interface SolverSidecarStatusDto {
  is_running: boolean;
  is_healthy: boolean;
  endpoint_url: string;
  pid: number | null;
  active_jobs: number;
  idle_seconds: number;
  version?: string | null;
}

export type SolverSetupState = "idle" | "preparing" | "ready" | "failed";

export interface SolverSetupStatusDto {
  state: SolverSetupState;
  error: string | null;
  version?: string | null;
  latest_version?: string | null;
  update_available?: boolean;
  downloaded_bytes?: number | null;
  total_bytes?: number | null;
  progress_percent?: number | null;
}

export interface PersonDto {
  id: string;
  org_id?: string | null;
  first_name: string;
  middle_name?: string | null;
  last_name: string;
  first_name_ar?: string | null;
  middle_name_ar?: string | null;
  last_name_ar?: string | null;
  display_name?: string | null;
  full_name: string;
  full_name_ar?: string | null;
  national_id?: string | null;
  passport_number?: string | null;
  gender?: string | null;
  birth_date?: string | null;
  place_of_birth?: string | null;
  nationality?: string | null;
  blood_type?: string | null;
  marital_status?: string | null;
  medical_notes?: string | null;
  special_needs_notes?: string | null;
  phone?: string | null;
  email?: string | null;
  address?: string | null;
  avatar_url?: string | null;
  created_at: string;
  updated_at: string;
}

export interface UpdatePersonInput {
  first_name?: string | null;
  middle_name?: string | null;
  last_name?: string | null;
  first_name_ar?: string | null;
  middle_name_ar?: string | null;
  last_name_ar?: string | null;
  display_name?: string | null;
  national_id?: string | null;
  passport_number?: string | null;
  gender?: string | null;
  birth_date?: string | null;
  place_of_birth?: string | null;
  nationality?: string | null;
  blood_type?: string | null;
  marital_status?: string | null;
  medical_notes?: string | null;
  special_needs_notes?: string | null;
  phone?: string | null;
  email?: string | null;
  address?: string | null;
  avatar_url?: string | null;
}

export interface StudentDetailDto {
  student: StudentDto;
  person: PersonDto;
  enrollment?: EnrollmentDto | null;
}

export interface StudentFilterParams {
  study_mode?: string;
  period_id?: string;
  class_id?: string;
  status?: string;
  enrollment_status?: string;
  standing?: string;
  search?: string;
  page?: number;
  page_size?: number;
  sort_by?: string;
  sort_dir?: string;
  periodId?: string;
  sectionId?: string;
  pageSize?: number;
  sortBy?: string;
  sortDir?: string;
}

export interface EnrollmentFilterParams {
  period_id?: string;
  class_id?: string;
  student_id?: string;
  study_mode?: string;
  status?: string;
  page?: number;
  page_size?: number;
  sort_by?: string;
  sort_dir?: string;
  periodId?: string;
  sectionId?: string;
  studentId?: string;
  studyMode?: string;
  pageSize?: number;
  sortBy?: string;
  sortDir?: string;
}

export interface RegistrationFinanceInput {
  optional_fees?: Record<string, string>;
  discount_template_id?: string;
  discount_amount?: string;
}

export interface RegisterStudentInput extends RegistrationFinanceInput {
  person_id?: string;
  user_id?: string;
  student_number?: string;
  first_name: string;
  middle_name?: string;
  last_name: string;
  first_name_ar?: string;
  middle_name_ar?: string;
  last_name_ar?: string;
  display_name?: string;
  national_id?: string;
  passport_number?: string;
  gender?: string;
  birth_date?: string;
  place_of_birth?: string;
  nationality?: string;
  blood_type?: string;
  medical_notes?: string;
  special_needs_notes?: string;
  phone?: string;
  email?: string;
  address?: string;
  initial_period_id?: string;
  initial_section_id?: string;
  initial_class_id?: string;
  study_mode?: string;
  is_draft?: boolean;
  // Aliases for compatibility
  personId?: string;
  userId?: string;
  studentNumber?: string;
  firstName?: string;
  middleName?: string;
  lastName?: string;
  firstNameAr?: string;
  middleNameAr?: string;
  lastNameAr?: string;
  displayName?: string;
  nationalId?: string;
  passportNumber?: string;
  birthDate?: string;
  placeOfBirth?: string;
  bloodType?: string;
  medicalNotes?: string;
  specialNeedsNotes?: string;
  initialPeriodId?: string;
  initialSectionId?: string;
  studyMode?: string;
}

export interface BulkRegisterStudentCommandItem {
  row_index: number;
  registration: RegisterStudentInput;
  guardian_name?: string;
  guardian_phone?: string;
  guardian_relationship?: string;
}

export interface BulkRegisterItemCommandResultDto {
  row_index: number;
  success: boolean;
  student_id?: string;
  student_number?: string;
  error?: string;
  billing_warning?: string;
}

export interface BulkRegisterStudentCommandResultDto {
  total: number;
  succeeded: number;
  failed: number;
  items: BulkRegisterItemCommandResultDto[];
}

export interface ActiveJobDto {
  id: string;
  job_type: string;
  status: "running" | "completed" | "failed";
  progress: number;
  total: number;
  processed: number;
  succeeded: number;
  failed: number;
  error?: string | null;
  updated_at: number;
  fee_counts?: BulkFeeCounts;
}

export interface BulkRegisterJobDto {
  id: string;
  status: "running" | "completed" | "failed";
  total: number;
  processed: number;
  succeeded: number;
  failed: number;
  result?: BulkRegisterStudentCommandResultDto;
  error?: string;
  override_targets?: import("./period-override").PeriodOverrideTarget[];
}

export interface BulkTransferStudentCommandItem {
  enrollment_id: string;
  target_section_id: string;
  reason?: string;
}

export interface BulkTransferStudentCommandItemResult {
  enrollment_id: string;
  success: boolean;
  error?: string;
}

export interface BulkTransferStudentCommandResultDto {
  total: number;
  succeeded: number;
  failed: number;
  items: BulkTransferStudentCommandItemResult[];
}

export interface BulkRegisterEmployeeJobDto {
  id: string;
  status: "running" | "completed" | "failed";
  total: number;
  processed: number;
  succeeded: number;
  failed: number;
  result?: {
    total: number;
    succeeded: number;
    failed: number;
    items: Array<{
      row_index: number;
      success: boolean;
      employee_id?: string;
      employee_number?: string;
      user_id?: string;
      error?: string;
    }>;
  };
  error?: string;
}

export interface UpdateStudentStatusInput {
  student_id: string;
  status: string;
  reason?: string;
  studentId?: string;
}

export interface UpdateStudentProfileInput {
  student_id: string;
  first_name?: string;
  middle_name?: string;
  last_name?: string;
  first_name_ar?: string;
  middle_name_ar?: string;
  last_name_ar?: string;
  display_name?: string;
  national_id?: string;
  passport_number?: string;
  gender?: string;
  birth_date?: string;
  place_of_birth?: string;
  nationality?: string;
  blood_type?: string;
  medical_notes?: string;
  special_needs_notes?: string;
  phone?: string;
  email?: string;
  address?: string;
  avatar_url?: string;
  // Aliases
  studentId?: string;
  firstName?: string;
  middleName?: string;
  lastName?: string;
  firstNameAr?: string;
  middleNameAr?: string;
  lastNameAr?: string;
  displayName?: string;
  nationalId?: string;
  passportNumber?: string;
  birthDate?: string;
  placeOfBirth?: string;
  bloodType?: string;
  medicalNotes?: string;
  specialNeedsNotes?: string;
  avatarUrl?: string;
}

export interface ChangeStudyModeInput {
  enrollment_id: string;
  study_mode: string;
  reason?: string;
  enrollmentId?: string;
  studyMode?: string;
}

export interface TransferClassInput {
  enrollment_id: string;
  target_class_id: string;
  reason?: string;
  enrollmentId?: string;
  targetSectionId?: string;
}

export interface ReportJobStatusDto {
  job_id: string;
  status: string;
  output_size_bytes?: number | null;
  error_message?: string | null;
}

export interface AiCustomReportRequest {
  report_code: string;
  title: string;
  columns: string[];
  parameters: Record<string, unknown>;
  output_format: string;
  locale: string;
  template_id?: string | null;
}

export interface AiCustomReportResponse {
  job_id: string;
  status: string;
  title: string;
  output_format: string;
}

export interface BulkApprovalActionDto {
  override_type: string;
  count: number;
  label: string;
  label_ar: string;
}

export interface BulkApproveResponse {
  approved_count: number;
  failed_count: number;
  billing_warnings: string[];
}

export type ReportExtractionScope =
  | { kind: "student"; student_id: string }
  | { kind: "student_group"; student_ids: string[] }
  | { kind: "section"; section_id: string }
  | { kind: "section_group"; section_ids: string[] }
  | { kind: "grade"; grade_id?: string; level?: string }
  | { kind: "organization" }
  | { kind: "org_unit"; org_unit_path: string };

export interface BatchPrintParams {
  scope?: ReportExtractionScope;
  previewLimit?: number;
  sourceKey?: string;
  entityType?: string;
  entityIds?: string[];
  templateId?: string;
  title?: string;
  reportCode?: string;
  parameters?: Record<string, unknown>;
  batchConfig: Record<string, unknown>;
  locale?: string;
}

export interface StudentFeeFilterParams {
  period_id?: string;
  student_id?: string;
  enrollment_id?: string;
  feeTemplate_id?: string;
  org_unit_id?: string;
  currency_code?: string;
  from_date?: string;
  to_date?: string;
  status?: string;
  is_overdue?: boolean;
  search?: string;
  page?: number;
  page_size?: number;
  sort_by?: string;
  sort_dir?: string;
}

export interface StudentFeeSummaryDto {
  currency: string;
  due: number;
  paid: number;
  balance: number;
}

export interface FinanceCurrencyOverviewDto {
  currency: string;
  due: string | number;
  paid: string | number;
  balance: string | number;
  receipts_total: string | number;
  collection_rate: number;
}

export interface BranchReceivableOverviewDto {
  id: string;
  name: string;
  name_ar?: string | null;
  balance: string | number;
  currency: string;
}

export interface OverdueDebtorOverviewDto {
  student_id: string;
  student_number?: string | null;
  student_name: string;
  student_name_ar?: string | null;
  class_name?: string | null;
  class_name_ar?: string | null;
  remaining: string | number;
  days_late: number;
  due_date: string;
  currency: string;
}

export type FinanceOverviewFilter = Pick<
  StudentFeeFilterParams,
  "org_unit_id" | "from_date" | "to_date" | "currency_code"
> & { cost_center_id?: string };

export interface TreasuryMovementDto {
  debits: string | number;
  credits: string | number;
  net: string | number;
}

export interface FinanceOverviewDto {
  treasury: {
    currency: string;
    totals: TreasuryMovementDto;
    periods: { date: string; movement: TreasuryMovementDto }[];
    daily: boolean;
    chart_max: string | number;
  }[];
  summaries_by_currency: FinanceCurrencyOverviewDto[];
  branch_receivables: BranchReceivableOverviewDto[];
  overdue_debtors: OverdueDebtorOverviewDto[];
}

export interface PaymentFilterParams {
  fee_id?: string;
  student_id?: string;
  enrollment_id?: string;
  org_unit_id?: string;
  currency_code?: string;
  method?: string;
  from_date?: string;
  to_date?: string;
  search?: string;
  page?: number;
  page_size?: number;
  sort_by?: string;
  sort_dir?: string;
}

export interface StatementTransactionItemDto {
  id: string;
  date: string;
  reference_number: string;
  source_type: string;
  source_id?: string | null;
  description: string;
  description_ar?: string | null;
  debit: number | string;
  credit: number | string;
  running_balance: number | string;
  contra_account_name?: string | null;
}

export interface StatementCurrencyBreakdownDto {
  currency: string;
  opening_balance: number | string;
  total_debit: number | string;
  total_credit: number | string;
  closing_balance: number | string;
  transactions: StatementTransactionItemDto[];
}

export interface StatementResponseDto extends StatementCurrencyBreakdownDto {
  account_id?: string | null;
  account_code?: string | null;
  account_name?: string | null;
  account_name_ar?: string | null;
  entity_type?: string | null;
  entity_id?: string | null;
  currency_breakdown?: StatementCurrencyBreakdownDto[];
}

export interface StatementFilterParams {
  account_id?: string;
  entity_type?: string;
  entity_id?: string;
  start_date?: string;
  end_date?: string;
  currency_code?: string;
  currency?: string;
  all_currencies?: boolean;
}

export interface ProcessDisbursementRequest {
  additional_lines?: Array<{
    beneficiary_account_id: string;
    amount: number | string;
    notes?: string;
  }>;
  treasury_account_id: string;
  beneficiary_account_id: string;
  amount: number | string;
  currency_code?: string;
  payment_method?: string;
  reference?: string;
  beneficiary_name?: string;
  beneficiary_type?: string;
  beneficiary_id?: string;
  notes?: string;
  voucher_date?: string;
}

export interface CreateSubAccountRequest {
  parent_id?: string;
  parent_code?: string;
  code?: string;
  name: string;
  name_ar?: string;
  entity_type?: string;
  entity_id?: string;
  currency_code?: string;
}

export interface SettleGatewayPayoutRequest {
  clearing_account_id?: string;
  bank_account_id: string;
  gross_amount: number | string;
  fee_amount: number | string;
  net_amount: number | string;
  payout_reference: string;
  accounting_date?: string;
}

export interface PayrollItemInputDto {
  employee_id: string;
  employee_name: string;
  is_academic: boolean;
  base_salary: number | string;
  allowances: number | string;
  deductions: number | string;
  other_withholdings?: number | string;
  gosi_deduction: number | string;
  net_salary: number | string;
}

export interface PostPayrollRequest {
  payroll_period: string;
  accounting_date: string;
  items: PayrollItemInputDto[];
}

export interface DisbursePayrollRequest {
  bank_account_id: string;
  payroll_period: string;
  amount?: number | string;
  notes?: string;
}

export interface PrerequisiteCheckResultDto {
  subject_id: string;
  prerequisite_subject_id: string;
  requirement_type: string;
  is_satisfied: boolean;
  min_score_required?: number | null;
  current_score?: number | null;
  failure_reason?: string | null;
}

export type SubmitOverrideRequestInput = SubmitOverrideRequest;

export interface ApproveOverrideInput {
  request_id: string;
  notes?: string;
  requestId?: string;
}

export interface RejectOverrideInput {
  request_id: string;
  reason: string;
  requestId?: string;
}

export interface PromotionSettingsDto {
  financial_clearance_mode: "ignore" | "warn" | "block";
  check_attendance: boolean;
  auto_assess_target_fees: boolean;
  level_progression_order: string[];
}

export interface WorkflowPolicyCatalogItemDto {
  override_type: string;
  risk_level: string;
  default_unit_roles: string[];
  default_org_roles: string[];
  default_expires_days: number;
  unit_roles: string[];
  org_roles: string[];
  expires_days?: number | null;
}

export interface WorkflowApprovalPolicyRuleDto {
  unit_roles: string[];
  org_roles: string[];
  expires_days?: number | null;
}

export interface WorkflowApprovalSettingsDto {
  policies: Record<string, WorkflowApprovalPolicyRuleDto>;
}

export interface ExamSolverPreferencesDto {
  scope: "unscheduled" | "all";
  max_exams_per_day: number;
  min_days_between_exams: number;
  morning_start: string;
  morning_end: string;
  afternoon_enabled: boolean;
  afternoon_start: string;
  afternoon_end: string;
  exclude_weekends: boolean;
  unify_same_subject: boolean;
  enforce_capacity: boolean;
  conflict_same_subject: boolean;
  prefer_core_in_morning: boolean;
}

export interface TimetableRulesSettingsDto {
  employment_type_rules: EmploymentTypeRuleDto[];
  solver_preferences?: SolverPreferencesDto | null;
  exam_solver_preferences?: ExamSolverPreferencesDto | null;
  teacher_constraints: Record<string, TeacherConstraintDto>;
  unavailable_slots: Array<{
    teacher_id: string;
    day_of_week: number;
    time_slot_id: string;
  }>;
}

export type OrganizationSettingsDto = SdkOrganizationSettingsDto & {
  promotion?: PromotionSettingsDto;
  security?: SecuritySettings;
  workflow?: WorkflowApprovalSettingsDto;
  timetable_rules?: TimetableRulesSettingsDto;
};

export interface StudentProgressionItemDto {
  student_id: string;
  student_number?: string | null;
  student_name?: string | null;
  student_name_ar?: string | null;
  enrollment_id: string;
  source_section_id?: string | null;
  target_section_id?: string | null;
  decision: string;
  reason?: string;
  final_gpa?: string | number | null;
  overall_percentage?: string | number | null;
  attendance_rate?: string | number | null;
  failed_subjects_count?: number;
  academic_status?: string | null;
  failed_subjects?: string[];
  financial_balance_due?: string | number;
  has_financial_hold?: boolean;
  already_enrolled_in_target?: boolean;
  manual_override?: boolean;
  override_reason?: string | null;
}

export interface ProgressionDetailDto {
  id: string;
  job_id: string;
  student_id: string;
  enrollment_id: string;
  target_enrollment_id?: string | null;
  source_section_id?: string | null;
  target_section_id?: string | null;
  decision: string;
  reason: string;
  manual_override: boolean;
  override_by?: string | null;
  override_reason?: string | null;
  final_gpa?: string | number | null;
  attendance_rate?: string | number | null;
  created_at: string;
}

export interface ProgressionFeeAssessmentSummaryDto {
  promotion_job_id: string;
  enrollment_count: number;
  invoices_created: number;
}

export interface AssessEnrollmentFeesResultDto {
  queued?: boolean;
  assessed_count: number;
  fees: unknown[];
}

export interface PromoteCohortInput {
  source_period_id: string;
  target_period_id: string;
  job_name: string;
  items: StudentProgressionItemDto[];
  auto_assess_fees?: boolean;
  sourcePeriodId?: string;
  targetPeriodId?: string;
  jobName?: string;
}

export interface AuditLogDto {
  id: string;
  org_id?: string;
  user_id?: string | null;
  action: string;
  entity_type: string;
  entity_id?: string | null;
  ip_address?: string | null;
  metadata?: string | null;
  details?: unknown;
  created_at: string;
}

export interface IntegrationStatusResponse {
  connected: boolean;
  is_enabled: boolean;
  is_healthy?: boolean | null;
  health_error?: string | null;
  config?: IntegrationDto | null;
}

export interface MulverseConnectionDto {
  connected: boolean;
  customer_id: string | null;
  application_customer_id: string | null;
}

export interface MulverseDeploymentDto {
  id: string;
  name: string;
  environment: string;
  status: string;
  verification_status: string;
  created_at: string;
  updated_at: string;
}

export interface MulverseEndpointDto {
  id: string;
  deployment_id: string;
  url: string;
  network_scope: string;
  status: string;
  created_at: string;
  updated_at: string;
}

export interface MulverseDeploymentRequest {
  name: string;
  environment: string;
}

export interface MulverseEndpointRequest {
  url: string;
  network_scope: "public" | "local_network";
}

export interface MulverseEndpointUpdateRequest {
  url?: string;
  status?: "active" | "pending" | "disabled";
}

// ── Document & Storage Types ──────────────────────────────────────────────

export interface StorageUploadRequest {
  file: File | Blob;
  name?: string;
  category?: string;
  entity_type?: string;
  entity_id?: string;
  org_unit_id?: string;
  folder_id?: string;
  asset_type?: string;
  description?: string;
  calendar_id?: string;
  term_id?: string;
  tags?: string;
  visibility?: string;
}

// ── Connection & Database Management Types (Desktop / Hybrid) ─────────────

export type ConnectionMode = "local" | "api";

export interface LocalConfig {
  db_filename: string;
  custom_path?: string;
  wal_mode?: boolean;
  busy_timeout_ms?: number;
}

export interface ApiConfig {
  server_url: string;
}

export interface DatabaseSettingsDto {
  auto_backup_enabled: boolean;
  auto_backup_interval_hours: number;
  backup_dir?: string;
  max_backup_files: number;
  last_backup_timestamp?: string;
  last_backup_path?: string;
  integrity_check_on_startup: boolean;
}

export interface ConnectionConfig {
  mode: ConnectionMode;
  local?: LocalConfig;
  api?: ApiConfig;
  settings?: DatabaseSettingsDto;
}

export interface ConnectionValidation {
  is_valid: boolean;
  mode: string;
  message: string;
  resolved_url?: string;
  resolved_path?: string;
}

export interface RemoteHealthResult {
  reachable: boolean;
  status?: string;
  version?: string;
  api_version?: string;
  latency_ms: number;
  error?: string;
}

export interface DatabaseStatusDto {
  mode: "local" | "direct" | "api" | "remote";
  state:
    | "connected"
    | "disconnected"
    | "connecting"
    | "migration_required"
    | "warning"
    | "error"
    | "not_found";
  database_name: string;
  connection_target: string;
  file_size_bytes?: number;
  file_size_formatted?: string;
  schema_version: string;
  applied_migrations_count: number;
  total_migrations_count: number;
  pending_migrations: string[];
  is_compatible: boolean;
  journal_mode?: string;
  integrity_status?: string;
  last_backup_timestamp?: string;
  last_backup_path?: string;
  last_connected_at?: string;
  error_message?: string;
}

export interface BackupResultDto {
  success: boolean;
  backup_path: string;
  file_size_bytes: number;
  file_size_formatted: string;
  duration_ms: number;
  timestamp: string;
  integrity_verified: boolean;
  message: string;
}

export interface BackupInspectionDto {
  is_valid: boolean;
  file_path: string;
  file_size_bytes: number;
  file_size_formatted: string;
  schema_version: string;
  applied_migrations_count: number;
  is_compatible: boolean;
  error?: string;
}

export interface RestoreResultDto {
  success: boolean;
  message: string;
  pre_restore_backup_path?: string;
  applied_migrations: string[];
  duration_ms: number;
}

export interface IntegrityResultDto {
  is_healthy: boolean;
  status: string;
  details: string[];
  checked_at: string;
}

export interface OptimizeResultDto {
  success: boolean;
  message: string;
  size_before_bytes: number;
  size_after_bytes: number;
  space_freed_bytes: number;
  space_freed_formatted: string;
}

export interface MigrationResultDto {
  success: boolean;
  applied_migrations: string[];
  total_applied: number;
  message: string;
}

export interface ConnectResult {
  connected: boolean;
  mode: string;
  server_url?: string;
  server_version?: string;
  message: string;
}

// ── System & Bootstrap Types ──────────────────────────────────

export interface HealthResponse {
  status: string;
  version: string;
  api_version: string;
  database_connected: boolean;
  has_organization: boolean;
  schema_version: string;
}

export type OrgLifecycleState =
  | "empty"
  | "core_ready"
  | "ready_with_setup"
  | "operational";

export interface SetupItem {
  key: string;
  label: string;
  label_ar: string;
  is_required: boolean;
  is_completed: boolean;
}

export interface OrganizationReadiness {
  state: OrgLifecycleState;
  org_id?: string;
  org_name?: string;
  has_organization: boolean;
  has_admin: boolean;
  has_academic_calendar: boolean;
  has_classes: boolean;
  has_subjects: boolean;
  pending_setup_items: SetupItem[];
}

export interface ReleaseNoteItem {
  title: string;
  description: string;
}

export interface ReleaseNoteSection {
  type:
    | "feature"
    | "improvement"
    | "fix"
    | "security"
    | "breaking"
    | "technical";
  title: string;
  items: ReleaseNoteItem[];
}

export interface ReleaseChangelogItem {
  version: string;
  title: string;
  subtitle?: string;
  published_at?: string;
  body?: string;
  sections?: ReleaseNoteSection[];
  images?: string[];
  resources?: ReleaseResource[];
  is_current: boolean;
  is_latest: boolean;
  html_url: string;
}

export interface ReleaseResource {
  name: string;
  url: string;
  size: number;
}

export interface SystemEnvironmentInfo {
  os_locale: string | null;
  timezone: string | null;
}

export interface AppInfo {
  name: string;
  version: string;
  build_profile: string;
  target_os: string;
  target_arch?: string;
}

export interface UpdateCheckResult {
  current_version: string;
  latest_version: string;
  has_update: boolean;
  release_notes?: string;
  release_date?: string;
  release_url?: string;
  channel: string;
  status: "up_to_date" | "update_available" | "checking_failed" | "unavailable";
  error_message?: string;
}

export interface ReleaseNotesState {
  schemaVersion: number;
  lastSeenVersion?: string | null;
  initialized: boolean;
}

export interface EnvironmentDetectionResult {
  detected_locale: string;
  detected_language: string;
  country_code: string;
  country_name_en: string;
  country_name_ar: string;
  flag_emoji: string;
  timezone: string;
  timezone_offset: string;
  timezone_offset_hours: number;
  currency_code: string;
  currency_symbol_en: string;
  currency_symbol_ar: string;
  currency_name_en: string;
  currency_name_ar: string;
  is_hijri_recommended: boolean;
  date_format: string;
  suggested_academic_calendar: string;
  suggested_academic_calendar_ar: string;
}

export interface SlugGenerationResult {
  slug: string;
  is_available: boolean;
  suggestions: string[];
}

export interface BootstrapRequest {
  institution_type: string;
  organization_name: string;
  organization_name_ar?: string;
  organization_slug?: string;
  organization_code?: string;
  country_name?: string;
  ministry_name?: string;
  region_name?: string;
  educational_track?: string;
  organization_size?: string;
  country_code?: string;
  city?: string;
  phone?: string;
  website?: string;
  tax_id?: string;
  license_number?: string;
  mulverse_node_id?: string;
  timezone: string;
  locale: string;
  date_format?: string;
  format_locale?: string;
  time_format?: "locale" | "12-hour" | "24-hour";
  is_hijri_enabled?: boolean;
  base_currency_code?: string;
  primary_color?: string;
  admin_first_name: string;
  admin_last_name: string;
  admin_first_name_ar?: string;
  admin_last_name_ar?: string;
  admin_email: string;
  admin_password: string;
  admin_phone?: string;
}

export interface BootstrapResult {
  success: boolean;
  organization_id: string;
  organization_name: string;
  organization_slug: string;
  institution_type: string;
  admin_user_id: string;
  admin_email: string;
  setup_required: boolean;
  warnings: string[];
}

export interface BootstrapStatusResponse {
  status: "required" | "in_progress" | "completed";
  organization_id?: string | null;
  organization_name?: string | null;
  organization_name_ar?: string | null;
  institution_type?: string | null;
  has_admin: boolean;
  manifest_status?: string | null;
  current_stage?: string | null;
  completed_stages?: number;
  failed_stages?: number;
  total_stages?: number;
  country_profile_version?: number | null;
}

export interface CompleteOrganizationOnboardingRequest {
  orgId?: string;
  profile: {
    institutionType: string;
    name: string;
    nameAr?: string;
    baseCurrencyCode: string;
    timezone: string;
    locale: string;
    studentNumberPattern?: string;
    requiredFields?: Record<string, unknown>;
    activeFields?: Record<string, unknown>;
    preventDuplicates?: Record<string, unknown>;
    requiredDocuments?: string[];
  };
  calendar: {
    academicCalendarName: string;
    academicCalendarNameAr?: string;
    startDate: string;
    endDate: string;
    periods: Array<{
      id?: string;
      parentId?: string;
      name: string;
      nameAr?: string;
      periodType: string;
      startDate: string;
      endDate: string;
    }>;
  };
  academics: {
    classes: Array<{
      name: string;
      nameAr?: string;
      level: string;
      division?: string;
    }>;
    subjects: Array<{
      code: string;
      name: string;
      nameAr?: string;
      isCore: boolean;
    }>;
    timeSlots?: Array<{
      name: string;
      nameAr?: string;
      startTime: string;
      endTime: string;
      dayOfWeek?: number;
      isBreak?: boolean;
      breakType?: string;
    }>;
    workingDays?: number[];
  };
  facilities?: {
    buildings: string[];
    rooms: Array<{
      name: string;
      nameAr?: string;
      roomType: string;
      capacity: number;
      floor?: number;
      building?: string;
    }>;
  };
  finance?: {
    initializeChartOfAccounts?: boolean;
    taxRate?: number;
    feeTemplates?: Array<{
      code: string;
      name: string;
      nameAr?: string;
      category: string;
      defaultAmount: number;
      applicableLevels?: string[];
      frequency: string;
      isMandatory?: boolean;
    }>;
    discountTemplates?: Array<{
      code: string;
      name: string;
      nameAr?: string;
      discountType: string;
      value: number;
      isApprovalRequired?: boolean;
      isAutoApply?: boolean;
      isStackable?: boolean;
      priority?: number;
    }>;
  };
}

export interface OnboardingResult {
  success: boolean;
  orgId: string;
  readiness: OrganizationReadiness;
}

export interface EntitlementResult {
  status: string;
  plan?: string;
  max_users?: number;
  max_students?: number;
  features: string[];
  expires_at?: string;
  grace_period_until?: string;
}

export type StartupPhase =
  | "loading"
  | "connection_setup"
  | "connecting"
  | "bootstrap"
  | "login"
  | "ready"
  | "error";

export interface EmployeeFilterInput {
  query?: string;
  employee_type?: string;
  department?: string;
  status?: string;
  org_unit_id?: string;
  page?: number;
  page_size?: number;
}

export interface BulkRegisterEmployeeCommandItem {
  row_index: number;
  registration: RegisterEmployeeRequest;
}

export interface BulkRegisterEmployeeItemCommandResultDto {
  row_index: number;
  success: boolean;
  employee_id?: string;
  employee_number?: string;
  user_id?: string;
  error?: string;
}

export interface BulkRegisterEmployeeCommandResultDto {
  total: number;
  succeeded: number;
  failed: number;
  items: BulkRegisterEmployeeItemCommandResultDto[];
}

// ═══════════════════════════════════════════════════════════════
// ONBOARDING & DAG READINESS
// ═══════════════════════════════════════════════════════════════

export type OnboardingTaskCategory =
  | "organization"
  | "calendar"
  | "academics"
  | "assessment"
  | "finance"
  | "students"
  | "templates"
  | "integrations";

export type OnboardingTaskStatus =
  | "not_started"
  | "in_progress"
  | "completed"
  | "blocked"
  | "optional"
  | "not_applicable";

export interface SetupTaskDto {
  id: string;
  category: OnboardingTaskCategory;
  title: string;
  title_ar: string;
  description: string;
  description_ar: string;
  is_required: boolean;
  status: OnboardingTaskStatus;
  dependencies: string[];
  progress: number;
  route: string;
  action_type: string;
  institution_types: string[];
  required_permissions: string[];
  completion_condition: string;
  blocking_reason?: string;
  blocking_reason_ar?: string;
  metadata?: Record<string, unknown>;
}

export interface CategoryProgressDto {
  category: OnboardingTaskCategory;
  label: string;
  label_ar: string;
  total_tasks: number;
  completed_tasks: number;
  progress_percentage: number;
}

export interface OnboardingStateDto {
  org_id: string;
  org_name: string;
  institution_type: string;
  total_tasks: number;
  completed_tasks: number;
  required_tasks: number;
  required_completed: number;
  optional_tasks: number;
  optional_completed: number;
  blocked_tasks: number;
  progress_percentage: number;
  required_progress_percentage: number;
  is_institution_ready: boolean;
  tasks: SetupTaskDto[];
  categories: CategoryProgressDto[];
  recommended_next_task?: SetupTaskDto;
  warnings: string[];
}

export interface ProvisionDefaultsReqDto {
  calendar_id?: string;
  academic_calendar_name?: string;
  academic_calendar_name_ar?: string;
  start_date?: string;
  end_date?: string;
  provision_academic_calendar?: boolean;
  provision_default_academic_periods?: boolean;
  provision_stages_and_grades?: boolean;
  provision_subjects?: boolean;
  provision_assessment_scheme?: boolean;
  provision_tuition_fee_template?: boolean;
  provision_discount_templates?: boolean;
  provision_hijri_school_calendar?: boolean;
  hijri_start_year?: number;
  hijri_start_month?: number;
  hijri_start_day?: number;
  hijri_month_lengths?: number[];
  provision_time_slots?: boolean;
  enable_period_autopilot?: boolean;
  stage_codes?: string[];
  level_codes?: string[];
}

export interface ProvisionDefaultsResultDto {
  success: boolean;
  created_items: string[];
  state: OnboardingStateDto;
}

export interface OfficialCalendarTemplateDto {
  code: string;
  name: string;
  name_ar: string;
  country: string;
  country_name: string;
  country_name_ar: string;
  hijri_year: number;
  gregorian_years: string;
  decision_number?: string;
  decision_date?: string;
  authority: string;
  authority_ar: string;
}

export interface ApplyCalendarTemplateRequest {
  template_code: string;
}

export interface EducationLevelDto {
  code: string;
  name: string;
  name_ar: string;
  order: number;
  track?: string | null;
}

export interface EducationStageDto {
  code: string;
  name: string;
  name_ar: string;
  order: number;
  levels: EducationLevelDto[];
}

export interface RegulatoryAuthorityDto {
  institution_type: string;
  ministry_name: string;
  ministry_name_ar: string;
}

export interface DefaultSubjectDto {
  code: string;
  name: string;
  name_ar: string;
  is_core: boolean;
  credit_hours: number;
  institution_type: string;
}

export interface CalendarDefaultsDto {
  suggested_name: string;
  suggested_name_ar: string;
  start_date: string;
  end_date: string;
  hijri_start_year: number;
  hijri_start_month: number;
  hijri_start_day: number;
  hijri_month_lengths: number[];
  selected_study_days: number[];
  periods_summary: PeriodSummaryDto[];
  assessment_schemes: AssessmentSchemeSummaryDto[];
  timetable_slots: TimeSlotSummaryDto[];
  education_stages?: EducationStageDto[];
  default_subjects?: DefaultSubjectDto[];
  authority?: RegulatoryAuthorityDto | null;
}

export interface PeriodSummaryDto {
  code: string;
  name: string;
  name_ar: string;
  period_type: string;
  period_kind: string;
  sort_order: number;
  parent_code?: string;
}

export interface AssessmentSchemeSummaryDto {
  name: string;
  name_ar: string;
  scheme_type: string;
  max_score: number;
  passing_score: number;
  description_ar: string;
}

export interface TimeSlotSummaryDto {
  slot_index: number;
  name: string;
  name_ar: string;
  start_time: string;
  end_time: string;
  is_break: boolean;
  break_type?: string;
}

export type RoundingMode =
  | "round_half_up"
  | "round_up"
  | "round_down"
  | "truncate";
export type RankingScope = "class" | "grade_level" | "org_unit" | "cohort";
export type TiePolicy = "standard_competition" | "dense" | "fractional";
export type AcademicStatus =
  | "passed"
  | "passed_with_honors"
  | "conditional_pass"
  | "failed"
  | "incomplete"
  | "absent"
  | "probation"
  | "withdrawn";

export interface ComponentScore {
  code: string;
  name: string;
  name_ar?: string | null;
  score: number;
  max_score: number;
}

export interface PeriodComponentScores {
  components: ComponentScore[];
  total: number;
  total_max: number;
}

export interface PeriodAssessmentResult {
  period_id: string;
  period_code: string;
  period_name: string;
  period_name_ar?: string | null;
  breakdown: PeriodComponentScores;
}

export interface SubjectTermResult {
  subject_id: string;
  subject_code: string;
  subject_name: string;
  subject_name_ar?: string | null;
  credit_hours: number;
  monthly_results: PeriodAssessmentResult[];
  monthly_average: number;
  monthly_contribution: number;
  monthly_contribution_max: number;
  term_final_exam?: number | null;
  term_final_exam_max: number;
  term_total: number;
  term_max: number;
  percentage: number;
  letter_grade?: string | null;
  status: AcademicStatus;
}

export interface SubjectAnnualResult {
  subject_id: string;
  subject_code: string;
  subject_name: string;
  subject_name_ar?: string | null;
  credit_hours: number;
  term_1_result?: SubjectTermResult | null;
  term_2_result?: SubjectTermResult | null;
  term_results?: Array<{
    term_id?: string | null;
    term_code: string;
    term_name: string;
    term_name_ar: string;
    weighted_contribution: number;
    result?: SubjectTermResult | null;
  }>;
  annual_total: number;
  annual_max: number;
  percentage: number;
  letter_grade?: string | null;
  status: AcademicStatus;
}

export interface StudentTermReportCard {
  student_id: string;
  student_name: string;
  student_name_ar?: string | null;
  student_number?: string | null;
  section_id: string;
  section_name: string;
  section_name_ar?: string | null;
  period_id: string;
  period_name: string;
  subjects: SubjectTermResult[];
  total_score: number;
  max_possible_score: number;
  overall_percentage: number;
  gpa?: number | null;
  rank_in_class?: number | null;
  rank_in_grade?: number | null;
  total_students_in_class: number;
  total_students_in_grade: number;
  status: AcademicStatus;
  calculated_at: string;
}

export interface StudentAnnualReportCard {
  student_id: string;
  student_name: string;
  student_name_ar?: string | null;
  student_number?: string | null;
  section_id: string;
  section_name: string;
  section_name_ar?: string | null;
  calendar_id: string;
  academic_calendar_name: string;
  subjects: SubjectAnnualResult[];
  total_score: number;
  max_possible_score: number;
  overall_percentage: number;
  cumulative_gpa?: number | null;
  rank_in_class?: number | null;
  rank_in_grade?: number | null;
  total_students_in_class: number;
  total_students_in_grade: number;
  status: AcademicStatus;
  calculated_at: string;
}

export interface StudentCertificateReportCard {
  student_id: string;
  student_name: string;
  student_name_ar?: string | null;
  student_number?: string | null;
  section_id: string;
  section_name: string;
  section_name_ar?: string | null;
  calendar_id: string;
  academic_calendar_name: string;
  /** "basic_grade9" or "secondary_thanawiya" */
  certificate_type: string;
  subjects: SubjectTermResult[];
  total_score: number;
  max_possible_score: number;
  overall_percentage: number;
  rank_in_class?: number | null;
  rank_in_grade?: number | null;
  total_students_in_class: number;
  total_students_in_grade: number;
  status: AcademicStatus;
  calculated_at: string;
}

export interface AcademicPolicy {
  org_id: string;
  passing_threshold_percentage: number;
  honors_threshold_percentage: number;
  minimum_final_exam_score?: number | null;
  max_failed_subjects_for_conditional_pass: number;
  rounding_mode: RoundingMode;
  decimal_places: number;
  ranking_scope: RankingScope;
  tie_policy: TiePolicy;
  ranking_enabled: boolean;
  max_displayed_rank?: number | null;
  show_tied_rank_label?: boolean;
}

export type DecimalValue = number | string;

export type CalculationUnit =
  | { type: "dimensionless" }
  | { type: "score"; scale: string }
  | { type: "credit" }
  | { type: "count" }
  | { type: "custom"; scale: string };

export interface CalculationWeightedItem {
  node: CalculationExpression;
  weight: DecimalValue;
}

export type CalculationExpression =
  | { type: "literal"; value: DecimalValue }
  | { type: "measure_literal"; value: DecimalValue; unit: CalculationUnit }
  | { type: "variable"; name: string }
  | {
      type: "add" | "multiply";
      operands: CalculationExpression[];
      left?: CalculationExpression | null;
      right?: CalculationExpression | null;
    }
  | {
      type: "subtract" | "divide";
      left: CalculationExpression;
      right: CalculationExpression;
    }
  | { type: "max" | "min" | "average"; operands: CalculationExpression[] }
  | {
      type: "weighted_sum";
      items: CalculationWeightedItem[];
      normalize: boolean;
    }
  | {
      type: "convert";
      value: CalculationExpression;
      from: CalculationUnit;
      to: CalculationUnit;
      factor: DecimalValue;
      offset: DecimalValue;
    };

export type CalculationRoundingMode =
  | "round_half_up"
  | "round_up"
  | "round_down"
  | "truncate";

export interface CalculationRoundingRule {
  mode: CalculationRoundingMode;
  decimal_places: number;
}

export interface CalculationInput {
  name: string;
  unit: CalculationUnit;
  minimum?: DecimalValue | null;
  maximum?: DecimalValue | null;
  is_required: boolean;
}

export interface CalculationOutput {
  name: string;
  unit: CalculationUnit;
  expression: CalculationExpression;
  rounding?: CalculationRoundingRule | null;
}

export interface CalculationGradeBand {
  code: string;
  label: string;
  minimum_score: DecimalValue;
}

export interface CalculationOutcomePolicy {
  unit: CalculationUnit;
  pass_at_or_above?: DecimalValue | null;
  honors_at_or_above?: DecimalValue | null;
  grade_bands: CalculationGradeBand[];
}

export interface CalculationPlan {
  version: number;
  inputs: CalculationInput[];
  outputs: CalculationOutput[];
}

export interface CalculationEngineSettings {
  outcome_policy: CalculationOutcomePolicy | null;
  ranking_enabled: boolean;
  ranking_scope: RankingScope;
  tie_policy: TiePolicy;
  max_displayed_rank: number | null;
  show_tied_rank_label?: boolean;
}

export interface CalculationResult {
  policy_version: number;
  outputs: Array<{
    name: string;
    unit: CalculationUnit;
    value: DecimalValue;
  }>;
}

export interface CalculationOutcome {
  is_passed?: boolean | null;
  is_honors?: boolean | null;
  grade_code?: string | null;
}

export interface CalculationPreview {
  result: CalculationResult;
  outcomes: Array<{
    output_name: string;
    outcome: CalculationOutcome;
  }>;
}

// ═══════════════════════════════════════════════════════════════
// LICENSE & ACTIVATION TYPES (Mulverse Platform)
// ═══════════════════════════════════════════════════════════════

export type LicenseState =
  | "unavailable"
  | "pending"
  | "trial"
  | "active"
  | "expiring"
  | "offline_grace"
  | "expired"
  | "suspended"
  | "deactivation_pending"
  | "revoked"
  | "invalid";

export type EntitlementKey =
  | "students"
  | "ai_grading"
  | "multi_branch"
  | "offline_sync"
  | "parent_portal"
  | "campus_analytics"
  | "sso"
  | "exam_tools";

export type LimitKey =
  | "students.max"
  | "staff.max"
  | "devices.max"
  | "branches.max"
  | "classes.max"
  | "storage_gb.max";

export interface LimitEntry {
  key: string;
  /** `null` means the quota is unlimited. */
  max_value: number | null;
  unit?: string;
}

export interface LicenseStateDto {
  state: LicenseState;
  product: string;
  edition: string | null;
  plan: string | null;
  plan_name: string | null;
  organization_id: string | null;
  valid_until: string | null;
  days_until_expiry: number | null;
  trial_days_remaining: number;
  is_operational: boolean;
  is_restricted: boolean;
  installation_id: string;
  last_sync_at: string | null;
  enabled_features: string[];
  trial_features: string[];
  limits: LimitEntry[];
  app_version: string;
}

export interface ActivateKeyRequest {
  product_key: string;
}

// ═══════════════════════════════════════════════════════════════
// UNIFIED CLIENT INTERFACE
// ═══════════════════════════════════════════════════════════════

export interface DashboardAccessDto {
  organization_wide: boolean;
  units: { id: string; name: string; name_ar?: string | null }[];
}

export interface AcademicResultSnapshotDto {
  snapshot_id: string;
  org_id: string;
  learner_id: string;
  subject_id?: string | null;
  period_id?: string | null;
  calendar_id?: string | null;
  result_type: string;
  result_key: string;
  policy_version: number;
  revision: number;
  state: "draft" | "approved" | "published" | "archived";
  produced_at: string;
  approved_by?: string | null;
  approved_at?: string | null;
  correction_reason?: string | null;
  payload: Record<string, unknown>;
}

export interface OrbisApiClient {
  // ── Auth & MFA & Devices ────────────────────────────────────
  login(req: LoginRequest): Promise<LoginResponse>;
  requestPasswordRecovery(identifier: string, orgId?: string): Promise<boolean>;
  getSession(): Promise<SessionResponse>;
  refreshSession(refreshToken: string): Promise<RefreshTokenResponse>;
  heartbeatSession(): Promise<SessionMetadataDto>;
  logout(allSessions?: boolean): Promise<void>;
  listSessions(): Promise<ActiveSessionDto[]>;
  revokeSession(id: string): Promise<boolean>;
  revokeOtherSessions(): Promise<RevokeSessionsResponse>;
  mfaEnroll(req?: MfaEnrollRequest): Promise<MfaEnrollResponse>;
  mfaVerifyEnrollment(req: MfaVerifyEnrollmentRequest): Promise<string[]>;
  mfaChallenge(req: MfaChallengeRequest): Promise<LoginResponse>;
  linkGoogle(req: GoogleAuthRequest): Promise<UserIdentityDto>;
  loginWithGoogle(req: GoogleAuthRequest): Promise<LoginResponse>;
  listPublicIdentityProviders(
    orgId?: string,
  ): Promise<PublicIdentityProviderDto[]>;
  listMyIdentities(): Promise<UserIdentityDto[]>;
  unlinkMyIdentity(provider: string): Promise<void>;
  authorizeIdentity(
    provider: string,
    req: AuthorizeIdentityRequest,
  ): Promise<AuthorizeIdentityResponse>;
  linkIdentity(
    provider: string,
    req: ExternalIdentityAuthRequest,
  ): Promise<UserIdentityDto>;
  loginWithIdentity(
    provider: string,
    req: ExternalIdentityAuthRequest,
  ): Promise<LoginResponse>;
  callbackIdentity(
    provider: string,
    req: ExternalIdentityAuthRequest,
  ): Promise<LoginResponse>;
  listDevices(): Promise<UserDeviceDto[]>;
  revokeDevice(id: string): Promise<boolean>;

  // ── IAM ─────────────────────────────────────────────────────
  registerUser(req: RegisterUserRequest): Promise<UserDto>;
  provisionUser(
    req: ProvisionUserRequest,
  ): Promise<AccountProvisioningResultDto>;
  listUsers(): Promise<UserDto[]>;
  getUser(id: string): Promise<UserDto>;
  updateUser(id: string, req: UpdateUserRequest): Promise<UserDto>;
  deleteUser(id: string): Promise<void>;
  resetUserPassword(userId: string): Promise<AccountProvisioningResultDto>;
  unlockUser(userId: string): Promise<UserDto>;
  listUserSessions(userId: string): Promise<ActiveSessionDto[]>;
  revokeUserSession(userId: string, sessionId: string): Promise<boolean>;
  revokeUserSessions(userId: string): Promise<RevokeSessionsResponse>;
  listRoles(): Promise<RoleDto[]>;
  saveRole(req: SaveRoleRequest): Promise<RoleDto>;
  deleteRole(id: string): Promise<boolean>;
  listPermissions(): Promise<PermissionRuleDto[]>;
  savePermissions(req: PermissionRuleDto[]): Promise<boolean>;

  // ── Organization ────────────────────────────────────────────
  getCurrentOrg(): Promise<OrgDto>;
  updateCurrentOrg(req: UpdateOrgRequest): Promise<OrgDto>;
  getSettings(): Promise<OrganizationSettingsDto>;
  updateSettings(
    settings: OrganizationSettingsDto,
  ): Promise<OrganizationSettingsDto>;
  getDashboard(
    orgUnitId?: string,
    periodId?: string,
  ): Promise<DashboardCountsDto>;
  getDashboardAccess(): Promise<DashboardAccessDto>;

  // ── OrgUnits ────────────────────────────────────────────────
  createOrgUnit(req: CreateOrgUnitRequest): Promise<OrgUnitDto>;
  updateOrgUnit(id: string, req: UpdateOrgUnitRequest): Promise<OrgUnitDto>;
  listOrgUnits(): Promise<OrgUnitDto[]>;
  getOrgUnit(id: string): Promise<OrgUnitDto>;
  deleteOrgUnit(id: string): Promise<void>;

  // ── Calendar ────────────────────────────────────────────────
  createacademicCalendar(req: CreateYearRequest): Promise<AcademicCalendarDto>;
  updateacademicCalendar(
    id: string,
    req: UpdateYearRequest,
  ): Promise<AcademicCalendarDto>;
  listacademicCalendars(): Promise<AcademicCalendarDto[]>;
  getAcademicContext(): Promise<AcademicContextResponse>;
  getacademicCalendar(id: string): Promise<AcademicCalendarDto>;
  activateacademicCalendar(id: string): Promise<AcademicCalendarDto>;
  closeacademicCalendar(id: string): Promise<AcademicCalendarDto>;
  archiveacademicCalendar(id: string): Promise<AcademicCalendarDto>;
  deleteacademicCalendar(id: string): Promise<boolean>;
  createAcademicPeriod(req: CreatePeriodRequest): Promise<AcademicPeriodDto>;
  updateAcademicPeriod(
    id: string,
    req: UpdatePeriodRequest,
  ): Promise<AcademicPeriodDto>;
  deleteAcademicPeriod(id: string): Promise<boolean>;
  listAcademicPeriods(): Promise<AcademicPeriodDto[]>;
  getAcademicPeriod(id: string): Promise<AcademicPeriodDto>;
  lockAcademicPeriod(id: string): Promise<AcademicPeriodDto>;
  unlockAcademicPeriod(id: string): Promise<AcademicPeriodDto>;
  closeAcademicPeriod(id: string): Promise<AcademicPeriodDto>;
  openGradeEntryWindow(id: string): Promise<AcademicPeriodDto>;
  closeGradeEntryWindow(id: string): Promise<AcademicPeriodDto>;
  openEnrollmentWindow(id: string): Promise<AcademicPeriodDto>;
  closeEnrollmentWindow(id: string): Promise<AcademicPeriodDto>;
  transitionAcademicPeriodState(
    id: string,
    state: string,
  ): Promise<AcademicPeriodDto>;
  listPeriodTypes(): Promise<PeriodTypeDto[]>;
  listOfficialCalendarTemplates(): Promise<OfficialCalendarTemplateDto[]>;
  applyCalendarTemplate(
    yearId: string,
    req: ApplyCalendarTemplateRequest,
  ): Promise<AcademicPeriodDto[]>;
  getOnboardingDefaults(orgId?: string): Promise<CalendarDefaultsDto>;

  // ── Academic ────────────────────────────────────────────────
  createSubject(req: CreateSubjectRequest): Promise<SubjectDto>;
  updateSubject(id: string, req: UpdateSubjectRequest): Promise<SubjectDto>;
  listSubjects(): Promise<SubjectDto[]>;
  getSubject(id: string): Promise<SubjectDto>;
  createSection(req: CreateSectionRequest): Promise<SectionDto>;
  updateSection(id: string, req: UpdateSectionRequest): Promise<SectionDto>;
  listSections(): Promise<SectionDto[]>;
  getSectionsSummary(periodId?: string): Promise<SectionsSummaryDto>;
  getAcademicIntelligence(params?: {
    period_id?: string;
    section_id?: string;
  }): Promise<AcademicIntelligenceDto>;
  getSection(id: string): Promise<SectionDto>;
  deleteSection(id: string): Promise<void>;
  restoreSection(id: string): Promise<SectionDto>;
  listTrashSections(): Promise<SectionDto[]>;
  assignSectionSubject(
    req: AssignSectionSubjectRequest,
  ): Promise<SectionSubjectDto>;
  getSectionSubject(id: string): Promise<SectionSubjectDto>;
  updateSectionSubject(
    id: string,
    req: UpdateSectionSubjectRequest,
  ): Promise<SectionSubjectDto>;
  deleteSectionSubject(id: string): Promise<void>;
  batchUpdateSectionSubjects(
    req: BatchUpdateSectionSubjectsRequest,
  ): Promise<SectionSubjectDto[]>;
  copyPeriodSectionSubjects(
    req: CopyPeriodSectionSubjectsRequest,
  ): Promise<CopyPeriodSectionSubjectsResponse>;
  listSectionSubjects(
    sectionId?: string,
    periodId?: string,
  ): Promise<SectionSubjectDto[]>;
  checkPrerequisites(
    studentId: string,
    subjectId: string,
  ): Promise<PrerequisiteCheckResultDto[]>;

  // ── Student ─────────────────────────────────────────────────
  registerStudent(req: RegisterStudentInput): Promise<StudentDetailDto>;
  checkDuplicate(req: DuplicateCheckRequest): Promise<DuplicateCheckResponse>;
  listStudents(
    filter?: StudentFilterParams,
  ): Promise<PaginatedList<StudentDetailDto>>;
  getStudent(id: string): Promise<StudentDetailDto>;
  getPerson(id: string): Promise<PersonDto>;
  updatePerson(id: string, req: UpdatePersonInput): Promise<PersonDto>;
  updateStudentStatus(req: UpdateStudentStatusInput): Promise<StudentDto>;
  updateStudentProfile(
    req: UpdateStudentProfileInput,
  ): Promise<StudentDetailDto>;
  deleteStudent(id: string): Promise<boolean>;
  restoreStudent(id: string): Promise<StudentDto>;
  listTrashStudents(): Promise<StudentDto[]>;
  changeStudyMode(req: ChangeStudyModeInput): Promise<EnrollmentDto>;
  transferClass(req: TransferClassInput): Promise<EnrollmentDto>;
  enrollStudent(req: EnrollStudentRequest): Promise<EnrollmentDto>;
  listEnrollments(filter?: EnrollmentFilterParams): Promise<EnrollmentDto[]>;
  getEnrollment(id: string): Promise<EnrollmentDto>;
  enrollmentBillingStatus(
    id: string,
  ): Promise<{ status: string; error?: string | null } | null>;
  assessEnrollmentFees(
    id: string,
    current?: boolean,
  ): Promise<AssessEnrollmentFeesResultDto>;
  assignGuardian(req: AssignGuardianRequest): Promise<GuardianDto>;
  listGuardians(studentId: string): Promise<GuardianDto[]>;
  notifyGuardian(
    studentId: string,
    req: {
      channel: string;
      recipient: string;
      subject?: string;
      body: string;
      integration_id?: string;
      guardian_user_id?: string;
    },
  ): Promise<{ status: string; channel: string }>;
  removeGuardian(studentId: string, guardianId: string): Promise<boolean>;
  startBulkRegisterJob(
    items: BulkRegisterStudentCommandItem[],
    options?: { atomic?: boolean; dryRun?: boolean },
  ): Promise<BulkRegisterJobDto>;
  getBulkRegisterJob(jobId: string): Promise<BulkRegisterJobDto | null>;
  listActiveJobs(): Promise<ActiveJobDto[]>;
  bulkTransferStudents(
    items: BulkTransferStudentCommandItem[],
    options?: { atomic?: boolean },
  ): Promise<BulkTransferStudentCommandResultDto>;

  // ── Employee Affairs ────────────────────────────────────────
  registerEmployee(
    req: RegisterEmployeeRequest,
  ): Promise<RegisterEmployeeResponseDto>;
  listEmployees(filter?: EmployeeFilterInput): Promise<PaginatedEmployeesDto>;
  getEmployee(id: string): Promise<EmployeeDetailDto>;
  getEmployeeStats(): Promise<Record<string, number>>;
  updateEmployee(
    id: string,
    req: UpdateEmployeeRequest,
  ): Promise<EmployeeDetailDto>;
  updateEmployeeStatus(id: string, status: string): Promise<EmployeeDetailDto>;
  deleteEmployee(id: string): Promise<boolean>;
  restoreEmployee(id: string): Promise<EmployeeDetailDto>;
  listTrashEmployees(): Promise<EmployeeDetailDto[]>;
  provisionEmployeeAccount(
    id: string,
    req: ProvisionEmployeeAccountRequest,
  ): Promise<AccountProvisioningResultDto>;
  assignEmployeeGroups(id: string, groupIds: string[]): Promise<boolean>;
  startBulkRegisterEmployeeJob(
    items: BulkRegisterEmployeeCommandItem[],
    options?: { atomic?: boolean; dryRun?: boolean },
  ): Promise<BulkRegisterEmployeeJobDto>;
  getBulkRegisterEmployeeJob(
    jobId: string,
  ): Promise<BulkRegisterEmployeeJobDto | null>;

  // ── User Groups ─────────────────────────────────────────────
  createGroup(req: CreateGroupRequest): Promise<GroupDetailDto>;
  listGroups(): Promise<GroupDetailDto[]>;
  getGroup(id: string): Promise<GroupDetailDto>;
  updateGroup(id: string, req: UpdateGroupRequest): Promise<GroupDetailDto>;
  deleteGroup(id: string): Promise<boolean>;
  getGroupMembers(id: string): Promise<GroupMemberInfoDto[]>;
  addGroupMember(id: string, userId: string): Promise<boolean>;
  removeGroupMember(id: string, userId: string): Promise<boolean>;
  bulkAssignGroup(req: BulkAssignGroupRequest): Promise<number>;
  setGroupPermissions(id: string, permissions: string[]): Promise<boolean>;

  // ── Scheduling ──────────────────────────────────────────────
  createRoom(req: CreateRoomRequest): Promise<RoomDto>;
  listRooms(): Promise<RoomDto[]>;
  getRoom(id: string): Promise<RoomDto>;
  updateRoom(id: string, req: UpdateRoomRequest): Promise<RoomDto>;
  deleteRoom(id: string): Promise<void>;
  createTimeSlot(req: CreateTimeSlotRequest): Promise<TimeSlotDto>;
  batchCreateTimeSlots(
    req: BatchCreateTimeSlotsRequest,
  ): Promise<TimeSlotDto[]>;
  listTimeSlots(periodId?: string): Promise<TimeSlotDto[]>;
  getTimeSlot(id: string): Promise<TimeSlotDto>;
  updateTimeSlot(id: string, req: UpdateTimeSlotRequest): Promise<TimeSlotDto>;
  deleteTimeSlot(id: string): Promise<void>;
  scheduleLesson(req: ScheduleLessonRequest): Promise<ScheduledLessonDto>;
  updateScheduledLesson(
    id: string,
    req: ScheduleLessonRequest,
  ): Promise<ScheduledLessonDto>;
  bulkScheduleLessons(
    req: BulkScheduleLessonsRequest,
  ): Promise<ScheduledLessonDto[]>;
  deleteScheduledLesson(id: string): Promise<void>;
  listScheduledLessons(
    filterOrPeriodId?:
      | string
      | {
          SectionSubjectId?: string;
          periodId?: string;
          sectionId?: string;
          teacherId?: string;
        },
    SectionSubjectId?: string,
  ): Promise<ScheduledLessonDto[]>;
  submitTimetable(problem: TimetableProblem): Promise<void>;
  getTimetableSolveStatus(jobId: string): Promise<TimetableSolveStatusDto>;
  submitExam(problem: ExamProblem): Promise<void>;
  getExamSolveStatus(jobId: string): Promise<ExamSolveStatusDto>;

  // ── Assessment ──────────────────────────────────────────────
  createAssessmentScheme(
    req: CreateSchemeRequest,
  ): Promise<AssessmentSchemeDto>;
  updateAssessmentScheme(
    id: string,
    req: UpdateSchemeRequest,
  ): Promise<AssessmentSchemeDto>;
  deleteAssessmentScheme(id: string): Promise<void>;
  listAssessmentSchemes(): Promise<AssessmentSchemeDto[]>;
  getAssessmentScheme(id: string): Promise<AssessmentSchemeDto>;
  recordGrade(req: RecordGradeRequest): Promise<GradeDto>;
  batchRecordGrades(
    req: BatchRecordGradesRequest,
  ): Promise<BatchRecordGradesResponseDto>;
  bulkRecordGrades(req: BatchRecordGradesRequest): Promise<BulkGradeCountDto>;
  previewSecretGradeImportFile(
    scheduleId: string,
    req: SecretGradeImportFileRequest,
  ): Promise<GradeImportDto>;
  listSecretGrades(
    scheduleId: string,
    componentCode?: string,
  ): Promise<SecretGradeEntryDto[]>;
  batchRecordSecretGrades(
    scheduleId: string,
    req: SecretGradeBatchRequest,
  ): Promise<SecretGradeBatchReceiptDto>;
  getGradeImport(id: string): Promise<GradeImportDto>;
  commitGradeImport(id: string): Promise<GradeImportCommitDto>;
  approveSecretGradeImport(id: string): Promise<GradeImportDto>;
  deleteGrade(id: string): Promise<void>;
  listGrades(filter?: {
    studentId?: string;
    SectionSubjectId?: string;
  }): Promise<GradeDto[]>;
  calculateGrades(req: CalculateGradesRequest): Promise<CalculationResultDto>;
  calculateGpa(req: CalculateGpaRequest): Promise<CumulativeGpaRecordDto>;
  calculateRankings(req: CalculateRankingsRequest): Promise<RankingItemDto[]>;
  getCalculationEngineSettings(): Promise<CalculationEngineSettings>;
  updateCalculationEngineSettings(
    settings: CalculationEngineSettings,
  ): Promise<CalculationEngineSettings>;
  getStudentTermResults(
    studentId: string,
    periodId: string,
    sectionId?: string,
  ): Promise<StudentTermReportCard>;
  getStudentAnnualResults(
    studentId: string,
    yearId: string,
    sectionId?: string,
  ): Promise<StudentAnnualReportCard>;
  listEntityProfilePresets(): Promise<
    import("./entity-profile.types").EntityProfile[]
  >;
  listDocForgeSchemas(): Promise<
    import("./entity-profile.types").DocForgeDataSourceSchema[]
  >;
  getClassPeriodResults(
    sectionId: string,
    periodId: string,
  ): Promise<import("./entity-profile.types").StudentPeriodReportCard[]>;
  getClassTermResults(
    sectionId: string,
    periodId: string,
  ): Promise<StudentTermReportCard[]>;
  getClassAnnualResults(
    sectionId: string,
    yearId: string,
  ): Promise<StudentAnnualReportCard[]>;
  getStudentCertificateResults(
    studentId: string,
    calendarId: string,
    certificateType: string,
    sectionId?: string,
  ): Promise<StudentCertificateReportCard>;
  markAttendance(req: MarkAttendanceRequest): Promise<AttendanceDto>;
  batchMarkAttendance(
    req: BatchMarkAttendanceRequest,
  ): Promise<BatchMarkAttendanceResponseDto>;
  deleteAttendance(id: string): Promise<void>;
  listAttendance(sectionId: string, date: string): Promise<AttendanceDto[]>;
  listStudentAttendance(studentId: string): Promise<AttendanceDto[]>;
  recordBehavior(req: RecordBehaviorRequest): Promise<BehaviorRecordDto>;
  deleteBehavior(id: string): Promise<void>;
  listStudentBehaviorRecords(studentId: string): Promise<BehaviorRecordDto[]>;
  listAllBehavior(): Promise<BehaviorRecordDto[]>;

  // ── Student Cohort Progression ──────────────────────────────
  evaluateCohort(
    sourcePeriodId: string,
    targetPeriodId?: string,
  ): Promise<StudentProgressionItemDto[]>;
  promoteCohort(req: PromoteCohortInput): Promise<ProgressionJobDto>;
  listprogressionJobs(): Promise<ProgressionJobDto[]>;
  getprogressionJob(id: string): Promise<ProgressionJobDto>;
  getprogressionJobDetails(id: string): Promise<ProgressionDetailDto[]>;
  retryTargetFeeAssessment(
    id: string,
  ): Promise<ProgressionFeeAssessmentSummaryDto>;
  rollbackprogressionJob(id: string): Promise<ProgressionJobDto>;

  // ── Workflow & Academic Overrides ───────────────────────────
  submitOverride(req: SubmitOverrideRequestInput): Promise<OverrideRequestDto>;
  approveOverride(
    req: ApproveOverrideInput,
  ): Promise<
    OverrideRequestDto & { provisioning?: AccountProvisioningResultDto | null }
  >;
  rejectOverride(req: RejectOverrideInput): Promise<OverrideRequestDto>;
  listOverrides(
    params?: OverrideRequestListParams,
  ): Promise<PaginatedList<OverrideRequestDto>>;
  getOverride(id: string): Promise<OverrideRequestDto>;
  getOverrideBulkActions(): Promise<BulkApprovalActionDto[]>;
  getOverridePolicies(): Promise<WorkflowPolicyCatalogItemDto[]>;
  bulkApproveOverrides(req?: {
    override_type?: string;
    notes?: string;
  }): Promise<BulkApproveResponse>;

  // ── Exam & Control ──────────────────────────────────────────
  createExamSession(req: CreateExamSessionRequest): Promise<ExamSessionDto>;
  listExamSessions(periodId?: string): Promise<ExamSessionDto[]>;
  getExamSession(id: string): Promise<ExamSessionDto>;
  updateExamSession(
    id: string,
    req: UpdateExamSessionRequest,
  ): Promise<ExamSessionDto>;
  deleteExamSession(id: string): Promise<void>;
  lockExamSeating(id: string, locked: boolean): Promise<ExamSessionDto>;
  lockExamSecrets(id: string, locked: boolean): Promise<ExamSessionDto>;
  getControlReconciliation(id: string): Promise<ReconciliationSummaryDto>;
  approveControlGrades(id: string, req: ApproveGradesRequest): Promise<void>;
  scheduleExam(req: ScheduleExamRequest): Promise<ExamScheduleDto>;
  scheduleExamsBulk(req: ScheduleExamsBulkRequest): Promise<ExamScheduleDto[]>;
  listExamSchedules(sessionId: string): Promise<ExamScheduleDto[]>;
  deleteExamSchedule(id: string): Promise<void>;
  previewSeating(req: GenerateSeatingRequest): Promise<SeatingPreviewDto>;
  listSeating(sessionId: string): Promise<SeatingDto[]>;
  generateSeating(req: GenerateSeatingRequest): Promise<SeatingDto[]>;
  deleteSeating(id: string): Promise<void>;
  bulkDeleteSeating(ids: string[]): Promise<{ deleted: number }>;
  listMinistryOffices(countryCode?: string): Promise<MinistryOfficeEntryDto[]>;
  getMinistrySyncConfig(): Promise<MinistryOfficeConfigDto | null>;
  saveMinistrySyncConfig(
    req: SaveMinistryConfigRequest,
  ): Promise<MinistryOfficeConfigDto>;
  testMinistrySyncConnection(): Promise<{
    connected: boolean;
    office_name: string;
  }>;
  previewMinistrySync(req: SyncPeriodRequest): Promise<MinistrySyncPreviewDto>;
  executeMinistrySync(req: SyncPeriodRequest): Promise<MinistrySyncBatchDto>;
  exportMinistryOfflineBundle(req: SyncPeriodRequest): Promise<Blob>;
  listMinistrySyncBatches(): Promise<MinistrySyncBatchDto[]>;
  refreshMinistrySyncBatch(id: string): Promise<MinistrySyncBatchDto>;
  previewSecrets(req: GenerateSecretsRequest): Promise<SecretPreviewDto>;
  listSecrets(sessionId: string, scheduleId?: string): Promise<SecretDto[]>;
  generateSecrets(req: GenerateSecretsRequest): Promise<SecretDto[]>;
  markSecretsDelivered(secretIds: string[]): Promise<number>;
  listCommittees(sessionId: string): Promise<CommitteeDto[]>;
  createCommittee(req: CreateCommitteeRequest): Promise<CommitteeDto>;
  deleteCommittee(id: string): Promise<void>;
  previewCommitteeDistribution(
    req: DistributeCommitteesRequest,
  ): Promise<CommitteeDistributionPreviewDto>;
  distributeCommittees(
    req: DistributeCommitteesRequest,
  ): Promise<CommitteeDistributionPreviewDto>;
  listExamAttendance(scheduleId: string): Promise<ExamAttendanceDto[]>;
  recordExamAttendance(
    req: RecordExamAttendanceRequest,
  ): Promise<ExamAttendanceDto[]>;
  listExamCustody(sessionId: string): Promise<ExamCustodyLogDto[]>;
  recordExamCustody(req: RecordCustodyLogRequest): Promise<ExamCustodyLogDto>;
  assignProctor(req: AssignProctorRequest): Promise<ProctorDto>;
  listProctors(scheduleId: string): Promise<ProctorDto[]>;
  deleteProctor(id: string): Promise<void>;
  listLessonSubstitutions(
    periodId: string,
    substituteDate?: string,
  ): Promise<
    Array<{
      id: string;
      org_id: string;
      period_id: string;
      scheduled_lesson_id: string;
      substitute_date: string;
      original_teacher_id: string;
      substitute_teacher_id: string;
      notes?: string | null;
      status: string;
    }>
  >;
  listSubstituteCandidates(
    periodId: string,
    scheduledLessonId: string,
    substituteDate: string,
  ): Promise<
    Array<{
      teacher_id: string;
      full_name: string;
      full_name_ar?: string | null;
      is_designated_substitute: boolean;
      is_assistant: boolean;
      weekly_load: number;
      has_conflict: boolean;
    }>
  >;
  assignLessonSubstitution(body: {
    period_id: string;
    scheduled_lesson_id: string;
    substitute_date: string;
    substitute_teacher_id: string;
    notes?: string;
  }): Promise<unknown>;
  deleteLessonSubstitution(id: string): Promise<void>;
  autoAssignSubstitutions(
    periodId: string,
    substituteDate: string,
  ): Promise<
    Array<{
      id: string;
      scheduled_lesson_id: string;
      substitute_teacher_id: string;
    }>
  >;

  // ── Finance ─────────────────────────────────────────────────
  createAccount(req: CreateAccountRequest): Promise<AccountDto>;
  listAccounts(): Promise<AccountDto[]>;
  getAccount(id: string): Promise<AccountDto>;
  updateAccount(id: string, req: UpdateAccountRequest): Promise<AccountDto>;
  deleteAccount(id: string): Promise<boolean>;
  createFeeTemplate(req: CreateFeeTemplateRequest): Promise<FeeTemplateDto>;
  getFeeTemplate(id: string): Promise<FeeTemplateDto>;
  updateFeeTemplate(
    id: string,
    req: UpdateFeeTemplateRequest,
  ): Promise<FeeTemplateDto>;
  deleteFeeTemplate(id: string): Promise<boolean>;
  listFeeTemplates(): Promise<FeeTemplateDto[]>;
  generateStudentFee(req: GenerateFeeRequest): Promise<StudentFeeDto>;
  getStudentFeeSummary(
    filter?: Pick<
      StudentFeeFilterParams,
      "student_id" | "org_unit_id" | "from_date" | "to_date" | "currency_code"
    >,
  ): Promise<StudentFeeSummaryDto[]>;
  getFinanceOverview(
    filter?: FinanceOverviewFilter,
  ): Promise<FinanceOverviewDto>;
  listStudentFees(filter?: StudentFeeFilterParams): Promise<StudentFeeDto[]>;
  listStudentFeesPaginated(
    filter?: StudentFeeFilterParams,
  ): Promise<PaginatedList<StudentFeeDto>>;
  deleteStudentFee(id: string): Promise<boolean>;
  processPayment(req: ProcessPaymentRequest): Promise<PaymentDto>;
  createPaymentCheckoutLink(
    req: CreateCheckoutLinkRequest,
  ): Promise<CheckoutLinkResultDto>;
  gatewayPaymentStatus(id: string): Promise<{ status: string | null }>;
  listPayments(filter?: PaymentFilterParams): Promise<PaymentDto[]>;
  listPaymentsPaginated(
    filter?: PaymentFilterParams,
  ): Promise<PaginatedList<PaymentDto>>;
  listBulkFeeSections(): Promise<BulkFeeSection[]>;
  bulkStudentFee(request: BulkStudentFeeRequest): Promise<BulkStudentFeeResult>;
  updatePayment(
    id: string,
    request:
      | { operation: "reference"; reference: string; reason: string }
      | { operation: "reverse"; reason: string },
  ): Promise<boolean>;
  deletePayment(id: string): Promise<boolean>;
  listCurrencies(): Promise<CurrencyDto[]>;
  createCurrency(request: CurrencyInput): Promise<void>;
  updateCurrency(code: string, request: CurrencyInput): Promise<void>;
  listJournalEntries(): Promise<JournalEntryDto[]>;
  getJournalEntry(id: string): Promise<JournalEntryDto>;
  createJournalEntry(req: CreateJournalEntryRequest): Promise<JournalEntryDto>;
  reverseJournalEntry(
    id: string,
    req: ReverseJournalRequest,
  ): Promise<JournalEntryDto>;
  deleteJournalEntry(id: string): Promise<boolean>;
  splitStudentFee(id: string, req: SplitFeeRequest): Promise<StudentFeeDto[]>;
  refundStudentFee(
    id: string,
    req: RefundStudentFeeRequest,
  ): Promise<StudentFeeDto>;
  listDiscountTemplates(): Promise<DiscountTemplateDto[]>;
  createDiscountTemplate(
    req: CreateDiscountTemplateRequest,
  ): Promise<DiscountTemplateDto>;
  deleteDiscountTemplate(id: string): Promise<boolean>;
  getAccountStatement(
    filter: StatementFilterParams,
  ): Promise<StatementResponseDto>;
  processDisbursement(
    req: ProcessDisbursementRequest,
  ): Promise<JournalEntryDto>;
  createSubAccount(req: CreateSubAccountRequest): Promise<AccountDto>;
  settleGatewayPayout(
    req: SettleGatewayPayoutRequest,
  ): Promise<JournalEntryDto>;
  previewPayroll(period: string): Promise<PayrollItemInputDto[]>;
  postPayrollAccrual(req: PostPayrollRequest): Promise<JournalEntryDto>;
  disbursePayroll(req: DisbursePayrollRequest): Promise<JournalEntryDto>;
  listCostCenters(): Promise<CostCenterDto[]>;
  createCostCenter(req: CreateCostCenterRequest): Promise<CostCenterDto>;
  updateCostCenter(
    id: string,
    req: UpdateCostCenterRequest,
  ): Promise<CostCenterDto>;
  deleteCostCenter(id: string): Promise<boolean>;
  closeCalendarAccounting(
    calendarId: string,
    retainedEarningsAccountId: string,
  ): Promise<JournalEntryDto>;
  listAccountBalances(
    query?: AccountBalancesQuery,
  ): Promise<AccountBalanceDto[]>;
  setOpeningBalance(req: SetOpeningBalanceRequest): Promise<AccountBalanceDto>;
  createDualCurrencyEntry(
    req: DualCurrencyEntryRequest,
  ): Promise<JournalEntryDto>;
  createInterBranchEntry(
    req: InterBranchEntryRequest,
  ): Promise<JournalEntryDto>;
  ensureBranchClearingAccount(orgUnitId: string): Promise<AccountDto>;

  // ── Document & Storage Management ───────────────────────────
  uploadDocument(req: UploadDocumentRequest): Promise<DocumentDto>;
  uploadFile(req: StorageUploadRequest): Promise<DocumentDto>;
  listDocuments(params?: {
    entity_type?: string;
    entity_id?: string;
    folder_id?: string;
  }): Promise<DocumentDto[]>;
  listDocumentsByEntity(
    entityType: string,
    entityId: string,
  ): Promise<DocumentDto[]>;
  getDocument(id: string): Promise<DocumentDto>;
  updateDocument(id: string, req: UpdateDocumentRequest): Promise<DocumentDto>;
  deleteDocument(id: string): Promise<void>;
  archiveDocument(id: string, reason?: string): Promise<DocumentDto>;
  restoreDocument(id: string): Promise<DocumentDto>;
  trashDocument(id: string): Promise<void>;
  purgeDocument(id: string): Promise<void>;
  listArchivedDocuments(): Promise<DocumentDto[]>;
  listTrashDocuments(): Promise<DocumentDto[]>;
  getDocumentAccessUrl(id: string, expiresInSeconds?: number): Promise<string>;
  downloadDocumentFile(id: string): Promise<Blob | Uint8Array>;
  createDocumentRequirement(
    req: CreateDocumentRequirementRequest,
  ): Promise<DocumentRequirementDto>;
  getDocumentRequirement(id: string): Promise<DocumentRequirementDto>;
  updateDocumentRequirement(
    id: string,
    req: UpdateDocumentRequirementRequest,
  ): Promise<DocumentRequirementDto>;
  listDocumentRequirements(): Promise<DocumentRequirementDto[]>;
  deleteDocumentRequirement(id: string): Promise<void>;
  evaluateStudentDocumentRequirements(
    studentId: string,
    params?: {
      grade_level_id?: string;
      is_national?: boolean;
      is_special_needs?: boolean;
      is_transfer?: boolean;
    },
  ): Promise<StudentDocumentFulfillmentDto[]>;

  // ── Folders & Curriculum Knowledge Base ─────────────────────
  createFolder(req: CreateFolderRequest): Promise<FolderDto>;
  listFolders(parentId?: string): Promise<FolderDto[]>;
  getFolder(id: string): Promise<FolderDto>;
  getFolderContents(id: string): Promise<FolderContentsDto>;
  getOrCreateStudentFolder(
    studentId: string,
    studentName?: string,
  ): Promise<FolderDto>;
  listCurriculumFolders(): Promise<FolderDto[]>;
  getOrCreateCurriculumFolder(
    req: CreateCurriculumFolderRequest,
  ): Promise<FolderDto>;
  updateFolder(id: string, req: UpdateFolderRequest): Promise<FolderDto>;
  deleteFolder(id: string): Promise<void>;

  // ── Integration ─────────────────────────────────────────────
  connectApp(req: ConnectAppRequest): Promise<IntegrationDto>;
  listIntegrations(): Promise<IntegrationDto[]>;
  discoverIntegrationCapabilities(
    category?: string,
  ): Promise<DiscoveredCapabilityDto[]>;
  listIntegrationManifests(category?: string): Promise<ProviderManifestDto[]>;
  getIntegrationStatus(
    providerName: string,
  ): Promise<IntegrationStatusResponse>;
  disconnectApp(providerName: string): Promise<boolean>;
  toggleIntegration(providerName: string, isEnabled: boolean): Promise<boolean>;
  getMulverseConnection(): Promise<MulverseConnectionDto>;
  connectMulverse(apiKey: string): Promise<MulverseConnectionDto>;
  disconnectMulverse(): Promise<boolean>;
  listMulverseDeployments(): Promise<MulverseDeploymentDto[]>;
  createMulverseDeployment(
    req: MulverseDeploymentRequest,
  ): Promise<MulverseDeploymentDto>;
  updateMulverseDeployment(
    id: string,
    req: Partial<MulverseDeploymentRequest>,
  ): Promise<MulverseDeploymentDto>;
  listMulverseEndpoints(deploymentId: string): Promise<MulverseEndpointDto[]>;
  createMulverseEndpoint(
    deploymentId: string,
    req: MulverseEndpointRequest,
  ): Promise<MulverseEndpointDto>;
  updateMulverseEndpoint(
    id: string,
    req: MulverseEndpointUpdateRequest,
  ): Promise<MulverseEndpointDto>;

  // ── Templates ───────────────────────────────────────────────
  createTemplate(req: CreateTemplateRequest): Promise<TemplateDto>;
  getTemplate(id: string): Promise<TemplateDto>;
  listTemplates(filter?: {
    documentType?: string;
    entityType?: string;
    status?: string;
  }): Promise<TemplateDto[]>;
  updateTemplate(id: string, req: UpdateTemplateRequest): Promise<TemplateDto>;
  deleteTemplate(id: string): Promise<void>;
  publishTemplate(id: string): Promise<TemplateDto>;
  archiveTemplate(id: string): Promise<void>;
  getTemplateVersions(id: string): Promise<TemplateVersionDto[]>;
  revertTemplateVersion(
    id: string,
    targetVersion: number,
  ): Promise<TemplateDto>;
  previewTemplate(
    documentJson: string,
    contextData: any,
    locale?: string,
  ): Promise<Uint8Array>;
  validateTemplate(documentJson: string): Promise<ValidationResultDto>;
  syncDefaultTemplates(options?: { reset?: boolean }): Promise<{
    templates_inserted: number;
    templates_updated: number;
    templates_skipped_customized: number;
    reports_synced: number;
  }>;
  listResultSnapshots(query: {
    period_id?: string;
    calendar_id?: string;
    result_type?: string;
  }): Promise<AcademicResultSnapshotDto[]>;
  listResultSnapshotHistory(query: {
    period_id?: string;
    calendar_id?: string;
    result_type?: string;
  }): Promise<AcademicResultSnapshotDto[]>;
  approveResultSnapshots(req: {
    section_id: string;
    period_id?: string;
    calendar_id?: string;
  }): Promise<AcademicResultSnapshotDto[]>;
  publishResultSnapshots(req: {
    period_id?: string;
    calendar_id?: string;
    section_id?: string;
    result_type: string;
  }): Promise<{ count: number }>;
  reviseResultSnapshots(req: {
    period_id?: string;
    calendar_id?: string;
    section_id?: string;
    result_type: string;
    reason: string;
  }): Promise<{ count: number }>;

  // ── Template Bindings ───────────────────────────────────────
  listTemplateBindings(definitionId: string): Promise<TemplateBindingDto[]>;
  createTemplateBinding(
    definitionId: string,
    templateId: string,
    locale: string,
    format: string,
  ): Promise<TemplateBindingDto>;

  // ── Report Definitions ──────────────────────────────────────
  listReportDefinitions(
    domain?: string,
    category?: string,
  ): Promise<ReportDefinitionDto[]>;
  getReportDefinition(code: string): Promise<ReportDefinitionDto>;

  // ── Report Execution & Printing & Audit Logs ───────────────
  generateReport(
    templateId: string,
    format: string,
    parameters: Record<string, unknown>,
  ): Promise<string>;
  getReportJobStatus(jobId: string): Promise<ReportJobStatusDto>;
  downloadReportFile(jobId: string): Promise<Uint8Array>;
  batchPrint(req: BatchPrintParams): Promise<Uint8Array>;
  executeReport(req: {
    reportCode: string;
    scope?: ReportExtractionScope;
    parameters?: Record<
      string,
      | { type: "id" | "text" | "enum" | "date"; value: string }
      | { type: "id_list"; value: string[] }
    >;
    format: "pdf" | "xlsx" | "csv" | "html" | "json" | "data_only";
    delivery?: "auto" | "sync" | "async";
    bundle?: "auto" | "zip" | "merged_pdf";
    templateId?: string;
    locale?: "ar" | "en";
  }): Promise<Uint8Array>;
  listAuditLogs(limit?: number, offset?: number): Promise<AuditLogDto[]>;
  getEntityAudit(
    entityType: string,
    entityId: string,
    limit?: number,
    offset?: number,
  ): Promise<AuditLogDto[]>;

  // ── System ──────────────────────────────────────────────────
  systemHealth(): Promise<HealthResponse>;
  systemHasOrganization(): Promise<boolean>;
  systemGetReadiness(): Promise<OrganizationReadiness>;
  systemGetEntitlement(): Promise<EntitlementResult>;
  systemGetAppInfo(): Promise<AppInfo>;
  systemGetEnvironment(): Promise<SystemEnvironmentInfo>;
  systemGetChangelog(): Promise<ReleaseChangelogItem[]>;
  systemGetReleaseNotesState(): Promise<ReleaseNotesState>;
  systemAcknowledgeReleaseNotes(version: string): Promise<void>;
  systemGetCachedUpdateState(): Promise<UpdateCheckResult | null>;
  systemCheckForUpdates(force?: boolean): Promise<UpdateCheckResult>;
  systemDownloadUpdate(): Promise<string>;
  systemInstallUpdate(): Promise<void>;
  openChangelogWindow(): Promise<void>;
  openAgentWindow(): Promise<void>;
  openStandaloneWindow(path: string): Promise<void>;

  // ── License & Activation ────────────────────────────────
  licenseGetState(): Promise<LicenseStateDto>;
  licenseActivateKey(req: ActivateKeyRequest): Promise<LicenseStateDto>;
  licenseStartTrial(): Promise<LicenseStateDto>;
  licenseDeactivate(): Promise<LicenseStateDto>;
  licenseRefresh(): Promise<LicenseStateDto>;
  licenseOnlinePing(): Promise<void>;
  licenseCheckFeature(featureKey: string): Promise<boolean>;
  licenseGetInstallationId(): Promise<string>;

  // ── Module Entitlements ─────────────────────────────────
  getMyEntitlements(): Promise<
    import("@orbis/sdk").OrganizationEntitlementsDto
  >;
  updateMyEntitlement(
    moduleId: import("@orbis/sdk").OrbisModuleId,
    enabled: boolean,
  ): Promise<import("@orbis/sdk").OrganizationEntitlementsDto>;

  // ── ORBIS LIVE ──────────────────────────────────────────
  getLiveStatus(): Promise<import("./domains/live").LiveModuleStatusDto>;
  listLiveSessions(params?: {
    sectionSubjectId?: string;
    status?: string;
  }): Promise<import("./domains/live").LiveSessionDto[]>;
  createLiveSession(
    req: import("./domains/live").CreateLiveSessionRequest,
  ): Promise<import("./domains/live").LiveSessionDto>;
  startLiveSession(
    sessionId: string,
  ): Promise<import("./domains/live").LiveSessionDto>;
  endLiveSession(
    sessionId: string,
  ): Promise<import("./domains/live").LiveSessionDto>;
  cancelLiveSession(
    sessionId: string,
  ): Promise<import("./domains/live").LiveSessionDto>;
  updateLiveSession(
    sessionId: string,
    req: import("./domains/live").UpdateLiveSessionRequest,
  ): Promise<import("./domains/live").LiveSessionDto>;
  deleteLiveSession(sessionId: string): Promise<void>;
  getLiveJoinToken(
    sessionId: string,
    mode?: import("./domains/live").LiveJoinMode,
  ): Promise<import("./domains/live").JoinTokenResponseDto>;
  moderateLiveParticipant(
    sessionId: string,
    body: {
      identity: string;
      remove?: boolean;
      can_publish_audio?: boolean;
      can_publish_video?: boolean;
      can_publish_data?: boolean;
    },
  ): Promise<void>;
  muteAllLiveParticipants(sessionId: string): Promise<{ muted_count: number }>;
  updateLiveRoomModeration(
    sessionId: string,
    body: { chat_locked: boolean; slow_mode_seconds?: number },
  ): Promise<{ chat_locked: boolean; slow_mode_seconds: number }>;

  // ── ORBIS LEARNING ──────────────────────────────────────
  listLearningCourses(
    sectionSubjectId?: string,
  ): Promise<import("./domains/learning").LmsCourseDto[]>;
  createLearningCourse(
    req: import("./domains/learning").CreateLmsCourseRequest,
  ): Promise<import("./domains/learning").LmsCourseDto>;
  getLearningCourseTree(
    courseId: string,
  ): Promise<import("./domains/learning").LmsCourseTreeDto>;
  getLearningCourseAnalytics(
    courseId: string,
  ): Promise<import("./domains/learning").LmsCourseAnalyticsDto>;
  syncLearningCourseGrades(
    courseId: string,
  ): Promise<import("./domains/learning").LmsSyncGradesDto>;
  createLearningModule(
    courseId: string,
    req: {
      title: string;
      title_ar?: string;
      sort_order?: number;
      is_published?: boolean;
    },
  ): Promise<import("./domains/learning").LmsModuleDto>;
  createLearningLesson(
    moduleId: string,
    req: {
      title: string;
      title_ar?: string;
      lesson_type?: string;
      duration_secs?: number;
      is_published?: boolean;
    },
  ): Promise<import("./domains/learning").LmsLessonDto>;
  createLearningQuestionBank(req: {
    title: string;
    title_ar?: string;
    subject_id?: string;
  }): Promise<import("./domains/learning").LmsQuestionBankDto>;
  importLearningQtiQuestion(
    bankId: string,
    req: { xml: string; default_points?: string },
  ): Promise<import("./domains/learning").LmsQuestionDto>;
  listLearningDiscussions(
    courseId: string,
  ): Promise<import("./domains/learning").LmsDiscussionThreadDto[]>;
  createLearningDiscussion(
    courseId: string,
    req: { title: string; body: string },
  ): Promise<import("./domains/learning").LmsDiscussionThreadDto>;
  exportLearningCaliperEvents(
    courseId: string,
  ): Promise<import("./domains/learning").LmsCaliperEnvelopeDto>;
  updateLearningCourse(
    courseId: string,
    req: import("./domains/learning").UpdateLmsCourseRequest,
  ): Promise<import("./domains/learning").LmsCourseDto>;
  deleteLearningCourse(
    courseId: string,
  ): Promise<{ deleted: boolean; id: string }>;
  updateLearningModule(
    moduleId: string,
    req: {
      title?: string;
      title_ar?: string;
      sort_order?: number;
      is_published?: boolean;
    },
  ): Promise<import("./domains/learning").LmsModuleDto>;
  deleteLearningModule(
    moduleId: string,
  ): Promise<{ deleted: boolean; id: string }>;
  updateLearningLesson(
    lessonId: string,
    req: {
      title?: string;
      title_ar?: string;
      lesson_type?: string;
      duration_secs?: number;
      sort_order?: number;
      is_published?: boolean;
    },
  ): Promise<import("./domains/learning").LmsLessonDto>;
  deleteLearningLesson(
    lessonId: string,
  ): Promise<{ deleted: boolean; id: string }>;
  listLearningQuestionBanks(): Promise<
    import("./domains/learning").LmsQuestionBankDto[]
  >;
  deleteLearningQuestionBank(
    bankId: string,
  ): Promise<{ deleted: boolean; id: string }>;
  listLearningQuestions(
    bankId: string,
  ): Promise<import("./domains/learning").LmsQuestionDto[]>;
  listLearningAssignments(
    courseId: string,
  ): Promise<import("./domains/learning").LmsAssignmentDto[]>;
  createLearningAssignment(
    courseId: string,
    req: {
      title: string;
      title_ar?: string;
      max_score: string;
      is_published?: boolean;
    },
  ): Promise<import("./domains/learning").LmsAssignmentDto>;
  updateLearningAssignment(
    assignmentId: string,
    req: {
      title?: string;
      title_ar?: string;
      max_score?: string;
      is_published?: boolean;
    },
  ): Promise<import("./domains/learning").LmsAssignmentDto>;
  deleteLearningAssignment(
    assignmentId: string,
  ): Promise<{ deleted: boolean; id: string }>;
  listLearningQuizzes(
    courseId: string,
  ): Promise<import("./domains/learning").LmsQuizDto[]>;
  createLearningQuiz(
    courseId: string,
    req: {
      title: string;
      title_ar?: string;
      max_attempts?: number;
      time_limit_mins?: number;
    },
  ): Promise<import("./domains/learning").LmsQuizDto>;
  deleteLearningQuiz(quizId: string): Promise<{ deleted: boolean; id: string }>;
  upsertLearningLessonProgress(
    lessonId: string,
    req: {
      student_id: string;
      course_id: string;
      progress_pct: number;
      last_position_secs?: number;
    },
  ): Promise<{
    lesson_id: string;
    student_id: string;
    status: string;
    progress_pct: number;
    last_position_secs: number | null;
  }>;
  submitLearningAssignment(
    assignmentId: string,
    req: {
      student_id: string;
      text_body?: string;
      attachment_keys?: string[];
    },
  ): Promise<{
    id: string;
    assignment_id: string;
    student_id: string;
    status: string;
  }>;
  gradeLearningSubmission(
    submissionId: string,
    req: { score: string; feedback?: string },
  ): Promise<{ id: string; status: string }>;
  createLearningQuestion(
    bankId: string,
    req: {
      question_type: string;
      difficulty?: string;
      prompt: unknown;
      options?: unknown;
      answer_key?: unknown;
      default_points: string;
    },
  ): Promise<import("./domains/learning").LmsQuestionDto>;
  attachLearningQuizQuestion(
    quizId: string,
    req: { question_id: string; points: string; sort_order?: number },
  ): Promise<{ attached: boolean }>;
  startLearningQuizAttempt(
    quizId: string,
    req: { student_id: string },
  ): Promise<{
    id: string;
    quiz_id: string;
    student_id: string;
    status: string;
    total_score: string | null;
    max_score: string | null;
  }>;
  submitLearningQuizAttempt(
    attemptId: string,
    req: { answers: Array<{ question_id: string; answer: unknown }> },
  ): Promise<{
    id: string;
    quiz_id: string;
    student_id: string;
    status: string;
    total_score: string | null;
    max_score: string | null;
  }>;
  createLearningDiscussionPost(
    threadId: string,
    req: { body: string },
  ): Promise<{
    id: string;
    thread_id: string;
    body: string;
    author_user_id: string;
    created_at: string;
  }>;
  getLearningLtiConfig(): Promise<import("./domains/learning").LmsLtiConfigDto>;

  // ── Bootstrap & Regional Initialization ─────────────────────
  bootstrapDetectEnvironment(): Promise<EnvironmentDetectionResult>;
  bootstrapGenerateSlug(
    name: string,
    nameAr?: string,
  ): Promise<SlugGenerationResult>;
  bootstrapGetStatus(): Promise<BootstrapStatusResponse>;
  bootstrapOrganization(req: BootstrapRequest): Promise<BootstrapResult>;
  completeOnboarding(
    req: CompleteOrganizationOnboardingRequest,
  ): Promise<OnboardingResult>;

  // ── Onboarding & DAG Readiness ──────────────────────────────
  onboardingGetState(orgId?: string): Promise<OnboardingStateDto>;
  onboardingProvisionDefaults(
    req: ProvisionDefaultsReqDto,
    orgId?: string,
  ): Promise<ProvisionDefaultsResultDto>;

  // ── Connection & Database Management ─────────────────────────
  connectionGetConfig(): Promise<ConnectionConfig>;
  connectionSetConfig(params: {
    mode: ConnectionMode;
    databaseEngine?: "postgres";
    serverUrl?: string;
    dbFilename?: string;
    customPath?: string;
    host?: string;
    port?: number;
    databaseName?: string;
    username?: string;
    password?: string;
    sslMode?: string;
    walMode?: boolean;
    busyTimeoutMs?: number;
  }): Promise<ConnectionConfig>;
  connectionReset(): Promise<ConnectionConfig>;
  connectionValidate(): Promise<ConnectionValidation>;
  connectionCheckRemoteHealth(serverUrl: string): Promise<RemoteHealthResult>;
  connectionConnect(): Promise<ConnectResult>;
  connectionOpenWindow(): Promise<void>;

  databaseGetStatus(): Promise<DatabaseStatusDto>;
  databaseCreateLocal(params: {
    customDir?: string;
    filename: string;
  }): Promise<DatabaseStatusDto>;
  databaseOpenExisting(filePath: string): Promise<DatabaseStatusDto>;
  databaseBackup(destinationPath?: string): Promise<BackupResultDto>;
  databaseValidateBackupFile(filePath: string): Promise<BackupInspectionDto>;
  databaseRestore(backupFilePath: string): Promise<RestoreResultDto>;
  databaseRunMigrations(): Promise<MigrationResultDto>;
  databaseCheckIntegrity(): Promise<IntegrityResultDto>;
  databaseOptimize(): Promise<OptimizeResultDto>;
  databaseGetSettings(): Promise<DatabaseSettingsDto>;
  databaseUpdateSettings(
    settings: DatabaseSettingsDto,
  ): Promise<DatabaseSettingsDto>;
  databasePickFile(params?: {
    filterName?: string;
    extensions?: string[];
  }): Promise<string | null>;
  databasePickFolder(): Promise<string | null>;
  databasePickSavePath(params?: {
    defaultFilename?: string;
    filterName?: string;
    extensions?: string[];
  }): Promise<string | null>;

  // ── AI Platform ─────────────────────────────────────────────
  aiChat(req: AiChatRequest): Promise<AiChatResponse>;
  aiListTools(): Promise<AiToolDefinition[]>;
  aiExecuteTool(
    toolName: string,
    args: Record<string, unknown>,
  ): Promise<Record<string, unknown>>;
  aiCreateCustomReport(
    req: AiCustomReportRequest,
  ): Promise<AiCustomReportResponse>;
  aiSaveSession(session: AiStoredSession): Promise<boolean>;
  aiLoadSessions(orgId: string): Promise<AiStoredSession[]>;
  aiDeleteSession(orgId: string, sessionId: string): Promise<boolean>;
  aiSaveContext(
    orgId: string,
    context: Record<string, unknown>,
  ): Promise<boolean>;
  aiLoadContext(orgId: string): Promise<Record<string, unknown> | null>;

  // ── Autopilot System ────────────────────────────────────────
  autopilotListTasks(params?: {
    status?: string;
    task_type?: string;
    limit?: number;
    offset?: number;
  }): Promise<ListTasksResponse>;
  autopilotRunTick(dryRun?: boolean): Promise<AutopilotTaskDto[]>;
  autopilotGetTask(id: string): Promise<AutopilotTaskDto>;
  autopilotExecuteTask(id: string): Promise<AutopilotTaskDto>;
  autopilotRetryTask(id: string): Promise<AutopilotTaskDto>;
  autopilotDismissTask(id: string): Promise<AutopilotTaskDto>;
  autopilotGetDiagnostics(): Promise<AutopilotDiagnosticsDto>;

  // ── Notifications ──────────────────────────────────────────
  listNotifications(params?: {
    category?: string;
    is_read?: boolean;
    is_dismissed?: boolean;
    limit?: number;
    offset?: number;
  }): Promise<NotificationDto[]>;
  getUnreadNotificationCount(): Promise<{ count: number }>;
  markNotificationRead(id: string): Promise<void>;
  markAllNotificationsRead(): Promise<{ updated: number }>;
  dismissNotification(id: string): Promise<void>;
  dismissAllNotifications(): Promise<{ updated: number }>;
  getNotificationPreferences(): Promise<NotificationPreferenceResponseDto[]>;
  updateNotificationPreferences(
    preferences: NotificationPreferenceDto[],
  ): Promise<NotificationPreferenceResponseDto[]>;
}

export interface ProviderManifestFieldDto {
  key: string;
  label: string;
  label_ar: string;
  required: boolean;
  is_secret: boolean;
  placeholder?: string | null;
}

export interface ProviderManifestDto {
  provider_id: string;
  display_name: string;
  display_name_ar: string;
  category: string;
  driver_kind: string;
  capabilities: string[];
  input_mode: string;
  fields: ProviderManifestFieldDto[];
}

export interface DiscoveredCapabilityDto {
  integration_id: string;
  provider_id: string;
  display_name: string;
  display_name_ar: string;
  category: string;
  capability: string;
  method_id: string;
  input_mode: string;
  requires_source_token: boolean;
}

export interface CreateCheckoutLinkRequest {
  notify_fee_payer?: boolean;
  fee_id?: string;
  student_id?: string;
  enrollment_id?: string;
  account_id: string;
  receivable_account_id?: string;
  amount: string;
  additional_allocations?: Array<{
    account_id: string;
    amount: string;
    notes?: string;
  }>;
  method: string;
  payer_name?: string;
  payer_phone?: string;
  notes?: string;
  currency_code?: string;
  description?: string;
  success_url?: string;
  cancel_url?: string;
}

export interface CheckoutLinkResultDto {
  guardian_notification_created?: boolean | null;
  payment_id: string;
  provider_id: string;
  checkout_url: string;
  external_reference: string;
}

export interface BulkStudentFeeRequest {
  template_id: string;
  template_revision: string;
  level?: string;
  section_id?: string;
  enrollment_ids?: string[];
  job_id?: string;
}

export type BulkStudentFeeResult =
  | { enrollment_ids: string[] }
  | { job_id: string };

export interface BulkFeeCounts {
  created: number;
  existing: number;
  skipped: number;
}

export type BulkFeeSection = Pick<
  SectionDto,
  "id" | "name" | "name_ar" | "level"
>;

export interface GradeDistributionDto {
  a_plus: number;
  a: number;
  b_plus: number;
  b: number;
  c_plus: number;
  c: number;
  d_plus: number;
  d: number;
  f: number;
}

export interface GenderDistributionDto {
  male: number;
  female: number;
  other: number;
}

export interface AttendanceTrendPointDto {
  date: string;
  rate: number;
  present: number;
  total: number;
}

export interface AcademicIntelligenceDto {
  period_id?: string | null;
  section_id?: string | null;
  passing_threshold: number;
  excellence_threshold: number;
  graded_records_count: number;
  graded_students_count: number;
  average_score?: number | null;
  pass_rate?: number | null;
  excellence_rate?: number | null;
  at_risk_students_count: number;
  grade_distribution: GradeDistributionDto;
  gender_distribution: GenderDistributionDto;
  attendance_records_count: number;
  attendance_rate?: number | null;
  attendance_trend: AttendanceTrendPointDto[];
  behavior_records_count: number;
  behavior_positive_count: number;
  behavior_negative_count: number;
  behavior_health_rate?: number | null;
  behavior_net_points: number;
}

export interface MinistryOfficeEntryDto {
  code: string;
  country_code: string;
  region_ar: string;
  region_en: string;
  name_ar: string;
  name: string;
  api_url: string;
}

export interface MinistryOfficeConfigDto {
  id: string;
  org_id: string;
  office_code: string;
  office_name: string;
  office_name_ar: string;
  api_url: string;
  school_code: string;
  sync_secret: string;
  auto_sync_enabled: boolean;
  last_tested_at?: string | null;
}

export interface SaveMinistryConfigRequest {
  office_code: string;
  api_url?: string | null;
  school_code: string;
  sync_secret?: string | null;
  auto_sync_enabled?: boolean;
}

export interface SyncPeriodRequest {
  period_id: string;
  sync_type?: string;
  report_codes?: string[];
}

export interface MinistryGradeSyncSampleDto {
  snapshot_id: string;
  student_number: string;
  student_name: string;
  student_name_ar: string;
  section_name?: string | null;
  subject_name?: string | null;
  score?: number | null;
  max_score?: number | null;
  percentage?: number | null;
  outcome?: string | null;
}

export interface MinistrySyncPreviewDto {
  period_id: string;
  period_name: string;
  approved_grades_count: number;
  unapproved_grades_count: number;
  available_reports: string[];
  warnings: string[];
  sample_grades: MinistryGradeSyncSampleDto[];
}

export interface MinistrySyncBatchDto {
  id: string;
  period_id: string;
  period_name: string;
  office_code: string;
  office_name_ar: string;
  sync_type: string;
  transport_mode: "online" | "offline_export";
  status: "draft" | "sending" | "synced" | "approved" | "rejected" | "failed";
  records_count: number;
  reports_count: number;
  payload_hash: string;
  remote_batch_id?: string | null;
  office_feedback?: string | null;
  synced_at: string;
}
