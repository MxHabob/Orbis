import {
  createQuery,
  createMutation,
  useQueryClient,
  type QueryClient,
} from "@tanstack/svelte-query";
import {
  api,
  queryKeys,
  type CalculateRankingsRequest,
  type RankingItemDto,
  type ClassDto,
  type SectionDto,
  type SectionsSummaryDto,
  type SubjectDto,
  type AcademicPeriodDto,
  type AcademicCalendarDto,
  type SectionSubjectDto,
  type AssessmentSchemeDto,
  type TimeSlotDto,
  type ScheduledLessonDto,
  type PrerequisiteCheckResultDto,
  type RoomDto,
  type AttendanceDto,
  type GradeDto,
  type ReportDefinitionDto,
} from "#lib/api";
import { academicContext } from "#lib/stores";

/** Invalidate all cached academic calendar (years & periods) queries. */
export async function invalidateCalendarQueries(queryClient: QueryClient) {
  await queryClient.invalidateQueries({ queryKey: queryKeys.calendar.all });
}

/** Lifecycle mutations for academic years with automatic cache & context sync. */
export function createAcademicYearLifecycleMutations(orgId: () => string) {
  const queryClient = useQueryClient();

  async function syncCalendarState() {
    await academicContext.resolveContext(orgId());
    await invalidateCalendarQueries(queryClient);
  }

  const activateYear = createMutation(() => ({
    mutationFn: (yearId: string) => api.activateacademicCalendar(yearId),
    onSuccess: syncCalendarState,
  }));

  const closeYear = createMutation(() => ({
    mutationFn: (yearId: string) => api.closeacademicCalendar(yearId),
    onSuccess: syncCalendarState,
  }));

  const archiveYear = createMutation(() => ({
    mutationFn: (yearId: string) => api.archiveacademicCalendar(yearId),
    onSuccess: syncCalendarState,
  }));

  return {
    activateYear,
    closeYear,
    archiveYear,
    refresh: () => invalidateCalendarQueries(queryClient),
  };
}

/** Lifecycle mutations for academic periods with automatic cache sync. */
export function createPeriodLifecycleMutations() {
  const queryClient = useQueryClient();

  const activatePeriod = createMutation(() => ({
    mutationFn: (periodId: string) => api.unlockAcademicPeriod(periodId),
    onSuccess: () => invalidateCalendarQueries(queryClient),
  }));

  const lockPeriod = createMutation(() => ({
    mutationFn: (periodId: string) => api.lockAcademicPeriod(periodId),
    onSuccess: () => invalidateCalendarQueries(queryClient),
  }));

  const toggleGradeEntry = createMutation(() => ({
    mutationFn: (period: AcademicPeriodDto) =>
      period.is_grade_entry_open
        ? api.closeGradeEntryWindow(period.id)
        : api.openGradeEntryWindow(period.id),
    onSuccess: () => invalidateCalendarQueries(queryClient),
  }));

  const deletePeriod = createMutation(() => ({
    mutationFn: (periodId: string) => api.deleteAcademicPeriod(periodId),
    onSuccess: () => invalidateCalendarQueries(queryClient),
  }));

  return {
    activatePeriod,
    lockPeriod,
    toggleGradeEntry,
    deletePeriod,
    refresh: () => invalidateCalendarQueries(queryClient),
  };
}

/** All academic years for current organization. */
export function createacademicCalendarsQuery(orgId: () => string) {
  return createQuery<AcademicCalendarDto[]>(() => ({
    queryKey: queryKeys.calendar.years(orgId()),
    queryFn: () => api.listacademicCalendars(),
    enabled: !!orgId(),
    staleTime: 10 * 60 * 1000,
  }));
}

/** All academic periods for current organization/year. */
export function createPeriodsQuery(orgId: () => string) {
  return createQuery<AcademicPeriodDto[]>(() => ({
    queryKey: queryKeys.calendar.periods(orgId()),
    queryFn: () => api.listAcademicPeriods(),
    enabled: !!orgId(),
    staleTime: 10 * 60 * 1000,
  }));
}

/** Classes for an organization. */
export function createClassesQuery(orgId: () => string) {
  return createQuery<SectionDto[]>(() => ({
    queryKey: queryKeys.academic.classes(orgId()),
    queryFn: () => api.listSections(),
    enabled: !!orgId(),
    staleTime: 5 * 60 * 1000,
  }));
}

