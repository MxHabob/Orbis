import { api, type EnrollmentDto, type StudentDetailDto } from "$lib/api";
import { academicPeriodChain } from "$lib/features/academics/period-chain";

const pageSize = 100; // The API caps pagination at 100 rows.

export async function collectPages<T>(
  fetchPage: (
    page: number,
    size: number,
  ) => Promise<{ items: T[]; totalPages?: number }>,
  key: (item: T) => string,
): Promise<T[]> {
  const byId = new Map<string, T>();
  for (let page = 1; ; page += 1) {
    const { items, totalPages } = await fetchPage(page, pageSize);
    if (!items.length && totalPages !== undefined && page <= totalPages) {
      throw new Error("Pagination ended before its reported total");
    }
    const before = byId.size;
    for (const item of items) byId.set(key(item), item);
    if (totalPages !== undefined ? page >= totalPages : items.length < pageSize)
      break;
    if (byId.size === before) {
      throw new Error("Pagination returned a repeated page");
    }
  }
  return [...byId.values()];
}

async function mapBatches<T, R>(
  items: T[],
  size: number,
  load: (item: T) => Promise<R>,
): Promise<R[]> {
  const results: R[] = [];
  for (let index = 0; index < items.length; index += size) {
    results.push(
      ...(await Promise.all(items.slice(index, index + size).map(load))),
    );
  }
  return results;
}

export async function loadPeriodStudents(
  assignments: Array<{ periodId: string; sectionId: string }>,
): Promise<StudentDetailDto[]> {
  const byId = new Map<string, StudentDetailDto>();
  await mapBatches(assignments, 4, async ({ periodId, sectionId }) => {
    const students = await collectPages(
      async (page, size) => {
        const result = await api.listStudents({
          period_id: periodId,
          class_id: sectionId,
          page,
          page_size: size,
        });
        return { items: result.items, totalPages: result.total_pages };
      },
      (item) => item.student.id,
    );
    for (const item of students) byId.set(item.student.id, item);
  });
  return [...byId.values()];
}

export async function loadPeriodEnrollments(
  periodIds: string[],
): Promise<EnrollmentDto[]> {
  const byId = new Map<string, EnrollmentDto>();
  await mapBatches(periodIds, 4, async (periodId) => {
    const enrollments = await collectPages(
      async (page, size) => ({
        items: await api.listEnrollments({
          period_id: periodId,
          page,
          page_size: size,
        }),
      }),
      (item) => item.id,
    );
    for (const item of enrollments) byId.set(item.id, item);
  });
  return [...byId.values()];
}

export function resolveEffectiveEnrollments(
  enrollments: EnrollmentDto[],
  periodIds: string[],
  sectionIds: string[],
): EnrollmentDto[] {
  const rank = new Map(periodIds.map((id, position) => [id, position]));
  const byStudent = new Map<string, EnrollmentDto>();
  for (const enrollment of enrollments) {
    const position = rank.get(enrollment.period_id);
    if (position === undefined) continue;
    const previous = byStudent.get(enrollment.student_id);
    const previousPosition = previous && rank.get(previous.period_id);
    if (
      !previous ||
      previousPosition === undefined ||
      position < previousPosition ||
      (position === previousPosition &&
        enrollment.updated_at > previous.updated_at)
    ) {
      byStudent.set(enrollment.student_id, enrollment);
    }
  }
  const scheduledSections = new Set(sectionIds);
  return [...byStudent.values()].filter(
    (enrollment) =>
      !!enrollment.section_id && scheduledSections.has(enrollment.section_id),
  );
}

export function selectEffectiveEnrollments(
  enrollments: EnrollmentDto[],
  periodIds: string[],
  sectionIds: string[],
): EnrollmentDto[] {
  return resolveEffectiveEnrollments(enrollments, periodIds, sectionIds).filter(
    (enrollment) => enrollment.status === "active",
  );
}

export async function loadActiveTeachers() {
  return collectPages(
    async (page, size) => {
      const result = await api.listEmployees({
        employee_type: "teacher",
        status: "active",
        page,
        page_size: size,
      });
      return { items: result.items, totalPages: result.total_pages };
    },
    (teacher) => teacher.id,
  );
}

export async function loadSessionDetails(
  sessionId: string,
  canRevealSecrets: boolean,
) {
  const session = await api.getExamSession(sessionId);
  const [schedules, seatingNumbers, rooms, classes, schoolSubjects, teachers] =
    await Promise.all([
      api.listExamSchedules(sessionId),
      api.listSeating(sessionId),
      api.listRooms(),
      api.listSections(),
      api.listSubjects(),
      loadActiveTeachers(),
    ]);

  // An exam session owns schedules. An offering without a schedule belongs to
  // the academic catalog, not to this session's control room.
  const scheduledOfferingIds = new Set(
    schedules.map((schedule) => schedule.section_subject_id),
  );
  const sectionSubjects = (
    await api.listSectionSubjects(undefined, session.period_id)
  ).filter((offering) => scheduledOfferingIds.has(offering.id));
  const sectionIds = [
    ...new Set(sectionSubjects.map((offering) => offering.section_id)),
  ];
  const periodChain = academicPeriodChain(
    session.period_id,
    await api.listAcademicPeriods(),
  );
  if (!periodChain.length) {
    throw new Error("Exam session academic period was not found");
  }
  const periodIds = periodChain.map((period) => period.id);
  const allEnrollments = await loadPeriodEnrollments(periodIds);
  const effectiveEnrollments = resolveEffectiveEnrollments(
    allEnrollments,
    periodIds,
    sectionIds,
  );
  const activeEnrollments = effectiveEnrollments.filter(
    (enrollment) => enrollment.status === "active",
  );
  const studentAssignments = [
    ...new Map(
      activeEnrollments.map((enrollment) => [
        `${enrollment.period_id}:${enrollment.section_id}`,
        { periodId: enrollment.period_id, sectionId: enrollment.section_id! },
      ]),
    ).values(),
  ];

  const [students, proctorGroups, secretGroups] = await Promise.all([
    loadPeriodStudents(studentAssignments),
    mapBatches(schedules, 6, (schedule) => api.listProctors(schedule.id)),
    canRevealSecrets
      ? mapBatches(schedules, 6, (schedule) => api.listSecrets(schedule.id))
      : Promise.resolve([]),
  ]);
  const activeStudentIds = new Set(
    activeEnrollments.map((enrollment) => enrollment.student_id),
  );
  const activeStudents = students.filter((student) =>
    activeStudentIds.has(student.student.id),
  );
  const visibleStudentIds = new Set(
    activeStudents.map((student) => student.student.id),
  );
  const assignedStudentIds = new Set([
    ...seatingNumbers.map((seat) => seat.student_id),
    ...secretGroups.flat().map((secret) => secret.student_id),
  ]);
  const missingAssignedIds = [...assignedStudentIds].filter(
    (id) => !visibleStudentIds.has(id),
  );
  const historicalStudents = await mapBatches(
    missingAssignedIds,
    6,
    async (id) => {
      try {
        return await api.getStudent(id);
      } catch {
        return null;
      }
    },
  );

  return {
    session,
    schedules,
    seatingNumbers,
    secretNumbers: secretGroups.flat(),
    rooms,
    classes,
    schoolSubjects,
    teachers,
    enrollments: activeEnrollments,
    pendingEnrollmentCount: effectiveEnrollments.filter(
      (enrollment) => enrollment.status === "pending_approval",
    ).length,
    students: [
      ...activeStudents,
      ...historicalStudents.filter((student) => student !== null),
    ],
    sectionSubjects,
    proctors: proctorGroups.flat(),
  };
}
