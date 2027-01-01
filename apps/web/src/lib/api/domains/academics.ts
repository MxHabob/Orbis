import { realtimeSync } from "../realtime-sync";
import type { ApiTransport } from "../transport";
import { isDesktopApp } from "../runtime";
import { ApiRequestError } from "../transport";
import {
  createYear as sdk_createYear,
  updateYear as sdk_updateYear,
  listYears as sdk_listYears,
  getCurrentContext as sdk_getCurrentContext,
  getYear as sdk_getYear,
  activateYear as sdk_activateYear,
  closeYearHandler as sdk_closeYearHandler,
  archiveYearHandler as sdk_archiveYearHandler,
  createPeriod as sdk_createPeriod,
  updatePeriod as sdk_updatePeriod,
  deletePeriodHandler as sdk_deletePeriodHandler,
  listPeriods as sdk_listPeriods,
  getPeriod as sdk_getPeriod,
  lockPeriod as sdk_lockPeriod,
  unlockPeriod as sdk_unlockPeriod,
  closePeriod as sdk_closePeriod,
  listPeriodTypes as sdk_listPeriodTypes,
  createSubject as sdk_createSubject,
  updateSubject as sdk_updateSubject,
  listSections as sdk_listSections,
  getSectionsSummary as sdk_getSectionsSummary,
  getSection as sdk_getSection,
  createSection as sdk_createSection,
  updateSection as sdk_updateSection,
  deleteSection as sdk_deleteSection,
  listSubjects as sdk_listSubjects,
  getSubject as sdk_getSubject,
  assignSectionSubject as sdk_assignSectionSubject,
  getSectionSubject as sdk_getSectionSubject,
  updateSectionSubject as sdk_updateSectionSubject,
  deleteSectionSubject as sdk_deleteSectionSubject,
  batchUpdateSectionSubjects as sdk_batchUpdateSectionSubjects,
  copyPeriodSectionSubjects as sdk_copyPeriodSectionSubjects,
  listSectionSubjects as sdk_listSectionSubjects,
  createRoom as sdk_createRoom,
  listRooms as sdk_listRooms,
  getRoom as sdk_getRoom,
  updateRoom as sdk_updateRoom,
  deleteRoom as sdk_deleteRoom,
  createTimeSlot as sdk_createTimeSlot,
  batchCreateTimeSlots as sdk_batchCreateTimeSlots,
  listTimeSlots as sdk_listTimeSlots,
  getTimeSlot as sdk_getTimeSlot,
  updateTimeSlot as sdk_updateTimeSlot,
  deleteTimeSlot as sdk_deleteTimeSlot,
  scheduleLesson as sdk_scheduleLesson,
  updateLesson as sdk_updateLesson,
  bulkScheduleLessons as sdk_bulkScheduleLessons,
  deleteLesson as sdk_deleteLesson,
  listLessons as sdk_listLessons,
  createScheme as sdk_createScheme,
  updateScheme as sdk_updateScheme,
  deleteScheme as sdk_deleteScheme,
  listSchemes as sdk_listSchemes,
  getScheme as sdk_getScheme,
  recordGrade as sdk_recordGrade,
  batchRecordGrades as sdk_batchRecordGrades,
  bulkRecordGrades as sdk_bulkRecordGrades,
  previewSecretGradeImportFile as sdk_previewSecretGradeImportFile,
  batchRecordSecretGrades as sdk_batchRecordSecretGrades,
  getGradeImport as sdk_getGradeImport,
  commitGradeImport as sdk_commitGradeImport,
  approveSecretGradeImport as sdk_approveSecretGradeImport,
  deleteGrade as sdk_deleteGrade,
  listGrades as sdk_listGrades,
  calculateGrades as sdk_calculateGrades,
  calculateGpa as sdk_calculateGpa,
  calculateRankings as sdk_calculateRankings,
  markAttendance as sdk_markAttendance,
  batchMarkAttendance as sdk_batchMarkAttendance,
  deleteAttendance as sdk_deleteAttendance,
  listAttendance as sdk_listAttendance,
  listStudentAttendance as sdk_listStudentAttendance,
  recordBehavior as sdk_recordBehavior,
  deleteBehavior as sdk_deleteBehavior,
  listStudentBehavior as sdk_listStudentBehavior,
  listAllBehavior as sdk_listAllBehavior,
  evaluateCohort as sdk_evaluateCohort,
  promoteCohort as sdk_promoteCohort,
  listJobs as sdk_listJobs,
  getJob as sdk_getJob,
  retryTargetFeeAssessment as sdk_retryTargetFeeAssessment,
  submitOverride as sdk_submitOverride,
  approveOverride as sdk_approveOverride,
  rejectOverride as sdk_rejectOverride,
  listOverrides as sdk_listOverrides,
  getOverride as sdk_getOverride,
  createSession as sdk_createSession,
  listSessions2 as sdk_listSessions2,
  getSession2 as sdk_getSession2,
  updateSession as sdk_updateSession,
  deleteSession as sdk_deleteSession,
  lockSeating as sdk_lockSeating,
  lockSecrets as sdk_lockSecrets,
  getReconciliation as sdk_getReconciliation,
  approveSessionGrades as sdk_approveSessionGrades,
  scheduleExam as sdk_scheduleExam,
  scheduleExamsBulk as sdk_scheduleExamsBulk,
  listSchedules as sdk_listSchedules,
  deleteSchedule as sdk_deleteSchedule,
  previewSeating as sdk_previewSeating,
  listSeating as sdk_listSeating,
  generateSeating as sdk_generateSeating,
  deleteSeating as sdk_deleteSeating,
  previewSecrets as sdk_previewSecrets,
  listSecrets as sdk_listSecrets,
  generateSecrets as sdk_generateSecrets,
  markSecretsDelivered as sdk_markSecretsDelivered,
  listCommittees as sdk_listCommittees,
  createCommittee as sdk_createCommittee,
  deleteCommittee as sdk_deleteCommittee,
  previewCommitteeDistribution as sdk_previewCommitteeDistribution,
  distributeCommittees as sdk_distributeCommittees,
  listAttendance2 as sdk_listExamAttendance,
  recordAttendance as sdk_recordExamAttendance,
  listCustody as sdk_listExamCustody,
  recordCustody as sdk_recordExamCustody,
  assignProctor as sdk_assignProctor,
  listProctors as sdk_listProctors,
  deleteProctor as sdk_deleteProctor,
  getSettings as sdk_getSettings,
  updateSettings as sdk_updateSettings,
} from "@orbis/sdk";
import type {
  DocForgeDataSourceSchema,
  EntityProfile,
  StudentPeriodReportCard,
} from "../entity-profile.types";
import type {
  OrganizationSettingsDto,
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
  RoomDto,
  TimeSlotDto,
  ScheduledLessonDto,
  CreateRoomRequest,
  UpdateRoomRequest,
  CreateTimeSlotRequest,
  BatchCreateTimeSlotsRequest,
  UpdateTimeSlotRequest,
  ScheduleLessonRequest,
  BulkScheduleLessonsRequest,
  ExamProblem,
  ExamSolveStatusDto,
  TimetableProblem,
  TimetableSolveStatusDto,
  SolverSidecarStatusDto,
  SolverSetupStatusDto,
  AssessmentSchemeDto,
  GradeDto,
  SecretGradeImportFileRequest,
  SecretGradeBatchRequest,
  SecretGradeBatchReceiptDto,
  GradeImportDto,
  GradeImportCommitDto,
  AttendanceDto,
  BehaviorRecordDto,
  CumulativeGpaRecordDto,
  CalculationResultDto,
  CalculationEngineSettings,
  CalculationPlan,
  CalculationOutcomePolicy,
  RankingScope,
  TiePolicy,
  CreateSchemeRequest,
  UpdateSchemeRequest,
  RecordGradeRequest,
  BatchRecordGradesRequest,
  BatchRecordGradesResponseDto,
  MarkAttendanceRequest,
  BatchMarkAttendanceRequest,
  BatchMarkAttendanceResponseDto,
  RecordBehaviorRequest,
  CalculateGradesRequest,
  CalculateGpaRequest,
  CalculateRankingsRequest,
  RankingItemDto,
  StudentTermReportCard,
  StudentAnnualReportCard,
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
  CreateExamSessionRequest,
  UpdateExamSessionRequest,
  GenerateSeatingRequest,
  GenerateSecretsRequest,
  ScheduleExamRequest,
  ScheduleExamsBulkRequest,
  CreateCommitteeRequest,
  DistributeCommitteesRequest,
  RecordExamAttendanceRequest,
  RecordCustodyLogRequest,
  ApproveGradesRequest,
  AssignProctorRequest,
  PaginatedList,
  OverrideRequestListParams,
  PrerequisiteCheckResultDto,
  OverrideRequestDto,
  SubmitOverrideRequestInput,
  ApproveOverrideInput,
  RejectOverrideInput,
  progressionJobDto,
  PromoteCohortInput,
  StudentCertificateReportCard,
  SecretGradeEntryDto,
  AcademicIntelligenceDto,
} from "../types";