/** Sections directory with server-aggregated student and subject counts. */
export function createSectionsSummaryQuery(
  orgId: () => string,
  periodId?: () => string | undefined,
) {
  return createQuery<SectionsSummaryDto>(() => {
    const resolvedPeriodId = periodId?.() || undefined;
    return {
      queryKey: queryKeys.academic.sectionsSummary(orgId(), resolvedPeriodId),
      queryFn: () => api.getSectionsSummary(resolvedPeriodId),
      enabled: !!orgId(),
      staleTime: 3 * 60 * 1000,
    };
  });
}

export function createAcademicIntelligenceQuery(
  orgId: () => string,
  periodId?: () => string | undefined,
  sectionId?: () => string | undefined,
) {
  return createQuery(() => {
    const resolvedPeriodId = periodId?.() || undefined;
    const resolvedSectionId =
      sectionId?.() && sectionId?.() !== "all" ? sectionId?.() : undefined;
    return {
      queryKey: [
        "academics",
        "intelligence",
        orgId(),
        resolvedPeriodId ?? null,
        resolvedSectionId ?? null,
      ],
      queryFn: () =>
        api.getAcademicIntelligence({
          period_id: resolvedPeriodId,
          section_id: resolvedSectionId,
        }),
      enabled: !!orgId(),
      staleTime: 60_000,
    };
  });
}

/** Single class by ID. */
export function createClassQuery(sectionId: () => string | undefined) {
  return createQuery<SectionDto>(() => ({
    queryKey: queryKeys.academic.class(sectionId() ?? ""),
    queryFn: () => api.getSection(sectionId()!),
    enabled: !!sectionId(),
    staleTime: 5 * 60 * 1000,
  }));
}

/** Students enrolled in a specific class. */
export function createClassStudentsQuery(sectionId: () => string | undefined) {
  return createQuery<any[]>(() => ({
    queryKey: [
      ...queryKeys.student.all,
      "class-students",
      sectionId() ?? "",
      academicContext.effectivePeriodId,
    ],
    queryFn: async () => {
      const targetSectionId = sectionId();
      const periodId = academicContext.effectivePeriodId;
      if (!targetSectionId || !periodId) return [];

      const students = [];
      let page = 1;
      let totalPages = 1;
      do {
        const result = await api.listStudents({
          class_id: targetSectionId,
          period_id: periodId,
          page,
          page_size: 100,
        });
        students.push(...result.items);
        totalPages = result.total_pages;
        page += 1;
      } while (page <= totalPages);
      return students;
    },
    enabled: !!sectionId() && !!academicContext.effectivePeriodId,
    staleTime: 3 * 60 * 1000,
  }));
}

/** Attendance records for a class on a specific date. */
export function createClassAttendanceQuery(
  sectionId: () => string | undefined,
  date: () => string | undefined,
) {
  return createQuery<AttendanceDto[]>(() => ({
    queryKey: queryKeys.assessment.attendance(sectionId() ?? "", date() ?? ""),
    queryFn: () => api.listAttendance(sectionId()!, date()!),
    enabled: !!sectionId() && !!date(),
    staleTime: 2 * 60 * 1000,
  }));
}

/** Subjects catalog for an organization. */
export function createSubjectsQuery(orgId: () => string) {
  return createQuery<SubjectDto[]>(() => ({
    queryKey: queryKeys.academic.subjects(orgId()),
    queryFn: () => api.listSubjects(),
    enabled: !!orgId(),
    staleTime: 10 * 60 * 1000,
  }));
}

/** Single subject by ID. */
export function createSubjectQuery(subjectId: () => string | undefined) {
  return createQuery<SubjectDto>(() => ({
    queryKey: queryKeys.academic.subject(subjectId() ?? ""),
    queryFn: () => api.getSubject(subjectId()!),
    enabled: !!subjectId(),
    staleTime: 10 * 60 * 1000,
  }));
}

/** Class subjects / assignments for a specific class and period. */
export function createSectionSubjectsQuery(
  sectionId: () => string | undefined,
  periodId: () => string | undefined,
) {
  return createQuery<SectionSubjectDto[]>(() => ({
    queryKey: queryKeys.academic.SectionSubjects(
      sectionId() ?? "",
      periodId() ?? "",
    ),
    queryFn: () => api.listSectionSubjects(sectionId()!, periodId()!),
    enabled: !!sectionId() && !!periodId(),
    staleTime: 5 * 60 * 1000,
  }));
}

/** All active section-subject assignments across the organization. */
export function createAllSectionSubjectsQuery(orgId: () => string) {
  return createQuery<SectionSubjectDto[]>(() => ({
    queryKey: queryKeys.academic.SectionSubjects(orgId(), "all"),
    queryFn: () => api.listSectionSubjects(),
    enabled: !!orgId(),
    staleTime: 5 * 60 * 1000,
  }));
}

