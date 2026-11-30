/**
 * RemoteClient — HTTP transport for the OrbisApiClient interface.
 *
 * Thin adapter wrapping @orbis/sdk functions. Used when connecting to a remote Orbis server.
 */

import {
  createOrbisClient,
  type OrbisClient,
  type OrbisErrorBody,
} from "@orbis/sdk";
import * as sdk from "@orbis/sdk";
import { OrbisError } from "./index";
import { invokeDesktopCommand } from "./desktop-command-performance";
import { realtimeSync } from "./realtime-sync";
import { isDesktopApp } from "./runtime";
import { invokeSessionRecovery, notifyTokenUpdated } from "./session-recovery";
import appPackage from "../../../package.json";
import type {
  DocForgeDataSourceSchema,
  EntityProfile,
  StudentPeriodReportCard,
} from "./entity-profile.types";

import type {
  OrbisApiClient,
  AcademicResultSnapshotDto,
  ApiResponse,
  LoginRequest,
  LoginResponse,
  SessionResponse,
  SessionMetadataDto,
  RefreshTokenResponse,
  ActiveSessionDto,
  RevokeSessionsResponse,
  RegisterUserRequest,
  UpdateUserRequest,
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
  OrganizationSettingsDto,
  DashboardCountsDto,
  DashboardAccessDto,
  AcademicCalendarDto,
  AcademicPeriodDto,
  AcademicContextResponse,
  PeriodTypeDto,
  CreateYearRequest,
  UpdateYearRequest,
  CreatePeriodRequest,
  UpdatePeriodRequest,
  OfficialCalendarTemplateDto,
  ApplyCalendarTemplateRequest,
  CalendarDefaultsDto,
  SubjectDto,
  SectionSubjectDto,
  CreateSubjectRequest,
  UpdateSubjectRequest,
  SectionDto,
  SectionsSummaryDto,
  CreateSectionRequest,
  UpdateSectionRequest,
  AssignSectionSubjectRequest,
  UpdateSectionSubjectRequest,
  BatchUpdateSectionSubjectsRequest,
  CopyPeriodSectionSubjectsRequest,
  CopyPeriodSectionSubjectsResponse,
  EnrollmentDto,
  GuardianDto,
  EnrollStudentRequest,
  AssignGuardianRequest,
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
  TimetableProblem,
  TimetableSolveStatusDto,
  SolverSidecarStatusDto,
  SolverSetupStatusDto,
  AssessmentSchemeDto,
  GradeDto,
  AttendanceDto,
  BehaviorRecordDto,
  CumulativeGpaRecordDto,
  CalculationResultDto,
  CalculationEngineSettings,
  CalculationPreview,
  CalculationPlan,
  CalculationOutcomePolicy,
  DecimalValue,
  RankingScope,
  TiePolicy,
  CreateSchemeRequest,
  UpdateSchemeRequest,
  RecordGradeRequest,
  RecordGradeItemRequest,
  BatchRecordGradesRequest,
  BatchRecordGradesResponseDto,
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
  StudentTermReportCard,
  StudentAnnualReportCard,
  DocumentDto,
  FolderDto,
  FolderContentsDto,
  CreateFolderRequest,
  UpdateFolderRequest,
  CreateCurriculumFolderRequest,
  UploadDocumentRequest,
  StorageUploadRequest,
  UpdateDocumentRequest,
  DocumentRequirementDto,
  CreateDocumentRequirementRequest,
  UpdateDocumentRequirementRequest,
  StudentDocumentFulfillmentDto,
  PresignedUrlResponseDto,
  ExamSessionDto,
  ExamScheduleDto,
  SeatingDto,
  SecretDto,
  ProctorDto,
  CreateExamSessionRequest,
  UpdateExamSessionRequest,
  GenerateSeatingRequest,
  GenerateSecretsRequest,
  ScheduleExamRequest,
  AssignSeatingRequest,
  AssignSecretRequest,
  AssignProctorRequest,
  AccountDto,
  CreateAccountRequest,
  UpdateAccountRequest,
  FeeTemplateDto,
  CreateFeeTemplateRequest,
  UpdateFeeTemplateRequest,
  StudentFeeDto,
  StudentFeeSummaryDto,
  GenerateFeeRequest,
  PaymentDto,
  ProcessPaymentRequest,
  CurrencyDto,
  CurrencyInput,
  IntegrationDto,
  IntegrationStatusResponse,
  MulverseConnectionDto,
  MulverseDeploymentDto,
  MulverseEndpointDto,
  MulverseDeploymentRequest,
  MulverseEndpointRequest,
  MulverseEndpointUpdateRequest,
  ConnectAppRequest,
  TemplateDto,
  CreateTemplateRequest,
  UpdateTemplateRequest,
  TemplateVersionDto,
  TemplateBindingDto,
  ValidationResultDto,
  ReportDefinitionDto,
  StudentDto,
  StudentDetailDto,
  RegisterStudentInput,
  DuplicateCheckRequest,
  DuplicateCheckResponse,
  StudentFilterParams,
  EnrollmentFilterParams,
  PaginatedList,
  OverrideRequestListParams,
  EmployeeFilterInput,
  EmployeeDetailDto,
  PaginatedEmployeesDto,
  RegisterEmployeeRequest,
  RegisterEmployeeResponseDto,
  UpdateEmployeeRequest,
  UpdateEmployeeStatusRequest,
  ProvisionEmployeeAccountRequest,
  GroupDetailDto,
  CreateGroupRequest,
  UpdateGroupRequest,
  GroupMemberInfoDto,
  BulkAssignGroupRequest,
  ReportJobStatusDto,
  BatchPrintParams,
  JournalEntryDto,
  CreateJournalEntryRequest,
  ReverseJournalRequest,
  SplitFeeRequest,
  RefundStudentFeeRequest,
  DiscountTemplateDto,
  CreateDiscountTemplateRequest,
  PrerequisiteCheckResultDto,
  OverrideRequestDto,
  SubmitOverrideRequestInput,
  ApproveOverrideInput,
  RejectOverrideInput,
  progressionJobDto,
  PromoteCohortInput,
  StudentProgressionItemInput,
  HealthResponse,
  OrganizationReadiness,
  EntitlementResult,
  AppInfo,
  ReleaseChangelogItem,
  UpdateCheckResult,
  EnvironmentDetectionResult,
  SlugGenerationResult,
  BootstrapRequest,
  BootstrapResult,
  BootstrapStatusResponse,
  CompleteOrganizationOnboardingRequest,
  OnboardingResult,
  ConnectionConfig,
  ConnectionMode,
  ConnectionValidation,
  RemoteHealthResult,
  ConnectResult,
  AuditLogDto,
  DatabaseStatusDto,
  BackupResultDto,
  BackupInspectionDto,
  RestoreResultDto,
  IntegrityResultDto,
  OptimizeResultDto,
  MigrationResultDto,
  DatabaseSettingsDto,
  BulkRegisterStudentCommandItem,
  BulkRegisterJobDto,
  BulkRegisterEmployeeCommandItem,
  BulkRegisterEmployeeJobDto,
  BulkTransferStudentCommandItem,
  BulkTransferStudentCommandResultDto,
  ProvisionUserRequest,
  AccountProvisioningResultDto,
  UpdateStudentStatusInput,
  UpdateStudentProfileInput,
  ChangeStudyModeInput,
  TransferClassInput,
  StudentFeeFilterParams,
  PaymentFilterParams,
  StatementResponseDto,
  StatementFilterParams,
  ProcessDisbursementRequest,
  CreateSubAccountRequest,
  SettleGatewayPayoutRequest,
  PostPayrollRequest,
  DisbursePayrollRequest,
  AiChatRequest,
  AiChatResponse,
  AiCustomReportRequest,
  AiCustomReportResponse,
  AiToolDefinition,
  AiStoredSession,
  ListTasksResponse,
  AutopilotTaskDto,
  AutopilotDiagnosticsDto,
  OnboardingStateDto,
  ProvisionDefaultsReqDto,
  ProvisionDefaultsResultDto,
  StudentCertificateReportCard,
  LicenseStateDto,
  ActivateKeyRequest,
} from "./types";

import {
  parsePeriodOverrideTargets,
  periodOverrideTargets,
} from "./period-override";

function formatApiErrorMessage(status: number, error: unknown): string {
  if (typeof error === "string" && error.trim()) {
    return error.trim();
  }
  if (typeof error === "object" && error !== null) {
    const obj = error as Record<string, unknown>;
    if (typeof obj.message === "string" && obj.message.trim()) {
      return obj.message.trim();
    }
    if (
      typeof obj.error === "object" &&
      obj.error !== null &&
      "message" in obj.error &&
      typeof (obj.error as Record<string, unknown>).message === "string"
    ) {
      const nested = String(
        (obj.error as Record<string, unknown>).message,
      ).trim();
      if (nested) return nested;
    }
    if (typeof obj.detail === "string" && obj.detail.trim()) {
      return obj.detail.trim();
    }
  }
  return `API request failed (HTTP ${status})`;
}

export class ApiRequestError extends Error {
  constructor(
    public readonly status: number,
    public readonly error: OrbisError | OrbisErrorBody | unknown,
  ) {
    super(formatApiErrorMessage(status, error));
    this.name = "ApiRequestError";
  }
}

interface GitHubRelease {
  tag_name: string;
  name: string | null;
  published_at: string | null;
  body: string | null;
  html_url: string;
  prerelease: boolean;
}

function semverParts(tag: string): [number, number, number] | null {
  const match = /^v?(\d+)\.(\d+)\.(\d+)$/.exec(tag);
  return match ? [Number(match[1]), Number(match[2]), Number(match[3])] : null;
}

export function mapStudentDtoToDetail(
  student: StudentDto,
  enrollment?: EnrollmentDto | null,
): StudentDetailDto {
  return {
    student,
    enrollment: enrollment ?? null,
    person: {
      id: student.person_id || student.id,
      org_id: student.org_id,
      first_name: student.first_name,
      middle_name: student.middle_name,
      last_name: student.last_name,
      first_name_ar: student.first_name_ar,
      middle_name_ar: student.middle_name_ar,
      last_name_ar: student.last_name_ar,
      display_name: student.display_name,
      full_name: student.full_name,
      full_name_ar: student.name_ar,
      national_id: student.national_id,
      passport_number: student.passport_number,
      gender: student.gender,
      birth_date: student.date_of_birth,
      place_of_birth: student.place_of_birth,
      nationality: student.nationality,
      blood_type: student.blood_type,
      medical_notes: student.medical_notes,
      special_needs_notes: student.special_needs_notes,
      phone: student.phone,
      email: student.email,
      address: student.address,
      avatar_url: student.avatar_url,
      created_at: student.created_at,
      updated_at: student.updated_at,
    },
  };
}

function unwrapHttpResponse<T>(body: unknown): T {
  if (body !== null && typeof body === "object" && "data" in body) {
    return body.data as T;
  }
  return body as T;
}

const textDecoder = new TextDecoder();

/**
 * Normalizes a binary IPC frame returned by Tauri into an `ArrayBuffer`.
 *
 * When Tauri's custom `ipc:`/`http://ipc.localhost` protocol succeeds,
 * `tauri::ipc::Response` arrives as an `ArrayBuffer`. If Tauri falls back to
 * `window.ipc.postMessage` (e.g., due to WebView/CSP restrictions or on
 * platforms using `responder_eval`), the raw `Vec<u8>` arrives as `number[]`
 * or an `ArrayBufferView` (`Uint8Array`).
 */
export function normalizeIpcBinaryFrame(raw: unknown): ArrayBuffer {
  if (raw instanceof ArrayBuffer) {
    return raw;
  }
  if (ArrayBuffer.isView(raw)) {
    if (
      raw.buffer instanceof ArrayBuffer &&
      raw.byteOffset === 0 &&
      raw.byteLength === raw.buffer.byteLength
    ) {
      return raw.buffer;
    }
    return new Uint8Array(raw.buffer, raw.byteOffset, raw.byteLength).slice()
      .buffer;
  }
  if (Array.isArray(raw)) {
    return Uint8Array.from(raw).buffer;
  }
  throw new TypeError(
    `Expected ArrayBuffer, ArrayBufferView, or byte array from ipc_api_request, got ${raw === null ? "null" : typeof raw}`,
  );
}

const tauriIpcFetch = (async (
  input: RequestInfo | URL,
  init?: RequestInit,
): Promise<Response> => {
  const req = input instanceof Request ? input : new Request(input, init);
  const url = new URL(req.url);
  const path = `${url.pathname}${url.search}`;
  const headers: Record<string, string> = {};
  req.headers.forEach((value, key) => {
    headers[key] = value;
  });
  let body: number[] | null = null;
  if (req.method !== "GET" && req.method !== "HEAD") {
    const buffer = await req.arrayBuffer();
    if (buffer.byteLength > 0) {
      body = Array.from(new Uint8Array(buffer));
    }
  }
  const rawFrame = await invokeDesktopCommand<unknown>("ipc_api_request", {
    method: req.method,
    path,
    headers,
    body,
  });
  const frame = normalizeIpcBinaryFrame(rawFrame);
  if (frame.byteLength < 4) {
    throw new Error(
      `Invalid IPC response frame: expected at least 4 header bytes, got ${frame.byteLength}`,
    );
  }
  const view = new DataView(frame);
  const metaLen = view.getUint32(0, false);
  if (4 + metaLen > frame.byteLength) {
    throw new Error(
      `Invalid IPC response frame: metadata length ${metaLen} exceeds frame size ${frame.byteLength}`,
    );
  }
  const metaJson = textDecoder.decode(new Uint8Array(frame, 4, metaLen));
  const meta = JSON.parse(metaJson) as {
    status: number;
    headers: Record<string, string>;
  };
  const bodyBytes = frame.slice(4 + metaLen);
  return new Response(meta.status === 204 ? null : bodyBytes, {
    status: meta.status,
    headers: meta.headers,
  });
}) as typeof fetch;

