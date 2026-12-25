/**
 * @module @orbis/mobile/hooks/use-api-queries
 *
 * Centralized, performance-optimized React Query hooks using the unified `api` client.
 * Eliminates manual data fetching, providing instant cache,
 * background revalidation, and type-safe query results.
 */

import { useAuth } from "@/lib/api";
import { api } from "@/lib/api/client";
import {
  bulkApproveOverrides,
  dismissAllNotifications,
  dismissNotification,
  fetchNotifications,
  fetchUnreadCount,
  markAllNotificationsRead,
  markNotificationRead,
} from "@/lib/api/notifications";
import { queryKeys } from "@/lib/api/query-keys";
import {
  ApiRequestError,
  type AcademicContextResponse,
  type AcademicIntelligenceDto,
  type AiChatRequest,
  type AiChatResponse,
  type AttendanceDto,
  type BatchMarkAttendanceRequest,
  type BatchRecordGradesRequest,
  type BehaviorRecordDto,
  type DashboardCountsDto,
  type EnrollmentDto,
  type ExamScheduleDto,
  type ExamSessionDto,
  type GradeDto,
  type GuardianDto,
  type MobileStudentFeeItemDto,
  type MobileStudentPaymentDto,
  type MobileStudentStatementDto,
  type ListNotificationsParams,
  type MarkAttendanceRequest,
  type NotificationDto,
  type OrganizationSettingsDto,
  type OrgDto,
  type OverrideRequestDto,
  type PaginatedOverrideRequestsDto,
  type RecordGradeRequest,
  type RoomDto,
  type ScheduledLessonDto,
  type SectionDto,
  type SectionSubjectDto,
  type StudentDto,
  type StudentFeeDto,
  type SubjectDto,
  type TemplateDto,
  type TimeSlotDto,
  type UserDeviceDto,
  type UserDto,
} from "@/lib/api/types";
import { useEffectiveContext } from "@/providers/effective-context";
import type { AssessmentSchemeDto } from "@orbis/sdk";
import {
  useInfiniteQuery,
  useMutation,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";

const STALE_TIME = 1000 * 60 * 5; // 5 minutes cache
const GC_TIME = 1000 * 60 * 60 * 24 * 7;

/**
 * Helper to safely extract response data from SDK calls
 */
function extractData<T>(response: unknown): T {
  let data = response;
  while (typeof data === "object" && data !== null && "data" in data) {
    data = data.data;
  }
  return data as T;
}

/**
 * Fetch Current Organization Metadata
 */
export function useCurrentOrgQuery(enabled = true) {
  return useQuery({
    queryKey: queryKeys.org.current(),
    queryFn: async (): Promise<OrgDto | null> => {
      const res = await api.getCurrentOrg({ throwOnError: true });
      return extractData<OrgDto>(res);
    },
    enabled,
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

export function useDevicesQuery() {
  return useQuery({
    queryKey: queryKeys.auth.devices(),
    queryFn: async (): Promise<UserDeviceDto[]> => {
      const response = await api.listDevices({ throwOnError: true });
      const devices = extractData<UserDeviceDto[]>(response);
      if (!Array.isArray(devices)) {
        throw new Error("The device list response was not a list.");
      }
      return devices;
    },
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

export function useRevokeDeviceMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (deviceId: string) => {
      await api.revokeDevice({
        path: { id: deviceId },
        throwOnError: true,
      });
    },
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: queryKeys.auth.devices(),
      });
    },
  });
}

/**
 * Fetch Organization / Academic Dashboard Metrics
 */
export function useDashboardQuery(enabled = true, periodId?: string | null) {
  return useQuery({
    queryKey: [...queryKeys.org.dashboard(), periodId ?? null],
    queryFn: async ({ signal }): Promise<DashboardCountsDto> => {
      const res = await api.getDashboard({
        query: { period_id: periodId ?? undefined },
        throwOnError: true,
        signal,
      });
      return extractData<DashboardCountsDto>(res);
    },
    enabled,
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

/**
 * Fetch Current Academic Context (Year, Active Period)
 */
export function useAcademicContextQuery() {
  return useQuery({
    queryKey: queryKeys.calendar.context(),
    queryFn: async (): Promise<AcademicContextResponse | null> => {
      const res = await api.getCurrentContext({ throwOnError: true });
      return extractData<AcademicContextResponse>(res);
    },
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

/**
 * Fetch Academic Sections List
 */
export function useClassesQuery(enabled = true) {
  return useQuery({
    queryKey: queryKeys.academic.classes(),
    queryFn: async (): Promise<SectionDto[]> => {
      const res = await api.listSections({ throwOnError: true });
      const sections = extractData<SectionDto[]>(res);
      if (!Array.isArray(sections)) {
        throw new Error("The sections response was not a list.");
      }
      return sections;
    },
    enabled,
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

export interface TeacherRosterEntry {
  student: StudentDto;
  enrollment: EnrollmentDto;
}

export interface TeacherClassData {
  classItem: SectionDto;
  roster: TeacherRosterEntry[];
  classSubjects: SectionSubjectDto[];
  subjects: SubjectDto[];
}

export type TeacherClassMeta = {
  classItem: SectionDto;
  classSubjects: SectionSubjectDto[];
  subjects: SubjectDto[];
};

const ROSTER_PAGE_SIZE = 25;

export function useTeacherClassMetaQuery(classId?: string) {
  const { effectiveContext } = useAuth();
  const periodId = effectiveContext?.active_period_id;
  const isInScope = Boolean(
    periodId &&
      classId &&
      Array.isArray(effectiveContext?.teaching_classes) &&
      effectiveContext.teaching_classes.some(
        (classItem) =>
          typeof classItem === "object" &&
          classItem !== null &&
          "section_id" in classItem &&
          classItem.section_id === classId,
      ),
  );
  const query = useQuery({
    queryKey: [
      ...queryKeys.academic.classRoster(classId ?? ""),
      periodId,
      "meta",
    ],
    enabled: Boolean(classId && isInScope),
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
    queryFn: async (): Promise<TeacherClassMeta> => {
      if (!classId || !periodId) {
        throw new Error("A section and teaching period are required.");
      }
      const [sectionResponse, classSubjectsResponse, subjectsResponse] =
        await Promise.all([
          api.getSection({ path: { id: classId }, throwOnError: true }),
          api.listSectionSubjects({
            query: { section_id: classId, period_id: periodId },
            throwOnError: true,
          }),
          api.listSubjects({ throwOnError: true }),
        ]);
      const classItem = extractData<SectionDto>(sectionResponse);
      const classSubjects = extractData<SectionSubjectDto[]>(
        classSubjectsResponse,
      );
      const subjects = extractData<SubjectDto[]>(subjectsResponse);
      if (
        !classItem ||
        !Array.isArray(classSubjects) ||
        !Array.isArray(subjects)
      ) {
        throw new Error("Invalid section metadata response.");
      }
      const activeClassSubjects = classSubjects.filter(
        (item) => item.is_active,
      );
      const allowedSubjectIds = new Set(
        activeClassSubjects.map((item) => item.subject_id),
      );
      return {
        classItem,
        classSubjects: activeClassSubjects,
        subjects: subjects.filter((s) => allowedSubjectIds.has(s.id)),
      };
    },
  });
  return { ...query, isInScope };
}

export function useClassRosterInfiniteQuery(classId?: string, search?: string) {
  const { effectiveContext } = useAuth();
  const periodId = effectiveContext?.active_period_id;
  const isInScope = Boolean(
    periodId &&
      classId &&
      Array.isArray(effectiveContext?.teaching_classes) &&
      effectiveContext.teaching_classes.some(
        (classItem) =>
          typeof classItem === "object" &&
          classItem !== null &&
          "section_id" in classItem &&
          classItem.section_id === classId,
      ),
  );
  const trimmedSearch = search?.trim() || undefined;

  return useInfiniteQuery({
    queryKey: [
      ...queryKeys.academic.classRoster(classId ?? ""),
      periodId,
      "roster-infinite",
      trimmedSearch ?? "",
    ],
    enabled: Boolean(classId && isInScope),
    initialPageParam: 1,
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
    queryFn: async ({ pageParam }) => {
      if (!classId || !periodId) {
        return { items: [] as StudentDto[], totalCount: 0, hasMore: false };
      }
      const response = await api.listStudents({
        query: {
          section_id: classId,
          period_id: periodId,
          enrollment_status: "active",
          search: trimmedSearch,
          page: pageParam,
          page_size: ROSTER_PAGE_SIZE,
        },
        throwOnError: true,
      });
      const raw = extractData<
        StudentDto[] | { items?: StudentDto[]; total_count?: number }
      >(response);
      const items = Array.isArray(raw) ? raw : (raw?.items ?? []);
      const totalCount = !Array.isArray(raw) ? raw?.total_count : undefined;
      return {
        items,
        totalCount,
        hasMore: items.length >= ROSTER_PAGE_SIZE,
      };
    },
    getNextPageParam: (lastPage, allPages) =>
      lastPage.hasMore ? allPages.length + 1 : undefined,
  });
}

export function useTeacherClassDataQuery(classId?: string) {
  const { effectiveContext } = useAuth();
  const periodId = effectiveContext?.active_period_id;
  const isInScope = Boolean(
    periodId &&
      classId &&
      Array.isArray(effectiveContext?.teaching_classes) &&
      effectiveContext.teaching_classes.some(
        (classItem) =>
          typeof classItem === "object" &&
          classItem !== null &&
          "section_id" in classItem &&
          classItem.section_id === classId,
      ),
  );
  const query = useQuery({
    queryKey: [...queryKeys.academic.classRoster(classId ?? ""), periodId],
    queryFn: async (): Promise<TeacherClassData> => {
      if (!classId || !periodId)
        throw new Error("A section and teaching period are required.");
      const sectionResponse = await api.getSection({
        path: { id: classId },
        throwOnError: true,
      });
      const classItem = extractData<SectionDto>(sectionResponse);
      if (!classItem) {
        throw new Error("The section response was invalid.");
      }
      const [classSubjectsResponse, subjectsResponse] = await Promise.all([
        api.listSectionSubjects({
          query: {
            section_id: classId,
            period_id: periodId,
          },
          throwOnError: true,
        }),
        api.listSubjects({ throwOnError: true }),
      ]);
      const pageSize = 100;
      const enrollments: EnrollmentDto[] = [];
      for (let page = 1; ; page += 1) {
        const response = await api.listEnrollments({
          query: {
            section_id: classId,
            period_id: periodId,
            page,
            page_size: pageSize,
          },
          throwOnError: true,
        });
        const pageEnrollments = extractData<EnrollmentDto[]>(response);
        if (!Array.isArray(pageEnrollments)) {
          throw new Error("The enrollment list response was not a list.");
        }
        enrollments.push(...pageEnrollments);
        if (pageEnrollments.length < pageSize) break;
      }
      const classSubjects = extractData<SectionSubjectDto[]>(
        classSubjectsResponse,
      );
      const subjects = extractData<SubjectDto[]>(subjectsResponse);
      if (
        !Array.isArray(enrollments) ||
        !Array.isArray(classSubjects) ||
        !Array.isArray(subjects)
      ) {
        throw new Error("The section roster response contained invalid data.");
      }
      const activeEnrollments = enrollments.filter(
        (enrollment) =>
          enrollment.status === "active" &&
          enrollment.section_id === classId &&
          enrollment.period_id === periodId,
      );
      const activeStudentIds = new Set(
        activeEnrollments.map((enrollment) => enrollment.student_id),
      );
      const studentsById = new Map<string, StudentDto>();
      for (let page = 1; ; page += 1) {
        const response = await api.listStudents({
          query: {
            section_id: classId,
            period_id: periodId,
            page,
            page_size: pageSize,
          },
          throwOnError: true,
        });
        const rawStudents = extractData<
          StudentDto[] | { items?: StudentDto[] }
        >(response);
        const pageOfStudents = Array.isArray(rawStudents)
          ? rawStudents
          : rawStudents?.items;
        if (!Array.isArray(pageOfStudents)) {
          throw new Error("The student list response was not a list.");
        }
        for (const student of pageOfStudents) {
          if (activeStudentIds.has(student.id)) {
            studentsById.set(student.id, student);
          }
        }
        if (pageOfStudents.length < pageSize) break;
      }
      const activeClassSubjects = classSubjects.filter(
        (item) => item.is_active,
      );
      const allowedSubjectIds = new Set(
        activeClassSubjects.map((item) => item.subject_id),
      );
      const scopedSubjects = subjects.filter((s) =>
        allowedSubjectIds.has(s.id),
      );

      return {
        classItem,
        roster: activeEnrollments.flatMap((enrollment) => {
          const student = studentsById.get(enrollment.student_id);
          return student ? [{ student, enrollment }] : [];
        }),
        classSubjects: activeClassSubjects,
        subjects: scopedSubjects,
      };
    },
    enabled: Boolean(classId && isInScope),
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
  return { ...query, isInScope };
}

export function useClassAttendanceQuery(
  classId?: string,
  date?: string,
  enabled = true,
) {
  return useQuery({
    queryKey: queryKeys.assessment.attendance(classId ?? "", date ?? ""),
    queryFn: async (): Promise<AttendanceDto[]> => {
      if (!classId || !date)
        throw new Error("A section and date are required.");
      const response = await api.listAttendance({
        query: { section_id: classId, date } as never,
        throwOnError: true,
      });
      const attendance = extractData<AttendanceDto[]>(response);
      if (!Array.isArray(attendance)) {
        throw new Error("The section attendance response was not a list.");
      }
      return attendance;
    },
    enabled: enabled && Boolean(classId && date),
    staleTime: 30_000,
    gcTime: GC_TIME,
  });
}

export function useClassGradesQuery(classSubjectId?: string, enabled = true) {
  return useQuery({
    queryKey: queryKeys.assessment.classGrades(classSubjectId ?? ""),
    queryFn: async (): Promise<GradeDto[]> => {
      if (!classSubjectId) throw new Error("A class subject is required.");
      const response = await api.listGrades({
        query: { section_subject_id: classSubjectId } as never,
        throwOnError: true,
      });
      const grades = extractData<GradeDto[]>(response);
      if (!Array.isArray(grades)) {
        throw new Error("The class grades response was not a list.");
      }
      return grades;
    },
    enabled: enabled && Boolean(classSubjectId),
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

export function useClassScheduleQuery(classId?: string) {
  const { effectiveContext } = useAuth();
  const { hasPermission } = useEffectiveContext();
  const periodId = effectiveContext?.active_period_id;
  const isInScope =
    hasPermission("schedule:read") &&
    Boolean(
      classId &&
        periodId &&
        effectiveContext?.teaching_classes.some(
          ({ section_id }) => section_id === classId,
        ),
    );
  const query = useQuery({
    queryKey: queryKeys.scheduling.lessons({
      classSubjectId: classId,
      periodId: periodId ?? undefined,
    }),
    queryFn: async (): Promise<StudentScheduleItem[]> => {
      if (!classId || !periodId)
        throw new Error("A section and teaching period are required.");
      const [sectionResponse, subjectResponse] = await Promise.all([
        api.getSection({ path: { id: classId }, throwOnError: true }),
        api.listSubjects({ throwOnError: true }),
      ]);
      const sectionItem = extractData<SectionDto>(sectionResponse);
      const subjects = extractData<SubjectDto[]>(subjectResponse);
      if (!sectionItem || !Array.isArray(subjects)) {
        throw new Error("The section schedule response was invalid.");
      }
      const classSubjectsResponse = await api.listSectionSubjects({
        query: {
          section_id: classId,
          period_id: periodId,
        },
        throwOnError: true,
      });
      const classSubjects = extractData<SectionSubjectDto[]>(
        classSubjectsResponse,
      );
      if (!Array.isArray(classSubjects)) {
        throw new Error("The section subject response was not a list.");
      }
      const activeClassSubjects = classSubjects.filter(
        (item) => item.is_active,
      );
      const [lessonResponses, slotResponse, roomsResponse] = await Promise.all([
        Promise.all(
          activeClassSubjects.map((classSubject) =>
            api.listLessons({
              query: { section_subject_id: classSubject.id } as never,
              throwOnError: true,
            }),
          ),
        ),
        api.listTimeSlots({
          query: { period_id: periodId } as never,
          throwOnError: true,
        }),
        api.listRooms({ throwOnError: true }).catch(() => null),
      ]);
      const lessons = lessonResponses.flatMap((response) => {
        const data = extractData<ScheduledLessonDto[]>(response);
        if (!Array.isArray(data)) {
          throw new Error("The scheduled lessons response was not a list.");
        }
        return data;
      });
      const timeSlots = extractData<TimeSlotDto[]>(slotResponse);
      if (!Array.isArray(timeSlots)) {
        throw new Error("The time slots response was not a list.");
      }
      const rooms = roomsResponse ? extractData<RoomDto[]>(roomsResponse) : [];
      const roomsById = new Map(
        (Array.isArray(rooms) ? rooms : []).map((room) => [room.id, room]),
      );
      const timeSlotsById = new Map(timeSlots.map((slot) => [slot.id, slot]));
      const classSubjectsById = new Map(
        activeClassSubjects.map((item) => [item.id, item]),
      );
      const subjectsById = new Map(
        subjects.map((subject) => [subject.id, subject]),
      );
      return lessons
        .flatMap((lesson) => {
          const timeSlot = timeSlotsById.get(lesson.time_slot_id);
          const classSubject = classSubjectsById.get(lesson.section_subject_id);
          if (!timeSlot || !classSubject) return [];
          return [
            {
              lesson,
              timeSlot,
              sectionSubject: classSubject,
              subject: subjectsById.get(classSubject.subject_id),
              room: lesson.room_id ? roomsById.get(lesson.room_id) : undefined,
            },
          ];
        })
        .sort(
          (a, b) =>
            a.timeSlot.day_of_week - b.timeSlot.day_of_week ||
            a.timeSlot.slot_index - b.timeSlot.slot_index,
        );
    },
    enabled: isInScope,
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
  return { ...query, isInScope };
}

/**
 * Fetch Single Section Details
 */
export function useClassQuery(classId?: string) {
  return useQuery({
    queryKey: queryKeys.academic.class(classId || ""),
    queryFn: async (): Promise<SectionDto | null> => {
      if (!classId) throw new Error("A section ID is required.");
      const res = await api.getSection({
        path: { id: classId },
        throwOnError: true,
      });
      return extractData<SectionDto>(res);
    },
    enabled: Boolean(classId),
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

/**
 * Fetch Student Enrollments
 */
export function useEnrollmentsQuery(filter?: {
  classId?: string;
  studentId?: string;
}) {
  return useQuery({
    queryKey: queryKeys.student.enrollments(filter),
    queryFn: async (): Promise<EnrollmentDto[]> => {
      const res = await api.listEnrollments({
        query: { section_id: filter?.classId, student_id: filter?.studentId },
        throwOnError: true,
      });
      const enrollments = extractData<EnrollmentDto[]>(res);
      if (!Array.isArray(enrollments)) {
        throw new Error("The enrollments response was not a list.");
      }
      return enrollments;
    },
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

/**
 * Fetch Grades & Academic Assessments
 */
export function useGradesQuery(filter?: {
  studentId?: string;
  classSubjectId?: string;
}) {
  return useQuery({
    queryKey: queryKeys.assessment.grades(filter),
    queryFn: async (): Promise<GradeDto[]> => {
      if (!filter?.studentId && !filter?.classSubjectId) {
        throw new Error(
          "A student or class subject is required to load grades.",
        );
      }
      const query = filter.studentId
        ? { student_id: filter.studentId }
        : { section_subject_id: filter.classSubjectId };
      const res = await api.listGrades({
        query: query as never,
        throwOnError: true,
      });
      const grades = extractData<GradeDto[]>(res);
      if (!Array.isArray(grades)) {
        throw new Error("The grades response was not a list.");
      }
      return grades;
    },
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

export type StudentGradesMatrixData = {
  grades: GradeDto[];
  sectionSubjects: SectionSubjectDto[];
  subjects: SubjectDto[];
  schemes: AssessmentSchemeDto[];
};

export function useStudentGradesMatrixQuery(studentId?: string) {
  return useQuery({
    queryKey: [...queryKeys.assessment.grades({ studentId }), "matrix"],
    enabled: Boolean(studentId),
    queryFn: async (): Promise<StudentGradesMatrixData> => {
      if (!studentId) {
        throw new Error("A student ID is required to load grades.");
      }

      const [gradesRes, enrollmentsRes, subjectsRes, schemesRes] =
        await Promise.all([
          api.listGrades({
            query: { student_id: studentId } as never,
            throwOnError: true,
          }),
          api.listEnrollments({
            query: { student_id: studentId },
            throwOnError: true,
          }),
          api.listSubjects({ throwOnError: true }),
          api.listSchemes({ throwOnError: true }),
        ]);

      const grades = extractData<GradeDto[]>(gradesRes);
      const enrollments = extractData<EnrollmentDto[]>(enrollmentsRes);
      const subjects = extractData<SubjectDto[]>(subjectsRes);
      const schemes = extractData<AssessmentSchemeDto[]>(schemesRes);

      const activeClasses = (
        Array.isArray(enrollments) ? enrollments : []
      ).flatMap((enrollment) =>
        enrollment.section_id
          ? [
              {
                classId: enrollment.section_id,
                periodId: enrollment.period_id ?? undefined,
              },
            ]
          : [],
      );

      const uniquePairs = Array.from(
        new Map(
          activeClasses.map((c) => [`${c.classId}::${c.periodId ?? ""}`, c]),
        ).values(),
      );

      const sectionSubjectLists = await Promise.all(
        uniquePairs.map(async ({ classId, periodId }) => {
          const res = await api.listSectionSubjects({
            query: { section_id: classId, period_id: periodId },
            throwOnError: true,
          });
          return extractData<SectionSubjectDto[]>(res) ?? [];
        }),
      );

      return {
        grades: Array.isArray(grades) ? grades : [],
        sectionSubjects: sectionSubjectLists.flat(),
        subjects: Array.isArray(subjects) ? subjects : [],
        schemes: Array.isArray(schemes) ? schemes : [],
      };
    },
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

/**
 * Fetch Attendance Logs
 */
export function useAttendanceQuery(filter?: {
  classId?: string;
  studentId?: string;
  date?: string;
}) {
  return useQuery({
    queryKey: queryKeys.assessment.attendance(
      filter?.classId || "",
      filter?.date || "",
    ),
    queryFn: async (): Promise<AttendanceDto[]> => {
      const res = await api.listAttendance({
        query: {
          section_id: filter?.classId,
          student_id: filter?.studentId,
          date: filter?.date,
        } as never,
        throwOnError: true,
      });
      const attendance = extractData<AttendanceDto[]>(res);
      if (!Array.isArray(attendance)) {
        throw new Error("The attendance response was not a list.");
      }
      return attendance;
    },
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

export function useStudentQuery(studentId?: string) {
  return useQuery({
    queryKey: queryKeys.student.detail(studentId ?? ""),
    queryFn: async (): Promise<StudentDto> => {
      if (!studentId) throw new Error("A student ID is required.");
      const res = await api.getStudent({
        path: { id: studentId },
        throwOnError: true,
      });
      const student = extractData<StudentDto>(res);
      if (!student || typeof student.id !== "string") {
        throw new Error("The student response was invalid.");
      }
      return student;
    },
    enabled: Boolean(studentId),
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

export function useDigitalIdTemplateQuery(
  organizationId?: string,
  entityType: "student" | "employee" = "student",
) {
  return useQuery({
    queryKey: queryKeys.report.templates({
      documentType: "ID_CARD",
      entityType,
      status: "published",
      organizationId,
    }),
    queryFn: async (): Promise<TemplateDto[]> => {
      const response = await api.listTemplates({
        query: {
          document_type: "ID_CARD",
          entity_type: entityType,
          status: "published",
        },
        throwOnError: true,
      });
      const templates = extractData<TemplateDto[]>(response);
      if (!Array.isArray(templates)) {
        throw new Error("The digital ID template response was not a list.");
      }
      return templates;
    },
    enabled: Boolean(organizationId),
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

export function useMyStudentQuery(
  enabled: boolean,
  expectedStudentId?: string | null,
) {
  return useQuery({
    queryKey: queryKeys.student.detail(expectedStudentId ?? "me"),
    queryFn: async (): Promise<StudentDto> => {
      const response = await api.getMyStudent({ throwOnError: true });
      const student = extractData<StudentDto>(response);
      if (!student || typeof student.id !== "string") {
        throw new Error("The student profile response was invalid.");
      }
      if (expectedStudentId && student.id !== expectedStudentId) {
        throw new Error(
          "The student profile does not match the active context.",
        );
      }
      return student;
    },
    enabled,
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

export function useLinkedStudentId(requestedId?: string) {
  const {
    effectiveContext,
    isLoading: isAuthLoading,
    refreshSessionData,
  } = useAuth();
  const { hasPermission } = useEffectiveContext();
  const ownStudentId = effectiveContext?.student_id ?? undefined;
  const isStudentRole = Boolean(ownStudentId);
  const resolvedRequestedId = requestedId === "me" ? ownStudentId : requestedId;
  const isDependent = Boolean(
    resolvedRequestedId &&
      effectiveContext?.dependents.some(
        (dependent) => dependent.student_id === resolvedRequestedId,
      ),
  );
  const isOwnStudent =
    Boolean(resolvedRequestedId) && ownStudentId === resolvedRequestedId;
  const canReadAnyStudent =
    Boolean(resolvedRequestedId) && hasPermission("student:read");
  const isLinked =
    Boolean(resolvedRequestedId) &&
    (isDependent || isOwnStudent || canReadAnyStudent);
  const isResolving = isAuthLoading && Boolean(requestedId);
  const identityMissing =
    !isAuthLoading && requestedId === "me" && !ownStudentId;

  return {
    studentId: isLinked ? resolvedRequestedId : undefined,
    isLinked,
    isResolving,
    isStudentRole,
    identityMissing,
    retryIdentity: refreshSessionData,
  };
}

export function isApiNotFoundError(error: unknown): boolean {
  if (error instanceof ApiRequestError) return error.status === 404;
  if (typeof error !== "object" || error === null) return false;

  const candidate = error as Record<string, unknown>;
  if (
    candidate.status === 404 ||
    candidate.statusCode === 404 ||
    candidate.code === "NOT_FOUND"
  ) {
    return true;
  }
  if (typeof candidate.error === "object" && candidate.error !== null) {
    const nestedError = candidate.error as Record<string, unknown>;
    return nestedError.code === "NOT_FOUND";
  }
  return false;
}

export function useStudentAttendanceQuery(studentId?: string) {
  return useQuery({
    queryKey: queryKeys.student.attendance(studentId ?? ""),
    queryFn: async (): Promise<AttendanceDto[]> => {
      if (!studentId) throw new Error("A student ID is required.");
      const res = await api.listStudentAttendance({
        path: { id: studentId },
        throwOnError: true,
      });
      const attendance = extractData<AttendanceDto[]>(res);
      if (!Array.isArray(attendance)) {
        throw new Error("The attendance response was not a list.");
      }
      return attendance;
    },
    enabled: Boolean(studentId),
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

export function useStudentBehaviorQuery(studentId?: string) {
  return useQuery({
    queryKey: queryKeys.student.behavior(studentId ?? ""),
    queryFn: async (): Promise<BehaviorRecordDto[]> => {
      if (!studentId) throw new Error("A student ID is required.");
      const response = await api.listStudentBehavior({
        path: { id: studentId },
        throwOnError: true,
      });
      const records = extractData<BehaviorRecordDto[]>(response);
      if (!Array.isArray(records)) {
        throw new Error("The behavior response was not a list.");
      }
      return records;
    },
    enabled: Boolean(studentId),
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

export interface StudentExamItem {
  schedule: ExamScheduleDto;
  session: ExamSessionDto;
  subject: SubjectDto | undefined;
}

export function useStudentExamsQuery(studentId?: string) {
  return useQuery({
    queryKey: queryKeys.student.exams(studentId ?? ""),
    queryFn: async (): Promise<StudentExamItem[]> => {
      if (!studentId) throw new Error("A student ID is required.");
      const enrollmentResponse = await api.listEnrollments({
        query: { student_id: studentId },
        throwOnError: true,
      });
      const enrollments = extractData<EnrollmentDto[]>(enrollmentResponse);
      if (!Array.isArray(enrollments)) {
        throw new Error("The enrollments response was not a list.");
      }

      const activeEnrollments = enrollments.filter(
        (enrollment) => enrollment.status === "active" && enrollment.section_id,
      );
      if (activeEnrollments.length === 0) return [];

      const classSubjectLists = await Promise.all(
        activeEnrollments.map((enrollment) => {
          if (!enrollment.section_id) {
            throw new Error("An active enrollment is missing its section.");
          }
          return api.listSectionSubjects({
            query: {
              section_id: enrollment.section_id,
              period_id: enrollment.period_id ?? "",
            },
            throwOnError: true,
          });
        }),
      );
      const classSubjects = classSubjectLists.flatMap((response) => {
        const items = extractData<SectionSubjectDto[]>(response);
        if (!Array.isArray(items)) {
          throw new Error("The class subjects response was not a list.");
        }
        return items.filter((item) => item.is_active);
      });
      if (classSubjects.length === 0) return [];

      const periodIds = [
        ...new Set(activeEnrollments.map((item) => item.period_id)),
      ];
      const [sessionResponses, subjectsResponse] = await Promise.all([
        Promise.all(
          periodIds.map((periodId) =>
            api.listSessions2({
              query: { period_id: periodId } as never,
              throwOnError: true,
            }),
          ),
        ),
        api.listSubjects({ throwOnError: true }),
      ]);
      const sessions = sessionResponses.flatMap((response) => {
        const items = extractData<ExamSessionDto[]>(response);
        if (!Array.isArray(items)) {
          throw new Error("The exam sessions response was not a list.");
        }
        return items;
      });
      const subjects = extractData<SubjectDto[]>(subjectsResponse);
      if (!Array.isArray(subjects)) {
        throw new Error("The subjects response was not a list.");
      }
      if (sessions.length === 0) return [];

      const schedulesResponse = await api.listSchedules({
        throwOnError: true,
      });
      const schedules = extractData<ExamScheduleDto[]>(schedulesResponse);
      if (!Array.isArray(schedules)) {
        throw new Error("The exam schedule response was not a list.");
      }
      const sessionById = new Map(
        sessions.map((session) => [session.id, session]),
      );
      const classSubjectById = new Map(
        classSubjects.map((classSubject) => [classSubject.id, classSubject]),
      );
      const subjectById = new Map(
        subjects.map((subject) => [subject.id, subject]),
      );

      return schedules
        .flatMap((schedule) => {
          const session = sessionById.get(schedule.exam_session_id);
          const classSubject = schedule.section_subject_id
            ? classSubjectById.get(schedule.section_subject_id)
            : undefined;
          if (!session || !classSubject) return [];
          return [
            {
              schedule,
              session,
              subject: subjectById.get(classSubject.subject_id),
            },
          ];
        })
        .sort(
          (a, b) =>
            a.schedule.exam_date.localeCompare(b.schedule.exam_date) ||
            a.schedule.start_time.localeCompare(b.schedule.start_time),
        );
    },
    enabled: Boolean(studentId),
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

export interface StudentScheduleItem {
  lesson: ScheduledLessonDto;
  timeSlot: TimeSlotDto;
  sectionSubject?: SectionSubjectDto;
  subject: SubjectDto | undefined;
  room: RoomDto | undefined;
}

export function useStudentScheduleQuery(studentId?: string) {
  return useQuery({
    queryKey: queryKeys.student.schedule(studentId ?? ""),
    queryFn: async (): Promise<StudentScheduleItem[]> => {
      if (!studentId) throw new Error("A student ID is required.");

      const enrollmentResponse = await api.listEnrollments({
        query: { student_id: studentId },
        throwOnError: true,
      });
      const enrollments = extractData<EnrollmentDto[]>(enrollmentResponse);
      if (!Array.isArray(enrollments)) {
        throw new Error("The enrollments response was not a list.");
      }
      const activeClasses = enrollments.flatMap((enrollment) =>
        enrollment.status === "active" && enrollment.section_id
          ? [
              {
                classId: enrollment.section_id,
                periodId: enrollment.period_id ?? "",
              },
            ]
          : [],
      );
      const classSubjectsByEnrollment = await Promise.all(
        activeClasses.map(async ({ classId, periodId }) => {
          const response = await api.listSectionSubjects({
            query: { section_id: classId, period_id: periodId },
            throwOnError: true,
          });
          const classSubjects = extractData<SectionSubjectDto[]>(response);
          if (!Array.isArray(classSubjects)) {
            throw new Error("The class subjects response was not a list.");
          }
          return classSubjects;
        }),
      );
      const classSubjects = classSubjectsByEnrollment.flat();
      const activeClassSubjects = classSubjects.filter(
        (classSubject) => classSubject.is_active,
      );
      const classSubjectIds = new Set(
        activeClassSubjects.map((classSubject) => classSubject.id),
      );
      if (classSubjectIds.size === 0) return [];

      const periods = [
        ...new Set(activeClasses.map(({ periodId }) => periodId)),
      ];
      const [
        lessonResponses,
        timeSlotResponses,
        subjectResponse,
        roomsResponse,
      ] = await Promise.all([
        Promise.all(
          activeClassSubjects.map((classSubject) =>
            api.listLessons({
              query: { section_subject_id: classSubject.id } as never,
              throwOnError: true,
            }),
          ),
        ),
        Promise.all(
          periods.map((periodId) =>
            api.listTimeSlots({
              query: { period_id: periodId } as never,
              throwOnError: true,
            }),
          ),
        ),
        api.listSubjects({ throwOnError: true }),
        api.listRooms({ throwOnError: true }).catch(() => null),
      ]);
      const lessons = lessonResponses.flatMap((response) => {
        const items = extractData<ScheduledLessonDto[]>(response);
        if (!Array.isArray(items)) {
          throw new Error("The lessons response was not a list.");
        }
        return items;
      });
      const timeSlots = timeSlotResponses.flatMap((response) => {
        const items = extractData<TimeSlotDto[]>(response);
        if (!Array.isArray(items)) {
          throw new Error("The time slots response was not a list.");
        }
        return items;
      });
      const subjects = extractData<SubjectDto[]>(subjectResponse);
      if (
        !Array.isArray(lessons) ||
        !Array.isArray(timeSlots) ||
        !Array.isArray(subjects)
      ) {
        throw new Error("The schedule response contained invalid data.");
      }

      const rooms = roomsResponse ? extractData<RoomDto[]>(roomsResponse) : [];
      const roomsById = new Map(
        (Array.isArray(rooms) ? rooms : []).map((room) => [room.id, room]),
      );
      const timeSlotsById = new Map(timeSlots.map((slot) => [slot.id, slot]));
      const subjectsById = new Map(
        subjects.map((subject) => [subject.id, subject]),
      );
      const classSubjectsById = new Map(
        activeClassSubjects.map((item) => [item.id, item]),
      );
      return lessons
        .flatMap((lesson) => {
          const timeSlot = timeSlotsById.get(lesson.time_slot_id);
          if (!timeSlot) return [];
          const classSubject = classSubjectsById.get(lesson.section_subject_id);
          return [
            {
              lesson,
              timeSlot,
              sectionSubject: classSubject,
              subject: classSubject
                ? subjectsById.get(classSubject.subject_id)
                : undefined,
              room: lesson.room_id ? roomsById.get(lesson.room_id) : undefined,
            },
          ];
        })
        .sort(
          (a, b) =>
            a.timeSlot.day_of_week - b.timeSlot.day_of_week ||
            a.timeSlot.slot_index - b.timeSlot.slot_index,
        );
    },
    enabled: Boolean(studentId),
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

/**
 * Fetch Student Fees and Payments
 */
type StudentFeePage = {
  items: StudentFeeDto[];
  page: number;
  total_pages: number;
};

export function useFeesQuery(studentId?: string) {
  return useInfiniteQuery({
    queryKey: [...queryKeys.finance.studentFees({ studentId }), "pages"],
    initialPageParam: 1,
    queryFn: async ({ pageParam, signal }): Promise<StudentFeePage> => {
      if (!studentId) throw new Error("A student ID is required.");
      const response = await api.listFees({
        query: {
          student_id: studentId,
          page: pageParam,
          sort_by: "due_date",
          sort_dir: "asc",
        } as never,
        signal,
        throwOnError: true,
      });
      return extractData<StudentFeePage>(response);
    },
    getNextPageParam: (page) =>
      page.page < page.total_pages ? page.page + 1 : undefined,
    enabled: Boolean(studentId),
    staleTime: STALE_TIME,
  });
}

type StudentFeeTotal = { currency: string; balance: string | number };

export type MobileStudentFeeItem = MobileStudentFeeItemDto;
export type MobileStudentPayment = MobileStudentPaymentDto;
export type MobileStudentStatementResponse = MobileStudentStatementDto;

export function useMobileStudentStatementQuery(studentId?: string) {
  const { orgId } = useAuth();
  return useQuery({
    queryKey: ["mobile", orgId, "student-statement", studentId],
    enabled: Boolean(studentId) && Boolean(orgId),
    staleTime: STALE_TIME,
    queryFn: async ({ signal }) => {
      if (!studentId) throw new Error("A student ID is required.");
      const response = await api.getMobileStudentStatement({
        path: { student_id: studentId },
        signal,
        throwOnError: true,
      });
      return extractData<MobileStudentStatementDto>(response);
    },
  });
}

export function useFeeTotalsQuery(studentId?: string) {
  return useQuery({
    queryKey: [...queryKeys.finance.studentFees({ studentId }), "summary"],
    queryFn: async ({ signal }) => {
      if (!studentId) throw new Error("A student ID is required.");
      const response = await api.summarizeStudentFees({
        query: { student_id: studentId },
        signal,
        throwOnError: true,
      });
      return extractData<StudentFeeTotal[]>(response);
    },
    enabled: Boolean(studentId),
    staleTime: STALE_TIME,
  });
}

/**
 * Fetch Guardians / Linked Parents for a Student
 */
export function useGuardiansQuery(studentId?: string) {
  return useQuery({
    queryKey: queryKeys.student.guardians(studentId || ""),
    queryFn: async (): Promise<GuardianDto[]> => {
      if (!studentId) throw new Error("A student ID is required.");
      const res = await api.listGuardians({
        query: { student_id: studentId },
        throwOnError: true,
      });
      const guardians = extractData<GuardianDto[]>(res);
      if (!Array.isArray(guardians)) {
        throw new Error("The guardians response was not a list.");
      }
      return guardians;
    },
    enabled: Boolean(studentId),
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

/**
 * Fetch User Profile and System Settings
 */
export function useUserQuery(userId?: string) {
  return useQuery({
    queryKey: queryKeys.auth.user(userId || ""),
    queryFn: async (): Promise<UserDto | null> => {
      if (!userId) throw new Error("A user ID is required.");
      const res = await api.getUser({
        path: { id: userId },
        throwOnError: true,
      });
      return extractData<UserDto>(res);
    },
    enabled: Boolean(userId),
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

export function useSystemSettingsQuery() {
  return useQuery({
    queryKey: queryKeys.org.settings(),
    queryFn: async (): Promise<OrganizationSettingsDto | null> => {
      const res = await api.getSettings({ throwOnError: true });
      return extractData<OrganizationSettingsDto>(res);
    },
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

/**
 * Mutation: Record Student Attendance
 */
export function useMarkAttendanceMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (variables: MarkAttendanceRequest) => {
      const res = await api.markAttendance({
        body: variables,
        throwOnError: true,
      });
      return extractData<AttendanceDto>(res);
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.assessment.all });
      queryClient.invalidateQueries({ queryKey: queryKeys.org.dashboard() });
    },
  });
}

export function useBatchMarkAttendanceMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (variables: BatchMarkAttendanceRequest) => {
      const response = await api.batchMarkAttendance({
        body: variables,
        throwOnError: true,
      });
      return extractData(response);
    },
    onSuccess: async (
      _data: unknown,
      variables: BatchMarkAttendanceRequest,
    ) => {
      await queryClient.invalidateQueries({
        queryKey: queryKeys.assessment.attendance(
          variables.section_id,
          variables.date,
        ),
      });
      await queryClient.invalidateQueries({
        queryKey: queryKeys.assessment.all,
      });
      for (const item of variables.items) {
        await queryClient.invalidateQueries({
          queryKey: queryKeys.student.attendance(item.student_id),
        });
      }
    },
  });
}

/**
 * Mutation: Record Assessment Grade
 */
export function useRecordGradeMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (variables: RecordGradeRequest) => {
      const res = await api.recordGrade({
        body: variables,
        throwOnError: true,
      });
      return extractData<GradeDto>(res);
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.assessment.all });
      queryClient.invalidateQueries({ queryKey: queryKeys.org.dashboard() });
    },
  });
}

export function useBatchRecordGradesMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (variables: BatchRecordGradesRequest) => {
      const response = await api.batchRecordGrades({
        body: variables,
        throwOnError: true,
      });
      return extractData(response);
    },
    onSuccess: async (_data: unknown, variables: BatchRecordGradesRequest) => {
      await queryClient.invalidateQueries({
        queryKey: queryKeys.assessment.all,
      });
      for (const item of variables.items) {
        await queryClient.invalidateQueries({
          queryKey: queryKeys.student.detail(item.student_id),
        });
      }
    },
  });
}

// ═══════════════════════════════════════════════════════════════
// NOTIFICATION QUERIES & MUTATIONS
// ═══════════════════════════════════════════════════════════════

const NOTIFICATION_STALE_TIME = 1000 * 60 * 2; // 2 minutes

export function useNotificationsQuery(params?: ListNotificationsParams) {
  return useQuery({
    queryKey: queryKeys.notifications.list(params),
    queryFn: async (): Promise<NotificationDto[]> => {
      return fetchNotifications(params);
    },
    staleTime: NOTIFICATION_STALE_TIME,
  });
}

export function useUnreadCountQuery() {
  return useQuery({
    queryKey: queryKeys.notifications.unreadCount(),
    queryFn: fetchUnreadCount,
    staleTime: NOTIFICATION_STALE_TIME,
    refetchInterval: 1000 * 60 * 2, // Poll every 2 minutes for badge
    retry: (failureCount, error) =>
      !(
        error instanceof Error &&
        error.message.toLowerCase().includes("license")
      ) && failureCount < 2,
  });
}

export function useMarkNotificationReadMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: markNotificationRead,
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: queryKeys.notifications.all,
      });
    },
  });
}

export function useMarkAllReadMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: markAllNotificationsRead,
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: queryKeys.notifications.all,
      });
    },
  });
}

export function useDismissNotificationMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: dismissNotification,
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: queryKeys.notifications.all,
      });
    },
  });
}

export function useDismissAllNotificationsMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: dismissAllNotifications,
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: queryKeys.notifications.all,
      });
    },
  });
}

export function useBulkApproveOverridesMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: bulkApproveOverrides,
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: queryKeys.workflow.all,
      });
    },
  });
}

export interface OverrideRequestFilter {
  status?: string;
  mine?: boolean;
  search?: string;
}

const APPROVALS_PAGE_SIZE = 30;

export function useOverrideRequestsQuery(filter: OverrideRequestFilter) {
  const { selectedInstitution } = useAuth();
  const orgId = selectedInstitution?.deployment_id ?? "";

  return useInfiniteQuery({
    queryKey: queryKeys.workflow.overrides(orgId, filter),
    queryFn: async ({ pageParam }): Promise<PaginatedOverrideRequestsDto> => {
      const response = await api.listOverrides({
        query: {
          status: filter.status,
          mine: filter.mine,
          search: filter.search || undefined,
          page: pageParam,
          page_size: APPROVALS_PAGE_SIZE,
        },
        throwOnError: true,
      });
      const payload = extractData<PaginatedOverrideRequestsDto>(response);
      return {
        items: Array.isArray(payload?.items) ? payload.items : [],
        page: payload?.page ?? pageParam,
        page_size: payload?.page_size ?? APPROVALS_PAGE_SIZE,
        total_count: payload?.total_count ?? 0,
        total_pages: payload?.total_pages ?? 1,
      };
    },
    initialPageParam: 1,
    getNextPageParam: (lastPage) =>
      lastPage.page < lastPage.total_pages ? lastPage.page + 1 : undefined,
    enabled: Boolean(orgId),
    staleTime: 30 * 1000,
  });
}

export function useApproveOverrideMutation(
  onTemporaryPassword: (password: string) => void,
) {
  const queryClient = useQueryClient();
  return useMutation({
    retry: false,
    mutationFn: async (input: { id: string; notes?: string }) => {
      const response = await api.approveOverride({
        path: { id: input.id },
        body: { notes: input.notes || undefined },
        throwOnError: true,
      });
      const result = extractData<{
        provisioning?: { temporary_password?: string | null } | null;
      }>(response);
      const password = result?.provisioning?.temporary_password;
      // Deliver the one-time credential without recording it as mutation data.
      if (password) onTemporaryPassword(password);
    },
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: queryKeys.workflow.all,
      });
    },
  });
}

export function useRejectOverrideMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (input: { id: string; notes?: string }) => {
      const response = await api.rejectOverride({
        path: { id: input.id },
        body: { notes: input.notes || undefined },
        throwOnError: true,
      });
      return extractData<OverrideRequestDto>(response);
    },
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: queryKeys.workflow.all,
      });
    },
  });
}

export type { AcademicIntelligenceDto };

export function useAcademicIntelligenceQuery(
  enabled: boolean,
  periodId?: string | null,
  sectionId?: string | null,
) {
  return useQuery({
    queryKey: [
      "academics",
      "intelligence",
      periodId ?? "active",
      sectionId ?? "all",
    ],
    queryFn: async ({ signal }): Promise<AcademicIntelligenceDto> => {
      const res = await api.getAcademicIntelligence({
        query: {
          ...(periodId ? { period_id: periodId } : {}),
          ...(sectionId && sectionId !== "all"
            ? { section_id: sectionId }
            : {}),
        },
        signal,
        throwOnError: true,
      });
      return extractData<AcademicIntelligenceDto>(res);
    },
    enabled,
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}

export function useAiChatMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (req: AiChatRequest): Promise<AiChatResponse> => {
      const response = await api.chat({
        body: req,
        throwOnError: true,
      });
      return extractData<AiChatResponse>(response);
    },
    onSuccess: (data) => {
      if (data.executed_tools?.length) {
        void queryClient.invalidateQueries({ queryKey: queryKeys.student.all });
      }
    },
  });
}

export interface LiveSectionSubjectOption {
  value: string;
  label: string;
}

export function useLiveSectionSubjectsQuery(isArabic: boolean, enabled = true) {
  return useQuery({
    queryKey: ["live", "form-section-subjects", isArabic],
    queryFn: async ({ signal }): Promise<LiveSectionSubjectOption[]> => {
      const [ssRes, secRes, subRes] = await Promise.all([
        api.listSectionSubjects({ signal }).catch(() => null),
        api.listSections({ signal }).catch(() => null),
        api.listSubjects({ signal }).catch(() => null),
      ]);
      const sectionSubjects = extractData<SectionSubjectDto[]>(ssRes) ?? [];
      const sections = extractData<SectionDto[]>(secRes) ?? [];
      const subjects = extractData<SubjectDto[]>(subRes) ?? [];
      const secMap = new Map(
        sections.map((s) => [s.id, isArabic && s.name_ar ? s.name_ar : s.name]),
      );
      const subMap = new Map(
        subjects.map((s) => [s.id, isArabic && s.name_ar ? s.name_ar : s.name]),
      );
      return sectionSubjects
        .filter((ss) => ss.is_active)
        .map((ss) => ({
          value: ss.id,
          label: `${secMap.get(ss.section_id) ?? ss.section_id} — ${subMap.get(ss.subject_id) ?? ss.subject_id}`,
        }));
    },
    enabled,
    staleTime: STALE_TIME,
    gcTime: GC_TIME,
  });
}
