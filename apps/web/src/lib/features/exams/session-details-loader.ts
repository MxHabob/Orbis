import { api } from "$lib/api";

export async function loadPeriodStudents(periodId: string) {
  const pageSize = 500;
  const loaded: any[] = [];
  const studentIds = new Set<string>();

  for (let page = 1; ; page += 1) {
    const result = await api.listStudents({
      period_id: periodId,
      status: "active",
      page,
      page_size: pageSize,
    });
    const newStudents = result.items.filter((item: any) => {
      const id = String(item.student?.id ?? item.id);
      if (studentIds.has(id)) return false;
      studentIds.add(id);
      return true;
    });
    loaded.push(...newStudents);

    if (result.items.length < pageSize) break;
    if (newStudents.length === 0) {
      throw new Error("Student pagination returned a repeated page");
    }
  }

  return loaded;
}

export async function loadPeriodEnrollments(periodId: string) {
  const pageSize = 500;
  const loaded: any[] = [];
  const enrollmentIds = new Set<string>();

  for (let page = 1; ; page += 1) {
    const result = await api.listEnrollments({
      period_id: periodId,
      status: "active",
      page,
      page_size: pageSize,
    });
    const newEnrollments = result.filter((item: any) => {
      if (enrollmentIds.has(item.id)) return false;
      enrollmentIds.add(item.id);
      return true;
    });
    loaded.push(...newEnrollments);

    if (result.length < pageSize) break;
    if (newEnrollments.length === 0) {
      throw new Error("Enrollment pagination returned a repeated page");
    }
  }

  return loaded;
}

export async function loadActiveTeachers() {
  const pageSize = 500;
  const loaded: any[] = [];

  for (let page = 1; ; page += 1) {
    const result = await api.listEmployees({
      employee_type: "teacher",
      status: "active",
      page,
      page_size: pageSize,
    });
    loaded.push(...result.items);
    if (result.items.length < pageSize) break;
  }

  return loaded;
}

export async function loadSessionDetails(
  sessionId: string,
  canRevealSecrets: boolean,
) {
  const loadedSession = await api.getExamSession(sessionId);
  const [
    loadedSchedules,
    loadedSeatingNumbers,
    loadedRooms,
    [loadedClasses, loadedSubjects],
    loadedTeachers,
    loadedEnrollments,
    loadedStudents,
  ] = await Promise.all([
    api.listExamSchedules(sessionId),
    api.listSeating(sessionId),
    api.listRooms(),
    Promise.all([api.listSections(), api.listSubjects()]),
    loadActiveTeachers(),
    loadPeriodEnrollments(loadedSession.period_id),
    loadPeriodStudents(loadedSession.period_id),
  ]);
  const activeSections = loadedClasses.filter(
    (section: any) => section.is_active,
  );
  const [loadedSectionSubjects, loadedProctors, loadedSecrets] =
    await Promise.all([
      Promise.all(
        activeSections.map((section: any) =>
          api.listSectionSubjects(section.id, loadedSession.period_id),
        ),
      ).then((sectionSubjectGroups) =>
        sectionSubjectGroups
          .flat()
          .filter((sectionSubject: any) => sectionSubject.is_active),
      ),
      Promise.all(
        loadedSchedules.map((schedule: any) => api.listProctors(schedule.id)),
      ).then((proctorGroups) => proctorGroups.flat()),
      canRevealSecrets
        ? Promise.all(
            loadedSchedules.map((schedule: any) =>
              api.listSecrets(schedule.id),
            ),
          ).then((secretGroups) => secretGroups.flat())
        : Promise.resolve([]),
    ]);

  return {
    session: loadedSession,
    schedules: loadedSchedules,
    seatingNumbers: loadedSeatingNumbers,
    secretNumbers: loadedSecrets,
    rooms: loadedRooms,
    classes: loadedClasses,
    schoolSubjects: loadedSubjects,
    teachers: loadedTeachers,
    enrollments: loadedEnrollments,
    students: loadedStudents,
    sectionSubjects: loadedSectionSubjects,
    proctors: loadedProctors,
  };
}