/** All rooms available in the organization. */
export function createRoomsQuery(orgId: () => string) {
  return createQuery<RoomDto[]>(() => ({
    queryKey: queryKeys.scheduling.rooms(orgId()),
    queryFn: () => api.listRooms(),
    enabled: !!orgId(),
    staleTime: 10 * 60 * 1000,
  }));
}

/** Assessments schemes for an organization. */
export function createAssessmentsQuery(
  params: () => {
    periodId?: string;
    SectionSubjectId?: string;
  },
) {
  return createQuery<AssessmentSchemeDto[]>(() => ({
    queryKey: queryKeys.assessment.schemes(),
    queryFn: () => api.listAssessmentSchemes(),
    enabled: !!params().periodId,
    staleTime: 2 * 60 * 1000,
  }));
}

/** Grades for a class subject. */
export function createGradesQuery(SectionSubjectId: () => string | undefined) {
  return createQuery<GradeDto[]>(() => ({
    queryKey: queryKeys.assessment.grades({
      SectionSubjectId: SectionSubjectId(),
    }),
    queryFn: () => api.listGrades({ SectionSubjectId: SectionSubjectId() }),
    enabled: !!SectionSubjectId(),
    staleTime: 1 * 60 * 1000,
  }));
}

/** Time slots for an academic period. */
export function createTimeSlotsQuery(periodId: () => string | undefined) {
  return createQuery<TimeSlotDto[]>(() => ({
    queryKey: queryKeys.scheduling.timeSlots(periodId() ?? ""),
    queryFn: () => api.listTimeSlots(periodId()!),
    enabled: !!periodId(),
    staleTime: 10 * 60 * 1000,
  }));
}

/** Class schedule lessons. */
export function createClassScheduleQuery(
  orgId: () => string | undefined,
  periodId: () => string | undefined,
  sectionId: () => string | undefined,
) {
  return createQuery<ScheduledLessonDto[]>(() => ({
    queryKey: queryKeys.scheduling.lessons({ periodId: periodId() }),
    queryFn: () => api.listScheduledLessons({ periodId: periodId() }),
    enabled: !!orgId() && !!periodId() && !!sectionId(),
    staleTime: 2 * 60 * 1000,
  }));
}

/** Teacher schedule lessons. */
export function createTeacherScheduleQuery(
  orgId: () => string | undefined,
  periodId: () => string | undefined,
  teacherId: () => string | undefined,
) {
  return createQuery<ScheduledLessonDto[]>(() => ({
    queryKey: queryKeys.scheduling.lessons({ periodId: periodId() }),
    queryFn: () => api.listScheduledLessons({ periodId: periodId() }),
    enabled: !!orgId() && !!periodId() && !!teacherId(),
    staleTime: 2 * 60 * 1000,
  }));
}

/** Check student prerequisites for a subject */
export function createPrerequisitesQuery(
  studentId: () => string,
  subjectId: () => string,
) {
  return createQuery<PrerequisiteCheckResultDto[]>(() => ({
    queryKey: queryKeys.academic.prerequisites(studentId(), subjectId()),
    queryFn: () => api.checkPrerequisites(studentId(), subjectId()),
    enabled: !!studentId() && !!subjectId(),
    staleTime: 5 * 60 * 1000,
  }));
}

/** Report definitions for academics domain */
export function createReportDefinitionsQuery(
  domain: () => string = () => "academic",
) {
  return createQuery<ReportDefinitionDto[]>(() => {
    const rawDomain = domain();
    const normalizedDomain = rawDomain === "academics" ? "academic" : rawDomain;
    return {
      queryKey: queryKeys.report.definitions(normalizedDomain),
      queryFn: () => api.listReportDefinitions(normalizedDomain),
      staleTime: 10 * 60 * 1000,
    };
  });
}

/** Calculate student rankings using authoritative backend engine */
export function createCalculateRankingsMutation() {
  return createMutation(() => ({
    mutationFn: (
      params: CalculateRankingsRequest,
    ): Promise<RankingItemDto[]> => {
      return api.calculateRankings(params);
    },
  }));
}

/** Generate student certificates & grade sheets */
export function createGenerateReportMutation() {
  return createMutation(() => ({
    mutationFn: (params: {
      reportCode: string;
      format?: string;
      parameters?: Record<string, unknown>;
    }) => {
      return api.generateReport(
        params.reportCode,
        params.format || "PDF",
        params.parameters || {},
      );
    },
  }));
}

/** Sections for an organization (unified concept). */
export function createSectionsQuery(orgId: () => string) {
  return createQuery<SectionDto[]>(() => ({
    queryKey: queryKeys.academic.classes(orgId()),
    queryFn: () => api.listSections(),
    enabled: !!orgId(),
    staleTime: 5 * 60 * 1000,
  }));
}

