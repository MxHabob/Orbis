import type { ApiTransport } from "../transport";
import { ApiRequestError } from "../transport";
import { realtimeSync } from "../realtime-sync";
import {
  registerStudent as sdk_registerStudent,
  checkDuplicate as sdk_checkDuplicate,
  listStudents as sdk_listStudents,
  getStudent as sdk_getStudent,
  updateStudentStatus as sdk_updateStudentStatus,
  updateStudentProfile as sdk_updateStudentProfile,
  deleteStudent as sdk_deleteStudent,
  restoreStudent as sdk_restoreStudent,
  changeStudyMode as sdk_changeStudyMode,
  transferClass as sdk_transferClass,
  enrollStudent as sdk_enrollStudent,
  listEnrollments as sdk_listEnrollments,
  getEnrollment as sdk_getEnrollment,
  assessEnrollmentFees as sdk_assessEnrollmentFees,
  assignGuardian as sdk_assignGuardian,
  listGuardians as sdk_listGuardians,
  removeGuardian as sdk_removeGuardian,
  bulkRegisterStudents as _sdk_bulkRegisterStudents,
  registerEmployee as sdk_registerEmployee,
  listEmployees as sdk_listEmployees,
  getEmployee as sdk_getEmployee,
  getEmployeeStats as sdk_getEmployeeStats,
  updateEmployee as sdk_updateEmployee,
  updateEmployeeStatus as sdk_updateEmployeeStatus,
  deleteEmployee as sdk_deleteEmployee,
  restoreEmployee as sdk_restoreEmployee,
  provisionAccount as sdk_provisionAccount,
  assignGroups as sdk_assignGroups,
  bulkRegisterEmployees as _sdk_bulkRegisterEmployees,
} from "@orbis/sdk";
import {
  parsePeriodOverrideTargets,
  periodOverrideTargets,
} from "../period-override";
import { mapStudentDtoToDetail } from "../student-mapper";
import type {
  EnrollmentDto,
  GuardianDto,
  PersonDto,
  UpdatePersonInput,
  EnrollStudentRequest,
  AssignGuardianRequest,
  StudentDto,
  StudentDetailDto,
  RegisterStudentInput,
  DuplicateCheckRequest,
  DuplicateCheckResponse,
  StudentFilterParams,
  EnrollmentFilterParams,
  PaginatedList,
  EmployeeFilterInput,
  EmployeeDetailDto,
  PaginatedEmployeesDto,
  RegisterEmployeeRequest,
  RegisterEmployeeResponseDto,
  UpdateEmployeeRequest,
  ProvisionEmployeeAccountRequest,
  BulkRegisterStudentCommandItem,
  BulkRegisterJobDto,
  BulkRegisterEmployeeCommandItem,
  BulkRegisterEmployeeJobDto,
  BulkTransferStudentCommandItem,
  BulkTransferStudentCommandResultDto,
  AccountProvisioningResultDto,
  ActiveJobDto,
  UpdateStudentStatusInput,
  UpdateStudentProfileInput,
  ChangeStudyModeInput,
  TransferClassInput,
} from "../types";

