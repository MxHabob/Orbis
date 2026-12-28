import { createQuery } from "@tanstack/svelte-query";
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import { formatDate } from "#lib/core/i18n";
import { toast } from "@orbis/ui";
import { Check, Pencil } from "@orbis/icons";
import type { SplitActionItem } from "#lib/shared/components/split-action-menu.svelte";
import {
  api,
  extractErrorMessage,
  queryKeys,
  type EnrollmentDto,
  type ExamScheduleDto,
  type ExamSessionDto,
  type ProctorDto,
  type RoomDto,
  type SeatingDto,
  type SectionDto,
  type SectionSubjectDto,
  type StudentDto,
  type SubjectDto,
} from "#lib/api";
import { confirmStore, effectiveContext } from "#lib/stores";
import {
  createClassesQuery,
  createPeriodsQuery,
  createRoomsQuery,
  createSubjectsQuery,
} from "#lib/features/academics";
import { academicPeriodChain } from "#lib/features/academics/period-chain";
import {
  loadPeriodEnrollments,
  loadPeriodStudents,
  resolveEffectiveEnrollments,
} from "#lib/features/exams/session-details-loader";
import { createAllEmployeesQuery } from "#lib/features/employees/queries";
import { createStudentsQuery } from "#lib/features/students/queries";
import {
  createDeleteProctorMutation,
  createBulkDeleteSeatingMutation,
  createDeleteSeatingMutation,
  createExamProctorsQuery,
  createExamSeatingQuery,
  createExamSessionQuery,
  createExamSubjectsQuery,
  createGenerateSeatingMutation,
  createUpdateExamHallMutation,
  createUpdateSessionMutation,
} from "#lib/features/exams/queries";
import type {
  SeatingDistributionMode,
  SeatingFillMode,
} from "#lib/features/exams/seating-distribution";