/** Single section by ID. */
export function createSectionQuery(sectionId: () => string | undefined) {
  return createQuery<SectionDto>(() => ({
    queryKey: queryKeys.academic.class(sectionId() ?? ""),
    queryFn: () => api.getSection(sectionId()!),
    enabled: !!sectionId(),
    staleTime: 5 * 60 * 1000,
  }));
}

/** Students enrolled in a specific section. */
export function createSectionStudentsQuery(
  sectionId: () => string | undefined,
) {
  return createClassStudentsQuery(sectionId);
}

/** Attendance records for a section on a specific date. */
export function createSectionAttendanceQuery(
  sectionId: () => string | undefined,
  date: () => string | undefined,
) {
  return createQuery<AttendanceDto[]>(() => ({
    queryKey: queryKeys.assessment.attendance(sectionId() ?? "", date() ?? ""),
    queryFn: () => api.listAttendance(sectionId()!, date()!),
    enabled: !!sectionId() && !!date(),
    staleTime: 2 * 60 * 1000,
  }));
}

/** Section schedule lessons. */
export function createSectionScheduleQuery(
  orgId: () => string | undefined,
  periodId: () => string | undefined,
  sectionId: () => string | undefined,
) {
  return createQuery<ScheduledLessonDto[]>(() => ({
    queryKey: queryKeys.scheduling.lessons({ periodId: periodId() }),
    queryFn: () => api.listScheduledLessons({ periodId: periodId() }),
    enabled: !!orgId() && !!periodId() && !!sectionId(),
    staleTime: 2 * 60 * 1000,
  }));
}

/** Active teachers list for an organization. */
export function createTeachersQuery(orgId: () => string | undefined) {
  return createQuery(() => ({
    queryKey: queryKeys.employees.list(orgId() ?? "", {
      employee_type: "teacher",
      status: "active",
    }),
    queryFn: () =>
      api.listEmployees({ employee_type: "teacher", status: "active" }),
    enabled: !!orgId(),
    staleTime: 5 * 60 * 1000,
  }));
}

/** Combined academic & exam report definitions deduplicated by code. */
export function createAcademicReportDefinitionsQuery(
  orgId: () => string | undefined,
) {
  return createQuery<ReportDefinitionDto[]>(() => ({
    queryKey: queryKeys.report.definitions(orgId() ?? "", {
      domain: "academic+exam",
    }),
    queryFn: async () => {
      const [academicReports, examReports] = await Promise.all([
        api.listReportDefinitions("academic").catch(() => []),
        api.listReportDefinitions("exam").catch(() => []),
      ]);
      const seen = new Set<string>();
      const combined: ReportDefinitionDto[] = [];
      for (const r of [...academicReports, ...examReports]) {
        if (!seen.has(r.code)) {
          seen.add(r.code);
          combined.push(r);
        }
      }
      return combined;
    },
    enabled: !!orgId(),
    staleTime: 5 * 60 * 1000,
  }));
}

/** Recorded grades for a specific section-subject offering. */
export function createSectionSubjectGradesQuery(
  sectionSubjectId: () => string | undefined,
) {
  return createQuery<GradeDto[]>(() => ({
    queryKey: queryKeys.assessment.grades({
      SectionSubjectId: sectionSubjectId() ?? "",
    }),
    queryFn: () => api.listGrades({ SectionSubjectId: sectionSubjectId()! }),
    enabled: !!sectionSubjectId(),
    staleTime: 2 * 60 * 1000,
  }));
}

/** Delete a section and invalidate section caches. */
export function createDeleteSectionMutation(orgId: () => string) {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (sectionId: string) => api.deleteSection(sectionId),
    onSuccess: () =>
      queryClient.invalidateQueries({
        queryKey: queryKeys.academic.classes(orgId()),
      }),
  }));
}

/** Query soft-deleted sections for Trash Center. */
export function createTrashSectionsQuery(
  orgId: () => string,
  enabled: () => boolean = () => true,
) {
  return createQuery(() => ({
    queryKey: [...queryKeys.academic.classes(orgId()), "trash"],
    queryFn: () => api.listTrashSections(),
    enabled: Boolean(orgId()) && enabled(),
    staleTime: 60 * 1000,
  }));
}

/** Restore a soft-deleted section and invalidate section caches. */
export function createRestoreSectionMutation(orgId: () => string) {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (sectionId: string) => api.restoreSection(sectionId),
    onSuccess: () =>
      queryClient.invalidateQueries({
        queryKey: queryKeys.academic.classes(orgId()),
      }),
  }));
}