export function createPeopleApi(transport: ApiTransport) {
  async function requestJson<T>(path: string, init?: RequestInit): Promise<T> {
    const response = await transport.transportFetch(
      `${transport.baseUrl}${path}`,
      {
        ...init,
        headers: {
          "Content-Type": "application/json",
          ...(transport.token
            ? { Authorization: `Bearer ${transport.token}` }
            : {}),
          ...(init?.headers ?? {}),
        },
      },
    );
    if (!response.ok) {
      throw new ApiRequestError(response.status, await response.text());
    }
    const payload = (await response.json()) as { data: T };
    return payload.data;
  }

  const api = {
    // ── Student ─────────────────────────────────────────────────
    async registerStudent(
      req: RegisterStudentInput,
    ): Promise<StudentDetailDto> {
      const res = await transport.call(
        sdk_registerStudent({ client: transport.client, body: req as any }),
      );
      if ((res as any)?.student && (res as any)?.person) {
        return res as any;
      }
      return mapStudentDtoToDetail(res as unknown as StudentDto);
    },

    async checkDuplicate(
      req: DuplicateCheckRequest,
    ): Promise<DuplicateCheckResponse> {
      return transport.call(
        sdk_checkDuplicate({ client: transport.client, body: req }),
      );
    },

    async listStudents(
      filter?: StudentFilterParams,
    ): Promise<PaginatedList<StudentDetailDto>> {
      const query: any = { ...filter };
      if (filter?.class_id || filter?.sectionId) {
        query.section_id = filter.class_id || filter.sectionId;
        delete query.class_id;
        delete query.sectionId;
      }
      if (filter?.period_id || filter?.periodId) {
        query.period_id = filter.period_id || filter.periodId;
        delete query.periodId;
      }
      const res = await transport.call(
        sdk_listStudents({ client: transport.client, query }),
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
          total_pages:
            pageSize > 0 && items.length >= pageSize ? page + 1 : page,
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
    },

    async getStudent(id: string): Promise<StudentDetailDto> {
      const res = await transport.call(
        sdk_getStudent({ client: transport.client, path: { id } }),
      );
      if ((res as any)?.student && (res as any)?.person) {
        return res as any;
      }
      return mapStudentDtoToDetail(res as unknown as StudentDto);
    },

    async updateStudentStatus(
      req: UpdateStudentStatusInput,
    ): Promise<StudentDto> {
      return transport.call(
        sdk_updateStudentStatus({
          client: transport.client,
          path: { id: req.student_id || req.studentId || "" },
          body: { status: req.status, reason: req.reason },
        }),
      );
    },

    async updateStudentProfile(
      req: UpdateStudentProfileInput,
    ): Promise<StudentDetailDto> {
      const studentId = req.student_id || req.studentId || "";
      const res = await transport.call(
        sdk_updateStudentProfile({
          client: transport.client,
          path: { id: studentId },
          body: req as any,
        }),
      );
      if ((res as any)?.student && (res as any)?.person) {
        return res as any;
      }
      return mapStudentDtoToDetail(res as unknown as StudentDto);
    },

    async deleteStudent(id: string): Promise<boolean> {
      return transport.call(
        sdk_deleteStudent({ client: transport.client, path: { id } }),
      );
    },

    async restoreStudent(id: string): Promise<StudentDto> {
      return transport.call(
        sdk_restoreStudent({ client: transport.client, path: { id } }),
      );
    },

    async listTrashStudents(): Promise<StudentDto[]> {
      return transport.fetchApi<StudentDto[]>("/api/v1/students/trash");
    },

    async changeStudyMode(req: ChangeStudyModeInput): Promise<EnrollmentDto> {
      const id = req.enrollment_id || req.enrollmentId || "";
      return transport.call(
        sdk_changeStudyMode({
          client: transport.client,
          path: { id },
          body: {
            new_mode: req.study_mode || req.studyMode || "",
            reason: req.reason,
          },
        }),
      );
    },

    async transferClass(req: TransferClassInput): Promise<EnrollmentDto> {
      const id = req.enrollment_id || req.enrollmentId || "";
      const targetSectionId = req.target_class_id || req.targetSectionId || "";
      return transport.call(
        sdk_transferClass({
          client: transport.client,
          path: { id },
          body: { target_section_id: targetSectionId, reason: req.reason },
        }),
      );
    },

    async enrollStudent(req: EnrollStudentRequest): Promise<EnrollmentDto> {
      return transport.call(
        sdk_enrollStudent({ client: transport.client, body: req }),
      );
    },

    async getPerson(id: string): Promise<PersonDto> {
      return transport.fetchApi<PersonDto>(
        `/api/v1/persons/${encodeURIComponent(id)}`,
      );
    },

    async updatePerson(id: string, req: UpdatePersonInput): Promise<PersonDto> {
      return transport.fetchApi<PersonDto>(
        `/api/v1/persons/${encodeURIComponent(id)}`,
        {
          method: "PATCH",
          body: JSON.stringify(req),
        },
      );
    },

    async listEnrollments(
      filter?: EnrollmentFilterParams,
    ): Promise<EnrollmentDto[]> {
      const query = filter
        ? {
            period_id: filter.period_id ?? filter.periodId,
            section_id: filter.class_id ?? filter.sectionId,
            student_id: filter.student_id ?? filter.studentId,
            status: filter.status,
            page: filter.page,
            page_size: filter.page_size ?? filter.pageSize,
          }
        : undefined;
      return (
        transport.call(
          sdk_listEnrollments({
            client: transport.client,
            query: query as any,
          }),
        ) ?? []
      );
    },

    async getEnrollment(id: string): Promise<EnrollmentDto> {
      return transport.call(
        sdk_getEnrollment({ client: transport.client, path: { id } }),
      );
    },

    enrollmentBillingStatus(id: string) {
      return transport.fetchApi<{
        status: string;
        error?: string | null;
      } | null>(`/api/v1/enrollments/${encodeURIComponent(id)}/assess-fees`);
    },

    async assessEnrollmentFees(
      id: string,
      current = false,
    ): Promise<import("../types").AssessEnrollmentFeesResultDto> {
      if (current)
        return transport.fetchApi(
          `/api/v1/enrollments/${encodeURIComponent(id)}/assess-fees?current=true`,
          { method: "POST" },
        );
      return transport.call(
        sdk_assessEnrollmentFees({ client: transport.client, path: { id } }),
      ) as Promise<import("../types").AssessEnrollmentFeesResultDto>;
    },

    async assignGuardian(req: AssignGuardianRequest): Promise<GuardianDto> {
      return transport.call(
        sdk_assignGuardian({ client: transport.client, body: req }),
      );
    },

    async listGuardians(studentId: string): Promise<GuardianDto[]> {
      return (
        (await transport.call(
          sdk_listGuardians({
            client: transport.client,
            query: { student_id: studentId },
          }),
        )) ?? []
      );
    },

    async notifyGuardian(
      studentId: string,
      req: {
        channel: string;
        recipient: string;
        subject?: string;
        body: string;
        integration_id?: string;
        guardian_user_id?: string;
      },
    ): Promise<{ status: string; channel: string }> {
      return requestJson(`/api/v1/students/${studentId}/notify-guardian`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(req),
      });
    },

    async removeGuardian(
      studentId: string,
      guardianId: string,
    ): Promise<boolean> {
      return transport.call(
        sdk_removeGuardian({
          client: transport.client,
          path: { student_id: studentId, guardian_id: guardianId },
        }),
      );
    },

    async startBulkRegisterJob(
      items: BulkRegisterStudentCommandItem[],
      options?: { atomic?: boolean; dryRun?: boolean },
    ): Promise<BulkRegisterJobDto> {
      const job = await requestJson<BulkRegisterJobDto>(
        "/api/v1/students/bulk-register/jobs",
        {
          method: "POST",
          body: JSON.stringify({
            items,
            atomic: options?.atomic ?? true,
            dry_run: options?.dryRun ?? false,
          }),
        },
      );
      realtimeSync.emitLocal("jobs", "/api/v1/students/bulk-register/jobs");
      return job;
    },

    async getBulkRegisterJob(
      jobId: string,
    ): Promise<BulkRegisterJobDto | null> {
      try {
        return await requestJson<BulkRegisterJobDto>(
          `/api/v1/students/bulk-register/jobs/${encodeURIComponent(jobId)}`,
        );
      } catch (err) {
        if (err instanceof ApiRequestError && err.status === 404) return null;
        throw err;
      }
    },

    async listActiveJobs(): Promise<ActiveJobDto[]> {
      return requestJson<ActiveJobDto[]>("/api/v1/jobs/active");
    },

    // ── Employee Affairs ────────────────────────────────────────
    async registerEmployee(
      req: RegisterEmployeeRequest,
    ): Promise<RegisterEmployeeResponseDto> {
      return transport.call(
        sdk_registerEmployee({ client: transport.client, body: req as any }),
      ) as any;
    },

    async listEmployees(
      filter?: EmployeeFilterInput,
    ): Promise<PaginatedEmployeesDto> {
      return transport.call(
        sdk_listEmployees({ client: transport.client, query: filter as any }),
      ) as any;
    },

    async getEmployee(id: string): Promise<EmployeeDetailDto> {
      return transport.call(
        sdk_getEmployee({ client: transport.client, path: { id } }),
      ) as any;
    },

    async getEmployeeStats(): Promise<Record<string, number>> {
      return transport.call(
        sdk_getEmployeeStats({ client: transport.client }),
      ) as any;
    },

    async updateEmployee(
      id: string,
      req: UpdateEmployeeRequest,
    ): Promise<EmployeeDetailDto> {
      return transport.call(
        sdk_updateEmployee({
          client: transport.client,
          path: { id },
          body: req as any,
        }),
      ) as any;
    },

    async updateEmployeeStatus(
      id: string,
      status: string,
    ): Promise<EmployeeDetailDto> {
      return transport.call(
        sdk_updateEmployeeStatus({
          client: transport.client,
          path: { id },
          body: { status } as any,
        }),
      ) as any;
    },

    async deleteEmployee(id: string): Promise<boolean> {
      return transport.call(
        sdk_deleteEmployee({ client: transport.client, path: { id } }),
      ) as any;
    },

    async restoreEmployee(id: string): Promise<EmployeeDetailDto> {
      return transport.call(
        sdk_restoreEmployee({ client: transport.client, path: { id } }),
      ) as any;
    },

    async listTrashEmployees(): Promise<EmployeeDetailDto[]> {
      return transport.fetchApi<EmployeeDetailDto[]>("/api/v1/employees/trash");
    },

    async provisionEmployeeAccount(
      id: string,
      req: ProvisionEmployeeAccountRequest,
    ): Promise<AccountProvisioningResultDto> {
      return transport.call(
        sdk_provisionAccount({
          client: transport.client,
          path: { id },
          body: req as any,
        }),
      ) as any;
    },

    async assignEmployeeGroups(
      id: string,
      groupIds: string[],
    ): Promise<boolean> {
      return transport.call(
        sdk_assignGroups({
          client: transport.client,
          path: { id },
          body: { group_ids: groupIds } as any,
        }),
      ) as any;
    },

    async startBulkRegisterEmployeeJob(
      items: BulkRegisterEmployeeCommandItem[],
      options?: { atomic?: boolean; dryRun?: boolean },
    ): Promise<BulkRegisterEmployeeJobDto> {
      const job = await requestJson<BulkRegisterEmployeeJobDto>(
        "/api/v1/employees/bulk-register/jobs",
        {
          method: "POST",
          body: JSON.stringify({
            items,
            atomic: options?.atomic ?? true,
            dry_run: options?.dryRun ?? false,
          }),
        },
      );
      realtimeSync.emitLocal("jobs", "/api/v1/employees/bulk-register/jobs");
      return job;
    },

    async getBulkRegisterEmployeeJob(
      jobId: string,
    ): Promise<BulkRegisterEmployeeJobDto | null> {
      try {
        return await requestJson<BulkRegisterEmployeeJobDto>(
          `/api/v1/employees/bulk-register/jobs/${encodeURIComponent(jobId)}`,
        );
      } catch (err) {
        if (err instanceof ApiRequestError && err.status === 404) return null;
        throw err;
      }
    },

    async bulkTransferStudents(
      items: BulkTransferStudentCommandItem[],
      options?: { atomic?: boolean },
    ): Promise<BulkTransferStudentCommandResultDto> {
      const response = await transport.transportFetch(
        `${transport.baseUrl}/api/v1/enrollments/bulk-transfer`,
        {
          method: "POST",
          headers: {
            "Content-Type": "application/json",
            ...(transport.token
              ? { Authorization: `Bearer ${transport.token}` }
              : {}),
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
    },
  };
  return api;
}