export function createExamSessionStudioState(
  getOrgId: () => string,
  getSessionId: () => string,
) {
  const isArabic = $derived(getLocale() === "ar");

  let selectedProctorScheduleId = $state("");
  let togglingRoomIds = $state<Set<string>>(new Set());

  // Permissions (strictly matching backend Permission enum)
  const canWriteSession = $derived(
    effectiveContext.hasPermission("exam_session:write"),
  );
  const canActivateSession = $derived(
    effectiveContext.hasPermission("exam_session:activate"),
  );
  const canWriteSchedule = $derived(
    effectiveContext.hasPermission("exam_schedule:write"),
  );
  const canManageRooms = $derived(
    effectiveContext.hasPermission("schedule:write"),
  );
  const canManageSeating = $derived(
    effectiveContext.hasPermission("seating_number:generate"),
  );
  const canManageProctors = $derived(
    effectiveContext.hasPermission("proctor:assign"),
  );
  const canGradeWrite = $derived(effectiveContext.hasPermission("grade:write"));
  const canApproveGrades = $derived(
    effectiveContext.hasPermission("grade:approve"),
  );
  const canGenerateSecrets = $derived(
    effectiveContext.hasPermission("secret_number:generate"),
  );
  const canRevealSecrets = $derived(
    effectiveContext.hasPermission("secret_number:reveal"),
  );

  // Core TanStack Queries
  const sessionQuery = createExamSessionQuery(getSessionId);
  const schedulesQuery = createExamSubjectsQuery(getSessionId);
  const seatingQuery = createExamSeatingQuery(getSessionId);
  const subjectsQuery = createSubjectsQuery(getOrgId);
  const sectionsQuery = createClassesQuery(getOrgId);
  const periodsQuery = createPeriodsQuery(getOrgId);
  const roomsQuery = createRoomsQuery(getOrgId);
  const studentsQuery = createStudentsQuery(getOrgId);
  const employeesQuery = createAllEmployeesQuery(getOrgId);

  const session = $derived(sessionQuery.data as ExamSessionDto | undefined);
  const schedules = $derived((schedulesQuery.data ?? []) as ExamScheduleDto[]);
  const seating = $derived((seatingQuery.data ?? []) as SeatingDto[]);
  const subjects = $derived((subjectsQuery.data ?? []) as SubjectDto[]);
  const sections = $derived((sectionsQuery.data ?? []) as SectionDto[]);
  const periods = $derived(periodsQuery.data ?? []);
  const rooms = $derived((roomsQuery.data ?? []) as RoomDto[]);
  const employees = $derived(employeesQuery.data?.items ?? []);

  // Hierarchical period chain
  const periodChain = $derived.by(() =>
    session?.period_id && periods.length > 0
      ? academicPeriodChain(session.period_id, periods)
      : [],
  );
  const periodIds = $derived(
    periodChain.length > 0
      ? periodChain.map((p) => p.id)
      : session?.period_id
        ? [session.period_id]
        : [],
  );

  const sectionSubjectsQuery = createQuery(() => ({
    queryKey: [...queryKeys.academic.all, "section-subjects", periodIds],
    queryFn: async () => {
      for (const pid of periodIds) {
        const items = await api.listSectionSubjects(undefined, pid);
        const active = items.filter(
          (item) =>
            item.is_active !== false &&
            (!item.status || item.status === "active"),
        );
        if (active.length > 0) return active;
      }
      return [];
    },
    enabled: periodIds.length > 0,
    staleTime: 5 * 60 * 1000,
  }));
  const sectionSubjects = $derived.by(() => {
    const activeSectionIds = new Set(
      sections.filter((s) => s.is_active !== false).map((s) => s.id),
    );
    const activeSubjectIds = new Set(
      subjects.filter((s) => s.is_active !== false).map((s) => s.id),
    );
    return ((sectionSubjectsQuery.data ?? []) as SectionSubjectDto[]).filter(
      (ss) =>
        ss.is_active !== false &&
        (!ss.status || ss.status === "active") &&
        (activeSectionIds.size === 0 || activeSectionIds.has(ss.section_id)) &&
        (activeSubjectIds.size === 0 || activeSubjectIds.has(ss.subject_id)),
    );
  });

  const scheduledSectionIds = $derived.by(() => {
    const ssMap = new Map(sectionSubjects.map((ss) => [ss.id, ss]));
    const ids = new Set<string>();
    for (const sched of schedules) {
      const ss = ssMap.get(sched.section_subject_id ?? "");
      if (ss?.section_id) ids.add(ss.section_id);
    }
    return [...ids];
  });

  const enrollmentsQuery = createQuery(() => ({
    queryKey: [
      ...queryKeys.student.all,
      "exam-session-enrollments",
      session?.period_id,
      periodIds,
    ],
    queryFn: () => loadPeriodEnrollments(periodIds),
    enabled: periodIds.length > 0,
    staleTime: 5 * 60 * 1000,
  }));
  const allPeriodEnrollments = $derived(
    (enrollmentsQuery.data ?? []) as EnrollmentDto[],
  );

  const effectiveEnrollments = $derived.by(() => {
    if (periodIds.length === 0 || scheduledSectionIds.length === 0) return [];
    return resolveEffectiveEnrollments(
      allPeriodEnrollments,
      periodIds,
      scheduledSectionIds,
    );
  });

  const enrollments = $derived(
    effectiveEnrollments.filter((e) => e.status === "active"),
  );
  const pendingEnrollmentCount = $derived(
    effectiveEnrollments.filter((e) => e.status === "pending_approval").length,
  );

  const candidateAssignments = $derived.by(() => {
    const unique = new Map<string, { periodId: string; sectionId: string }>();
    for (const enr of enrollments) {
      if (!enr.section_id) continue;
      unique.set(`${enr.period_id}:${enr.section_id}`, {
        periodId: enr.period_id,
        sectionId: enr.section_id,
      });
    }
    return [...unique.values()];
  });

  const candidateStudentsQuery = createQuery(() => ({
    queryKey: [
      ...queryKeys.student.all,
      "exam-session-students",
      getSessionId(),
      candidateAssignments.map((a) => `${a.periodId}:${a.sectionId}`),
    ],
    queryFn: () => loadPeriodStudents(candidateAssignments),
    enabled: candidateAssignments.length > 0,
    staleTime: 5 * 60 * 1000,
  }));

  const students = $derived.by(() => {
    const fromLoader = candidateStudentsQuery.data ?? [];
    if (fromLoader.length > 0) {
      return fromLoader.map((d) => {
        const fullName = [
          d.person?.first_name,
          d.person?.middle_name,
          d.person?.last_name,
        ]
          .filter(Boolean)
          .join(" ")
          .trim();
        const fullNameAr = [
          d.person?.first_name_ar,
          d.person?.middle_name_ar,
          d.person?.last_name_ar,
        ]
          .filter(Boolean)
          .join(" ")
          .trim();
        return {
          ...d.student,
          full_name: fullName || d.student.student_number || d.student.id,
          full_name_ar: fullNameAr || null,
        } as unknown as StudentDto;
      });
    }
    return (studentsQuery.data?.items ?? []) as unknown as StudentDto[];
  });

  const scheduleIds = $derived(schedules.map((s) => s.id));
  const proctorsQuery = createQuery(() => ({
    queryKey: [
      ...queryKeys.exam.all,
      "proctors-view",
      selectedProctorScheduleId || "all",
      selectedProctorScheduleId ? [] : scheduleIds,
    ],
    queryFn: async () => {
      if (selectedProctorScheduleId) {
        return api.listProctors(selectedProctorScheduleId);
      }
      const lists = await Promise.all(
        schedules.map((s) => api.listProctors(s.id)),
      );
      return lists.flat();
    },
    enabled: Boolean(selectedProctorScheduleId || schedules.length > 0),
    staleTime: 60 * 1000,
  }));
  const proctors = $derived((proctorsQuery.data ?? []) as ProctorDto[]);

  // Mutations
  const updateSessionMutation = createUpdateSessionMutation();
  const updateExamHallMutation = createUpdateExamHallMutation(getOrgId);
  const generateSeatingMutation = createGenerateSeatingMutation();
  const bulkDeleteSeatingMutation = createBulkDeleteSeatingMutation();
  const deleteSeatingMutation = createDeleteSeatingMutation();
  const deleteProctorMutation = createDeleteProctorMutation();

  // Lookups
  const subjectMap = $derived(new Map(subjects.map((s) => [s.id, s])));
  const sectionMap = $derived(new Map(sections.map((s) => [s.id, s])));
  const sectionSubjectMap = $derived(
    new Map(sectionSubjects.map((ss) => [ss.id, ss])),
  );
  const roomMap = $derived(new Map(rooms.map((r) => [r.id, r])));
  const studentMap = $derived(new Map(students.map((s) => [s.id, s])));
  const employeeMap = $derived(new Map(employees.map((e) => [e.id, e])));

  function displayName(
    item: { name?: string | null; name_ar?: string | null } | undefined,
    fallback = "—",
  ): string {
    if (!item) return fallback;
    if (isArabic) return item.name_ar || item.name || fallback;
    return item.name || fallback;
  }

  const sessionTitle = $derived(
    session
      ? isArabic
        ? (session as { name_ar?: string | null }).name_ar || session.name
        : session.name
      : m.common_exams_sessions_title(),
  );

  // Lifecycle locks
  const isScheduleUnlocked = $derived(
    !!session && (session.status === "draft" || session.status === "scheduled"),
  );
  const isNumbersUnlocked = $derived(
    !!session &&
      (session.status === "draft" ||
        session.status === "scheduled" ||
        session.status === "active"),
  );

  // Rooms & capacity
  const allRoomRows = $derived.by(() =>
    [...rooms]
      .sort((a, b) => {
        const aHall = Boolean((a as { is_exam_hall?: boolean }).is_exam_hall);
        const bHall = Boolean((b as { is_exam_hall?: boolean }).is_exam_hall);
        if (aHall !== bHall) return aHall ? -1 : 1;
        return displayName(a).localeCompare(displayName(b));
      })
      .map((r) => {
        const isExamHall = Boolean(
          (r as { is_exam_hall?: boolean }).is_exam_hall,
        );
        const assigned = seating.filter((s) => s.room_id === r.id).length;
        const capacity = Number(r.capacity ?? 0);
        return {
          id: r.id,
          name: displayName(r),
          capacity,
          assigned,
          remaining: Math.max(0, capacity - assigned),
          is_exam_hall: isExamHall,
        };
      }),
  );

  const activeExamHalls = $derived(allRoomRows.filter((r) => r.is_exam_hall));
  const activeExamHallsCount = $derived(activeExamHalls.length);
  const totalHallCapacity = $derived(
    activeExamHalls.reduce((sum, r) => sum + r.capacity, 0),
  );

  const readinessPct = $derived.by(() => {
    let score = 0;
    if (schedules.length > 0) score += 25;
    if (activeExamHallsCount > 0) score += 25;
    if (seating.length > 0) score += 25;
    if (proctors.length > 0 || (session && session.status !== "draft"))
      score += 25;
    return score;
  });

  // Seating & waiting candidates
  const seatedStudentIds = $derived(
    new Set(seating.map((item) => item.student_id)),
  );

  const waitingCandidates = $derived.by(() => {
    const seen = new Set<string>();
    const list: Array<{
      student_id: string;
      section_id: string | null;
      student_number: string;
    }> = [];
    for (const enr of enrollments) {
      if (seatedStudentIds.has(enr.student_id) || seen.has(enr.student_id)) {
        continue;
      }
      seen.add(enr.student_id);
      list.push({
        student_id: enr.student_id,
        section_id: enr.section_id ?? null,
        student_number: enr.student_number,
      });
    }
    return list;
  });

  const waitingRows = $derived.by(() =>
    waitingCandidates.map((item, idx) => {
      const st = studentMap.get(item.student_id);
      const sec = item.section_id ? sectionMap.get(item.section_id) : undefined;
      const fullNameAr = st?.full_name_ar || st?.name_ar;
      return {
        id: item.student_id,
        row_num: idx + 1,
        student_number: st?.student_number || item.student_number || "—",
        student_name: st
          ? isArabic
            ? fullNameAr || st.full_name
            : st.full_name
          : item.student_id,
        section: displayName(sec),
      };
    }),
  );

  const seatingRows = $derived.by(() =>
    seating.map((item, idx) => {
      const st = studentMap.get(item.student_id);
      const room = item.room_id ? roomMap.get(item.room_id) : undefined;
      const section = item.section_id
        ? sectionMap.get(item.section_id)
        : undefined;
      const fullNameAr = st?.full_name_ar || st?.name_ar;
      return {
        id: item.id,
        row_num: idx + 1,
        seating_number: item.seating_number,
        student_name: st
          ? isArabic
            ? fullNameAr || st.full_name
            : st.full_name
          : item.student_id,
        section: displayName(section),
        room: displayName(room),
      };
    }),
  );

  const proctorRows = $derived.by(() => {
    const schMap = new Map(schedules.map((s) => [s.id, s]));
    return proctors.map((p) => {
      const emp = employeeMap.get(p.teacher_id);
      const room = p.room_id ? roomMap.get(p.room_id) : undefined;
      const sch = schMap.get(p.exam_schedule_id);
      const ss = sch?.section_subject_id
        ? sectionSubjectMap.get(sch.section_subject_id)
        : undefined;
      const subj = ss ? subjectMap.get(ss.subject_id) : undefined;
      const sec = ss ? sectionMap.get(ss.section_id) : undefined;
      const scheduleName =
        subj || sec
          ? [subj ? displayName(subj) : "", sec ? displayName(sec) : ""]
              .filter(Boolean)
              .join(" — ")
          : "—";
      return {
        id: p.id,
        schedule_name: scheduleName,
        proctor_name: emp
          ? isArabic
            ? emp.full_name_ar || emp.full_name
            : emp.full_name
          : p.teacher_id,
        room: displayName(room),
        role: p.is_chief
          ? m.operations_ui_proctor_chief()
          : m.academics_exams_proctor(),
      };
    });
  });

  // Actions
  async function toggleExamHall(roomId: string, nextValue: boolean) {
    if (!canManageRooms || togglingRoomIds.has(roomId)) return;
    const nextSet = new Set(togglingRoomIds);
    nextSet.add(roomId);
    togglingRoomIds = nextSet;
    try {
      await updateExamHallMutation.mutateAsync({
        roomId,
        isExamHall: nextValue,
      });
    } catch (err) {
      toast.error(extractErrorMessage(err));
    } finally {
      const doneSet = new Set(togglingRoomIds);
      doneSet.delete(roomId);
      togglingRoomIds = doneSet;
    }
  }

  async function assignSeating(_payload: {
    studentId: string;
    seatingNumber: string;
    roomId: string | null;
  }) {
    toast.info(m.exams_seating_all_seated());
    return false;
  }

  async function generateSeating(options: {
    prefix: string;
    startNumber: number;
    numberingMode?: "global_sequential" | "per_grade_sequential";
    excludeLevels?: string[];
  }) {
    if (!session || !isNumbersUnlocked) return false;
    try {
      await generateSeatingMutation.mutateAsync({
        exam_session_id: session.id,
        prefix: options.prefix.trim() || undefined,
        start_number: options.startNumber > 0 ? options.startNumber : 1001,
        numbering_mode: options.numberingMode ?? "global_sequential",
        ordering: "alphabetical_ar",
        conflict_mode: "skip_existing",
        exclude_levels: options.excludeLevels ?? [],
        exclude_deprived: true,
      });
      toast.success(m.common_grades_save_success());
      return true;
    } catch (err) {
      toast.error(extractErrorMessage(err));
      return false;
    }
  }

  async function deleteSeatingIds(ids: string[]) {
    if (!session || ids.length === 0) return false;
    try {
      await bulkDeleteSeatingMutation.mutateAsync({
        ids,
        sessionId: session.id,
      });
      toast.success(m.common_alert_deleted_successfully());
      return true;
    } catch (err) {
      toast.error(extractErrorMessage(err));
      return false;
    }
  }

  async function deleteProctorIds(ids: string[]) {
    if (ids.length === 0) return false;
    const proctorById = new Map(proctors.map((p) => [p.id, p]));
    try {
      for (const id of ids) {
        const scheduleId =
          proctorById.get(id)?.exam_schedule_id ?? selectedProctorScheduleId;
        if (!scheduleId) continue;
        await deleteProctorMutation.mutateAsync({ id, scheduleId });
      }
      await proctorsQuery.refetch();
      toast.success(m.common_alert_deleted_successfully());
      return true;
    } catch (err) {
      toast.error(extractErrorMessage(err));
      return false;
    }
  }

  function statusConfirmDescription(target: string): string {
    switch (target) {
      case "scheduled":
        return m.exams_confirm_status_scheduled();
      case "active":
        return m.exams_confirm_status_active();
      case "grading":
        return m.exams_confirm_status_grading();
      case "completed":
        return m.exams_confirm_status_completed();
      case "archived":
        return m.exams_confirm_status_archived();
      default:
        return "";
    }
  }

  async function requestStatusTransition(target: string) {
    if (!session) return;
    const base = statusConfirmDescription(target);
    const description =
      target === "grading" && waitingRows.length > 0
        ? `${base}\n\n${m.exams_confirm_waiting_seating_warning({ count: waitingRows.length })}`
        : base;
    const confirmed = await confirmStore.prompt({
      title: m.exams_confirm_status_title(),
      description,
      confirmText: m.exams_action_confirm(),
      cancelText: m.common_action_cancel(),
      variant:
        target === "grading" || target === "archived"
          ? "destructive"
          : "default",
      requireHold:
        target === "active" || target === "grading" || target === "archived",
      forceCustomDialog: true,
    });
    if (!confirmed) return;
    try {
      await updateSessionMutation.mutateAsync({
        id: session.id,
        data: { status: target },
      });
      toast.success(m.common_grades_save_success());
    } catch (err) {
      toast.error(extractErrorMessage(err));
    }
  }

  const primaryStatusAction = $derived.by(() => {
    switch (session?.status) {
      case "draft":
        return {
          label: m.exams_status_action_approve_schedule(),
          target: "scheduled",
          icon: Check,
        };
      case "scheduled":
        return {
          label: m.exams_status_action_activate(),
          target: "active",
          icon: Check,
        };
      case "active":
        return {
          label: m.exams_status_action_start_grading(),
          target: "grading",
          icon: Check,
        };
      case "grading":
        return {
          label: m.common_exams_status_completed(),
          target: "completed",
          icon: Check,
        };
      case "completed":
        return {
          label: m.exams_status_action_archive(),
          target: "archived",
          icon: Check,
        };
      default:
        return { label: m.common_action_edit(), target: null, icon: Pencil };
    }
  });

  function buildStatusActions(onOpenEdit: () => void): SplitActionItem[] {
    if (!session) return [];
    const items: SplitActionItem[] = [];
    if (canWriteSession) {
      items.push({
        id: "edit",
        label: m.common_action_edit(),
        icon: Pencil,
        onSelect: onOpenEdit,
      });
    }
    if (canActivateSession) {
      if (session.status === "draft") {
        items.push(
          {
            id: "scheduled",
            label: m.exams_status_action_approve_schedule(),
            icon: Check,
            onSelect: () => void requestStatusTransition("scheduled"),
          },
          {
            id: "active",
            label: m.exams_status_action_activate(),
            icon: Check,
            onSelect: () => void requestStatusTransition("active"),
          },
        );
      } else if (session.status === "scheduled") {
        items.push({
          id: "active",
          label: m.exams_status_action_activate(),
          icon: Check,
          onSelect: () => void requestStatusTransition("active"),
        });
      } else if (session.status === "active") {
        items.push(
          {
            id: "grading",
            label: m.exams_status_action_start_grading(),
            icon: Check,
            onSelect: () => void requestStatusTransition("grading"),
          },
          {
            id: "completed",
            label: m.common_exams_status_completed(),
            icon: Check,
            onSelect: () => void requestStatusTransition("completed"),
          },
        );
      } else if (session.status === "grading") {
        items.push({
          id: "completed",
          label: m.common_exams_status_completed(),
          icon: Check,
          onSelect: () => void requestStatusTransition("completed"),
        });
      } else if (session.status === "completed") {
        items.push({
          id: "archived",
          label: m.exams_status_action_archive(),
          icon: Check,
          onSelect: () => void requestStatusTransition("archived"),
        });
      }
    }
    return items;
  }

  function proctorScheduleLabel(s: ExamScheduleDto): string {
    const ss = sectionSubjectMap.get(s.section_subject_id ?? "");
    const sub = ss ? subjectMap.get(ss.subject_id) : undefined;
    return `${displayName(sub)} (${formatDate(s.exam_date)})`;
  }

  return {
    get isArabic() {
      return isArabic;
    },
    get sessionQuery() {
      return sessionQuery;
    },
    get session() {
      return session;
    },
    get sessionTitle() {
      return sessionTitle;
    },
    get schedules() {
      return schedules;
    },
    get seating() {
      return seating;
    },
    get subjects() {
      return subjects;
    },
    get sections() {
      return sections;
    },
    get periods() {
      return periods;
    },
    get sectionSubjects() {
      return sectionSubjects;
    },
    get enrollments() {
      return enrollments;
    },
    get pendingEnrollmentCount() {
      return pendingEnrollmentCount;
    },
    get students() {
      return students;
    },
    get proctors() {
      return proctors;
    },
    get selectedProctorScheduleId() {
      return selectedProctorScheduleId;
    },
    set selectedProctorScheduleId(value: string) {
      selectedProctorScheduleId = value;
    },
    get allRoomRows() {
      return allRoomRows;
    },
    get activeExamHalls() {
      return activeExamHalls;
    },
    get activeExamHallsCount() {
      return activeExamHallsCount;
    },
    get totalHallCapacity() {
      return totalHallCapacity;
    },
    get togglingRoomIds() {
      return togglingRoomIds;
    },
    get readinessPct() {
      return readinessPct;
    },
    get waitingCandidates() {
      return waitingCandidates;
    },
    get waitingRows() {
      return waitingRows;
    },
    get seatingRows() {
      return seatingRows;
    },
    get proctorRows() {
      return proctorRows;
    },
    get isScheduleUnlocked() {
      return isScheduleUnlocked;
    },
    get isNumbersUnlocked() {
      return isNumbersUnlocked;
    },
    get canWriteSession() {
      return canWriteSession;
    },
    get canActivateSession() {
      return canActivateSession;
    },
    get canWriteSchedule() {
      return canWriteSchedule;
    },
    get canManageRooms() {
      return canManageRooms;
    },
    get canManageSeating() {
      return canManageSeating;
    },
    get canManageProctors() {
      return canManageProctors;
    },
    get canGradeWrite() {
      return canGradeWrite;
    },
    get canApproveGrades() {
      return canApproveGrades;
    },
    get canGenerateSecrets() {
      return canGenerateSecrets;
    },
    get canRevealSecrets() {
      return canRevealSecrets;
    },
    get isUpdatingStatus() {
      return updateSessionMutation.isPending;
    },
    get isGeneratingSeating() {
      return generateSeatingMutation.isPending;
    },
    get isAssigningSeating() {
      return false;
    },
    get primaryStatusAction() {
      return primaryStatusAction;
    },
    displayName,
    proctorScheduleLabel,
    buildStatusActions,
    requestStatusTransition,
    toggleExamHall,
    assignSeating,
    generateSeating,
    deleteSeatingIds,
    deleteProctorIds,
  };
}