export function createAcademicsApi(transport: ApiTransport) {
  const api = {
    // ── Calendar ────────────────────────────────────────────────
    async createacademicCalendar(
      req: CreateYearRequest,
    ): Promise<AcademicCalendarDto> {
      return transport.call(
        sdk_createYear({ client: transport.client, body: req }),
      );
    },

    async updateacademicCalendar(
      id: string,
      req: UpdateYearRequest,
    ): Promise<AcademicCalendarDto> {
      return transport.call(
        sdk_updateYear({ client: transport.client, path: { id }, body: req }),
      );
    },

    async listacademicCalendars(): Promise<AcademicCalendarDto[]> {
      return transport.call(sdk_listYears({ client: transport.client })) ?? [];
    },

    async getAcademicContext(): Promise<AcademicContextResponse> {
      return transport.call(
        sdk_getCurrentContext({ client: transport.client }),
      );
    },

    async getacademicCalendar(id: string): Promise<AcademicCalendarDto> {
      return transport.call(
        sdk_getYear({ client: transport.client, path: { id } }),
      );
    },

    async activateacademicCalendar(id: string): Promise<AcademicCalendarDto> {
      return transport.call(
        sdk_activateYear({ client: transport.client, path: { id } }),
      );
    },

    async closeacademicCalendar(id: string): Promise<AcademicCalendarDto> {
      return transport.call(
        sdk_closeYearHandler({ client: transport.client, path: { id } }),
      );
    },

    async archiveacademicCalendar(id: string): Promise<AcademicCalendarDto> {
      return transport.call(
        sdk_archiveYearHandler({ client: transport.client, path: { id } }),
      );
    },

    async deleteacademicCalendar(id: string): Promise<boolean> {
      return transport.call<boolean>(
        transport.client.delete<boolean>({
          url: `/api/v1/academic-years/${encodeURIComponent(id)}`,
        }),
      );
    },

    async createAcademicPeriod(
      req: CreatePeriodRequest,
    ): Promise<AcademicPeriodDto> {
      return transport.call(
        sdk_createPeriod({ client: transport.client, body: req }),
      );
    },

    async updateAcademicPeriod(
      id: string,
      req: UpdatePeriodRequest,
    ): Promise<AcademicPeriodDto> {
      return transport.call(
        sdk_updatePeriod({ client: transport.client, path: { id }, body: req }),
      );
    },

    async deleteAcademicPeriod(id: string): Promise<boolean> {
      return transport.call(
        sdk_deletePeriodHandler({ client: transport.client, path: { id } }),
      );
    },

    async listAcademicPeriods(): Promise<AcademicPeriodDto[]> {
      return (
        transport.call(sdk_listPeriods({ client: transport.client })) ?? []
      );
    },

    async getAcademicPeriod(id: string): Promise<AcademicPeriodDto> {
      return transport.call(
        sdk_getPeriod({ client: transport.client, path: { id } }),
      );
    },

    async lockAcademicPeriod(id: string): Promise<AcademicPeriodDto> {
      return transport.call(
        sdk_lockPeriod({ client: transport.client, path: { id } }),
      );
    },

    async unlockAcademicPeriod(id: string): Promise<AcademicPeriodDto> {
      return transport.call(
        sdk_unlockPeriod({ client: transport.client, path: { id } }),
      );
    },

    async closeAcademicPeriod(id: string): Promise<AcademicPeriodDto> {
      return transport.call(
        sdk_closePeriod({ client: transport.client, path: { id } }),
      );
    },

    postPeriodAction(path: string, body?: unknown): Promise<AcademicPeriodDto> {
      return transport.call<AcademicPeriodDto>(
        transport.client.post<{ 200: AcademicPeriodDto }>({
          url: path,
          ...(body !== undefined
            ? {
                body: JSON.stringify(body),
                headers: { "Content-Type": "application/json" },
              }
            : {}),
        }),
      );
    },

    async openGradeEntryWindow(id: string): Promise<AcademicPeriodDto> {
      return api.postPeriodAction(
        `/api/v1/academic-periods/${id}/grade-entry/open`,
      );
    },

    async closeGradeEntryWindow(id: string): Promise<AcademicPeriodDto> {
      return api.postPeriodAction(
        `/api/v1/academic-periods/${id}/grade-entry/close`,
      );
    },

    async openEnrollmentWindow(id: string): Promise<AcademicPeriodDto> {
      return api.postPeriodAction(
        `/api/v1/academic-periods/${id}/enrollment/open`,
      );
    },

    async closeEnrollmentWindow(id: string): Promise<AcademicPeriodDto> {
      return api.postPeriodAction(
        `/api/v1/academic-periods/${id}/enrollment/close`,
      );
    },

    async transitionAcademicPeriodState(
      id: string,
      state: string,
    ): Promise<AcademicPeriodDto> {
      return api.postPeriodAction(`/api/v1/academic-periods/${id}/transition`, {
        state,
      });
    },

    async listPeriodTypes(): Promise<PeriodTypeDto[]> {
      return (
        transport.call(sdk_listPeriodTypes({ client: transport.client })) ?? []
      );
    },

    async listOfficialCalendarTemplates(): Promise<
      OfficialCalendarTemplateDto[]
    > {
      return (
        transport.call<OfficialCalendarTemplateDto[]>(
          transport.client.get<OfficialCalendarTemplateDto[]>({
            url: "/api/v1/official-calendar-templates",
          }),
        ) ?? []
      );
    },

    async applyCalendarTemplate(
      yearId: string,
      req: ApplyCalendarTemplateRequest,
    ): Promise<AcademicPeriodDto[]> {
      return (
        transport.call<AcademicPeriodDto[]>(
          transport.client.post<AcademicPeriodDto[]>({
            url: `/api/v1/academic-years/${encodeURIComponent(yearId)}/apply-template`,
            body: JSON.stringify(req),
            headers: { "Content-Type": "application/json" },
          }),
        ) ?? []
      );
    },

    async getOnboardingDefaults(orgId?: string): Promise<CalendarDefaultsDto> {
      return transport.call<CalendarDefaultsDto>(
        transport.client.get<CalendarDefaultsDto>({
          url: "/api/v1/onboarding/defaults",
          query: orgId ? { org_id: orgId } : undefined,
        }),
      );
    },

    // ── Academic ────────────────────────────────────────────────
    async createSubject(req: CreateSubjectRequest): Promise<SubjectDto> {
      return transport.call(
        sdk_createSubject({ client: transport.client, body: req }),
      );
    },

    async updateSubject(
      id: string,
      req: UpdateSubjectRequest,
    ): Promise<SubjectDto> {
      return transport.call(
        sdk_updateSubject({
          client: transport.client,
          path: { id },
          body: req,
        }),
      );
    },

    async listSections(orgId?: string): Promise<SectionDto[]> {
      const res = await transport.call(
        sdk_listSections({ client: transport.client }),
      );
      return res ?? [];
    },

    async getAcademicIntelligence(params?: {
      period_id?: string;
      section_id?: string;
    }): Promise<AcademicIntelligenceDto> {
      const res = await transport.call(
        transport.client.get<{ 200: AcademicIntelligenceDto }>({
          url: "/api/v1/academics/intelligence",
          query: params,
        }) as unknown as Promise<{
          data?: AcademicIntelligenceDto;
          error?: unknown;
        }>,
      );
      return (
        res ?? {
          period_id: params?.period_id ?? null,
          section_id: params?.section_id ?? null,
          passing_threshold: 50,
          excellence_threshold: 85,
          graded_records_count: 0,
          graded_students_count: 0,
          average_score: null,
          pass_rate: null,
          excellence_rate: null,
          at_risk_students_count: 0,
          grade_distribution: {
            a_plus: 0,
            a: 0,
            b_plus: 0,
            b: 0,
            c_plus: 0,
            c: 0,
            d_plus: 0,
            d: 0,
            f: 0,
          },
          gender_distribution: {
            male: 0,
            female: 0,
            other: 0,
          },
          attendance_records_count: 0,
          attendance_rate: null,
          attendance_trend: [],
          behavior_records_count: 0,
          behavior_positive_count: 0,
          behavior_negative_count: 0,
          behavior_health_rate: null,
          behavior_net_points: 0,
        }
      );
    },

    async getSectionsSummary(periodId?: string): Promise<SectionsSummaryDto> {
      const res = await transport.call(
        sdk_getSectionsSummary({
          client: transport.client,
          query: periodId ? { period_id: periodId } : undefined,
        }),
      );
      return (
        res ?? {
          period_id: periodId ?? null,
          total_sections: 0,
          total_enrolled_students: 0,
          average_section_size: 0,
          total_capacity: 0,
          branch_capacity: 0,
          effective_capacity: 0,
          occupancy_rate: 0,
          total_subjects: 0,
          total_rooms: 0,
          rooms_capacity: 0,
          items: [],
        }
      );
    },

    async getSection(id: string): Promise<SectionDto> {
      const res = await transport.call(
        sdk_getSection({ client: transport.client, path: { id } }),
      );
      return res as SectionDto;
    },

    async createSection(req: CreateSectionRequest): Promise<SectionDto> {
      return transport.call(
        sdk_createSection({ client: transport.client, body: req }),
      );
    },

    async updateSection(
      id: string,
      req: UpdateSectionRequest,
    ): Promise<SectionDto> {
      return transport.call(
        sdk_updateSection({
          client: transport.client,
          path: { id },
          body: req,
        }),
      );
    },

    async deleteSection(id: string): Promise<void> {
      await transport.call(
        sdk_deleteSection({ client: transport.client, path: { id } }),
      );
    },

    async restoreSection(id: string): Promise<SectionDto> {
      return transport.fetchApi<SectionDto>(
        `/api/v1/sections/${encodeURIComponent(id)}/restore`,
        {
          method: "POST",
        },
      );
    },

    async listTrashSections(): Promise<SectionDto[]> {
      return transport.fetchApi<SectionDto[]>("/api/v1/sections/trash");
    },

    async listSubjects(): Promise<SubjectDto[]> {
      return (
        transport.call(sdk_listSubjects({ client: transport.client })) ?? []
      );
    },

    async getSubject(id: string): Promise<SubjectDto> {
      return transport.call(
        sdk_getSubject({ client: transport.client, path: { id } }),
      );
    },

    async assignSectionSubject(
      req: AssignSectionSubjectRequest,
    ): Promise<SectionSubjectDto> {
      return transport.call(
        sdk_assignSectionSubject({ client: transport.client, body: req }),
      );
    },

    async getSectionSubject(id: string): Promise<SectionSubjectDto> {
      return transport.call(
        sdk_getSectionSubject({ client: transport.client, path: { id } }),
      );
    },

    async updateSectionSubject(
      id: string,
      req: UpdateSectionSubjectRequest,
    ): Promise<SectionSubjectDto> {
      return transport.call(
        sdk_updateSectionSubject({
          client: transport.client,
          path: { id },
          body: req,
        }),
      );
    },

    async deleteSectionSubject(id: string): Promise<void> {
      await transport.call(
        sdk_deleteSectionSubject({
          client: transport.client,
          path: { id },
        }),
      );
    },

    async batchUpdateSectionSubjects(
      req: BatchUpdateSectionSubjectsRequest,
    ): Promise<SectionSubjectDto[]> {
      return (
        transport.call(
          sdk_batchUpdateSectionSubjects({
            client: transport.client,
            body: req,
          }),
        ) ?? []
      );
    },

    async copyPeriodSectionSubjects(
      req: CopyPeriodSectionSubjectsRequest,
    ): Promise<CopyPeriodSectionSubjectsResponse> {
      return transport.call(
        sdk_copyPeriodSectionSubjects({
          client: transport.client,
          body: req,
        }),
      );
    },

    async listSectionSubjects(
      sectionId?: string,
      periodId?: string,
    ): Promise<SectionSubjectDto[]> {
      return (
        transport.call(
          sdk_listSectionSubjects({
            client: transport.client,
            query: {
              section_id: sectionId || undefined,
              period_id: periodId || undefined,
            },
          }),
        ) ?? []
      );
    },

    async checkPrerequisites(
      _studentId: string,
      _subjectId: string,
    ): Promise<PrerequisiteCheckResultDto[]> {
      return [];
    },

    // ── Scheduling ──────────────────────────────────────────────
    async createRoom(req: CreateRoomRequest): Promise<RoomDto> {
      return transport.call(
        sdk_createRoom({ client: transport.client, body: req }),
      );
    },

    async listRooms(): Promise<RoomDto[]> {
      return transport.call(sdk_listRooms({ client: transport.client })) ?? [];
    },

    async getRoom(id: string): Promise<RoomDto> {
      return transport.call(
        sdk_getRoom({ client: transport.client, path: { id } }),
      );
    },

    async updateRoom(id: string, req: UpdateRoomRequest): Promise<RoomDto> {
      return transport.call(
        sdk_updateRoom({ client: transport.client, path: { id }, body: req }),
      );
    },

    async deleteRoom(id: string): Promise<void> {
      await transport.call(
        sdk_deleteRoom({ client: transport.client, path: { id } }),
      );
    },

    async createTimeSlot(req: CreateTimeSlotRequest): Promise<TimeSlotDto> {
      return transport.call(
        sdk_createTimeSlot({ client: transport.client, body: req }),
      );
    },

    async batchCreateTimeSlots(
      req: BatchCreateTimeSlotsRequest,
    ): Promise<TimeSlotDto[]> {
      return (
        transport.call(
          sdk_batchCreateTimeSlots({ client: transport.client, body: req }),
        ) ?? []
      );
    },

    async listTimeSlots(periodId?: string): Promise<TimeSlotDto[]> {
      return (
        transport.call(
          sdk_listTimeSlots({
            client: transport.client,
            query: { period_id: periodId } as any,
          }),
        ) ?? []
      );
    },

    async getTimeSlot(id: string): Promise<TimeSlotDto> {
      return transport.call(
        sdk_getTimeSlot({ client: transport.client, path: { id } }),
      );
    },

    async updateTimeSlot(
      id: string,
      req: UpdateTimeSlotRequest,
    ): Promise<TimeSlotDto> {
      return transport.call(
        sdk_updateTimeSlot({
          client: transport.client,
          path: { id },
          body: req,
        }),
      );
    },

    async deleteTimeSlot(id: string): Promise<void> {
      await transport.call(
        sdk_deleteTimeSlot({ client: transport.client, path: { id } }),
      );
    },

    async scheduleLesson(
      req: ScheduleLessonRequest,
    ): Promise<ScheduledLessonDto> {
      return transport.call(
        sdk_scheduleLesson({ client: transport.client, body: req }),
      );
    },

    async updateScheduledLesson(
      id: string,
      req: ScheduleLessonRequest,
    ): Promise<ScheduledLessonDto> {
      return transport.call(
        sdk_updateLesson({ client: transport.client, path: { id }, body: req }),
      );
    },

    async bulkScheduleLessons(
      req: BulkScheduleLessonsRequest,
    ): Promise<ScheduledLessonDto[]> {
      return (
        transport.call(
          sdk_bulkScheduleLessons({ client: transport.client, body: req }),
        ) ?? []
      );
    },

    async deleteScheduledLesson(id: string): Promise<void> {
      await transport.call(
        sdk_deleteLesson({ client: transport.client, path: { id } }),
      );
    },

    async listScheduledLessons(
      filterOrPeriodId?:
        | string
        | {
            SectionSubjectId?: string;
            periodId?: string;
            sectionId?: string;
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
      const sectionId =
        typeof filterOrPeriodId === "object"
          ? filterOrPeriodId.sectionId
          : undefined;
      const teacherId =
        typeof filterOrPeriodId === "object"
          ? filterOrPeriodId.teacherId
          : undefined;
      return (
        transport.call(
          sdk_listLessons({
            client: transport.client,
            query: {
              period_id: periodId,
              section_subject_id: csId,
              class_id: sectionId,
              teacher_id: teacherId,
            } as any,
          }),
        ) ?? []
      );
    },

    async submitTimetable(problem: TimetableProblem): Promise<void> {
      if (isDesktopApp && transport.mode === "ipc") {
        await transport.invokeDesktop<void>("solver_submit_timetable", {
          problem,
        });
        return;
      }
      throw new Error(
        "The timetable solver is only available in local desktop mode.",
      );
    },

    async getTimetableSolveStatus(
      jobId: string,
    ): Promise<TimetableSolveStatusDto> {
      if (isDesktopApp && transport.mode === "ipc") {
        return transport.invokeDesktop<TimetableSolveStatusDto>(
          "solver_get_timetable_status",
          { jobId },
        );
      }
      throw new Error(
        "The timetable solver is only available in local desktop mode.",
      );
    },

    async submitExam(problem: ExamProblem): Promise<void> {
      if (isDesktopApp && transport.mode === "ipc") {
        await transport.invokeDesktop<void>("solver_submit_exam", {
          problem,
        });
        return;
      }
      throw new Error(
        "The exam solver is only available in local desktop mode.",
      );
    },

    async getExamSolveStatus(jobId: string): Promise<ExamSolveStatusDto> {
      if (isDesktopApp && transport.mode === "ipc") {
        return transport.invokeDesktop<ExamSolveStatusDto>(
          "solver_get_exam_status",
          { jobId },
        );
      }
      throw new Error(
        "The exam solver is only available in local desktop mode.",
      );
    },

    // ── Assessment ──────────────────────────────────────────────
    async createAssessmentScheme(
      req: CreateSchemeRequest,
    ): Promise<AssessmentSchemeDto> {
      return transport.call(
        sdk_createScheme({ client: transport.client, body: req }),
      );
    },

    async updateAssessmentScheme(
      id: string,
      req: UpdateSchemeRequest,
    ): Promise<AssessmentSchemeDto> {
      return transport.call(
        sdk_updateScheme({ client: transport.client, path: { id }, body: req }),
      );
    },

    async deleteAssessmentScheme(id: string): Promise<void> {
      await transport.call(
        sdk_deleteScheme({ client: transport.client, path: { id } }),
      );
    },

    async listAssessmentSchemes(): Promise<AssessmentSchemeDto[]> {
      return (
        transport.call(sdk_listSchemes({ client: transport.client })) ?? []
      );
    },

    async getAssessmentScheme(id: string): Promise<AssessmentSchemeDto> {
      return transport.call(
        sdk_getScheme({ client: transport.client, path: { id } }),
      );
    },

    async recordGrade(req: RecordGradeRequest): Promise<GradeDto> {
      const result = await transport.call(
        sdk_recordGrade({ client: transport.client, body: req }),
      );
      realtimeSync.emitLocal("assessment", "/api/v1/grades");
      return result;
    },

    async batchRecordGrades(
      req: BatchRecordGradesRequest,
    ): Promise<BatchRecordGradesResponseDto> {
      const result = await transport.call(
        sdk_batchRecordGrades({ client: transport.client, body: req }),
      );
      realtimeSync.emitLocal("assessment", "/api/v1/grades");
      return result;
    },

    async bulkRecordGrades(req: BatchRecordGradesRequest) {
      const result = await transport.call(
        sdk_bulkRecordGrades({ client: transport.client, body: req }),
      );
      realtimeSync.emitLocal("assessment", "/api/v1/grades");
      return result;
    },

    async previewSecretGradeImportFile(
      scheduleId: string,
      req: SecretGradeImportFileRequest,
    ): Promise<GradeImportDto> {
      return transport.call(
        sdk_previewSecretGradeImportFile({
          client: transport.client,
          path: { schedule_id: scheduleId },
          body: req,
        }),
      );
    },

    async listSecretGrades(
      scheduleId: string,
      componentCode?: string,
    ): Promise<SecretGradeEntryDto[]> {
      const params = componentCode?.trim()
        ? `?component_code=${encodeURIComponent(componentCode.trim())}`
        : "";
      return transport.requestJson<SecretGradeEntryDto[]>(
        "GET",
        `/api/v1/exams/schedules/${encodeURIComponent(scheduleId)}/secret-grades${params}`,
      );
    },

    async batchRecordSecretGrades(
      scheduleId: string,
      req: SecretGradeBatchRequest,
    ): Promise<SecretGradeBatchReceiptDto> {
      const result = await transport.call(
        sdk_batchRecordSecretGrades({
          client: transport.client,
          path: { schedule_id: scheduleId },
          body: req,
        }),
      );
      realtimeSync.emitLocal("assessment", "/api/v1/grades");
      return result;
    },

    async getGradeImport(id: string): Promise<GradeImportDto> {
      return transport.call(
        sdk_getGradeImport({ client: transport.client, path: { id } }),
      );
    },

    async commitGradeImport(id: string): Promise<GradeImportCommitDto> {
      const result = await transport.call(
        sdk_commitGradeImport({ client: transport.client, path: { id } }),
      );
      realtimeSync.emitLocal("assessment", "/api/v1/grades");
      return result;
    },

    async approveSecretGradeImport(id: string): Promise<GradeImportDto> {
      return transport.call(
        sdk_approveSecretGradeImport({
          client: transport.client,
          path: { id },
        }),
      );
    },

    async deleteGrade(id: string): Promise<void> {
      await transport.call(
        sdk_deleteGrade({ client: transport.client, path: { id } }),
      );
      realtimeSync.emitLocal("assessment", "/api/v1/grades");
    },

    async listGrades(filter?: {
      studentId?: string;
      SectionSubjectId?: string;
    }): Promise<GradeDto[]> {
      return (
        transport.call(
          sdk_listGrades({
            client: transport.client,
            query: {
              student_id: filter?.studentId,
              section_subject_id: filter?.SectionSubjectId,
            } as any,
          }),
        ) ?? []
      );
    },

    async calculateGrades(
      req: CalculateGradesRequest,
    ): Promise<CalculationResultDto> {
      return transport.call(
        sdk_calculateGrades({ client: transport.client, body: req }),
      );
    },

    async calculateGpa(
      req: CalculateGpaRequest,
    ): Promise<CumulativeGpaRecordDto> {
      return transport.call(
        sdk_calculateGpa({ client: transport.client, body: req }),
      );
    },

    async calculateRankings(
      req: CalculateRankingsRequest,
    ): Promise<RankingItemDto[]> {
      return (
        transport.call(
          sdk_calculateRankings({ client: transport.client, body: req }),
        ) ?? []
      );
    },

    async getCalculationEngineSettings(): Promise<CalculationEngineSettings> {
      const settings = await transport.call(
        sdk_getSettings({ client: transport.client }),
      );
      const academic = settings.academic as
        | (NonNullable<OrganizationSettingsDto["academic"]> & {
            outcome_policy?: CalculationOutcomePolicy | null;
          })
        | undefined;
      return {
        outcome_policy: academic?.outcome_policy ?? null,
        ranking_enabled: academic?.ranking_enabled ?? true,
        ranking_scope: (academic?.ranking_scope as RankingScope) ?? "class",
        tie_policy:
          (academic?.tie_policy as TiePolicy) ?? "standard_competition",
        max_displayed_rank: academic?.max_displayed_rank ?? null,
      };
    },

    async updateCalculationEngineSettings(
      engineSettings: CalculationEngineSettings,
    ): Promise<CalculationEngineSettings> {
      const current = await transport.call(
        sdk_getSettings({ client: transport.client }),
      );
      const academic = current.academic ?? {
        default_grading_system: "percentage",
      };
      const outcomePolicy = engineSettings.outcome_policy;
      const academicWithEngine = {
        ...academic,
        outcome_policy: outcomePolicy
          ? {
              ...outcomePolicy,
              pass_at_or_above:
                outcomePolicy.pass_at_or_above == null
                  ? null
                  : String(outcomePolicy.pass_at_or_above),
              honors_at_or_above:
                outcomePolicy.honors_at_or_above == null
                  ? null
                  : String(outcomePolicy.honors_at_or_above),
              grade_bands: outcomePolicy.grade_bands.map((band) => ({
                ...band,
                minimum_score: String(band.minimum_score),
              })),
            }
          : null,
        ranking_enabled: engineSettings.ranking_enabled,
        ranking_scope: engineSettings.ranking_scope,
        tie_policy: engineSettings.tie_policy,
        max_displayed_rank: engineSettings.max_displayed_rank,
      };
      const updated = await transport.call(
        sdk_updateSettings({
          client: transport.client,
          body: {
            ...current,
            academic: academicWithEngine,
          } as any,
        }),
      );
      const updatedAcademic = updated.academic as
        | (NonNullable<OrganizationSettingsDto["academic"]> & {
            outcome_policy?: CalculationOutcomePolicy | null;
          })
        | undefined;
      return {
        outcome_policy: updatedAcademic?.outcome_policy ?? null,
        ranking_enabled: updatedAcademic?.ranking_enabled ?? true,
        ranking_scope:
          (updatedAcademic?.ranking_scope as RankingScope) ?? "class",
        tie_policy:
          (updatedAcademic?.tie_policy as TiePolicy) ?? "standard_competition",
        max_displayed_rank: updatedAcademic?.max_displayed_rank ?? null,
      };
    },

    async getStudentTermResults(
      studentId: string,
      periodId: string,
      sectionId?: string,
    ): Promise<StudentTermReportCard> {
      const params = new URLSearchParams({ period_id: periodId });
      if (sectionId) {
        params.append("class_id", sectionId);
        params.append("section_id", sectionId);
      }
      const url = `${transport.baseUrl}/api/v1/students/${studentId}/term-results?${params.toString()}`;
      const res = await transport.transportFetch(url, {
        headers: transport.token
          ? {
              Authorization: `Bearer ${transport.token}`,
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
    },

    async getStudentAnnualResults(
      studentId: string,
      yearId: string,
      sectionId?: string,
    ): Promise<StudentAnnualReportCard> {
      const params = new URLSearchParams({ year_id: yearId });
      if (sectionId) {
        params.append("class_id", sectionId);
        params.append("section_id", sectionId);
      }
      const url = `${transport.baseUrl}/api/v1/students/${studentId}/annual-results?${params.toString()}`;
      const res = await transport.transportFetch(url, {
        headers: transport.token
          ? {
              Authorization: `Bearer ${transport.token}`,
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
    },

    async listEntityProfilePresets(): Promise<EntityProfile[]> {
      const url = `${transport.baseUrl}/api/v1/entity-profile/presets`;
      const res = await transport.transportFetch(url, {
        headers: transport.token
          ? {
              Authorization: `Bearer ${transport.token}`,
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
    },

    async listDocForgeSchemas(): Promise<DocForgeDataSourceSchema[]> {
      const url = `${transport.baseUrl}/api/v1/reports/schemas`;
      const res = await transport.transportFetch(url, {
        headers: transport.token
          ? {
              Authorization: `Bearer ${transport.token}`,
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
    },

    async getClassPeriodResults(
      sectionId: string,
      periodId: string,
    ): Promise<StudentPeriodReportCard[]> {
      const params = new URLSearchParams({ period_id: periodId });
      const url = `${transport.baseUrl}/api/v1/classes/${sectionId}/period-results?${params.toString()}`;
      const res = await transport.transportFetch(url, {
        headers: transport.token
          ? {
              Authorization: `Bearer ${transport.token}`,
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
    },

    async getClassTermResults(
      sectionId: string,
      periodId: string,
    ): Promise<StudentTermReportCard[]> {
      const params = new URLSearchParams({ period_id: periodId });
      const url = `${transport.baseUrl}/api/v1/classes/${sectionId}/term-results?${params.toString()}`;
      const res = await transport.transportFetch(url, {
        headers: transport.token
          ? {
              Authorization: `Bearer ${transport.token}`,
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
    },

    async getClassAnnualResults(
      sectionId: string,
      yearId: string,
    ): Promise<StudentAnnualReportCard[]> {
      const params = new URLSearchParams({ year_id: yearId });
      const url = `${transport.baseUrl}/api/v1/classes/${sectionId}/annual-results?${params.toString()}`;
      const res = await transport.transportFetch(url, {
        headers: transport.token
          ? {
              Authorization: `Bearer ${transport.token}`,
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
    },

    async getStudentCertificateResults(
      studentId: string,
      calendarId: string,
      certificateType: string,
      sectionId?: string,
    ): Promise<StudentCertificateReportCard> {
      const params = new URLSearchParams({
        calendar_id: calendarId,
        certificate_type: certificateType,
      });
      if (sectionId) {
        params.append("section_id", sectionId);
      }
      const url = `${transport.baseUrl}/api/v1/students/${studentId}/certificate-results?${params.toString()}`;
      const res = await transport.transportFetch(url, {
        headers: transport.token
          ? {
              Authorization: `Bearer ${transport.token}`,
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
    },

    async markAttendance(req: MarkAttendanceRequest): Promise<AttendanceDto> {
      return transport.call(
        sdk_markAttendance({ client: transport.client, body: req }),
      );
    },

    async batchMarkAttendance(
      req: BatchMarkAttendanceRequest,
    ): Promise<BatchMarkAttendanceResponseDto> {
      return transport.call(
        sdk_batchMarkAttendance({ client: transport.client, body: req }),
      );
    },

    async deleteAttendance(id: string): Promise<void> {
      await transport.call(
        sdk_deleteAttendance({ client: transport.client, path: { id } }),
      );
    },

    async listAttendance(
      sectionId: string,
      date: string,
    ): Promise<AttendanceDto[]> {
      return (
        transport.call(
          sdk_listAttendance({
            client: transport.client,
            query: { section_id: sectionId, date } as any,
          }),
        ) ?? []
      );
    },

    async listStudentAttendance(studentId: string): Promise<AttendanceDto[]> {
      return (
        transport.call(
          sdk_listStudentAttendance({
            client: transport.client,
            path: { id: studentId },
          }),
        ) ?? []
      );
    },

    async recordBehavior(
      req: RecordBehaviorRequest,
    ): Promise<BehaviorRecordDto> {
      return transport.call(
        sdk_recordBehavior({ client: transport.client, body: req }),
      );
    },

    async deleteBehavior(id: string): Promise<void> {
      await transport.call(
        sdk_deleteBehavior({ client: transport.client, path: { id } }),
      );
    },

    async listStudentBehaviorRecords(
      studentId: string,
    ): Promise<BehaviorRecordDto[]> {
      return (
        transport.call(
          sdk_listStudentBehavior({
            client: transport.client,
            path: { id: studentId },
          }),
        ) ?? []
      );
    },

    async listAllBehavior(): Promise<BehaviorRecordDto[]> {
      return (
        transport.call(sdk_listAllBehavior({ client: transport.client })) ?? []
      );
    },

    // ── Student Cohort Progression ──────────────────────────────
    async evaluateCohort(
      sourcePeriodId: string,
      targetPeriodId?: string,
    ): Promise<import("../types").StudentProgressionItemDto[]> {
      return (
        transport.call(
          sdk_evaluateCohort({
            client: transport.client,
            body: {
              source_period_id: sourcePeriodId,
              ...(targetPeriodId ? { target_period_id: targetPeriodId } : {}),
            } as any,
          }),
        ) ?? []
      );
    },

    async promoteCohort(req: PromoteCohortInput): Promise<progressionJobDto> {
      return transport.call(
        sdk_promoteCohort({ client: transport.client, body: req as any }),
      );
    },

    async listprogressionJobs(): Promise<progressionJobDto[]> {
      return transport.call(sdk_listJobs({ client: transport.client })) ?? [];
    },

    async getprogressionJob(id: string): Promise<progressionJobDto> {
      return transport.call(
        sdk_getJob({ client: transport.client, path: { id } }),
      );
    },

    async getprogressionJobDetails(
      id: string,
    ): Promise<import("../types").ProgressionDetailDto[]> {
      return (
        transport.call(
          transport.client.get({
            url: "/api/v1/progression/jobs/{id}/details",
            path: { id },
          }) as any,
        ) ?? []
      );
    },

    async retryTargetFeeAssessment(
      id: string,
    ): Promise<import("../types").ProgressionFeeAssessmentSummaryDto> {
      return transport.call(
        sdk_retryTargetFeeAssessment({
          client: transport.client,
          path: { id },
        }),
      );
    },

    async rollbackprogressionJob(id: string): Promise<progressionJobDto> {
      return transport.call(
        transport.client.post({
          url: "/api/v1/progression/jobs/{id}/rollback",
          path: { id },
        }) as any,
      );
    },

    // ── Workflow & Academic Overrides ───────────────────────────
    async submitOverride(
      req: SubmitOverrideRequestInput,
    ): Promise<OverrideRequestDto> {
      return transport.call(
        sdk_submitOverride({ client: transport.client, body: req }),
      );
    },

    async approveOverride(
      req: ApproveOverrideInput,
    ): Promise<OverrideRequestDto> {
      return transport.call(
        sdk_approveOverride({
          client: transport.client,
          path: { id: req.request_id || req.requestId || "" },
          body: { notes: req.notes },
        }),
      );
    },

    async rejectOverride(
      req: RejectOverrideInput,
    ): Promise<OverrideRequestDto> {
      return transport.call(
        sdk_rejectOverride({
          client: transport.client,
          path: { id: req.request_id || req.requestId || "" },
          body: { notes: req.reason },
        }),
      );
    },

    async listOverrides(
      params: OverrideRequestListParams = {},
    ): Promise<PaginatedList<OverrideRequestDto>> {
      return transport.call(
        sdk_listOverrides({ client: transport.client, query: params }),
      );
    },

    async getOverride(id: string): Promise<OverrideRequestDto> {
      return transport.call(
        sdk_getOverride({ client: transport.client, path: { id } }),
      );
    },

    async getOverridePolicies(): Promise<
      import("../types").WorkflowPolicyCatalogItemDto[]
    > {
      const url = `${transport.baseUrl}/api/v1/overrides/policies`;
      const res = await transport.transportFetch(url, {
        headers: transport.token
          ? {
              Authorization: `Bearer ${transport.token}`,
              "Content-Type": "application/json",
            }
          : { "Content-Type": "application/json" },
      });
      if (!res.ok) return [];
      const json = await res.json();
      return (json.data ??
        json ??
        []) as import("../types").WorkflowPolicyCatalogItemDto[];
    },

    async getOverrideBulkActions(): Promise<
      import("../types").BulkApprovalActionDto[]
    > {
      const url = `${transport.baseUrl}/api/v1/overrides/bulk-actions`;
      const res = await transport.transportFetch(url, {
        headers: transport.token
          ? {
              Authorization: `Bearer ${transport.token}`,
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
    },

    async bulkApproveOverrides(
      req: { override_type?: string; notes?: string } = {},
    ): Promise<import("../types").BulkApproveResponse> {
      const url = `${transport.baseUrl}/api/v1/overrides/bulk-approve`;
      const res = await transport.transportFetch(url, {
        method: "POST",
        headers: transport.token
          ? {
              Authorization: `Bearer ${transport.token}`,
              "Content-Type": "application/json",
            }
          : { "Content-Type": "application/json" },
        body: JSON.stringify(req),
      });
      if (!res.ok)
        throw new ApiRequestError(
          res.status,
          await res.json().catch(() => ({ message: res.statusText })),
        );
      const json = await res.json();
      return json.data;
    },

    // ── Exam & Control ──────────────────────────────────────────
    async createExamSession(
      req: CreateExamSessionRequest,
    ): Promise<ExamSessionDto> {
      return transport.call(
        sdk_createSession({ client: transport.client, body: req }),
      );
    },

    async listExamSessions(periodId?: string): Promise<ExamSessionDto[]> {
      return (
        transport.call(
          sdk_listSessions2({
            client: transport.client,
            query: (periodId ? { period_id: periodId } : {}) as any,
          }),
        ) ?? []
      );
    },

    async getExamSession(id: string): Promise<ExamSessionDto> {
      return transport.call(
        sdk_getSession2({ client: transport.client, path: { id } }),
      );
    },

    async updateExamSession(
      id: string,
      req: UpdateExamSessionRequest,
    ): Promise<ExamSessionDto> {
      return transport.call(
        sdk_updateSession({
          client: transport.client,
          path: { id },
          body: req,
        }),
      );
    },

    async deleteExamSession(id: string): Promise<void> {
      await transport.call(
        sdk_deleteSession({ client: transport.client, path: { id } }),
      );
    },

    async lockExamSeating(
      id: string,
      locked: boolean,
    ): Promise<ExamSessionDto> {
      return transport.call(
        sdk_lockSeating({
          client: transport.client,
          path: { id },
          body: { locked },
        }),
      );
    },

    async lockExamSecrets(
      id: string,
      locked: boolean,
    ): Promise<ExamSessionDto> {
      return transport.call(
        sdk_lockSecrets({
          client: transport.client,
          path: { id },
          body: { locked },
        }),
      );
    },

    async getControlReconciliation(
      id: string,
    ): Promise<ReconciliationSummaryDto> {
      return transport.call(
        sdk_getReconciliation({ client: transport.client, path: { id } }),
      );
    },

    async approveControlGrades(
      id: string,
      req: ApproveGradesRequest,
    ): Promise<void> {
      await transport.call(
        sdk_approveSessionGrades({
          client: transport.client,
          path: { id },
          body: req,
        }),
      );
    },

    async scheduleExam(req: ScheduleExamRequest): Promise<ExamScheduleDto> {
      return transport.call(
        sdk_scheduleExam({ client: transport.client, body: req }),
      );
    },

    async scheduleExamsBulk(
      req: ScheduleExamsBulkRequest,
    ): Promise<ExamScheduleDto[]> {
      return transport.call(
        sdk_scheduleExamsBulk({ client: transport.client, body: req }),
      );
    },

    async listExamSchedules(sessionId: string): Promise<ExamScheduleDto[]> {
      return (
        transport.call(
          sdk_listSchedules({
            client: transport.client,
            query: { session_id: sessionId } as any,
          }),
        ) ?? []
      );
    },

    async deleteExamSchedule(id: string): Promise<void> {
      await transport.call(
        sdk_deleteSchedule({ client: transport.client, path: { id } }),
      );
    },

    async previewSeating(
      req: GenerateSeatingRequest,
    ): Promise<SeatingPreviewDto> {
      return transport.call(
        sdk_previewSeating({ client: transport.client, body: req }),
      );
    },

    async listSeating(sessionId: string): Promise<SeatingDto[]> {
      return (
        transport.call(
          sdk_listSeating({
            client: transport.client,
            query: { session_id: sessionId } as any,
          }),
        ) ?? []
      );
    },

    async generateSeating(req: GenerateSeatingRequest): Promise<SeatingDto[]> {
      return (
        transport.call(
          sdk_generateSeating({ client: transport.client, body: req }),
        ) ?? []
      );
    },

    async deleteSeating(id: string): Promise<void> {
      await transport.call(
        sdk_deleteSeating({ client: transport.client, path: { id } }),
      );
    },

    async bulkDeleteSeating(ids: string[]): Promise<{ deleted: number }> {
      return transport.call(
        transport.client.post<{ deleted: number }>({
          url: "/api/v1/exam-seating/actions/bulk-delete",
          body: { ids },
        }) as Promise<{ data?: { deleted: number }; error?: unknown }>,
      );
    },

    async listMinistryOffices(countryCode?: string) {
      return (
        transport.call(
          transport.client.get({
            url: "/api/v1/ministry-sync/offices",
            query: countryCode ? { country_code: countryCode } : undefined,
          }) as Promise<{ data?: any[]; error?: unknown }>,
        ) ?? []
      );
    },

    async getMinistrySyncConfig() {
      return transport.call(
        transport.client.get({
          url: "/api/v1/ministry-sync/config",
        }) as Promise<{ data?: any; error?: unknown }>,
      );
    },

    async saveMinistrySyncConfig(req: any) {
      return transport.call(
        transport.client.put({
          url: "/api/v1/ministry-sync/config",
          body: req,
        }) as Promise<{ data?: any; error?: unknown }>,
      );
    },

    async testMinistrySyncConnection() {
      return transport.call(
        transport.client.post({
          url: "/api/v1/ministry-sync/config/test",
        }) as Promise<{
          data?: { connected: boolean; office_name: string };
          error?: unknown;
        }>,
      );
    },

    async previewMinistrySync(req: any) {
      return transport.call(
        transport.client.post({
          url: "/api/v1/ministry-sync/preview",
          body: req,
        }) as Promise<{ data?: any; error?: unknown }>,
      );
    },

    async executeMinistrySync(req: any) {
      return transport.call(
        transport.client.post({
          url: "/api/v1/ministry-sync/execute",
          body: req,
        }) as Promise<{ data?: any; error?: unknown }>,
      );
    },

    async exportMinistryOfflineBundle(req: any): Promise<Blob> {
      const response = await transport.client.post({
        url: "/api/v1/ministry-sync/export-bundle",
        body: req,
        parseAs: "blob",
      });
      if (response.error) throw response.error;
      return response.data as Blob;
    },

    async listMinistrySyncBatches() {
      return (
        transport.call(
          transport.client.get({
            url: "/api/v1/ministry-sync/batches",
          }) as Promise<{ data?: any[]; error?: unknown }>,
        ) ?? []
      );
    },

    async refreshMinistrySyncBatch(id: string) {
      return transport.call(
        transport.client.post({
          url: "/api/v1/ministry-sync/batches/{id}/refresh",
          path: { id },
        }) as Promise<{ data?: any; error?: unknown }>,
      );
    },

    async previewSecrets(
      req: GenerateSecretsRequest,
    ): Promise<SecretPreviewDto> {
      return transport.call(
        sdk_previewSecrets({ client: transport.client, body: req }),
      );
    },

    async listSecrets(
      sessionId: string,
      scheduleId?: string,
    ): Promise<SecretDto[]> {
      return (
        transport.call(
          sdk_listSecrets({
            client: transport.client,
            query: {
              session_id: sessionId,
              ...(scheduleId ? { schedule_id: scheduleId } : {}),
            } as any,
          }),
        ) ?? []
      );
    },

    async generateSecrets(req: GenerateSecretsRequest): Promise<SecretDto[]> {
      return (
        transport.call(
          sdk_generateSecrets({ client: transport.client, body: req }),
        ) ?? []
      );
    },

    async markSecretsDelivered(secretIds: string[]): Promise<number> {
      return transport.call(
        sdk_markSecretsDelivered({
          client: transport.client,
          body: { secret_ids: secretIds },
        }),
      );
    },

    async listCommittees(sessionId: string): Promise<CommitteeDto[]> {
      return (
        transport.call(
          sdk_listCommittees({
            client: transport.client,
            query: { session_id: sessionId } as any,
          }),
        ) ?? []
      );
    },

    async createCommittee(req: CreateCommitteeRequest): Promise<CommitteeDto> {
      return transport.call(
        sdk_createCommittee({ client: transport.client, body: req }),
      );
    },

    async deleteCommittee(id: string): Promise<void> {
      await transport.call(
        sdk_deleteCommittee({ client: transport.client, path: { id } }),
      );
    },

    async previewCommitteeDistribution(
      req: DistributeCommitteesRequest,
    ): Promise<CommitteeDistributionPreviewDto> {
      return transport.call(
        sdk_previewCommitteeDistribution({
          client: transport.client,
          body: req,
        }),
      );
    },

    async distributeCommittees(
      req: DistributeCommitteesRequest,
    ): Promise<CommitteeDistributionPreviewDto> {
      return transport.call(
        sdk_distributeCommittees({ client: transport.client, body: req }),
      );
    },

    async listExamAttendance(scheduleId: string): Promise<ExamAttendanceDto[]> {
      return (
        transport.call(
          sdk_listExamAttendance({
            client: transport.client,
            query: { schedule_id: scheduleId } as any,
          }),
        ) ?? []
      );
    },

    async recordExamAttendance(
      req: RecordExamAttendanceRequest,
    ): Promise<ExamAttendanceDto[]> {
      return (
        transport.call(
          sdk_recordExamAttendance({ client: transport.client, body: req }),
        ) ?? []
      );
    },

    async listExamCustody(sessionId: string): Promise<ExamCustodyLogDto[]> {
      return (
        transport.call(
          sdk_listExamCustody({
            client: transport.client,
            query: { session_id: sessionId } as any,
          }),
        ) ?? []
      );
    },

    async recordExamCustody(
      req: RecordCustodyLogRequest,
    ): Promise<ExamCustodyLogDto> {
      return transport.call(
        sdk_recordExamCustody({ client: transport.client, body: req }),
      );
    },

    async assignProctor(req: AssignProctorRequest): Promise<ProctorDto> {
      return transport.call(
        sdk_assignProctor({ client: transport.client, body: req }),
      );
    },

    async listProctors(scheduleId: string): Promise<ProctorDto[]> {
      return (
        transport.call(
          sdk_listProctors({
            client: transport.client,
            query: { schedule_id: scheduleId } as any,
          }),
        ) ?? []
      );
    },

    async deleteProctor(id: string): Promise<void> {
      await transport.call(
        sdk_deleteProctor({ client: transport.client, path: { id } }),
      );
    },

    async listLessonSubstitutions(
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
    > {
      const qs = new URLSearchParams({ period_id: periodId });
      if (substituteDate) qs.set("substitute_date", substituteDate);
      return (
        (await transport.requestJson(
          "GET",
          `/api/v1/lesson-substitutions?${qs.toString()}`,
        )) ?? []
      );
    },

    async listSubstituteCandidates(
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
    > {
      const qs = new URLSearchParams({
        period_id: periodId,
        scheduled_lesson_id: scheduledLessonId,
        substitute_date: substituteDate,
      });
      return (
        (await transport.requestJson(
          "GET",
          `/api/v1/lesson-substitutions/candidates?${qs.toString()}`,
        )) ?? []
      );
    },

    async assignLessonSubstitution(body: {
      period_id: string;
      scheduled_lesson_id: string;
      substitute_date: string;
      substitute_teacher_id: string;
      notes?: string;
    }) {
      return transport.requestJson(
        "POST",
        "/api/v1/lesson-substitutions",
        body,
      );
    },

    async deleteLessonSubstitution(id: string): Promise<void> {
      await transport.call(
        transport.client.delete({ url: `/api/v1/lesson-substitutions/${id}` }),
      );
    },

    async autoAssignSubstitutions(
      periodId: string,
      substituteDate: string,
    ): Promise<
      Array<{
        id: string;
        scheduled_lesson_id: string;
        substitute_teacher_id: string;
      }>
    > {
      return (
        (await transport.requestJson(
          "POST",
          "/api/v1/lesson-substitutions/auto-assign",
          { period_id: periodId, substitute_date: substituteDate },
        )) ?? []
      );
    },
  };
  return api;
}