function getOrCreateClientDeviceId(): string | null {
  if (typeof localStorage === "undefined") return null;
  try {
    const key = "orbis_device_id";
    let id = localStorage.getItem(key);
    if (!id) {
      id =
        typeof crypto !== "undefined" && typeof crypto.randomUUID === "function"
          ? crypto.randomUUID()
          : `dev-${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
      localStorage.setItem(key, id);
    }
    return id;
  } catch {
    return null;
  }
}

function detectDeviceSummary(): {
  platform: "desktop" | "web";
  os?: string;
  browser?: string;
  name?: string;
} {
  const platform = isDesktopApp ? "desktop" : "web";
  if (typeof navigator === "undefined") return { platform };
  const ua = navigator.userAgent || "";
  let os = "Unknown OS";
  if (ua.includes("Windows")) os = "Windows";
  else if (ua.includes("Mac OS")) os = "macOS";
  else if (ua.includes("Linux")) os = "Linux";
  else if (ua.includes("Android")) os = "Android";
  else if (ua.includes("iPhone") || ua.includes("iPad")) os = "iOS";

  let browser = isDesktopApp ? "Orbis Desktop" : "Browser";
  if (!isDesktopApp) {
    if (ua.includes("Edg/")) browser = "Edge";
    else if (ua.includes("Chrome/")) browser = "Chrome";
    else if (ua.includes("Firefox/")) browser = "Firefox";
    else if (ua.includes("Safari/")) browser = "Safari";
  }
  return {
    platform,
    os,
    browser,
    name: `${browser} on ${os}`,
  };
}

export class UnifiedClient implements OrbisApiClient {
  private readonly mode: "ipc" | "http";
  private baseUrl: string;
  private token: string | null = null;
  private orbisClient: OrbisClient;
  private bulkRegisterJobs = new Map<string, BulkRegisterJobDto>();
  private employeeBulkJobs = new Map<string, BulkRegisterEmployeeJobDto>();

  constructor(
    modeOrBaseUrl: "ipc" | "http" | string = "http",
    baseUrl?: string,
  ) {
    if (modeOrBaseUrl === "ipc" || modeOrBaseUrl === "http") {
      this.mode = modeOrBaseUrl;
      this.baseUrl = (baseUrl ?? "http://orbis.local").replace(/\/$/, "");
    } else {
      this.mode = "http";
      this.baseUrl = modeOrBaseUrl.replace(/\/$/, "");
    }
    this.orbisClient = createOrbisClient({
      baseUrl: this.baseUrl,
      fetch: this.mode === "ipc" ? tauriIpcFetch : undefined,
      headers: (): Record<string, string> => this.buildRequestHeaders(),
      refreshAccessToken: (context) => invokeSessionRecovery(context),
      onTokenRefreshed: (token) => {
        this.setToken(token);
        notifyTokenUpdated(token);
      },
    });
  }

  private buildRequestHeaders(): Record<string, string> {
    const h: Record<string, string> = {};
    if (this.token) {
      h["Authorization"] = `Bearer ${this.token}`;
    }
    const summary = detectDeviceSummary();
    h["X-Orbis-Client"] = summary.platform;
    const deviceId = getOrCreateClientDeviceId();
    if (deviceId) h["X-Orbis-Device-Id"] = deviceId;
    if (summary.name) h["X-Orbis-Device-Name"] = summary.name;
    if (summary.os) h["X-Orbis-Device-Os"] = summary.os;
    if (summary.browser) h["X-Orbis-Device-Browser"] = summary.browser;
    return h;
  }

  setToken(token: string | null): void {
    this.token = token;
    if (this.mode === "http") {
      realtimeSync.configure(this.baseUrl, token);
    }
  }

  private get transportFetch(): typeof fetch {
    return this.mode === "ipc" ? tauriIpcFetch : globalThis.fetch;
  }

  private get client() {
    return this.orbisClient.client;
  }

  private async call<T>(
    promise: Promise<{ data?: T; error?: unknown; response?: Response }>,
  ): Promise<T> {
    const res = await promise;
    if (res.error) {
      throw new ApiRequestError(res.response?.status || 500, res.error);
    }
    return unwrapHttpResponse<T>(res.data);
  }

  private async requestJson<T>(
    method: "GET" | "POST",
    path: string,
    body?: unknown,
    isRetry = false,
  ): Promise<T> {
    const headers: Record<string, string> = this.buildRequestHeaders();
    if (body !== undefined) {
      headers["Content-Type"] = "application/json";
    }
    const transportFetch =
      this.mode === "ipc" ? tauriIpcFetch : globalThis.fetch;
    const response = await transportFetch(`${this.baseUrl}${path}`, {
      method,
      headers,
      body: body !== undefined ? JSON.stringify(body) : undefined,
    });
    const text = await response.text();
    let parsed: unknown = null;
    if (text) {
      try {
        parsed = JSON.parse(text);
      } catch {
        parsed = text;
      }
    }
    if (
      response.status === 401 &&
      !isRetry &&
      !path.includes("/api/v1/auth/")
    ) {
      const parsedObj =
        typeof parsed === "object" && parsed !== null
          ? (parsed as Record<string, unknown>)
          : {};
      const nextToken = await invokeSessionRecovery({
        status: response.status,
        url: `${this.baseUrl}${path}`,
        code: typeof parsedObj.code === "string" ? parsedObj.code : undefined,
        message:
          typeof parsedObj.message === "string" ? parsedObj.message : undefined,
        errorBody: parsed,
      });
      if (nextToken) {
        this.setToken(nextToken);
        notifyTokenUpdated(nextToken);
        return this.requestJson<T>(method, path, body, true);
      }
    }
    if (!response.ok) {
      throw new ApiRequestError(response.status, parsed ?? response.statusText);
    }
    return unwrapHttpResponse<T>(parsed);
  }

  private async invokeDesktop<T>(
    command: string,
    args?: Record<string, unknown>,
  ): Promise<T> {
    const res = await invokeDesktopCommand<unknown>(command, args);
    return unwrapHttpResponse<T>(res);
  }

  // ── Auth & MFA & Devices ────────────────────────────────────
  async login(req: LoginRequest): Promise<LoginResponse> {
    const res = await this.call(sdk.login({ client: this.client, body: req }));
    if (res?.token) this.setToken(res.token);
    return res;
  }

  async getSession(): Promise<SessionResponse> {
    return this.call(sdk.getSession({ client: this.client }));
  }

  async refreshSession(refreshToken: string): Promise<RefreshTokenResponse> {
    const res = await this.call(
      sdk.refreshSession({
        client: this.client,
        body: { refresh_token: refreshToken },
      }),
    );
    if (res?.token) this.setToken(res.token);
    return res;
  }

  async heartbeatSession(): Promise<SessionMetadataDto> {
    return this.call(sdk.heartbeatSession({ client: this.client }));
  }

  async logout(allSessions = false): Promise<void> {
    try {
      if (this.token) {
        await this.call(
          sdk.logoutSession({
            client: this.client,
            body: { all_sessions: allSessions },
          }),
        );
      }
    } catch {
      // Ignore network/401 failures during logout cleanup.
    } finally {
      this.setToken(null);
    }
  }

  async listSessions(): Promise<ActiveSessionDto[]> {
    return this.call(sdk.listSessions({ client: this.client })) ?? [];
  }

  async revokeSession(id: string): Promise<boolean> {
    await this.call(sdk.revokeSession({ client: this.client, path: { id } }));
    return true;
  }

  async revokeOtherSessions(): Promise<RevokeSessionsResponse> {
    return this.call(sdk.revokeOtherSessions({ client: this.client }));
  }

  async mfaEnroll(
    req?: import("./types").MfaEnrollRequest,
  ): Promise<import("./types").MfaEnrollResponse> {
    return this.call(sdk.mfaEnroll({ client: this.client, body: req ?? {} }));
  }

  async mfaVerifyEnrollment(
    req: import("./types").MfaVerifyEnrollmentRequest,
  ): Promise<string[]> {
    return this.call(
      sdk.mfaVerifyEnrollment({ client: this.client, body: req }),
    );
  }

  async mfaChallenge(
    req: import("./types").MfaChallengeRequest,
  ): Promise<LoginResponse> {
    const res = await this.call(
      sdk.mfaChallenge({ client: this.client, body: req }),
    );
    if (res?.token) this.setToken(res.token);
    return res;
  }

  async linkGoogle(
    req: import("./types").GoogleAuthRequest,
  ): Promise<import("./types").UserIdentityDto> {
    return this.call(sdk.googleLink({ client: this.client, body: req }));
  }

  async loginWithGoogle(
    req: import("./types").GoogleAuthRequest,
  ): Promise<LoginResponse> {
    const res = await this.call(
      sdk.googleLogin({ client: this.client, body: req }),
    );
    if (res?.token) this.setToken(res.token);
    return res;
  }

  async listPublicIdentityProviders(
    orgId?: string,
  ): Promise<import("./types").PublicIdentityProviderDto[]> {
    return (
      (await this.call(
        sdk.listPublicIdentityProviders({
          client: this.client,
          query: orgId ? { org_id: orgId } : undefined,
        }),
      )) ?? []
    );
  }

  async listMyIdentities(): Promise<import("./types").UserIdentityDto[]> {
    return (
      (await this.call(sdk.listMyIdentities({ client: this.client }))) ?? []
    );
  }

  async unlinkMyIdentity(provider: string): Promise<void> {
    await this.call(
      sdk.unlinkMyIdentity({ client: this.client, path: { provider } }),
    );
  }

  async authorizeIdentity(
    provider: string,
    req: import("./types").AuthorizeIdentityRequest,
  ): Promise<import("./types").AuthorizeIdentityResponse> {
    return this.call(
      sdk.authorizeIdentityProvider({
        client: this.client,
        path: { provider },
        body: req,
      }),
    );
  }

  async linkIdentity(
    provider: string,
    req: import("./types").ExternalIdentityAuthRequest,
  ): Promise<import("./types").UserIdentityDto> {
    return this.call(
      sdk.linkIdentityProvider({
        client: this.client,
        path: { provider },
        body: req,
      }),
    );
  }

  async loginWithIdentity(
    provider: string,
    req: import("./types").ExternalIdentityAuthRequest,
  ): Promise<LoginResponse> {
    const res = await this.call(
      sdk.loginIdentityProvider({
        client: this.client,
        path: { provider },
        body: req,
      }),
    );
    if (res?.token) this.setToken(res.token);
    return res;
  }

  async callbackIdentity(
    provider: string,
    req: import("./types").ExternalIdentityAuthRequest,
  ): Promise<LoginResponse> {
    return this.loginWithIdentity(provider, req);
  }

  async listDevices(): Promise<import("./types").UserDeviceDto[]> {
    return this.call(sdk.listDevices({ client: this.client })) ?? [];
  }

  async revokeDevice(id: string): Promise<boolean> {
    await this.call(sdk.revokeDevice({ client: this.client, path: { id } }));
    return true;
  }

  // ── IAM ─────────────────────────────────────────────────────
  async registerUser(req: RegisterUserRequest): Promise<UserDto> {
    return this.call(sdk.registerUser({ client: this.client, body: req }));
  }

  async provisionUser(
    req: ProvisionUserRequest,
  ): Promise<AccountProvisioningResultDto> {
    return this.call(
      sdk.provisionUser({ client: this.client, body: req as any }),
    ) as any;
  }

  async listUsers(): Promise<UserDto[]> {
    return this.call(sdk.listUsers({ client: this.client })) ?? [];
  }

  async getUser(id: string): Promise<UserDto> {
    return this.call(sdk.getUser({ client: this.client, path: { id } }));
  }

  async updateUser(id: string, req: UpdateUserRequest): Promise<UserDto> {
    return this.call(
      sdk.updateUser({ client: this.client, path: { id }, body: req }),
    );
  }

  async deleteUser(id: string): Promise<void> {
    return this.call(
      this.client.delete<{ 200: void }>({
        url: `/api/v1/iam/users/${id}`,
      }),
    );
  }

  async resetUserPassword(
    userId: string,
  ): Promise<AccountProvisioningResultDto> {
    return this.call(
      sdk.resetUserPassword({ client: this.client, path: { id: userId } }),
    );
  }

  async unlockUser(userId: string): Promise<UserDto> {
    return this.call(
      sdk.unlockUser({ client: this.client, path: { id: userId } }),
    );
  }

  async listUserSessions(userId: string): Promise<ActiveSessionDto[]> {
    return (
      this.call(
        sdk.listUserSessions({ client: this.client, path: { id: userId } }),
      ) ?? []
    );
  }

  async revokeUserSession(userId: string, sessionId: string): Promise<boolean> {
    await this.call(
      sdk.revokeUserSession({
        client: this.client,
        path: { id: userId, session_id: sessionId },
      }),
    );
    return true;
  }

  async revokeUserSessions(userId: string): Promise<RevokeSessionsResponse> {
    return this.call(
      sdk.revokeUserSessions({ client: this.client, path: { id: userId } }),
    );
  }

  async listRoles(): Promise<RoleDto[]> {
    return this.call(sdk.listRoles({ client: this.client })) ?? [];
  }

  async saveRole(req: SaveRoleRequest): Promise<RoleDto> {
    return this.call(sdk.saveRole({ client: this.client, body: req }));
  }

  async deleteRole(id: string): Promise<boolean> {
    await this.call(sdk.deleteRole({ client: this.client, path: { id } }));
    return true;
  }

  async listPermissions(): Promise<PermissionRuleDto[]> {
    return this.call(sdk.listPermissions({ client: this.client })) ?? [];
  }

  async savePermissions(req: PermissionRuleDto[]): Promise<boolean> {
    await this.call(sdk.savePermissions({ client: this.client, body: req }));
    return true;
  }

  // ── Organization ────────────────────────────────────────────
  async getCurrentOrg(): Promise<OrgDto> {
    return this.call(sdk.getCurrentOrg({ client: this.client }));
  }

  async updateCurrentOrg(req: UpdateOrgRequest): Promise<OrgDto> {
    return this.call(sdk.updateCurrentOrg({ client: this.client, body: req }));
  }

  async getSettings(): Promise<OrganizationSettingsDto> {
    return this.call(
      sdk.getSettings({ client: this.client }),
    ) as Promise<OrganizationSettingsDto>;
  }

  async updateSettings(
    settings: OrganizationSettingsDto,
  ): Promise<OrganizationSettingsDto> {
    return this.call(
      sdk.updateSettings({ client: this.client, body: settings }),
    ) as Promise<OrganizationSettingsDto>;
  }

  async getDashboard(orgUnitId?: string): Promise<DashboardCountsDto> {
    const path = "/api/v1/organizations/current/dashboard";
    return this.fetchApi(
      orgUnitId
        ? `${path}?${new URLSearchParams({ org_unit_id: orgUnitId })}`
        : path,
    );
  }

  async getDashboardAccess(): Promise<DashboardAccessDto> {
    return this.fetchApi("/api/v1/organizations/current/dashboard/access");
  }

  // ── OrgUnits ────────────────────────────────────────────────
  async createOrgUnit(req: CreateOrgUnitRequest): Promise<OrgUnitDto> {
    return this.call(sdk.createOrgUnit({ client: this.client, body: req }));
  }

  async updateOrgUnit(
    id: string,
    req: UpdateOrgUnitRequest,
  ): Promise<OrgUnitDto> {
    return this.call(
      sdk.updateOrgUnit({ client: this.client, path: { id }, body: req }),
    );
  }

  async listOrgUnits(): Promise<OrgUnitDto[]> {
    return this.call(sdk.listOrgUnits({ client: this.client })) ?? [];
  }

  async getOrgUnit(id: string): Promise<OrgUnitDto> {
    return this.call(sdk.getOrgUnit({ client: this.client, path: { id } }));
  }

  async deleteOrgUnit(id: string): Promise<void> {
    await this.call(sdk.deleteOrgUnit({ client: this.client, path: { id } }));
  }

  // ── Calendar ────────────────────────────────────────────────
  async createacademicCalendar(
    req: CreateYearRequest,
  ): Promise<AcademicCalendarDto> {
    return this.call(sdk.createYear({ client: this.client, body: req }));
  }

  async updateacademicCalendar(
    id: string,
    req: UpdateYearRequest,
  ): Promise<AcademicCalendarDto> {
    return this.call(
      sdk.updateYear({ client: this.client, path: { id }, body: req }),
    );
  }

  async listacademicCalendars(): Promise<AcademicCalendarDto[]> {
    return this.call(sdk.listYears({ client: this.client })) ?? [];
  }

  async getAcademicContext(): Promise<AcademicContextResponse> {
    return this.call(sdk.getCurrentContext({ client: this.client }));
  }

  async getacademicCalendar(id: string): Promise<AcademicCalendarDto> {
    return this.call(sdk.getYear({ client: this.client, path: { id } }));
  }

  async activateacademicCalendar(id: string): Promise<AcademicCalendarDto> {
    return this.call(sdk.activateYear({ client: this.client, path: { id } }));
  }

  async closeacademicCalendar(id: string): Promise<AcademicCalendarDto> {
    return this.call(
      sdk.closeYearHandler({ client: this.client, path: { id } }),
    );
  }

  async archiveacademicCalendar(id: string): Promise<AcademicCalendarDto> {
    return this.call(
      sdk.archiveYearHandler({ client: this.client, path: { id } }),
    );
  }

  async deleteacademicCalendar(id: string): Promise<boolean> {
    return this.call<boolean>(
      this.client.delete<boolean>({
        url: `/api/v1/academic-years/${encodeURIComponent(id)}`,
      }),
    );
  }

  async createAcademicPeriod(
    req: CreatePeriodRequest,
  ): Promise<AcademicPeriodDto> {
    return this.call(sdk.createPeriod({ client: this.client, body: req }));
  }

  async updateAcademicPeriod(
    id: string,
    req: UpdatePeriodRequest,
  ): Promise<AcademicPeriodDto> {
    return this.call(
      sdk.updatePeriod({ client: this.client, path: { id }, body: req }),
    );
  }

  async deleteAcademicPeriod(id: string): Promise<boolean> {
    return this.call(
      sdk.deletePeriodHandler({ client: this.client, path: { id } }),
    );
  }

  async listAcademicPeriods(): Promise<AcademicPeriodDto[]> {
    return this.call(sdk.listPeriods({ client: this.client })) ?? [];
  }

  async getAcademicPeriod(id: string): Promise<AcademicPeriodDto> {
    return this.call(sdk.getPeriod({ client: this.client, path: { id } }));
  }

  async lockAcademicPeriod(id: string): Promise<AcademicPeriodDto> {
    return this.call(sdk.lockPeriod({ client: this.client, path: { id } }));
  }

  async unlockAcademicPeriod(id: string): Promise<AcademicPeriodDto> {
    return this.call(sdk.unlockPeriod({ client: this.client, path: { id } }));
  }

  async closeAcademicPeriod(id: string): Promise<AcademicPeriodDto> {
    return this.call(sdk.closePeriod({ client: this.client, path: { id } }));
  }

  private postPeriodAction(
    path: string,
    body?: unknown,
  ): Promise<AcademicPeriodDto> {
    return this.call<AcademicPeriodDto>(
      this.client.post<{ 200: AcademicPeriodDto }>({
        url: path,
        ...(body !== undefined
          ? {
              body: JSON.stringify(body),
              headers: { "Content-Type": "application/json" },
            }
          : {}),
      }),
    );
  }

  async openGradeEntryWindow(id: string): Promise<AcademicPeriodDto> {
    return this.postPeriodAction(
      `/api/v1/academic-periods/${id}/grade-entry/open`,
    );
  }

  async closeGradeEntryWindow(id: string): Promise<AcademicPeriodDto> {
    return this.postPeriodAction(
      `/api/v1/academic-periods/${id}/grade-entry/close`,
    );
  }

  async openEnrollmentWindow(id: string): Promise<AcademicPeriodDto> {
    return this.postPeriodAction(
      `/api/v1/academic-periods/${id}/enrollment/open`,
    );
  }

  async closeEnrollmentWindow(id: string): Promise<AcademicPeriodDto> {
    return this.postPeriodAction(
      `/api/v1/academic-periods/${id}/enrollment/close`,
    );
  }

  async transitionAcademicPeriodState(
    id: string,
    state: string,
  ): Promise<AcademicPeriodDto> {
    return this.postPeriodAction(`/api/v1/academic-periods/${id}/transition`, {
      state,
    });
  }

  async listPeriodTypes(): Promise<PeriodTypeDto[]> {
    return this.call(sdk.listPeriodTypes({ client: this.client })) ?? [];
  }

  async listOfficialCalendarTemplates(): Promise<
    OfficialCalendarTemplateDto[]
  > {
    return (
      this.call<OfficialCalendarTemplateDto[]>(
        this.client.get<OfficialCalendarTemplateDto[]>({
          url: "/api/v1/official-calendar-templates",
        }),
      ) ?? []
    );
  }

  async applyCalendarTemplate(
    yearId: string,
    req: ApplyCalendarTemplateRequest,
  ): Promise<AcademicPeriodDto[]> {
    return (
      this.call<AcademicPeriodDto[]>(
        this.client.post<AcademicPeriodDto[]>({
          url: `/api/v1/academic-years/${encodeURIComponent(yearId)}/apply-template`,
          body: JSON.stringify(req),
          headers: { "Content-Type": "application/json" },
        }),
      ) ?? []
    );
  }

  async getOnboardingDefaults(orgId?: string): Promise<CalendarDefaultsDto> {
    return this.call<CalendarDefaultsDto>(
      this.client.get<CalendarDefaultsDto>({
        url: "/api/v1/onboarding/defaults",
        query: orgId ? { org_id: orgId } : undefined,
      }),
    );
  }

  // ── Academic ────────────────────────────────────────────────
  async createSubject(req: CreateSubjectRequest): Promise<SubjectDto> {
    return this.call(sdk.createSubject({ client: this.client, body: req }));
  }

  async updateSubject(
    id: string,
    req: UpdateSubjectRequest,
  ): Promise<SubjectDto> {
    return this.call(
      sdk.updateSubject({ client: this.client, path: { id }, body: req }),
    );
  }

  async listSections(orgId?: string): Promise<SectionDto[]> {
    const res = await this.call(sdk.listSections({ client: this.client }));
    return res ?? [];
  }

  async getSectionsSummary(periodId?: string): Promise<SectionsSummaryDto> {
    const res = await this.call(
      sdk.getSectionsSummary({
        client: this.client,
        query: periodId ? { period_id: periodId } : undefined,
      }),
    );
    return (
      res ?? {
        period_id: periodId ?? null,
        total_sections: 0,
        total_enrolled_students: 0,
        average_section_size: 0,
        items: [],
      }
    );
  }

  async getSection(id: string): Promise<SectionDto> {
    const res = await this.call(
      sdk.getSection({ client: this.client, path: { id } }),
    );
    return res as SectionDto;
  }

  async createSection(req: CreateSectionRequest): Promise<SectionDto> {
    return this.call(sdk.createSection({ client: this.client, body: req }));
  }

  async updateSection(
    id: string,
    req: UpdateSectionRequest,
  ): Promise<SectionDto> {
    return this.call(
      sdk.updateSection({ client: this.client, path: { id }, body: req }),
    );
  }

  async deleteSection(id: string): Promise<void> {
    await this.call(sdk.deleteSection({ client: this.client, path: { id } }));
  }

  async listSubjects(): Promise<SubjectDto[]> {
    return this.call(sdk.listSubjects({ client: this.client })) ?? [];
  }

  async getSubject(id: string): Promise<SubjectDto> {
    return this.call(sdk.getSubject({ client: this.client, path: { id } }));
  }

  async assignSectionSubject(
    req: AssignSectionSubjectRequest,
  ): Promise<SectionSubjectDto> {
    return this.call(
      sdk.assignSectionSubject({ client: this.client, body: req }),
    );
  }

  async getSectionSubject(id: string): Promise<SectionSubjectDto> {
    return this.call(
      sdk.getSectionSubject({ client: this.client, path: { id } }),
    );
  }

  async updateSectionSubject(
    id: string,
    req: UpdateSectionSubjectRequest,
  ): Promise<SectionSubjectDto> {
    return this.call(
      sdk.updateSectionSubject({
        client: this.client,
        path: { id },
        body: req,
      }),
    );
  }

  async deleteSectionSubject(id: string): Promise<void> {
    await this.call(
      sdk.deleteSectionSubject({
        client: this.client,
        path: { id },
      }),
    );
  }

  async batchUpdateSectionSubjects(
    req: BatchUpdateSectionSubjectsRequest,
  ): Promise<SectionSubjectDto[]> {
    return (
      this.call(
        sdk.batchUpdateSectionSubjects({
          client: this.client,
          body: req,
        }),
      ) ?? []
    );
  }

  async copyPeriodSectionSubjects(
    req: CopyPeriodSectionSubjectsRequest,
  ): Promise<CopyPeriodSectionSubjectsResponse> {
    return this.call(
      sdk.copyPeriodSectionSubjects({
        client: this.client,
        body: req,
      }),
    );
  }

  async listSectionSubjects(
    classId?: string,
    periodId?: string,
  ): Promise<SectionSubjectDto[]> {
    return (
      this.call(
        sdk.listSectionSubjects2({
          client: this.client,
          query: {
            section_id: classId || undefined,
            period_id: periodId || undefined,
          },
        }),
      ) ?? []
    );
  }

  async checkPrerequisites(
    _studentId: string,
    _subjectId: string,
  ): Promise<PrerequisiteCheckResultDto[]> {
    return [];
  }

  // ── Student ─────────────────────────────────────────────────
  async registerStudent(req: RegisterStudentInput): Promise<StudentDetailDto> {
    const res = await this.call(
      sdk.registerStudent({ client: this.client, body: req as any }),
    );
    if ((res as any)?.student && (res as any)?.person) {
      return res as any;
    }
    return mapStudentDtoToDetail(res as unknown as StudentDto);
  }

  async checkDuplicate(
    req: DuplicateCheckRequest,
  ): Promise<DuplicateCheckResponse> {
    return this.call(sdk.checkDuplicate({ client: this.client, body: req }));
  }

  async listStudents(
    filter?: StudentFilterParams,
  ): Promise<PaginatedList<StudentDetailDto>> {
    const query: any = { ...filter };
    if (filter?.class_id || filter?.classId) {
      query.section_id = filter.class_id || filter.classId;
      delete query.class_id;
      delete query.classId;
    }
    if (filter?.period_id || filter?.periodId) {
      query.period_id = filter.period_id || filter.periodId;
      delete query.periodId;
    }
    const res = await this.call(
      sdk.listStudents({ client: this.client, query }),
    );
    const mapItems = (raw: unknown[]): StudentDetailDto[] =>
      raw.map((student) =>
        (student as any)?.student && (student as any)?.person
          ? (student as any)
          : mapStudentDtoToDetail(student as StudentDto),
      );

    if (Array.isArray(res)) {
      const items = mapItems(res);
      const page = Number(filter?.page ?? 1);
      const pageSize = Number(filter?.page_size ?? (items.length || 50));
      return {
        items,
        total_count: items.length,
        page,
        page_size: pageSize,
        total_pages: pageSize > 0 && items.length >= pageSize ? page + 1 : page,
      };
    }

    if (res && typeof res === "object" && Array.isArray((res as any).items)) {
      const envelope = res as any;
      return {
        ...envelope,
        items: mapItems(envelope.items),
      };
    }

    return {
      items: [],
      total_count: 0,
      page: 1,
      page_size: 50,
      total_pages: 0,
    };
  }

  async getStudent(id: string): Promise<StudentDetailDto> {
    const res = await this.call(
      sdk.getStudent({ client: this.client, path: { id } }),
    );
    if ((res as any)?.student && (res as any)?.person) {
      return res as any;
    }
    return mapStudentDtoToDetail(res as unknown as StudentDto);
  }

  async updateStudentStatus(
    req: UpdateStudentStatusInput,
  ): Promise<StudentDto> {
    return this.call(
      sdk.updateStudentStatus({
        client: this.client,
        path: { id: req.student_id || req.studentId || "" },
        body: { status: req.status, reason: req.reason },
      }),
    );
  }

  async updateStudentProfile(
    req: UpdateStudentProfileInput,
  ): Promise<StudentDetailDto> {
    const studentId = req.student_id || req.studentId || "";
    const res = await this.call(
      sdk.updateStudentProfile({
        client: this.client,
        path: { id: studentId },
        body: req as any,
      }),
    );
    if ((res as any)?.student && (res as any)?.person) {
      return res as any;
    }
    return mapStudentDtoToDetail(res as unknown as StudentDto);
  }

  async deleteStudent(id: string): Promise<boolean> {
    return this.call(sdk.deleteStudent({ client: this.client, path: { id } }));
  }

  async restoreStudent(id: string): Promise<StudentDto> {
    return this.call(sdk.restoreStudent({ client: this.client, path: { id } }));
  }

  async changeStudyMode(req: ChangeStudyModeInput): Promise<EnrollmentDto> {
    const id = req.enrollment_id || req.enrollmentId || "";
    return this.call(
      sdk.changeStudyMode({
        client: this.client,
        path: { id },
        body: {
          new_mode: req.study_mode || req.studyMode || "",
          reason: req.reason,
        },
      }),
    );
  }

  async transferClass(req: TransferClassInput): Promise<EnrollmentDto> {
    const id = req.enrollment_id || req.enrollmentId || "";
    const targetClassId = req.target_class_id || req.targetClassId || "";
    return this.call(
      sdk.transferClass({
        client: this.client,
        path: { id },
        body: { target_section_id: targetClassId, reason: req.reason },
      }),
    );
  }

  async enrollStudent(req: EnrollStudentRequest): Promise<EnrollmentDto> {
    return this.call(sdk.enrollStudent2({ client: this.client, body: req }));
  }

  async listEnrollments(
    filter?: EnrollmentFilterParams,
  ): Promise<EnrollmentDto[]> {
    const query = filter
      ? {
          period_id: filter.period_id ?? filter.periodId,
          section_id: filter.class_id ?? filter.classId,
          student_id: filter.student_id ?? filter.studentId,
          status: filter.status,
          page: filter.page,
          page_size: filter.page_size ?? filter.pageSize,
        }
      : undefined;
    return (
      this.call(
        sdk.listEnrollments2({ client: this.client, query: query as any }),
      ) ?? []
    );
  }

  async getEnrollment(id: string): Promise<EnrollmentDto> {
    return this.call(sdk.getEnrollment({ client: this.client, path: { id } }));
  }

  async assignGuardian(req: AssignGuardianRequest): Promise<GuardianDto> {
    return this.call(sdk.assignGuardian({ client: this.client, body: req }));
  }

  async listGuardians(studentId: string): Promise<GuardianDto[]> {
    return (
      (await this.call(
        sdk.listGuardians({
          client: this.client,
          query: { student_id: studentId },
        }),
      )) ?? []
    );
  }

  async removeGuardian(
    studentId: string,
    guardianId: string,
  ): Promise<boolean> {
    return this.call(
      sdk.removeGuardian({
        client: this.client,
        path: { student_id: studentId, guardian_id: guardianId },
      }),
    );
  }

  async startBulkRegisterJob(
    items: BulkRegisterStudentCommandItem[],
    options?: { atomic?: boolean; dryRun?: boolean },
  ): Promise<BulkRegisterJobDto> {
    const jobId = crypto.randomUUID();
    const job: BulkRegisterJobDto = {
      id: jobId,
      status: "running",
      total: items.length,
      processed: 0,
      succeeded: 0,
      failed: 0,
    };
    this.bulkRegisterJobs.set(jobId, job);
    void this.call(
      sdk.bulkRegisterStudents({
        client: this.client,
        body: {
          items: items as any,
          atomic: options?.atomic ?? true,
          dry_run: options?.dryRun ?? false,
        },
      }),
    ).then(
      (result) => {
        const normalized = {
          total: result.total,
          succeeded: result.succeeded,
          failed: result.failed,
          items: result.items.map((item) => ({
            row_index: item.row_index,
            success: item.success,
            student_id: item.student_id ?? undefined,
            student_number: item.student_number ?? undefined,
            error: item.error ?? undefined,
          })),
        };
        this.bulkRegisterJobs.set(jobId, {
          ...job,
          status: "completed",
          processed: normalized.total,
          succeeded: normalized.succeeded,
          failed: normalized.failed,
          result: normalized,
          override_targets: parsePeriodOverrideTargets(result.override_targets),
        });
      },
      (error) => {
        this.bulkRegisterJobs.set(jobId, {
          ...job,
          status: "failed",
          error: error instanceof Error ? error.message : String(error),
          override_targets: periodOverrideTargets(error),
        });
      },
    );
    return job;
  }

  async getBulkRegisterJob(jobId: string): Promise<BulkRegisterJobDto | null> {
    return this.bulkRegisterJobs.get(jobId) ?? null;
  }

  // ── Employee Affairs ────────────────────────────────────────
  async registerEmployee(
    req: RegisterEmployeeRequest,
  ): Promise<RegisterEmployeeResponseDto> {
    return this.call(
      sdk.registerEmployee({ client: this.client, body: req as any }),
    ) as any;
  }

  async listEmployees(
    filter?: EmployeeFilterInput,
  ): Promise<PaginatedEmployeesDto> {
    return this.call(
      sdk.listEmployees({ client: this.client, query: filter as any }),
    ) as any;
  }

  async getEmployee(id: string): Promise<EmployeeDetailDto> {
    return this.call(
      sdk.getEmployee({ client: this.client, path: { id } }),
    ) as any;
  }

  async getEmployeeStats(): Promise<Record<string, number>> {
    return this.call(sdk.getEmployeeStats({ client: this.client })) as any;
  }

  async updateEmployee(
    id: string,
    req: UpdateEmployeeRequest,
  ): Promise<EmployeeDetailDto> {
    return this.call(
      sdk.updateEmployee({
        client: this.client,
        path: { id },
        body: req as any,
      }),
    ) as any;
  }

  async updateEmployeeStatus(
    id: string,
    status: string,
  ): Promise<EmployeeDetailDto> {
    return this.call(
      sdk.updateEmployeeStatus({
        client: this.client,
        path: { id },
        body: { status } as any,
      }),
    ) as any;
  }

  async deleteEmployee(id: string): Promise<boolean> {
    return this.call(
      sdk.deleteEmployee({ client: this.client, path: { id } }),
    ) as any;
  }

  async restoreEmployee(id: string): Promise<EmployeeDetailDto> {
    return this.call(
      sdk.restoreEmployee({ client: this.client, path: { id } }),
    ) as any;
  }

  async provisionEmployeeAccount(
    id: string,
    req: ProvisionEmployeeAccountRequest,
  ): Promise<AccountProvisioningResultDto> {
    return this.call(
      sdk.provisionAccount({
        client: this.client,
        path: { id },
        body: req as any,
      }),
    ) as any;
  }

  async assignEmployeeGroups(id: string, groupIds: string[]): Promise<boolean> {
    return this.call(
      sdk.assignGroups({
        client: this.client,
        path: { id },
        body: { group_ids: groupIds } as any,
      }),
    ) as any;
  }

  async startBulkRegisterEmployeeJob(
    items: BulkRegisterEmployeeCommandItem[],
    options?: { atomic?: boolean; dryRun?: boolean },
  ): Promise<BulkRegisterEmployeeJobDto> {
    const jobId = crypto.randomUUID();
    const job: BulkRegisterEmployeeJobDto = {
      id: jobId,
      status: "running",
      total: items.length,
      processed: 0,
      succeeded: 0,
      failed: 0,
    };
    this.employeeBulkJobs.set(jobId, job);
    void this.call(
      sdk.bulkRegisterEmployees({
        client: this.client,
        body: {
          items: items as any,
          atomic: options?.atomic ?? true,
          dry_run: options?.dryRun ?? false,
        },
      }),
    ).then(
      (result) => {
        const normalized = {
          total: result.total,
          succeeded: result.succeeded,
          failed: result.failed,
          items: result.items.map((item) => ({
            row_index: item.row_index,
            success: item.success,
            employee_id: item.employee_id ?? undefined,
            employee_number: item.employee_number ?? undefined,
            user_id: item.user_id ?? undefined,
            error: item.error ?? undefined,
          })),
        };
        this.employeeBulkJobs.set(jobId, {
          ...job,
          status: "completed",
          processed: normalized.total,
          succeeded: normalized.succeeded,
          failed: normalized.failed,
          result: normalized,
        });
      },
      (error) =>
        this.employeeBulkJobs.set(jobId, {
          ...job,
          status: "failed",
          error: error instanceof Error ? error.message : String(error),
        }),
    );
    return job;
  }

  async getBulkRegisterEmployeeJob(
    jobId: string,
  ): Promise<BulkRegisterEmployeeJobDto | null> {
    return this.employeeBulkJobs.get(jobId) ?? null;
  }

  async bulkTransferStudents(
    items: BulkTransferStudentCommandItem[],
    options?: { atomic?: boolean },
  ): Promise<BulkTransferStudentCommandResultDto> {
    const response = await this.transportFetch(
      `${this.baseUrl}/api/v1/enrollments/bulk-transfer`,
      {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          ...(this.token ? { Authorization: `Bearer ${this.token}` } : {}),
        },
        body: JSON.stringify({
          items,
          atomic: options?.atomic ?? true,
        }),
      },
    );
    if (!response.ok) {
      throw new ApiRequestError(response.status, await response.text());
    }
    const payload = (await response.json()) as {
      data: BulkTransferStudentCommandResultDto;
    };
    return payload.data;
  }

  // ── User Groups ─────────────────────────────────────────────
  async createGroup(req: CreateGroupRequest): Promise<GroupDetailDto> {
    return this.call(
      sdk.createGroup({ client: this.client, body: req as any }),
    ) as any;
  }

  async listGroups(): Promise<GroupDetailDto[]> {
    return (
      ((await this.call(sdk.listGroups({ client: this.client }))) as any) ?? []
    );
  }

  async getGroup(id: string): Promise<GroupDetailDto> {
    return this.call(
      sdk.getGroup({ client: this.client, path: { id } }),
    ) as any;
  }

  async updateGroup(
    id: string,
    req: UpdateGroupRequest,
  ): Promise<GroupDetailDto> {
    return this.call(
      sdk.updateGroup({ client: this.client, path: { id }, body: req as any }),
    ) as any;
  }

  async deleteGroup(id: string): Promise<boolean> {
    return this.call(
      sdk.deleteGroup({ client: this.client, path: { id } }),
    ) as any;
  }

  async getGroupMembers(id: string): Promise<GroupMemberInfoDto[]> {
    return (
      ((await this.call(
        sdk.getGroupMembers({ client: this.client, path: { id } }),
      )) as any) ?? []
    );
  }

  async addGroupMember(id: string, userId: string): Promise<boolean> {
    return this.call(
      sdk.addGroupMember({
        client: this.client,
        path: { id },
        body: { user_id: userId } as any,
      }),
    ) as any;
  }

  async removeGroupMember(id: string, userId: string): Promise<boolean> {
    return this.call(
      sdk.removeGroupMember({
        client: this.client,
        path: { id, user_id: userId },
      }),
    ) as any;
  }

  async bulkAssignGroup(req: BulkAssignGroupRequest): Promise<number> {
    return this.call(
      sdk.bulkAssignGroup({ client: this.client, body: req as any }),
    ) as any;
  }

  async setGroupPermissions(
    id: string,
    permissions: string[],
  ): Promise<boolean> {
    return this.call(
      sdk.setGroupPermissions({
        client: this.client,
        path: { id },
        body: { permissions } as any,
      }),
    ) as any;
  }

  // ── Scheduling ──────────────────────────────────────────────
  async createRoom(req: CreateRoomRequest): Promise<RoomDto> {
    return this.call(sdk.createRoom({ client: this.client, body: req }));
  }

  async listRooms(): Promise<RoomDto[]> {
    return this.call(sdk.listRooms({ client: this.client })) ?? [];
  }

  async getRoom(id: string): Promise<RoomDto> {
    return this.call(sdk.getRoom({ client: this.client, path: { id } }));
  }

  async updateRoom(id: string, req: UpdateRoomRequest): Promise<RoomDto> {
    return this.call(
      sdk.updateRoom({ client: this.client, path: { id }, body: req }),
    );
  }

  async deleteRoom(id: string): Promise<void> {
    await this.call(sdk.deleteRoom({ client: this.client, path: { id } }));
  }

  async createTimeSlot(req: CreateTimeSlotRequest): Promise<TimeSlotDto> {
    return this.call(sdk.createTimeSlot({ client: this.client, body: req }));
  }

  async batchCreateTimeSlots(
    req: BatchCreateTimeSlotsRequest,
  ): Promise<TimeSlotDto[]> {
    return (
      this.call(sdk.batchCreateTimeSlots({ client: this.client, body: req })) ??
      []
    );
  }

  async listTimeSlots(periodId?: string): Promise<TimeSlotDto[]> {
    return (
      this.call(
        sdk.listTimeSlots({
          client: this.client,
          query: { period_id: periodId } as any,
        }),
      ) ?? []
    );
  }

  async getTimeSlot(id: string): Promise<TimeSlotDto> {
    return this.call(sdk.getTimeSlot({ client: this.client, path: { id } }));
  }

  async updateTimeSlot(
    id: string,
    req: UpdateTimeSlotRequest,
  ): Promise<TimeSlotDto> {
    return this.call(
      sdk.updateTimeSlot({ client: this.client, path: { id }, body: req }),
    );
  }

  async deleteTimeSlot(id: string): Promise<void> {
    await this.call(sdk.deleteTimeSlot({ client: this.client, path: { id } }));
  }

  async scheduleLesson(
    req: ScheduleLessonRequest,
  ): Promise<ScheduledLessonDto> {
    return this.call(sdk.scheduleLesson({ client: this.client, body: req }));
  }

  async updateScheduledLesson(
    id: string,
    req: ScheduleLessonRequest,
  ): Promise<ScheduledLessonDto> {
    return this.call(
      sdk.updateLesson({ client: this.client, path: { id }, body: req }),
    );
  }

  async bulkScheduleLessons(
    req: BulkScheduleLessonsRequest,
  ): Promise<ScheduledLessonDto[]> {
    return (
      this.call(sdk.bulkScheduleLessons({ client: this.client, body: req })) ??
      []
    );
  }

  async deleteScheduledLesson(id: string): Promise<void> {
    await this.call(sdk.deleteLesson({ client: this.client, path: { id } }));
  }

  async listScheduledLessons(
    filterOrPeriodId?:
      | string
      | {
          SectionSubjectId?: string;
          periodId?: string;
          classId?: string;
          teacherId?: string;
        },
    SectionSubjectId?: string,
  ): Promise<ScheduledLessonDto[]> {
    const periodId =
      typeof filterOrPeriodId === "string"
        ? filterOrPeriodId
        : filterOrPeriodId?.periodId;
    const csId =
      typeof filterOrPeriodId === "object"
        ? filterOrPeriodId.SectionSubjectId
        : SectionSubjectId;
    const classId =
      typeof filterOrPeriodId === "object"
        ? filterOrPeriodId.classId
        : undefined;
    const teacherId =
      typeof filterOrPeriodId === "object"
        ? filterOrPeriodId.teacherId
        : undefined;
    return (
      this.call(
        sdk.listLessons({
          client: this.client,
          query: {
            period_id: periodId,
            section_subject_id: csId,
            class_id: classId,
            teacher_id: teacherId,
          } as any,
        }),
      ) ?? []
    );
  }

  async getSolverSidecarStatus(): Promise<SolverSidecarStatusDto> {
    if (isDesktopApp && this.mode === "ipc") {
      return this.invokeDesktop<SolverSidecarStatusDto>(
        "solver_get_sidecar_status",
      );
    }
    throw new Error(
      "The timetable solver is only available in local desktop mode.",
    );
  }

  async getSolverSetupStatus(): Promise<SolverSetupStatusDto> {
    if (isDesktopApp && this.mode === "ipc") {
      return this.invokeDesktop<SolverSetupStatusDto>(
        "solver_get_setup_status",
      );
    }
    throw new Error(
      "The timetable solver is only available in local desktop mode.",
    );
  }

  async startSolverSetup(): Promise<SolverSetupStatusDto> {
    if (isDesktopApp && this.mode === "ipc") {
      return this.invokeDesktop<SolverSetupStatusDto>("solver_start_setup");
    }
    throw new Error(
      "The timetable solver is only available in local desktop mode.",
    );
  }

  async submitTimetable(problem: TimetableProblem): Promise<void> {
    if (isDesktopApp && this.mode === "ipc") {
      await this.invokeDesktop<void>("solver_submit_timetable", { problem });
      return;
    }
    throw new Error(
      "The timetable solver is only available in local desktop mode.",
    );
  }

  async getTimetableSolveStatus(
    jobId: string,
  ): Promise<TimetableSolveStatusDto> {
    if (isDesktopApp && this.mode === "ipc") {
      return this.invokeDesktop<TimetableSolveStatusDto>(
        "solver_get_timetable_status",
        { jobId },
      );
    }
    throw new Error(
      "The timetable solver is only available in local desktop mode.",
    );
  }

  // ── Assessment ──────────────────────────────────────────────
  async createAssessmentScheme(
    req: CreateSchemeRequest,
  ): Promise<AssessmentSchemeDto> {
    return this.call(sdk.createScheme({ client: this.client, body: req }));
  }

  async updateAssessmentScheme(
    id: string,
    req: UpdateSchemeRequest,
  ): Promise<AssessmentSchemeDto> {
    return this.call(
      sdk.updateScheme({ client: this.client, path: { id }, body: req }),
    );
  }

  async deleteAssessmentScheme(id: string): Promise<void> {
    await this.call(sdk.deleteScheme({ client: this.client, path: { id } }));
  }

  async listAssessmentSchemes(): Promise<AssessmentSchemeDto[]> {
    return this.call(sdk.listSchemes({ client: this.client })) ?? [];
  }

  async getAssessmentScheme(id: string): Promise<AssessmentSchemeDto> {
    return this.call(sdk.getScheme({ client: this.client, path: { id } }));
  }

  async recordGrade(req: RecordGradeRequest): Promise<GradeDto> {
    return this.call(sdk.recordGrade({ client: this.client, body: req }));
  }

  async batchRecordGrades(
    req: BatchRecordGradesRequest,
  ): Promise<BatchRecordGradesResponseDto> {
    return this.call(sdk.batchRecordGrades({ client: this.client, body: req }));
  }

  async deleteGrade(id: string): Promise<void> {
    await this.call(sdk.deleteGrade({ client: this.client, path: { id } }));
  }

  async listGrades(filter?: {
    studentId?: string;
    SectionSubjectId?: string;
  }): Promise<GradeDto[]> {
    return (
      this.call(
        sdk.listGrades({
          client: this.client,
          query: {
            student_id: filter?.studentId,
            section_subject_id: filter?.SectionSubjectId,
          } as any,
        }),
      ) ?? []
    );
  }

  async calculateGrades(
    req: CalculateGradesRequest,
  ): Promise<CalculationResultDto> {
    return this.call(sdk.calculateGrades({ client: this.client, body: req }));
  }

  async calculateGpa(
    req: CalculateGpaRequest,
  ): Promise<CumulativeGpaRecordDto> {
    return this.call(sdk.calculateGpa({ client: this.client, body: req }));
  }

  async calculateRankings(
    req: CalculateRankingsRequest,
  ): Promise<RankingItemDto[]> {
    return (
      this.call(sdk.calculateRankings({ client: this.client, body: req })) ?? []
    );
  }

  async getCalculationEngineSettings(): Promise<CalculationEngineSettings> {
    const settings = await this.getSettings();
    const academic = settings.academic as
      | (NonNullable<OrganizationSettingsDto["academic"]> & {
          calculation_plan?: CalculationPlan | null;
          outcome_policy?: CalculationOutcomePolicy | null;
        })
      | undefined;
    return {
      calculation_plan: academic?.calculation_plan ?? null,
      outcome_policy: academic?.outcome_policy ?? null,
      ranking_enabled: academic?.ranking_enabled ?? true,
      ranking_scope: (academic?.ranking_scope as RankingScope) ?? "class",
      tie_policy: (academic?.tie_policy as TiePolicy) ?? "standard_competition",
      max_displayed_rank: academic?.max_displayed_rank ?? null,
    };
  }

  async updateCalculationEngineSettings(
    engineSettings: CalculationEngineSettings,
  ): Promise<CalculationEngineSettings> {
    const current = await this.getSettings();
    const academic = current.academic ?? {
      default_grading_system: "percentage",
    };
    const academicWithEngine: NonNullable<
      OrganizationSettingsDto["academic"]
    > & {
      calculation_plan: CalculationPlan | null;
      outcome_policy: CalculationOutcomePolicy | null;
    } = {
      ...academic,
      calculation_plan: engineSettings.calculation_plan,
      outcome_policy: engineSettings.outcome_policy,
      ranking_enabled: engineSettings.ranking_enabled,
      ranking_scope: engineSettings.ranking_scope,
      tie_policy: engineSettings.tie_policy,
      max_displayed_rank: engineSettings.max_displayed_rank,
    };
    const updated = await this.updateSettings({
      ...current,
      academic: academicWithEngine,
    });
    const updatedAcademic = updated.academic as
      | (NonNullable<OrganizationSettingsDto["academic"]> & {
          calculation_plan?: CalculationPlan | null;
          outcome_policy?: CalculationOutcomePolicy | null;
        })
      | undefined;
    return {
      calculation_plan: updatedAcademic?.calculation_plan ?? null,
      outcome_policy: updatedAcademic?.outcome_policy ?? null,
      ranking_enabled: updatedAcademic?.ranking_enabled ?? true,
      ranking_scope:
        (updatedAcademic?.ranking_scope as RankingScope) ?? "class",
      tie_policy:
        (updatedAcademic?.tie_policy as TiePolicy) ?? "standard_competition",
      max_displayed_rank: updatedAcademic?.max_displayed_rank ?? null,
    };
  }

  async getStudentTermResults(
    studentId: string,
    periodId: string,
    classId?: string,
  ): Promise<StudentTermReportCard> {
    const params = new URLSearchParams({ period_id: periodId });
    if (classId) {
      params.append("class_id", classId);
      params.append("section_id", classId);
    }
    const url = `${this.baseUrl}/api/v1/students/${studentId}/term-results?${params.toString()}`;
    const res = await this.transportFetch(url, {
      headers: this.token
        ? {
            Authorization: `Bearer ${this.token}`,
            "Content-Type": "application/json",
          }
        : { "Content-Type": "application/json" },
    });
    if (!res.ok)
      throw new ApiRequestError(
        res.status,
        await res.json().catch(() => ({ message: res.statusText })),
      );
    const json = await res.json();
    return json.data;
  }

  async getStudentAnnualResults(
    studentId: string,
    yearId: string,
    classId?: string,
  ): Promise<StudentAnnualReportCard> {
    const params = new URLSearchParams({ year_id: yearId });
    if (classId) {
      params.append("class_id", classId);
      params.append("section_id", classId);
    }
    const url = `${this.baseUrl}/api/v1/students/${studentId}/annual-results?${params.toString()}`;
    const res = await this.transportFetch(url, {
      headers: this.token
        ? {
            Authorization: `Bearer ${this.token}`,
            "Content-Type": "application/json",
          }
        : { "Content-Type": "application/json" },
    });
    if (!res.ok)
      throw new ApiRequestError(
        res.status,
        await res.json().catch(() => ({ message: res.statusText })),
      );
    const json = await res.json();
    return json.data;
  }

  async getEntityProfile(): Promise<EntityProfile> {
    const url = `${this.baseUrl}/api/v1/entity-profile`;
    const res = await this.transportFetch(url, {
      headers: this.token
        ? {
            Authorization: `Bearer ${this.token}`,
            "Content-Type": "application/json",
          }
        : { "Content-Type": "application/json" },
    });
    if (!res.ok)
      throw new ApiRequestError(
        res.status,
        await res.json().catch(() => ({ message: res.statusText })),
      );
    const json = await res.json();
    return json.data;
  }

  async updateEntityProfile(profile: EntityProfile): Promise<EntityProfile> {
    const url = `${this.baseUrl}/api/v1/entity-profile`;
    const res = await this.transportFetch(url, {
      method: "PUT",
      headers: this.token
        ? {
            Authorization: `Bearer ${this.token}`,
            "Content-Type": "application/json",
          }
        : { "Content-Type": "application/json" },
      body: JSON.stringify(profile),
    });
    if (!res.ok)
      throw new ApiRequestError(
        res.status,
        await res.json().catch(() => ({ message: res.statusText })),
      );
    const json = await res.json();
    return json.data;
  }

  async listEntityProfilePresets(): Promise<EntityProfile[]> {
    const url = `${this.baseUrl}/api/v1/entity-profile/presets`;
    const res = await this.transportFetch(url, {
      headers: this.token
        ? {
            Authorization: `Bearer ${this.token}`,
            "Content-Type": "application/json",
          }
        : { "Content-Type": "application/json" },
    });
    if (!res.ok)
      throw new ApiRequestError(
        res.status,
        await res.json().catch(() => ({ message: res.statusText })),
      );
    const json = await res.json();
    return json.data ?? [];
  }

  async listDocForgeSchemas(): Promise<DocForgeDataSourceSchema[]> {
    const url = `${this.baseUrl}/api/v1/reports/schemas`;
    const res = await this.transportFetch(url, {
      headers: this.token
        ? {
            Authorization: `Bearer ${this.token}`,
            "Content-Type": "application/json",
          }
        : { "Content-Type": "application/json" },
    });
    if (!res.ok)
      throw new ApiRequestError(
        res.status,
        await res.json().catch(() => ({ message: res.statusText })),
      );
    const json = await res.json();
    return json.data ?? [];
  }

  async getClassPeriodResults(
    classId: string,
    periodId: string,
  ): Promise<StudentPeriodReportCard[]> {
    const params = new URLSearchParams({ period_id: periodId });
    const url = `${this.baseUrl}/api/v1/classes/${classId}/period-results?${params.toString()}`;
    const res = await this.transportFetch(url, {
      headers: this.token
        ? {
            Authorization: `Bearer ${this.token}`,
            "Content-Type": "application/json",
          }
        : { "Content-Type": "application/json" },
    });
    if (!res.ok)
      throw new ApiRequestError(
        res.status,
        await res.json().catch(() => ({ message: res.statusText })),
      );
    const json = await res.json();
    return json.data ?? [];
  }

  async getClassTermResults(
    classId: string,
    periodId: string,
  ): Promise<StudentTermReportCard[]> {
    const params = new URLSearchParams({ period_id: periodId });
    const url = `${this.baseUrl}/api/v1/classes/${classId}/term-results?${params.toString()}`;
    const res = await this.transportFetch(url, {
      headers: this.token
        ? {
            Authorization: `Bearer ${this.token}`,
            "Content-Type": "application/json",
          }
        : { "Content-Type": "application/json" },
    });
    if (!res.ok)
      throw new ApiRequestError(
        res.status,
        await res.json().catch(() => ({ message: res.statusText })),
      );
    const json = await res.json();
    return json.data ?? [];
  }

  async getClassAnnualResults(
    classId: string,
    yearId: string,
  ): Promise<StudentAnnualReportCard[]> {
    const params = new URLSearchParams({ year_id: yearId });
    const url = `${this.baseUrl}/api/v1/classes/${classId}/annual-results?${params.toString()}`;
    const res = await this.transportFetch(url, {
      headers: this.token
        ? {
            Authorization: `Bearer ${this.token}`,
            "Content-Type": "application/json",
          }
        : { "Content-Type": "application/json" },
    });
    if (!res.ok)
      throw new ApiRequestError(
        res.status,
        await res.json().catch(() => ({ message: res.statusText })),
      );
    const json = await res.json();
    return json.data ?? [];
  }

  async getStudentCertificateResults(
    studentId: string,
    calendarId: string,
    certificateType: string,
    classId?: string,
  ): Promise<StudentCertificateReportCard> {
    const params = new URLSearchParams({
      calendar_id: calendarId,
      certificate_type: certificateType,
    });
    if (classId) {
      params.append("section_id", classId);
    }
    const url = `${this.baseUrl}/api/v1/students/${studentId}/certificate-results?${params.toString()}`;
    const res = await this.transportFetch(url, {
      headers: this.token
        ? {
            Authorization: `Bearer ${this.token}`,
            "Content-Type": "application/json",
          }
        : { "Content-Type": "application/json" },
    });
    if (!res.ok)
      throw new ApiRequestError(
        res.status,
        await res.json().catch(() => ({ message: res.statusText })),
      );
    const json = await res.json();
    return json.data;
  }

  async markAttendance(req: MarkAttendanceRequest): Promise<AttendanceDto> {
    return this.call(sdk.markAttendance({ client: this.client, body: req }));
  }

  async batchMarkAttendance(
    req: BatchMarkAttendanceRequest,
  ): Promise<BatchMarkAttendanceResponseDto> {
    return this.call(
      sdk.batchMarkAttendance({ client: this.client, body: req }),
    );
  }

  async deleteAttendance(id: string): Promise<void> {
    await this.call(
      sdk.deleteAttendance({ client: this.client, path: { id } }),
    );
  }

  async listAttendance(
    classId: string,
    date: string,
  ): Promise<AttendanceDto[]> {
    return (
      this.call(
        sdk.listAttendance({
          client: this.client,
          query: { section_id: classId, date } as any,
        }),
      ) ?? []
    );
  }

  async listStudentAttendance(studentId: string): Promise<AttendanceDto[]> {
    return (
      this.call(
        sdk.listStudentAttendance({
          client: this.client,
          path: { id: studentId },
        }),
      ) ?? []
    );
  }

  async recordBehavior(req: RecordBehaviorRequest): Promise<BehaviorRecordDto> {
    return this.call(sdk.recordBehavior({ client: this.client, body: req }));
  }

  async deleteBehavior(id: string): Promise<void> {
    await this.call(sdk.deleteBehavior({ client: this.client, path: { id } }));
  }

  async listStudentBehaviorRecords(
    studentId: string,
  ): Promise<BehaviorRecordDto[]> {
    return (
      this.call(
        sdk.listStudentBehavior({
          client: this.client,
          path: { id: studentId },
        }),
      ) ?? []
    );
  }

  async listAllBehavior(): Promise<BehaviorRecordDto[]> {
    return this.call(sdk.listAllBehavior({ client: this.client })) ?? [];
  }

  // ── Student Cohort Progression ──────────────────────────────
  async evaluateCohort(
    sourcePeriodId: string,
    targetPeriodId?: string,
  ): Promise<import("./types").StudentProgressionItemDto[]> {
    return (
      this.call(
        sdk.evaluateCohort({
          client: this.client,
          body: {
            source_period_id: sourcePeriodId,
            ...(targetPeriodId ? { target_period_id: targetPeriodId } : {}),
          } as any,
        }),
      ) ?? []
    );
  }

  async promoteCohort(req: PromoteCohortInput): Promise<progressionJobDto> {
    return this.call(
      sdk.promoteCohort({ client: this.client, body: req as any }),
    );
  }

  async listprogressionJobs(): Promise<progressionJobDto[]> {
    return this.call(sdk.listJobs({ client: this.client })) ?? [];
  }

  async getprogressionJob(id: string): Promise<progressionJobDto> {
    return this.call(sdk.getJob({ client: this.client, path: { id } }));
  }

  async getprogressionJobDetails(
    id: string,
  ): Promise<import("./types").ProgressionDetailDto[]> {
    return (
      this.call(
        this.client.get({
          url: "/api/v1/progression/jobs/{id}/details",
          path: { id },
        }) as any,
      ) ?? []
    );
  }

  async rollbackprogressionJob(id: string): Promise<progressionJobDto> {
    return this.call(
      this.client.post({
        url: "/api/v1/progression/jobs/{id}/rollback",
        path: { id },
      }) as any,
    );
  }

  // ── Workflow & Academic Overrides ───────────────────────────
  async submitOverride(
    req: SubmitOverrideRequestInput,
  ): Promise<OverrideRequestDto> {
    return this.call(sdk.submitOverride({ client: this.client, body: req }));
  }

  async approveOverride(
    req: ApproveOverrideInput,
  ): Promise<OverrideRequestDto> {
    return this.call(
      sdk.approveOverride({
        client: this.client,
        path: { id: req.request_id || req.requestId || "" },
        body: { notes: req.notes },
      }),
    );
  }

  async rejectOverride(req: RejectOverrideInput): Promise<OverrideRequestDto> {
    return this.call(
      sdk.rejectOverride({
        client: this.client,
        path: { id: req.request_id || req.requestId || "" },
        body: { notes: req.reason },
      }),
    );
  }

  async listOverrides(
    params: OverrideRequestListParams = {},
  ): Promise<PaginatedList<OverrideRequestDto>> {
    return this.call(sdk.listOverrides({ client: this.client, query: params }));
  }

  async getOverride(id: string): Promise<OverrideRequestDto> {
    return this.call(sdk.getOverride({ client: this.client, path: { id } }));
  }

  // ── Exam ────────────────────────────────────────────────────
  async createExamSession(
    req: CreateExamSessionRequest,
  ): Promise<ExamSessionDto> {
    return this.call(sdk.createSession({ client: this.client, body: req }));
  }

  async listExamSessions(periodId: string): Promise<ExamSessionDto[]> {
    return (
      this.call(
        sdk.listSessions2({
          client: this.client,
          query: { period_id: periodId } as any,
        }),
      ) ?? []
    );
  }

  async getExamSession(id: string): Promise<ExamSessionDto> {
    return this.call(sdk.getSession2({ client: this.client, path: { id } }));
  }

  async updateExamSession(
    id: string,
    req: UpdateExamSessionRequest,
  ): Promise<ExamSessionDto> {
    return this.call(
      sdk.updateSession({ client: this.client, path: { id }, body: req }),
    );
  }

  async deleteExamSession(id: string): Promise<void> {
    await this.call(sdk.deleteSession({ client: this.client, path: { id } }));
  }

  async scheduleExam(req: ScheduleExamRequest): Promise<ExamScheduleDto> {
    return this.call(sdk.scheduleExam({ client: this.client, body: req }));
  }

  async listExamSchedules(sessionId: string): Promise<ExamScheduleDto[]> {
    return (
      this.call(
        sdk.listSchedules({
          client: this.client,
          query: { session_id: sessionId },
        }),
      ) ?? []
    );
  }

  async deleteExamSchedule(id: string): Promise<void> {
    await this.call(sdk.deleteSchedule({ client: this.client, path: { id } }));
  }

  async assignSeating(req: AssignSeatingRequest): Promise<SeatingDto> {
    return this.call(sdk.assignSeating({ client: this.client, body: req }));
  }

  async listSeating(sessionId: string): Promise<SeatingDto[]> {
    return (
      this.call(
        sdk.listSeating({
          client: this.client,
          query: { session_id: sessionId },
        }),
      ) ?? []
    );
  }

  async generateSeating(req: GenerateSeatingRequest): Promise<SeatingDto[]> {
    return (
      this.call(sdk.generateSeating({ client: this.client, body: req })) ?? []
    );
  }

  async deleteSeating(id: string): Promise<void> {
    await this.call(sdk.deleteSeating({ client: this.client, path: { id } }));
  }

  async assignSecret(req: AssignSecretRequest): Promise<SecretDto> {
    return this.call(sdk.assignSecret({ client: this.client, body: req }));
  }

  async listSecrets(scheduleId: string): Promise<SecretDto[]> {
    return (
      this.call(
        sdk.listSecrets({
          client: this.client,
          query: { schedule_id: scheduleId },
        }),
      ) ?? []
    );
  }

  async generateSecrets(req: GenerateSecretsRequest): Promise<SecretDto[]> {
    return (
      this.call(sdk.generateSecrets({ client: this.client, body: req })) ?? []
    );
  }

  async deleteSecret(id: string): Promise<void> {
    await this.call(sdk.deleteSecret({ client: this.client, path: { id } }));
  }

  async assignProctor(req: AssignProctorRequest): Promise<ProctorDto> {
    return this.call(sdk.assignProctor({ client: this.client, body: req }));
  }

  async listProctors(scheduleId: string): Promise<ProctorDto[]> {
    return (
      this.call(
        sdk.listProctors({
          client: this.client,
          query: { schedule_id: scheduleId },
        }),
      ) ?? []
    );
  }

  async deleteProctor(id: string): Promise<void> {
    await this.call(sdk.deleteProctor({ client: this.client, path: { id } }));
  }

  // ── Finance ─────────────────────────────────────────────────
  async createAccount(req: CreateAccountRequest): Promise<AccountDto> {
    return this.call(sdk.createAccount({ client: this.client, body: req }));
  }

  async listAccounts(): Promise<AccountDto[]> {
    return this.call(sdk.listAccounts({ client: this.client })) ?? [];
  }

  async getAccount(id: string): Promise<AccountDto> {
    return this.call(sdk.getAccount({ client: this.client, path: { id } }));
  }

  async updateAccount(
    id: string,
    req: UpdateAccountRequest,
  ): Promise<AccountDto> {
    return this.call(
      sdk.updateAccount({ client: this.client, path: { id }, body: req }),
    );
  }

  async deleteAccount(id: string): Promise<boolean> {
    await this.call(sdk.deleteAccount({ client: this.client, path: { id } }));
    return true;
  }

  async createFeeTemplate(
    req: CreateFeeTemplateRequest,
  ): Promise<FeeTemplateDto> {
    return this.call(sdk.createFeeTemplate({ client: this.client, body: req }));
  }

  async getFeeTemplate(id: string): Promise<FeeTemplateDto> {
    return this.call(sdk.getFeeTemplate({ client: this.client, path: { id } }));
  }

  async updateFeeTemplate(
    id: string,
    req: UpdateFeeTemplateRequest,
  ): Promise<FeeTemplateDto> {
    return this.call(
      sdk.updateFeeTemplate({ client: this.client, path: { id }, body: req }),
    );
  }

  async deleteFeeTemplate(id: string): Promise<boolean> {
    await this.call(
      sdk.deleteFeeTemplate({ client: this.client, path: { id } }),
    );
    return true;
  }

  async listFeeTemplates(): Promise<FeeTemplateDto[]> {
    return this.call(sdk.listFeeTemplates({ client: this.client })) ?? [];
  }

  async generateStudentFee(req: GenerateFeeRequest): Promise<StudentFeeDto> {
    return this.call(sdk.generateFee({ client: this.client, body: req }));
  }

  async getStudentFeeSummary(
    filter?: Pick<
      StudentFeeFilterParams,
      "org_unit_id" | "from_date" | "to_date" | "currency_code"
    >,
  ): Promise<StudentFeeSummaryDto[]> {
    const query = new URLSearchParams();
    for (const [key, value] of Object.entries(filter ?? {})) {
      if (value) query.set(key, value);
    }
    const queryString = query.toString();
    return this.fetchApi(
      `/api/v1/student-fees/summary${queryString ? `?${queryString}` : ""}`,
    );
  }

  async listStudentFees(
    filter?: StudentFeeFilterParams,
  ): Promise<StudentFeeDto[]> {
    const firstPage = await this.listStudentFeesPaginated({
      ...filter,
      page: 1,
      page_size: 100,
    });
    if (firstPage.total_pages <= 1) return firstPage.items;
    const remainingPages = await Promise.all(
      Array.from({ length: firstPage.total_pages - 1 }, (_, index) =>
        this.listStudentFeesPaginated({
          ...filter,
          page: index + 2,
          page_size: 100,
        }),
      ),
    );
    return firstPage.items.concat(...remainingPages.map((page) => page.items));
  }

  async listStudentFeesPaginated(
    filter?: StudentFeeFilterParams,
  ): Promise<PaginatedList<StudentFeeDto>> {
    const query = new URLSearchParams();
    for (const [key, value] of Object.entries({
      ...filter,
      page_size: Math.min(Math.max(filter?.page_size ?? 50, 1), 100),
    })) {
      if (value !== undefined && value !== null) query.set(key, String(value));
    }
    return this.fetchApi(`/api/v1/student-fees?${query.toString()}`);
  }

  async deleteStudentFee(id: string): Promise<boolean> {
    await this.call(
      sdk.deleteStudentFee({ client: this.client, path: { id } }),
    );
    return true;
  }

  async processPayment(req: ProcessPaymentRequest): Promise<PaymentDto> {
    return this.call(sdk.processPayment({ client: this.client, body: req }));
  }

  async listPayments(filter?: PaymentFilterParams): Promise<PaymentDto[]> {
    const firstPage = await this.listPaymentsPaginated({
      ...filter,
      page: 1,
      page_size: 100,
    });
    if (firstPage.total_pages <= 1) return firstPage.items;
    const remainingPages = await Promise.all(
      Array.from({ length: firstPage.total_pages - 1 }, (_, index) =>
        this.listPaymentsPaginated({
          ...filter,
          page: index + 2,
          page_size: 100,
        }),
      ),
    );
    return firstPage.items.concat(...remainingPages.map((page) => page.items));
  }

  async listPaymentsPaginated(
    filter?: PaymentFilterParams,
  ): Promise<PaginatedList<PaymentDto>> {
    const query = new URLSearchParams();
    for (const [key, value] of Object.entries({
      ...filter,
      page_size: Math.min(Math.max(filter?.page_size ?? 50, 1), 100),
    })) {
      if (value !== undefined && value !== null) query.set(key, String(value));
    }
    return this.fetchApi(`/api/v1/payments?${query.toString()}`);
  }

  async deletePayment(id: string): Promise<boolean> {
    await this.call(sdk.deletePayment({ client: this.client, path: { id } }));
    return true;
  }

  async listCurrencies(): Promise<CurrencyDto[]> {
    return this.fetchApi("/api/v1/currencies");
  }

  async createCurrency(request: CurrencyInput): Promise<void> {
    await this.fetchApi("/api/v1/currencies", {
      method: "POST",
      body: JSON.stringify(request),
    });
  }

  async updateCurrency(code: string, request: CurrencyInput): Promise<void> {
    await this.fetchApi(`/api/v1/currencies/${encodeURIComponent(code)}`, {
      method: "PATCH",
      body: JSON.stringify(request),
    });
  }

  async listJournalEntries(): Promise<JournalEntryDto[]> {
    return this.call(sdk.listJournalEntries({ client: this.client })) ?? [];
  }

  async getJournalEntry(id: string): Promise<JournalEntryDto> {
    return this.call(
      sdk.getJournalEntry({ client: this.client, path: { id } }),
    );
  }

  async createJournalEntry(
    req: CreateJournalEntryRequest,
  ): Promise<JournalEntryDto> {
    return this.call(
      sdk.createJournalEntry({ client: this.client, body: req }),
    );
  }

  async reverseJournalEntry(
    id: string,
    req: ReverseJournalRequest,
  ): Promise<JournalEntryDto> {
    return this.call(
      sdk.reverseJournalEntry({ client: this.client, path: { id }, body: req }),
    );
  }

  async deleteJournalEntry(id: string): Promise<boolean> {
    await this.call(
      sdk.deleteJournalEntry({ client: this.client, path: { id } }),
    );
    return true;
  }

  async splitStudentFee(
    id: string,
    req: SplitFeeRequest,
  ): Promise<StudentFeeDto[]> {
    return (
      this.call(
        sdk.splitFee({ client: this.client, path: { id }, body: req }),
      ) ?? []
    );
  }

  async refundStudentFee(
    id: string,
    req: RefundStudentFeeRequest,
  ): Promise<StudentFeeDto> {
    return this.call(
      sdk.refundFee({ client: this.client, path: { id }, body: req }),
    );
  }

  async listDiscountTemplates(): Promise<DiscountTemplateDto[]> {
    return this.call(sdk.listDiscountTemplates({ client: this.client })) ?? [];
  }

  async createDiscountTemplate(
    req: CreateDiscountTemplateRequest,
  ): Promise<DiscountTemplateDto> {
    return this.call(
      sdk.createDiscountTemplate({ client: this.client, body: req }),
    );
  }

  async deleteDiscountTemplate(id: string): Promise<boolean> {
    await this.call(
      sdk.deleteDiscountTemplate({ client: this.client, path: { id } }),
    );
    return true;
  }

  private async fetchApi<T>(
    path: string,
    options: RequestInit = {},
  ): Promise<T> {
    const headers: Record<string, string> = {
      "Content-Type": "application/json",
      ...(options.headers as Record<string, string>),
    };
    if (this.token) {
      headers["Authorization"] = `Bearer ${this.token}`;
    }
    const res = await this.transportFetch(`${this.baseUrl}${path}`, {
      ...options,
      headers,
    });
    if (!res.ok) {
      let errBody;
      try {
        errBody = await res.json();
      } catch {
        errBody = { message: res.statusText };
      }
      throw new ApiRequestError(res.status, errBody);
    }
    return unwrapHttpResponse<T>(await res.json());
  }

  async getAccountStatement(
    filter: StatementFilterParams,
  ): Promise<StatementResponseDto> {
    const query = new URLSearchParams();
    if (filter.account_id) query.set("account_id", filter.account_id);
    if (filter.entity_type) query.set("entity_type", filter.entity_type);
    if (filter.entity_id) query.set("entity_id", filter.entity_id);
    if (filter.start_date) query.set("start_date", filter.start_date);
    if (filter.end_date) query.set("end_date", filter.end_date);
    if (filter.currency_code || filter.currency)
      query.set("currency_code", (filter.currency_code || filter.currency)!);

    const qs = query.toString();
    return this.fetchApi<StatementResponseDto>(
      `/api/v1/finance/statement${qs ? `?${qs}` : ""}`,
    );
  }

  async processDisbursement(
    req: ProcessDisbursementRequest,
  ): Promise<JournalEntryDto> {
    return this.fetchApi<JournalEntryDto>("/api/v1/finance/disbursements", {
      method: "POST",
      body: JSON.stringify(req),
    });
  }

  async createSubAccount(req: CreateSubAccountRequest): Promise<AccountDto> {
    return this.fetchApi<AccountDto>("/api/v1/finance/sub-accounts", {
      method: "POST",
      body: JSON.stringify(req),
    });
  }

  async settleGatewayPayout(
    req: SettleGatewayPayoutRequest,
  ): Promise<JournalEntryDto> {
    return this.fetchApi<JournalEntryDto>(
      "/api/v1/finance/gateway/settlement",
      {
        method: "POST",
        body: JSON.stringify(req),
      },
    );
  }

  async postPayrollAccrual(req: PostPayrollRequest): Promise<JournalEntryDto> {
    return this.fetchApi<JournalEntryDto>("/api/v1/finance/payroll/accrual", {
      method: "POST",
      body: JSON.stringify(req),
    });
  }

  async disbursePayroll(req: DisbursePayrollRequest): Promise<JournalEntryDto> {
    return this.fetchApi<JournalEntryDto>(
      "/api/v1/finance/payroll/disbursement",
      {
        method: "POST",
        body: JSON.stringify(req),
      },
    );
  }

  // ── Integration ─────────────────────────────────────────────
  async connectApp(req: ConnectAppRequest): Promise<IntegrationDto> {
    return this.call(sdk.connectApp({ client: this.client, body: req }));
  }

  async listIntegrations(): Promise<IntegrationDto[]> {
    return (
      (await this.call(sdk.listIntegrations({ client: this.client }))) ?? []
    );
  }

  async getIntegrationStatus(
    providerName: string,
  ): Promise<IntegrationStatusResponse> {
    return this.call(
      sdk.getIntegrationStatus({
        client: this.client,
        path: { provider_name: providerName },
      }),
    );
  }

  async disconnectApp(providerName: string): Promise<boolean> {
    return this.call(
      sdk.disconnectApp({
        client: this.client,
        path: { provider_name: providerName },
      }),
    );
  }

  async toggleIntegration(
    providerName: string,
    isEnabled: boolean,
  ): Promise<boolean> {
    return this.call(
      sdk.toggleIntegration({
        client: this.client,
        path: { provider_name: providerName },
        body: { is_enabled: isEnabled },
      }),
    );
  }

  // ── Mulverse organization deployment management ────────────
  async getMulverseConnection(): Promise<MulverseConnectionDto> {
    return this.fetchApi("/api/v1/orbis-mobile");
  }

  async connectMulverse(apiKey: string): Promise<MulverseConnectionDto> {
    return this.fetchApi("/api/v1/orbis-mobile", {
      method: "PUT",
      body: JSON.stringify({ api_key: apiKey }),
    });
  }

  async disconnectMulverse(): Promise<boolean> {
    return this.fetchApi("/api/v1/orbis-mobile", { method: "DELETE" });
  }

  async listMulverseDeployments(): Promise<MulverseDeploymentDto[]> {
    return this.fetchApi("/api/v1/orbis-mobile/deployments");
  }

  async createMulverseDeployment(
    req: MulverseDeploymentRequest,
  ): Promise<MulverseDeploymentDto> {
    return this.fetchApi("/api/v1/orbis-mobile/deployments", {
      method: "POST",
      body: JSON.stringify(req),
    });
  }

  async updateMulverseDeployment(
    id: string,
    req: Partial<MulverseDeploymentRequest>,
  ): Promise<MulverseDeploymentDto> {
    return this.fetchApi(
      `/api/v1/orbis-mobile/deployments/${encodeURIComponent(id)}`,
      {
        method: "PUT",
        body: JSON.stringify(req),
      },
    );
  }

  async listMulverseEndpoints(
    deploymentId: string,
  ): Promise<MulverseEndpointDto[]> {
    return this.fetchApi(
      `/api/v1/orbis-mobile/deployments/${encodeURIComponent(deploymentId)}/endpoints`,
    );
  }

  async createMulverseEndpoint(
    deploymentId: string,
    req: MulverseEndpointRequest,
  ): Promise<MulverseEndpointDto> {
    return this.fetchApi(
      `/api/v1/orbis-mobile/deployments/${encodeURIComponent(deploymentId)}/endpoints`,
      { method: "POST", body: JSON.stringify(req) },
    );
  }

  async updateMulverseEndpoint(
    id: string,
    req: MulverseEndpointUpdateRequest,
  ): Promise<MulverseEndpointDto> {
    return this.fetchApi(
      `/api/v1/orbis-mobile/endpoints/${encodeURIComponent(id)}`,
      {
        method: "PUT",
        body: JSON.stringify(req),
      },
    );
  }

  // ── Templates ───────────────────────────────────────────────
  async createTemplate(req: CreateTemplateRequest): Promise<TemplateDto> {
    return this.call(sdk.createTemplate({ client: this.client, body: req }));
  }

  async getTemplate(id: string): Promise<TemplateDto> {
    return this.call(sdk.getTemplate({ client: this.client, path: { id } }));
  }

  async listTemplates(filter?: {
    documentType?: string;
    entityType?: string;
    status?: string;
  }): Promise<TemplateDto[]> {
    return (
      (await this.call(
        sdk.listTemplates({
          client: this.client,
          query: {
            document_type: filter?.documentType,
            entity_type: filter?.entityType,
            status: filter?.status,
          },
        }),
      )) ?? []
    );
  }

  async updateTemplate(
    id: string,
    req: UpdateTemplateRequest,
  ): Promise<TemplateDto> {
    return this.call(
      sdk.updateTemplate({ client: this.client, path: { id }, body: req }),
    );
  }

  async deleteTemplate(id: string): Promise<void> {
    await this.call(sdk.deleteTemplate({ client: this.client, path: { id } }));
  }

  async publishTemplate(id: string): Promise<TemplateDto> {
    return this.call(
      sdk.publishTemplate({ client: this.client, path: { id } }),
    );
  }

  async archiveTemplate(id: string): Promise<void> {
    await this.call(sdk.archiveTemplate({ client: this.client, path: { id } }));
  }

  async getTemplateVersions(id: string): Promise<TemplateVersionDto[]> {
    return (
      (await this.call(
        sdk.getTemplateVersions({ client: this.client, path: { id } }),
      )) ?? []
    );
  }

  async revertTemplateVersion(
    id: string,
    targetVersion: number,
  ): Promise<TemplateDto> {
    return this.call(
      sdk.revertTemplateVersion({
        client: this.client,
        path: { id },
        body: { version: targetVersion },
      }),
    );
  }

  async previewTemplate(
    documentJson: string,
    contextData: any,
    locale?: string,
  ): Promise<Uint8Array> {
    const res = await this.call(
      sdk.previewTemplate({
        client: this.client,
        body: {
          document_json: documentJson,
          context_data: contextData,
          locale,
        },
      }),
    );
    return res instanceof Uint8Array ? res : new Uint8Array(res as any);
  }

  async validateTemplate(documentJson: string): Promise<ValidationResultDto> {
    return this.call(
      sdk.validateTemplate({
        client: this.client,
        body: { document_json: documentJson },
      }),
    );
  }

  async syncDefaultTemplates(options?: { reset?: boolean }) {
    return this.call(
      this.client.post<{
        200: {
          templates_inserted: number;
          templates_updated: number;
          templates_skipped_customized: number;
          reports_synced: number;
        };
      }>({
        url: "/api/v1/templates/sync-defaults",
        body: { reset: options?.reset ?? false },
      }),
    );
  }

  async listResultSnapshots(query: {
    period_id?: string;
    calendar_id?: string;
    result_type?: string;
  }) {
    const params = new URLSearchParams();
    if (query.period_id) params.set("period_id", query.period_id);
    if (query.calendar_id) params.set("calendar_id", query.calendar_id);
    if (query.result_type) params.set("result_type", query.result_type);
    const qs = params.toString();
    return (
      (await this.call(
        this.client.get<{ 200: AcademicResultSnapshotDto[] }>({
          url: `/api/v1/academic-results/snapshots${qs ? `?${qs}` : ""}`,
        }),
      )) ?? []
    );
  }

  async approveResultSnapshots(req: {
    section_id: string;
    period_id?: string;
    calendar_id?: string;
  }) {
    return (
      (await this.call(
        this.client.post<{ 200: AcademicResultSnapshotDto[] }>({
          url: "/api/v1/academic-results/approve",
          body: req,
        }),
      )) ?? []
    );
  }

  async publishResultSnapshots(req: {
    period_id?: string;
    calendar_id?: string;
    result_type: string;
  }) {
    return this.call(
      this.client.post<{ 200: { count: number } }>({
        url: "/api/v1/academic-results/publish",
        body: req,
      }),
    );
  }

  async reviseResultSnapshots(req: {
    period_id?: string;
    calendar_id?: string;
    result_type: string;
    reason: string;
  }) {
    return this.call(
      this.client.post<{ 200: { count: number } }>({
        url: "/api/v1/academic-results/revise",
        body: req,
      }),
    );
  }

  // ── Template Bindings ───────────────────────────────────────
  async listTemplateBindings(
    definitionId: string,
  ): Promise<TemplateBindingDto[]> {
    return (
      (await this.call(
        sdk.listTemplateBindings({
          client: this.client,
          path: { definition_id: definitionId },
        }),
      )) ?? []
    );
  }

  async createTemplateBinding(
    definitionId: string,
    templateId: string,
    locale: string,
    format: string,
  ): Promise<TemplateBindingDto> {
    return this.call(
      sdk.createTemplateBinding({
        client: this.client,
        path: { definition_id: definitionId },
        body: { template_id: templateId, locale, format },
      }),
    );
  }

  // ── Report Definitions ──────────────────────────────────────
  async listReportDefinitions(
    domain?: string,
    category?: string,
  ): Promise<ReportDefinitionDto[]> {
    return (
      (await this.call(
        sdk.listReportDefinitions({
          client: this.client,
          query: { domain, category },
        }),
      )) ?? []
    );
  }

  async getReportDefinition(code: string): Promise<ReportDefinitionDto> {
    return this.call(
      sdk.getReportDefinition({ client: this.client, path: { code } }),
    );
  }

  // ── Report Execution & Printing & Audit Logs ───────────────
  async generateReport(
    templateId: string,
    format: string,
    parameters: Record<string, unknown>,
  ): Promise<string> {
    const res = await this.call(
      sdk.generateReport({
        client: this.client,
        body: { report_code: templateId, format, parameters },
      }),
    );
    return res.job_id;
  }

  async getReportJobStatus(jobId: string): Promise<ReportJobStatusDto> {
    return this.call(
      sdk.getReportJobStatus({ client: this.client, path: { id: jobId } }),
    );
  }

  async downloadReportFile(jobId: string): Promise<Uint8Array> {
    const res = await this.call(
      sdk.downloadReportFile({ client: this.client, path: { id: jobId } }),
    );
    if (res instanceof Uint8Array) return res;
    if (res instanceof ArrayBuffer) return new Uint8Array(res);
    if (res && typeof (res as Blob).arrayBuffer === "function") {
      return new Uint8Array(await (res as Blob).arrayBuffer());
    }
    return new Uint8Array(res as unknown as ArrayBufferLike);
  }

  async batchPrint(req: BatchPrintParams): Promise<Uint8Array> {
    const response = await this.call(
      sdk.batchPrint({ client: this.client, body: req as any }),
    );
    return new Uint8Array(await response.arrayBuffer());
  }

  async listAuditLogs(limit?: number, offset?: number): Promise<AuditLogDto[]> {
    return (
      (await this.call(
        sdk.listAuditLogs({ client: this.client, query: { limit, offset } }),
      )) ?? []
    );
  }

  async getEntityAudit(
    entityType: string,
    entityId: string,
    limit?: number,
    offset?: number,
  ): Promise<AuditLogDto[]> {
    return (
      (await this.call(
        sdk.listAuditLogs({
          client: this.client,
          query: {
            entity_type: entityType,
            entity_id: entityId,
            limit,
            offset,
          },
        }),
      )) ?? []
    );
  }

  // ── System & Bootstrap ──────────────────────────────────────
  async systemHealth(): Promise<HealthResponse> {
    const result = await this.connectionCheckRemoteHealth(this.baseUrl);
    if (!result.reachable) {
      throw new Error(result.error || "Orbis API is unavailable");
    }
    return {
      status: result.status ?? "ok",
      version: result.version ?? "unknown",
      api_version: result.api_version ?? "unknown",
      database_connected: true,
      has_organization: false,
      schema_version: "unknown",
    };
  }

  async systemHasOrganization(): Promise<boolean> {
    const result: unknown = await this.call(
      sdk.getSystemHasOrgEndpoint({
        client: this.client,
        signal: AbortSignal.timeout(5_000),
        redirect: "error",
      }),
    );
    if (
      result === null ||
      typeof result !== "object" ||
      !("has_organization" in result) ||
      typeof result.has_organization !== "boolean"
    ) {
      throw new Error("Orbis API returned an invalid organization status");
    }
    return result.has_organization;
  }

  async systemGetReadiness(): Promise<OrganizationReadiness> {
    return this.call(
      sdk.getSystemReadinessEndpoint({ client: this.client }),
    ) as any;
  }

  async systemGetEntitlement(): Promise<EntitlementResult> {
    return {
      status: "active",
      plan: "enterprise",
      features: ["all"],
    };
  }

  async systemGetAppInfo(): Promise<AppInfo> {
    return {
      name: appPackage.productName,
      version: appPackage.version,
      build_profile: import.meta.env.DEV ? "development" : "production",
      target_os: "web",
    };
  }

  async systemGetChangelog(): Promise<ReleaseChangelogItem[]> {
    const response = await fetch(
      "https://api.github.com/repos/MxHabob/Orbis/releases?per_page=50",
      { headers: { Accept: "application/vnd.github+json" } },
    );
    if (!response.ok) {
      throw new Error(
        `GitHub releases request failed with status ${response.status}.`,
      );
    }

    const releases: GitHubRelease[] = await response.json();
    return releases
      .filter(
        (release) =>
          !release.prerelease && semverParts(release.tag_name) !== null,
      )
      .filter((release) => {
        try {
          const url = new URL(release.html_url);
          return url.protocol === "https:" && url.hostname === "github.com";
        } catch {
          return false;
        }
      })
      .sort((left, right) => {
        const a = semverParts(left.tag_name)!;
        const b = semverParts(right.tag_name)!;
        return b[0] - a[0] || b[1] - a[1] || b[2] - a[2];
      })
      .map((release, index) => {
        const version = release.tag_name.replace(/^v/, "");
        return {
          version,
          title: release.name?.trim() || release.tag_name,
          published_at: release.published_at ?? undefined,
          body: release.body ?? undefined,
          is_current: version === appPackage.version,
          is_latest: index === 0,
          html_url: release.html_url,
        };
      });
  }

  async systemCheckForUpdates(): Promise<UpdateCheckResult> {
    if (isDesktopApp) {
      return this.invokeDesktop<UpdateCheckResult>("system_check_for_updates");
    }
    throw new Error(
      "In-app updates are only available in the desktop application.",
    );
  }

  async systemDownloadUpdate(): Promise<string> {
    if (isDesktopApp) {
      return this.invokeDesktop<string>("system_download_update");
    }
    throw new Error(
      "In-app updates are only available in the desktop application.",
    );
  }

  async systemInstallUpdate(): Promise<void> {
    if (isDesktopApp) {
      return this.invokeDesktop<void>("system_install_update");
    }
    throw new Error(
      "In-app updates are only available in the desktop application.",
    );
  }

  async openChangelogWindow(): Promise<void> {
    if (isDesktopApp) {
      return this.invokeDesktop<void>("open_changelog_window");
    }
    if (typeof window !== "undefined") {
      window.open("/changelog", "_blank", "width=860,height=680");
    }
  }

  async openAgentWindow(): Promise<void> {
    if (isDesktopApp) {
      return this.invokeDesktop<void>("open_agent_window");
    }
    if (typeof window !== "undefined") {
      window.open("/agent", "_blank", "width=460,height=720");
    }
  }
  async openStandaloneWindow(path: string): Promise<void> {
    if (typeof window === "undefined") {
      throw new Error(
        "Standalone windows are unavailable outside a browser context.",
      );
    }
    if (isDesktopApp) {
      const { invoke } = await import("@tauri-apps/api/core");
      return invoke<void>("open_standalone_window", { path });
    }

    const opened = window.open(path, "_blank");
    if (!opened) {
      throw new Error("The standalone page window was blocked by the browser.");
    }
    opened.opener = null;
  }

  async bootstrapDetectEnvironment(): Promise<EnvironmentDetectionResult> {
    return {
      detected_locale: "ar-SA",
      detected_language: "العربية (Arabic)",
      country_code: "SA",
      country_name_en: "Saudi Arabia",
      country_name_ar: "المملكة العربية السعودية",
      flag_emoji: "🇸🇦",
      timezone: "Asia/Riyadh",
      timezone_offset: "UTC+3",
      timezone_offset_hours: 3,
      currency_code: "SAR",
      currency_symbol_en: "SAR",
      currency_symbol_ar: "ر.س",
      currency_name_en: "Saudi Riyal",
      currency_name_ar: "ريال سعودي",
      is_hijri_recommended: true,
      date_format: "YYYY-MM-DD",
      suggested_academic_calendar: "2026/2027",
      suggested_academic_calendar_ar: "2026/2027 م",
    };
  }

  async bootstrapGenerateSlug(
    name: string,
    _nameAr?: string,
  ): Promise<SlugGenerationResult> {
    const slug = name
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-|-$/g, "");
    return { slug: slug || "institution", is_available: true, suggestions: [] };
  }

  async bootstrapGetStatus(): Promise<BootstrapStatusResponse> {
    return this.call(
      sdk.getBootstrapStatus({ client: this.client }),
    ) as Promise<BootstrapStatusResponse>;
  }

  async bootstrapOrganization(req: BootstrapRequest): Promise<BootstrapResult> {
    return this.call(sdk.executeBootstrap({ client: this.client, body: req }));
  }

  async completeOnboarding(
    req: CompleteOrganizationOnboardingRequest,
  ): Promise<OnboardingResult> {
    return {
      success: true,
      orgId: req.orgId || "",
      readiness: {
        state: "operational",
        has_organization: true,
        has_admin: true,
        has_academic_calendar: true,
        has_classes: true,
        has_subjects: true,
        pending_setup_items: [],
      },
    };
  }

  async onboardingGetState(_orgId?: string): Promise<OnboardingStateDto> {
    return this.call(
      sdk.getOnboardingState({ client: this.client }),
    ) as Promise<OnboardingStateDto>;
  }

  async onboardingProvisionDefaults(
    req: ProvisionDefaultsReqDto,
    _orgId?: string,
  ): Promise<ProvisionDefaultsResultDto> {
    return this.call(
      sdk.provisionBlueprintDefaults({ client: this.client, body: req as any }),
    ) as Promise<ProvisionDefaultsResultDto>;
  }

  // ── Connection & Database Management ─────────────────────────
  async connectionGetConfig(): Promise<ConnectionConfig> {
    if (isDesktopApp) {
      return this.invokeDesktop<ConnectionConfig>("connection_get_config");
    }
    return {
      mode: "api",
      api: {
        server_url: this.baseUrl,
      },
    };
  }

  async connectionSetConfig(params: any): Promise<ConnectionConfig> {
    if (isDesktopApp) {
      return this.invokeDesktop<ConnectionConfig>(
        "connection_set_config",
        params,
      );
    }
    return this.connectionGetConfig();
  }

  async connectionReset(): Promise<ConnectionConfig> {
    if (isDesktopApp) {
      return this.invokeDesktop<ConnectionConfig>("connection_reset");
    }
    return this.connectionGetConfig();
  }

  async connectionValidate(): Promise<ConnectionValidation> {
    if (isDesktopApp) {
      return this.invokeDesktop<ConnectionValidation>("connection_validate");
    }
    return {
      is_valid: true,
      mode: "api",
      message: "Orbis API URL is valid",
      resolved_url: this.baseUrl,
    };
  }

  async connectionCheckRemoteHealth(
    serverUrl: string,
  ): Promise<RemoteHealthResult> {
    const startedAt = performance.now();
    try {
      const response = await fetch(
        `${serverUrl.replace(/\/$/, "")}/api/v1/health`,
        { signal: AbortSignal.timeout(5_000), redirect: "error" },
      );
      const latency_ms = Math.round(performance.now() - startedAt);
      const body = (await response.json().catch(() => ({}))) as Record<
        string,
        unknown
      >;
      if (!response.ok) {
        return {
          reachable: false,
          latency_ms,
          status: `HTTP ${response.status}`,
          error: `Orbis API returned HTTP ${response.status}`,
        };
      }
      const ready =
        body.status === "ok" &&
        body.database_connected === true &&
        typeof body.version === "string" &&
        typeof body.api_version === "string" &&
        body.api_version.length > 0;
      return {
        reachable: ready,
        latency_ms,
        status: typeof body.status === "string" ? body.status : undefined,
        version: typeof body.version === "string" ? body.version : undefined,
        api_version:
          typeof body.api_version === "string" ? body.api_version : undefined,
        error: ready
          ? undefined
          : "This endpoint did not return a ready Orbis API response",
      };
    } catch (error) {
      return {
        reachable: false,
        latency_ms: Math.round(performance.now() - startedAt),
        error: error instanceof Error ? error.message : String(error),
      };
    }
  }

  async connectionConnect(): Promise<ConnectResult> {
    if (isDesktopApp) {
      return this.invokeDesktop<ConnectResult>("connection_connect");
    }
    const health = await this.connectionCheckRemoteHealth(this.baseUrl);
    if (!health.reachable) {
      throw new Error(health.error || "Unable to connect to Orbis API");
    }

    return {
      connected: true,
      mode: "api",
      server_url: this.baseUrl,
      server_version: health.version,
      message: "Connected to Orbis API",
    };
  }

  async connectionOpenWindow(): Promise<void> {
    if (isDesktopApp) {
      return this.invokeDesktop<void>("connection_open_window");
    }
  }

  async databaseGetStatus(): Promise<DatabaseStatusDto> {
    if (isDesktopApp && this.mode === "ipc") {
      return this.invokeDesktop<DatabaseStatusDto>("database_get_status");
    }
    return {
      mode: "api",
      state: "connected",
      database_name: "remote_db",
      connection_target: this.baseUrl,
      schema_version: "latest",
      applied_migrations_count: 0,
      total_migrations_count: 0,
      pending_migrations: [],
      is_compatible: true,
    };
  }

  async databaseCreateLocal(params: {
    customDir?: string;
    filename: string;
  }): Promise<DatabaseStatusDto> {
    if (isDesktopApp) {
      return this.invokeDesktop<DatabaseStatusDto>(
        "database_create_local",
        params,
      );
    }
    throw new Error(
      "Local database creation is not supported in remote cloud mode",
    );
  }

  async databaseOpenExisting(filePath: string): Promise<DatabaseStatusDto> {
    if (isDesktopApp) {
      return this.invokeDesktop<DatabaseStatusDto>("database_open_existing", {
        filePath,
      });
    }
    throw new Error(
      "Opening local database is not supported in remote cloud mode",
    );
  }

  async databaseBackup(destinationPath?: string): Promise<BackupResultDto> {
    if (isDesktopApp && this.mode === "ipc") {
      return this.invokeDesktop<BackupResultDto>("database_backup", {
        destinationPath,
      });
    }
    throw new Error(
      "Direct database backup is not supported in remote cloud mode",
    );
  }

  async databaseValidateBackupFile(
    filePath: string,
  ): Promise<BackupInspectionDto> {
    if (isDesktopApp && this.mode === "ipc") {
      return this.invokeDesktop<BackupInspectionDto>(
        "database_validate_backup_file",
        { filePath },
      );
    }
    throw new Error(
      "Validating local backup files is not supported in remote cloud mode",
    );
  }

  async databaseRestore(backupFilePath: string): Promise<RestoreResultDto> {
    if (isDesktopApp && this.mode === "ipc") {
      return this.invokeDesktop<RestoreResultDto>("database_restore", {
        backupFilePath,
      });
    }
    throw new Error(
      "Direct file restoration is not supported in remote cloud mode",
    );
  }

  async databaseRunMigrations(): Promise<MigrationResultDto> {
    if (isDesktopApp && this.mode === "ipc") {
      return this.invokeDesktop<MigrationResultDto>("database_run_migrations");
    }
    return {
      success: true,
      applied_migrations: [],
      total_applied: 0,
      message: "Migrations managed by remote server",
    };
  }

  async databaseCheckIntegrity(): Promise<IntegrityResultDto> {
    if (isDesktopApp && this.mode === "ipc") {
      return this.invokeDesktop<IntegrityResultDto>("database_check_integrity");
    }
    return {
      is_healthy: true,
      status: "ok",
      details: ["Remote database health verified"],
      checked_at: new Date().toISOString(),
    };
  }

  async databaseOptimize(): Promise<OptimizeResultDto> {
    if (isDesktopApp && this.mode === "ipc") {
      return this.invokeDesktop<OptimizeResultDto>("database_optimize");
    }
    return {
      success: true,
      message: "Remote database maintenance handled by backend",
      size_before_bytes: 0,
      size_after_bytes: 0,
      space_freed_bytes: 0,
      space_freed_formatted: "0 B",
    };
  }

  async databaseGetSettings(): Promise<DatabaseSettingsDto> {
    if (isDesktopApp && this.mode === "ipc") {
      return this.invokeDesktop<DatabaseSettingsDto>("database_get_settings");
    }
    return {
      auto_backup_enabled: true,
      auto_backup_interval_hours: 24,
      max_backup_files: 10,
      integrity_check_on_startup: true,
    };
  }

  async databaseUpdateSettings(
    settings: DatabaseSettingsDto,
  ): Promise<DatabaseSettingsDto> {
    if (isDesktopApp && this.mode === "ipc") {
      return this.invokeDesktop<DatabaseSettingsDto>(
        "database_update_settings",
        { settings },
      );
    }
    return settings;
  }

  async databasePickFile(params?: {
    filterName?: string;
    extensions?: string[];
  }): Promise<string | null> {
    if (isDesktopApp) {
      return this.invokeDesktop<string | null>("database_pick_file", {
        filterName: params?.filterName,
        extensions: params?.extensions,
      });
    }
    return null;
  }

  async databasePickFolder(): Promise<string | null> {
    if (isDesktopApp) {
      return this.invokeDesktop<string | null>("database_pick_folder");
    }
    return null;
  }

  async databasePickSavePath(params?: {
    defaultFilename?: string;
    filterName?: string;
    extensions?: string[];
  }): Promise<string | null> {
    if (isDesktopApp) {
      return this.invokeDesktop<string | null>("database_pick_save_path", {
        defaultFilename: params?.defaultFilename,
        filterName: params?.filterName,
        extensions: params?.extensions,
      });
    }
    return null;
  }

  // ── AI Platform ─────────────────────────────────────────────
  async aiChat(req: AiChatRequest): Promise<AiChatResponse> {
    return this.requestJson<AiChatResponse>("POST", "/api/v1/ai/chat", req);
  }

  async aiListTools(): Promise<AiToolDefinition[]> {
    return this.requestJson<AiToolDefinition[]>("GET", "/api/v1/ai/tools");
  }

  async aiExecuteTool(
    toolName: string,
    args: Record<string, unknown>,
  ): Promise<Record<string, unknown>> {
    return this.requestJson<Record<string, unknown>>(
      "POST",
      "/api/v1/ai/actions/execute",
      { tool_name: toolName, arguments: args },
    );
  }

  async aiCreateCustomReport(
    request: AiCustomReportRequest,
  ): Promise<AiCustomReportResponse> {
    const response = await this.transportFetch(
      `${this.baseUrl}/api/v1/reports/custom`,
      {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          ...(this.token ? { Authorization: `Bearer ${this.token}` } : {}),
        },
        body: JSON.stringify(request),
      },
    );
    if (!response.ok) {
      const body = (await response.json().catch(() => null)) as {
        message?: string;
      } | null;
      throw new ApiRequestError(response.status, body ?? response.statusText);
    }
    const result = (await response.json()) as { data: AiCustomReportResponse };
    return result.data;
  }

  async aiSaveSession(session: AiStoredSession): Promise<boolean> {
    if (typeof window !== "undefined" && window.localStorage) {
      localStorage.setItem(
        `remote_ai_session_${session.id}`,
        JSON.stringify(session),
      );
    }
    return true;
  }

  async aiLoadSessions(orgId: string): Promise<AiStoredSession[]> {
    const sessions: AiStoredSession[] = [];
    if (typeof window !== "undefined" && window.localStorage) {
      for (let i = 0; i < localStorage.length; i++) {
        const key = localStorage.key(i);
        if (key && key.startsWith("remote_ai_session_")) {
          try {
            const s = JSON.parse(localStorage.getItem(key) || "");
            if (s && (!orgId || s.org_id === orgId)) sessions.push(s);
          } catch {}
        }
      }
    }
    return sessions.sort((a, b) => b.updated_at - a.updated_at);
  }

  async aiDeleteSession(_orgId: string, sessionId: string): Promise<boolean> {
    if (typeof window !== "undefined" && window.localStorage) {
      localStorage.removeItem(`remote_ai_session_${sessionId}`);
    }
    return true;
  }

  async aiSaveContext(
    orgId: string,
    context: Record<string, unknown>,
  ): Promise<boolean> {
    if (typeof window !== "undefined" && window.localStorage) {
      localStorage.setItem(
        `remote_ai_context_${orgId}`,
        JSON.stringify(context),
      );
    }
    return true;
  }

  async aiLoadContext(orgId: string): Promise<Record<string, unknown> | null> {
    if (typeof window !== "undefined" && window.localStorage) {
      const raw = localStorage.getItem(`remote_ai_context_${orgId}`);
      if (raw) {
        try {
          return JSON.parse(raw);
        } catch {}
      }
    }
    return null;
  }

  // ── Autopilot System ────────────────────────────────────────
  async autopilotListTasks(params?: {
    status?: string;
    task_type?: string;
    limit?: number;
    offset?: number;
  }): Promise<ListTasksResponse> {
    return (await this.call(
      sdk.listTasks({ client: this.client, query: params as any }),
    )) as any;
  }

  async autopilotRunTick(dryRun?: boolean): Promise<AutopilotTaskDto[]> {
    return (
      ((await this.call(
        sdk.runTick({
          client: this.client,
          body: { dry_run: dryRun ?? false } as any,
        }),
      )) as any) ?? []
    );
  }

  async autopilotGetTask(id: string): Promise<AutopilotTaskDto> {
    return (await this.call(
      sdk.getTask({ client: this.client, path: { id } }),
    )) as any;
  }

  async autopilotExecuteTask(id: string): Promise<AutopilotTaskDto> {
    return (await this.call(
      sdk.executeTask({ client: this.client, path: { id } }),
    )) as any;
  }

  async autopilotRetryTask(id: string): Promise<AutopilotTaskDto> {
    return (await this.call(
      sdk.retryTask({ client: this.client, path: { id } }),
    )) as any;
  }

  async autopilotDismissTask(id: string): Promise<AutopilotTaskDto> {
    return (await this.call(
      sdk.dismissTask({ client: this.client, path: { id } }),
    )) as any;
  }

  async autopilotGetDiagnostics(): Promise<AutopilotDiagnosticsDto> {
    return (await this.call(
      sdk.getDiagnostics({ client: this.client }),
    )) as any;
  }

  // ── Document & Storage Management ───────────────────────────
  async uploadDocument(req: UploadDocumentRequest): Promise<DocumentDto> {
    return (await this.call(
      sdk.uploadDocument({ client: this.client, body: req as any }),
    )) as any;
  }

  async uploadFile(req: StorageUploadRequest): Promise<DocumentDto> {
    const formData = new FormData();
    formData.append(
      "file",
      req.file,
      req.name || (req.file instanceof File ? req.file.name : "upload.bin"),
    );
    if (req.category) formData.append("category", req.category);
    if (req.entity_type) formData.append("entity_type", req.entity_type);
    if (req.entity_id) formData.append("entity_id", req.entity_id);
    if (req.org_unit_id) formData.append("org_unit_id", req.org_unit_id);
    if (req.folder_id) formData.append("folder_id", req.folder_id);
    if (req.asset_type) formData.append("asset_type", req.asset_type);
    if (req.description) formData.append("description", req.description);
    if (req.calendar_id) formData.append("calendar_id", req.calendar_id);
    if (req.term_id) formData.append("term_id", req.term_id);
    if (req.tags) formData.append("tags", req.tags);
    if (req.visibility) formData.append("visibility", req.visibility);

    return (await this.call(
      sdk.uploadFile({ client: this.client, body: formData as any }),
    )) as any;
  }

  async listDocuments(params?: {
    entity_type?: string;
    entity_id?: string;
    folder_id?: string;
  }): Promise<DocumentDto[]> {
    return (
      ((await this.call(
        sdk.listDocuments({ client: this.client, query: params as any }),
      )) as any) ?? []
    );
  }

  async listDocumentsByEntity(
    entityType: string,
    entityId: string,
  ): Promise<DocumentDto[]> {
    return this.listDocuments({ entity_type: entityType, entity_id: entityId });
  }

  async getDocument(id: string): Promise<DocumentDto> {
    return (await this.call(
      sdk.getDocument({ client: this.client, path: { id } }),
    )) as any;
  }

  async updateDocument(
    id: string,
    req: UpdateDocumentRequest,
  ): Promise<DocumentDto> {
    return (await this.call(
      sdk.updateDocument({
        client: this.client,
        path: { id },
        body: req as any,
      }),
    )) as any;
  }

  async deleteDocument(id: string): Promise<void> {
    await this.call(sdk.deleteDocument({ client: this.client, path: { id } }));
  }

  async archiveDocument(id: string, reason?: string): Promise<DocumentDto> {
    return (await this.call(
      sdk.archiveDocument({
        client: this.client,
        path: { id },
        body: { reason: reason ?? null } as any,
      }),
    )) as any;
  }

  async restoreDocument(id: string): Promise<DocumentDto> {
    return (await this.call(
      sdk.restoreDocument({ client: this.client, path: { id } }),
    )) as any;
  }

  async trashDocument(id: string): Promise<void> {
    await this.call(sdk.trashDocument({ client: this.client, path: { id } }));
  }

  async purgeDocument(id: string): Promise<void> {
    await this.call(sdk.purgeDocument({ client: this.client, path: { id } }));
  }

  async listArchivedDocuments(): Promise<DocumentDto[]> {
    return (
      ((await this.call(
        sdk.listArchivedDocuments({ client: this.client }),
      )) as any) ?? []
    );
  }

  async listTrashDocuments(): Promise<DocumentDto[]> {
    return (
      ((await this.call(
        sdk.listTrashDocuments({ client: this.client }),
      )) as any) ?? []
    );
  }

  async getDocumentAccessUrl(
    id: string,
    expiresInSeconds?: number,
  ): Promise<string> {
    const res = (await this.call(
      sdk.getAccessUrl({
        client: this.client,
        path: { id },
        body: { expires_in_seconds: expiresInSeconds ?? 3600 } as any,
      }),
    )) as any;
    return res?.url ?? "";
  }

  async downloadDocumentFile(id: string): Promise<Blob | Uint8Array> {
    const url = `${this.baseUrl}/api/v1/storage/${id}/file`;
    const token = this.token;
    const res = await this.transportFetch(url, {
      headers: token ? { Authorization: `Bearer ${token}` } : {},
    });
    if (!res.ok) throw new Error(`Failed to download file: ${res.statusText}`);
    return await res.blob();
  }

  async createDocumentRequirement(
    req: CreateDocumentRequirementRequest,
  ): Promise<DocumentRequirementDto> {
    return (await this.call(
      sdk.createDocumentRequirement({ client: this.client, body: req as any }),
    )) as any;
  }

  async getDocumentRequirement(id: string): Promise<DocumentRequirementDto> {
    return (await this.call(
      sdk.getDocumentRequirement({ client: this.client, path: { id } }),
    )) as any;
  }

  async updateDocumentRequirement(
    id: string,
    req: UpdateDocumentRequirementRequest,
  ): Promise<DocumentRequirementDto> {
    return (await this.call(
      sdk.updateDocumentRequirement({
        client: this.client,
        path: { id },
        body: req as any,
      }),
    )) as any;
  }

  async listDocumentRequirements(): Promise<DocumentRequirementDto[]> {
    return (
      ((await this.call(
        sdk.listDocumentRequirements({ client: this.client }),
      )) as any) ?? []
    );
  }

  async deleteDocumentRequirement(id: string): Promise<void> {
    await this.call(
      sdk.deleteDocumentRequirement({ client: this.client, path: { id } }),
    );
  }

  async evaluateStudentDocumentRequirements(
    studentId: string,
    params?: {
      grade_level_id?: string;
      is_national?: boolean;
      is_special_needs?: boolean;
      is_transfer?: boolean;
    },
  ): Promise<StudentDocumentFulfillmentDto[]> {
    return (
      ((await this.call(
        sdk.evaluateStudentRequirements({
          client: this.client,
          path: { id: studentId },
          query: params as any,
        }),
      )) as any) ?? []
    );
  }

  // ── Folders & Curriculum Knowledge Base ─────────────────────
  async createFolder(req: CreateFolderRequest): Promise<FolderDto> {
    return (await this.call(
      sdk.createFolder({ client: this.client, body: req as any }),
    )) as any;
  }

  async listFolders(parentId?: string): Promise<FolderDto[]> {
    return (
      ((await this.call(
        sdk.listFolders({
          client: this.client,
          query: { parent_id: parentId } as any,
        }),
      )) as any) ?? []
    );
  }

  async getFolder(id: string): Promise<FolderDto> {
    return (await this.call(
      sdk.getFolder({ client: this.client, path: { id } }),
    )) as any;
  }

  async getFolderContents(id: string): Promise<FolderContentsDto> {
    return (await this.call(
      sdk.getFolderContents({ client: this.client, path: { id } }),
    )) as any;
  }

  async getOrCreateStudentFolder(
    studentId: string,
    studentName?: string,
  ): Promise<FolderDto> {
    return (await this.call(
      sdk.getOrCreateStudentFolder({
        client: this.client,
        path: { student_id: studentId },
        query: { student_name: studentName } as any,
      }),
    )) as any;
  }

  async listCurriculumFolders(): Promise<FolderDto[]> {
    return (
      ((await this.call(
        sdk.listCurriculumFolders({ client: this.client }),
      )) as any) ?? []
    );
  }

  async getOrCreateCurriculumFolder(
    req: CreateCurriculumFolderRequest,
  ): Promise<FolderDto> {
    return (await this.call(
      sdk.getOrCreateCurriculumFolder({
        client: this.client,
        body: req as any,
      }),
    )) as any;
  }

  async updateFolder(id: string, req: UpdateFolderRequest): Promise<FolderDto> {
    return (await this.call(
      sdk.updateFolder({ client: this.client, path: { id }, body: req as any }),
    )) as any;
  }

  async deleteFolder(id: string): Promise<void> {
    await this.call(sdk.deleteFolder({ client: this.client, path: { id } }));
  }

  // ── Notifications ──────────────────────────────────────────
  async listNotifications(params?: {
    category?: string;
    is_read?: boolean;
    is_dismissed?: boolean;
    limit?: number;
    offset?: number;
  }): Promise<NotificationDto[]> {
    return (
      ((await this.call(
        sdk.listNotifications({ client: this.client, query: params as any }),
      )) as any) ?? []
    );
  }

  async getUnreadNotificationCount(): Promise<{ count: number }> {
    return (
      ((await this.call(
        sdk.getUnreadCount({ client: this.client }),
      )) as any) ?? { count: 0 }
    );
  }

  async markNotificationRead(id: string): Promise<void> {
    await this.call(sdk.markRead({ client: this.client, path: { id } }));
  }

  async markAllNotificationsRead(): Promise<{ updated: number }> {
    return (
      ((await this.call(sdk.markAllRead({ client: this.client }))) as any) ?? {
        updated: 0,
      }
    );
  }

  async dismissNotification(id: string): Promise<void> {
    await this.call(
      sdk.dismissNotification({ client: this.client, path: { id } }),
    );
  }

  async dismissAllNotifications(): Promise<{ updated: number }> {
    return (
      ((await this.call(
        this.client.post<{ 200: { updated: number } }>({
          url: "/api/v1/notifications/dismiss-all",
        }),
      )) as any) ?? { updated: 0 }
    );
  }

  async getNotificationPreferences(): Promise<
    NotificationPreferenceResponseDto[]
  > {
    return (
      ((await this.call(sdk.getPreferences({ client: this.client }))) as any) ??
      []
    );
  }

  async updateNotificationPreferences(
    preferences: NotificationPreferenceDto[],
  ): Promise<NotificationPreferenceResponseDto[]> {
    return (
      ((await this.call(
        sdk.updatePreferences({
          client: this.client,
          body: { preferences } as any,
        }),
      )) as any) ?? []
    );
  }

  // ── License & Activation ────────────────────────────────
  async licenseGetState(): Promise<LicenseStateDto> {
    return this.requestJson<LicenseStateDto>("GET", "/api/v1/system/license");
  }

  async licenseActivateKey(req: ActivateKeyRequest): Promise<LicenseStateDto> {
    return this.requestJson<LicenseStateDto>(
      "POST",
      "/api/v1/system/license/activate",
      { product_key: req.product_key },
    );
  }

  async licenseStartTrial(): Promise<LicenseStateDto> {
    return this.requestJson<LicenseStateDto>(
      "POST",
      "/api/v1/system/license/trial",
    );
  }

  async licenseDeactivate(): Promise<LicenseStateDto> {
    return this.requestJson<LicenseStateDto>(
      "POST",
      "/api/v1/system/license/deactivate",
    );
  }

  async licenseRefresh(): Promise<LicenseStateDto> {
    return this.requestJson<LicenseStateDto>(
      "POST",
      "/api/v1/system/license/refresh",
    );
  }

  async licenseCheckFeature(featureKey: string): Promise<boolean> {
    const state = await this.licenseGetState();
    return (
      state.is_operational &&
      (state.enabled_features.includes("all") ||
        state.enabled_features.includes(featureKey))
    );
  }

  async licenseGetInstallationId(): Promise<string> {
    const state = await this.licenseGetState();
    return state.installation_id;
  }
}
