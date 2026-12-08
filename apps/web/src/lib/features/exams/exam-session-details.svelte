<script lang="ts">
import { goto } from "$app/navigation";
import { createQuery, useQueryClient } from "@tanstack/svelte-query";
import * as m from "$lib/paraglide/messages";
import { getLocale, localizeHref } from "$lib/paraglide/runtime";
import { formatDate } from "$lib/core/i18n";
import { Button } from "@orbis/ui/button";
import { Badge } from "@orbis/ui/badge";
import { Skeleton } from "@orbis/ui/skeleton";
import { Switch } from "@orbis/ui/switch";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@orbis/ui/tabs";
import { FormField, LoadingIndicator, toast } from "@orbis/ui";
import { Input } from "@orbis/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { Sheet, SheetContent, SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import {
  OrbisGrid,
  selectionColumn,
  type GridActionEvent,
  type OrbisColumnDef,
} from "@orbis/svelte-grid";
import { Check, Pencil, Plus, Trash } from "@orbis/icons";
import SplitActionMenu, {
  type SplitActionItem,
} from "$lib/shared/components/split-action-menu.svelte";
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
} from "$lib/api";
import { effectiveContext } from "$lib/stores";
import {
  createClassesQuery,
  createPeriodsQuery,
  createRoomsQuery,
  createSubjectsQuery,
} from "$lib/features/academics";
import { academicPeriodChain } from "$lib/features/academics/period-chain";
import {
  loadPeriodEnrollments,
  loadPeriodStudents,
  resolveEffectiveEnrollments,
} from "$lib/features/exams/session-details-loader";
import { createAllEmployeesQuery } from "$lib/features/employees/queries";
import { createStudentsQuery } from "$lib/features/students/queries";
import {
  createExamProctorsQuery,
  createExamSeatingQuery,
  createExamSessionQuery,
  createExamSubjectsQuery,
} from "$lib/features/exams/queries";
import EmptyState from "$lib/shared/components/empty-state.svelte";
import SessionCreateSheet from "$lib/features/exams/components/session-create-sheet.svelte";
import SubjectAddSheet from "$lib/features/exams/components/subject-add-sheet.svelte";
import BulkSubjectAddSheet from "$lib/features/exams/components/bulk-subject-add-sheet.svelte";
import ExamProctorAssignSheet from "$lib/features/exams/components/exam-proctor-assign-sheet.svelte";
import SecretGradeGrid from "$lib/features/exams/components/secret-grade-grid.svelte";
import ExamScheduleStudio from "$lib/features/exams/components/exam-schedule-studio.svelte";
import ControlStudioSidebar, {
  type ControlStudioTab,
} from "$lib/features/exams/components/control-studio-sidebar.svelte";
import ExamReports from "$lib/features/exams/exam-reports.svelte";

let { orgId, sessionId }: { orgId: string; sessionId: string } = $props();

const queryClient = useQueryClient();
const isArabic = $derived(getLocale() === "ar");

let activeTab = $state<ControlStudioTab>("schedules");
let isEditSessionOpen = $state(false);
let isAddSubjectOpen = $state(false);
let isBulkSubjectOpen = $state(false);
let isAssignProctorOpen = $state(false);
let selectedSeatingIdSet = $state<Set<string>>(new Set());
let selectedProctorIdSet = $state<Set<string>>(new Set());
let selectedProctorScheduleId = $state<string>("");
let isGeneratingSeating = $state(false);
let togglingRoomIds = $state<Set<string>>(new Set());
let isAssignSeatingOpen = $state(false);
let isAssigningSeating = $state(false);
let assignSeatingStudentId = $state("");
let assignSeatingRoomId = $state("");
let assignSeatingNumber = $state("");
let seatingViewMode = $state<"issued" | "waiting">("issued");
let isGenerateSeatingOpen = $state(false);
let generatePrefix = $state("SIT-");
let generateStartNumber = $state("1");
let selectedGenerateHallIds = $state<Set<string>>(new Set());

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

// Queries
const sessionQuery = createExamSessionQuery(() => sessionId);
const schedulesQuery = createExamSubjectsQuery(() => sessionId);
const seatingQuery = createExamSeatingQuery(() => sessionId);
const subjectsQuery = createSubjectsQuery(() => orgId);
const sectionsQuery = createClassesQuery(() => orgId);
const periodsQuery = createPeriodsQuery(() => orgId);
const roomsQuery = createRoomsQuery(() => orgId);
const studentsQuery = createStudentsQuery(() => orgId);
const employeesQuery = createAllEmployeesQuery(() => orgId);

const session = $derived(sessionQuery.data as ExamSessionDto | undefined);
const schedules = $derived((schedulesQuery.data ?? []) as ExamScheduleDto[]);
const seating = $derived((seatingQuery.data ?? []) as SeatingDto[]);
const subjects = $derived((subjectsQuery.data ?? []) as SubjectDto[]);
const sections = $derived((sectionsQuery.data ?? []) as SectionDto[]);
const periods = $derived(periodsQuery.data ?? []);
const rooms = $derived((roomsQuery.data ?? []) as RoomDto[]);
const employees = $derived(employeesQuery.data?.items ?? []);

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
    const groups = await Promise.all(
      periodIds.map((pid) => api.listSectionSubjects(undefined, pid)),
    );
    const byId = new Map<string, SectionSubjectDto>();
    for (const item of groups.flat()) {
      byId.set(item.id, item);
    }
    return [...byId.values()];
  },
  enabled: periodIds.length > 0,
  staleTime: 5 * 60 * 1000,
}));
const sectionSubjects = $derived(
  (sectionSubjectsQuery.data ?? []) as SectionSubjectDto[],
);

const scheduledSectionIds = $derived.by(() => {
  const ssMap = new Map(sectionSubjects.map((ss) => [ss.id, ss]));
  const ids = new Set<string>();
  for (const sched of schedules) {
    const ss = ssMap.get(sched.section_subject_id);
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
    sessionId,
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

$effect(() => {
  if (!selectedProctorScheduleId && schedules.length > 0) {
    selectedProctorScheduleId = schedules[0].id;
  } else if (
    selectedProctorScheduleId &&
    !schedules.some((s) => s.id === selectedProctorScheduleId)
  ) {
    selectedProctorScheduleId = schedules[0]?.id ?? "";
  }
});

const proctorsQuery = createExamProctorsQuery(() => selectedProctorScheduleId);
const proctors = $derived((proctorsQuery.data ?? []) as ProctorDto[]);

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

const readinessPct = $derived.by(() => {
  let score = 0;
  if (schedules.length > 0) score += 25;
  if (activeExamHallsCount > 0) score += 25;
  if (seating.length > 0) score += 25;
  if (proctors.length > 0 || (session && session.status !== "draft"))
    score += 25;
  return score;
});

// Grids
const scheduleRows = $derived.by(() =>
  schedules.map((s) => {
    const ss = sectionSubjectMap.get(s.section_subject_id);
    const sub = ss ? subjectMap.get(ss.subject_id) : undefined;
    const sec = ss ? sectionMap.get(ss.section_id) : undefined;
    return {
      id: s.id,
      subject: displayName(sub),
      section: displayName(sec),
      exam_date: formatDate(s.exam_date),
      time: `${s.start_time} – ${s.end_time}`,
    };
  }),
);

const scheduleColumns: OrbisColumnDef[] = $derived([
  ...(canWriteSchedule ? [selectionColumn()] : []),
  { prop: "subject", name: m.exams_col_subject(), size: 240, readonly: true },
  { prop: "section", name: m.exams_col_section(), size: 180, readonly: true },
  { prop: "exam_date", name: m.exams_col_date(), size: 150, readonly: true },
  { prop: "time", name: m.exams_col_time(), size: 160, readonly: true },
]);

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
    const fullNameAr = (st as { full_name_ar?: string | null } | undefined)
      ?.full_name_ar;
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

const waitingColumns: OrbisColumnDef[] = $derived([
  { prop: "row_num", name: "#", size: 56, readonly: true },
  {
    prop: "student_number",
    name: m.exams_student_number_header(),
    size: 140,
    readonly: true,
  },
  {
    prop: "student_name",
    name: m.exams_col_student(),
    size: 240,
    readonly: true,
  },
  { prop: "section", name: m.exams_col_section(), size: 180, readonly: true },
]);

const seatingRows = $derived.by(() =>
  seating.map((item, idx) => {
    const st = studentMap.get(item.student_id);
    const room = item.room_id ? roomMap.get(item.room_id) : undefined;
    const fullNameAr = (st as { full_name_ar?: string | null } | undefined)
      ?.full_name_ar;
    return {
      id: item.id,
      row_num: idx + 1,
      seating_number: item.seating_number,
      student_name: st
        ? isArabic
          ? fullNameAr || st.full_name
          : st.full_name
        : item.student_id,
      room: displayName(room),
    };
  }),
);

const seatingColumns: OrbisColumnDef[] = $derived([
  ...(canManageSeating ? [selectionColumn()] : []),
  { prop: "row_num", name: "#", size: 56, readonly: true },
  {
    prop: "seating_number",
    name: m.common_exams_detail_seating(),
    size: 160,
    readonly: true,
  },
  {
    prop: "student_name",
    name: m.exams_col_student(),
    size: 240,
    readonly: true,
  },
  { prop: "room", name: m.exams_col_room(), size: 160, readonly: true },
]);

const proctorRows = $derived.by(() =>
  proctors.map((p) => {
    const emp = employeeMap.get(p.teacher_id);
    const room = p.room_id ? roomMap.get(p.room_id) : undefined;
    return {
      id: p.id,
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
  }),
);

const proctorColumns: OrbisColumnDef[] = $derived([
  ...(canManageProctors ? [selectionColumn()] : []),
  {
    prop: "proctor_name",
    name: m.academics_exams_proctor(),
    size: 240,
    readonly: true,
  },
  { prop: "room", name: m.exams_col_room(), size: 160, readonly: true },
  { prop: "role", name: m.exams_col_role(), size: 120, readonly: true },
]);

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

const selectedHallsRemainingCapacity = $derived(
  activeExamHalls
    .filter((r) => selectedGenerateHallIds.has(r.id))
    .reduce((sum, r) => sum + r.remaining, 0),
);

async function toggleExamHall(roomId: string, nextValue: boolean) {
  if (!canManageRooms || togglingRoomIds.has(roomId)) return;
  const nextSet = new Set(togglingRoomIds);
  nextSet.add(roomId);
  togglingRoomIds = nextSet;
  try {
    await api.updateRoom(roomId, { is_exam_hall: nextValue });
    await queryClient.invalidateQueries({
      queryKey: queryKeys.scheduling.rooms(orgId),
    });
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    const doneSet = new Set(togglingRoomIds);
    doneSet.delete(roomId);
    togglingRoomIds = doneSet;
  }
}

function proctorScheduleLabel(s: ExamScheduleDto): string {
  const ss = sectionSubjectMap.get(s.section_subject_id);
  const sub = ss ? subjectMap.get(ss.subject_id) : undefined;
  return `${displayName(sub)} (${formatDate(s.exam_date)})`;
}

function handleSeatingGridAction(event: GridActionEvent) {
  if (event.actionId === "toggle-select") {
    const next = new Set(selectedSeatingIdSet);
    const id = String(event.row.id);
    if (event.selected) next.add(id);
    else next.delete(id);
    selectedSeatingIdSet = next;
  } else if (event.actionId === "select-all") {
    selectedSeatingIdSet = event.selected
      ? new Set(event.selectedIds ?? [])
      : new Set();
  }
}

function handleProctorGridAction(event: GridActionEvent) {
  if (event.actionId === "toggle-select") {
    const next = new Set(selectedProctorIdSet);
    const id = String(event.row.id);
    if (event.selected) next.add(id);
    else next.delete(id);
    selectedProctorIdSet = next;
  } else if (event.actionId === "select-all") {
    selectedProctorIdSet = event.selected
      ? new Set(event.selectedIds ?? [])
      : new Set();
  }
}

async function handleDeleteSelectedSeating() {
  if (selectedSeatingIdSet.size === 0) return;
  try {
    await Promise.all(
      [...selectedSeatingIdSet].map((id) => api.deleteSeating(id)),
    );
    selectedSeatingIdSet = new Set();
    await queryClient.invalidateQueries({
      queryKey: queryKeys.exam.seating(sessionId),
    });
    toast.success(m.common_alert_deleted_successfully());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}

async function handleDeleteSelectedProctors() {
  if (selectedProctorIdSet.size === 0 || !selectedProctorScheduleId) return;
  try {
    await Promise.all(
      [...selectedProctorIdSet].map((id) => api.deleteProctor(id)),
    );
    selectedProctorIdSet = new Set();
    await queryClient.invalidateQueries({
      queryKey: queryKeys.exam.proctors(selectedProctorScheduleId),
    });
    toast.success(m.common_alert_deleted_successfully());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}

async function handleAssignSeatingSubmit(event: SubmitEvent) {
  event.preventDefault();
  if (!session || !assignSeatingStudentId || !assignSeatingNumber.trim())
    return;
  isAssigningSeating = true;
  try {
    await api.assignSeating({
      exam_session_id: session.id,
      student_id: assignSeatingStudentId,
      seating_number: assignSeatingNumber.trim(),
      room_id: assignSeatingRoomId || null,
    });
    isAssignSeatingOpen = false;
    await queryClient.invalidateQueries({
      queryKey: queryKeys.exam.seating(sessionId),
    });
    toast.success(m.common_grades_save_success());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isAssigningSeating = false;
  }
}

const seatingSplitActions = $derived.by<SplitActionItem[]>(() => {
  const items: SplitActionItem[] = [
    {
      id: "assign-seating",
      label: m.exams_action_assign(),
      icon: Plus,
      onSelect: () => {
        assignSeatingStudentId = "";
        assignSeatingRoomId = "";
        assignSeatingNumber = "";
        isAssignSeatingOpen = true;
      },
    },
  ];
  if (selectedSeatingIdSet.size > 0) {
    items.push({
      id: "delete-seating",
      label: `${m.common_action_delete()} (${selectedSeatingIdSet.size})`,
      icon: Trash,
      destructive: true,
      separatorBefore: true,
      onSelect: handleDeleteSelectedSeating,
    });
  }
  return items;
});

const proctorSplitActions = $derived.by<SplitActionItem[]>(() => {
  const items: SplitActionItem[] = [];
  if (selectedProctorIdSet.size > 0) {
    items.push({
      id: "delete-proctor",
      label: `${m.common_action_delete()} (${selectedProctorIdSet.size})`,
      icon: Trash,
      destructive: true,
      onSelect: handleDeleteSelectedProctors,
    });
  }
  return items;
});

let isUpdatingSessionStatus = $state(false);

async function handleSessionStatusChange(status: string) {
  if (!session) return;
  isUpdatingSessionStatus = true;
  try {
    await api.updateExamSession(session.id, { status });
    await queryClient.invalidateQueries({
      queryKey: queryKeys.exam.session(sessionId),
    });
    toast.success(m.common_grades_save_success());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isUpdatingSessionStatus = false;
  }
}

const sessionHeaderActions = $derived.by<SplitActionItem[]>(() => {
  if (!session) return [];
  const items: SplitActionItem[] = [];
  if (canWriteSession) {
    items.push({
      id: "edit",
      label: m.common_action_edit(),
      icon: Pencil,
      onSelect: () => (isEditSessionOpen = true),
    });
  }
  if (canActivateSession) {
    if (session.status === "draft") {
      items.push(
        {
          id: "scheduled",
          label: m.academics_schedule_apply_proposed(),
          icon: Check,
          onSelect: () => handleSessionStatusChange("scheduled"),
        },
        {
          id: "active",
          label: m.exams_status_action_activate(),
          icon: Check,
          onSelect: () => handleSessionStatusChange("active"),
        },
      );
    } else if (session.status === "scheduled") {
      items.push({
        id: "active",
        label: m.exams_status_action_activate(),
        icon: Check,
        onSelect: () => handleSessionStatusChange("active"),
      });
    } else if (session.status === "active") {
      items.push(
        {
          id: "grading",
          label: m.exams_status_action_start_grading(),
          icon: Check,
          onSelect: () => handleSessionStatusChange("grading"),
        },
        {
          id: "completed",
          label: m.common_exams_status_completed(),
          icon: Check,
          onSelect: () => handleSessionStatusChange("completed"),
        },
      );
    } else if (session.status === "grading") {
      items.push({
        id: "completed",
        label: m.common_exams_status_completed(),
        icon: Check,
        onSelect: () => handleSessionStatusChange("completed"),
      });
    } else if (session.status === "completed") {
      items.push({
        id: "archived",
        label: m.exams_status_action_archive(),
        icon: Check,
        onSelect: () => handleSessionStatusChange("archived"),
      });
    }
  }
  return items;
});

function handlePrimarySessionAction() {
  if (!session) return;
  if (canActivateSession) {
    if (session.status === "draft") {
      void handleSessionStatusChange("scheduled");
      return;
    }
    if (session.status === "scheduled") {
      void handleSessionStatusChange("active");
      return;
    }
    if (session.status === "active") {
      void handleSessionStatusChange("grading");
      return;
    }
    if (session.status === "grading") {
      void handleSessionStatusChange("completed");
      return;
    }
    if (session.status === "completed") {
      void handleSessionStatusChange("archived");
      return;
    }
  }
  if (canWriteSession) {
    isEditSessionOpen = true;
  }
}

function openGenerateSeatingSheet() {
  if (!session) return;
  if (enrollments.length === 0) {
    toast.error(
      schedules.length === 0
        ? m.exams_seating_empty_no_schedules()
        : m.exams_seating_empty_no_enrollments(),
    );
    return;
  }
  if (waitingCandidates.length === 0) {
    toast.info(m.exams_seating_all_seated());
    return;
  }
  selectedGenerateHallIds = new Set(activeExamHalls.map((r) => r.id));
  generatePrefix = "SIT-";
  generateStartNumber = String(seating.length + 1);
  isGenerateSeatingOpen = true;
}

function toggleGenerateHall(roomId: string, checked: boolean) {
  const next = new Set(selectedGenerateHallIds);
  if (checked) next.add(roomId);
  else next.delete(roomId);
  selectedGenerateHallIds = next;
}

async function handleGenerateSeatingSubmit(event: SubmitEvent) {
  event.preventDefault();
  if (!session) return;
  const studentIds = waitingCandidates.map((c) => c.student_id);
  if (studentIds.length === 0) {
    toast.info(m.exams_seating_all_seated());
    return;
  }
  const parsedStart = Number.parseInt(generateStartNumber, 10);
  isGeneratingSeating = true;
  try {
    await api.generateSeating({
      exam_session_id: session.id,
      prefix: generatePrefix.trim() || "SIT-",
      start_number:
        Number.isFinite(parsedStart) && parsedStart > 0 ? parsedStart : 1,
      room_ids: [...selectedGenerateHallIds],
      student_ids: studentIds,
    });
    isGenerateSeatingOpen = false;
    await queryClient.invalidateQueries({
      queryKey: queryKeys.exam.seating(sessionId),
    });
    toast.success(m.common_grades_save_success());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isGeneratingSeating = false;
  }
}
</script>

{#if sessionQuery.isPending}
  <div class="flex h-full w-full flex-col gap-4 p-6">
    <Skeleton class="h-12 w-full" />
    <Skeleton class="h-96 w-full" />
  </div>
{:else if sessionQuery.isError || !session}
  <div class="flex h-full w-full items-center justify-center p-6">
    <EmptyState
      title={m.common_exams_sessions_title()}
      description={sessionQuery.error ? extractErrorMessage(sessionQuery.error) : ""}
      actionLabel={m.common_action_back()}
      onaction={() => goto(localizeHref(`/${orgId}/academics/exams`))}
    />
  </div>
{:else}
  <div class="@container/workspace flex h-full w-full flex-col overflow-hidden bg-background font-sans text-start select-none @min-[52rem]/workspace:flex-row">
    <ControlStudioSidebar
      bind:activeTab
      {session}
      {sessionTitle}
      schedulesCount={schedules.length}
      hallsCount={activeExamHallsCount}
      seatingCount={seating.length}
      proctorsCount={proctors.length}
      candidatesCount={enrollments.length}
      {pendingEnrollmentCount}
      {readinessPct}
      {canWriteSession}
      {canActivateSession}
      isUpdatingStatus={isUpdatingSessionStatus}
      headerActions={sessionHeaderActions}
      onPrimaryAction={handlePrimarySessionAction}
      onEdit={() => (isEditSessionOpen = true)}
      onBack={() => goto(localizeHref(`/${orgId}/academics/exams`))}
    />

    <main class="flex min-w-0 flex-1 flex-col gap-3 overflow-hidden bg-background p-4">
      {#if activeTab === "schedules"}
        <ExamScheduleStudio
          {orgId}
          {session}
          {schedules}
          {sections}
          {sectionSubjects}
          {subjects}
          canEdit={canWriteSchedule}
          canActivate={canActivateSession}
          onAddSubject={() => (isAddSubjectOpen = true)}
          onBulkAdd={() => (isBulkSubjectOpen = true)}
          onInspectSchedule={() => (activeTab = "secret_control")}
        />
      {:else if activeTab === "halls"}
        <section class="flex min-h-0 flex-1 flex-col gap-3 overflow-hidden">
          <div class="flex shrink-0 flex-wrap items-center justify-between gap-2">
            <div class="flex items-center gap-2">
              <h2 class="text-sm font-medium text-foreground">
                {m.common_exams_stat_halls()}
              </h2>
              <Badge variant="outline" class="tabular-nums">
                {activeExamHallsCount} / {allRoomRows.length}
              </Badge>
            </div>
            <div class="flex items-center gap-3 text-xs text-muted-foreground tabular-nums">
              <span>{m.common_org_unit_capacity()}: {totalHallCapacity}</span>
              <span>·</span>
              <span>{m.exams_seating_candidates_title()}: {enrollments.length}</span>
            </div>
          </div>
          <div class="min-h-0 flex-1 overflow-y-auto rounded-md border border-border/80 bg-card">
            {#if allRoomRows.length === 0}
              <EmptyState
                title={m.common_dt_empty()}
                description={m.common_exams_stat_halls()}
              />
            {:else}
              <table class="w-full text-start text-sm">
                <thead class="sticky top-0 z-10 border-b border-border/60 bg-muted/40 text-xs text-muted-foreground">
                  <tr>
                    <th class="px-4 py-2.5 text-start font-medium">{m.exams_col_room()}</th>
                    <th class="px-4 py-2.5 text-center font-medium">{m.common_org_unit_capacity()}</th>
                    <th class="px-4 py-2.5 text-center font-medium">{m.common_exams_detail_seating()}</th>
                    <th class="px-4 py-2.5 text-center font-medium">{m.academic_calendar_remaining()}</th>
                    <th class="px-4 py-2.5 text-center font-medium">{m.common_exams_stat_halls()}</th>
                  </tr>
                </thead>
                <tbody class="divide-y divide-border/50">
                  {#each allRoomRows as room (room.id)}
                    <tr class="transition-colors hover:bg-muted/20">
                      <td class="px-4 py-2.5 font-medium text-foreground">
                        {room.name}
                      </td>
                      <td class="px-4 py-2.5 text-center tabular-nums text-muted-foreground">
                        {room.capacity}
                      </td>
                      <td class="px-4 py-2.5 text-center tabular-nums text-muted-foreground">
                        {room.assigned}
                      </td>
                      <td class="px-4 py-2.5 text-center tabular-nums text-muted-foreground">
                        {room.remaining}
                      </td>
                      <td class="px-4 py-2.5 text-center">
                        <div class="inline-flex items-center justify-center">
                          <Switch
                            checked={room.is_exam_hall}
                            disabled={!canManageRooms || togglingRoomIds.has(room.id)}
                            aria-label={`${m.common_exams_stat_halls()} — ${room.name}`}
                            onCheckedChange={(checked) => toggleExamHall(room.id, checked)}
                          />
                        </div>
                      </td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            {/if}
          </div>
        </section>
      {:else if activeTab === "seating"}
        <section class="flex min-h-0 flex-1 flex-col gap-3 overflow-hidden">
          <div class="flex shrink-0 flex-wrap items-center justify-between gap-2">
            <div class="flex flex-wrap items-center gap-2">
              <div class="flex items-center rounded-md border border-border/80 bg-card p-0.5">
                <Button
                  variant={seatingViewMode === "issued" ? "secondary" : "ghost"}
                  size="xs"
                  class="h-7 gap-1.5 px-2.5 text-xs"
                  onclick={() => (seatingViewMode = "issued")}
                >
                  <span>{m.exams_seating_issued_title()}</span>
                  <Badge variant="outline" class="px-1.5 py-0 text-[10px] tabular-nums">
                    {seating.length}
                  </Badge>
                </Button>
                <Button
                  variant={seatingViewMode === "waiting" ? "secondary" : "ghost"}
                  size="xs"
                  class="h-7 gap-1.5 px-2.5 text-xs"
                  onclick={() => (seatingViewMode = "waiting")}
                >
                  <span>{m.exams_seating_waiting_tab()}</span>
                  <Badge variant="outline" class="px-1.5 py-0 text-[10px] tabular-nums">
                    {waitingRows.length}
                  </Badge>
                </Button>
              </div>
            </div>
            {#if canManageSeating}
              <SplitActionMenu
                label={m.common_exams_actions_generate_seating()}
                menuLabel={m.operations_ui_actions()}
                variant="lime"
                size="sm"
                disabled={isGeneratingSeating}
                actions={seatingSplitActions}
                onprimary={openGenerateSeatingSheet}
              />
            {/if}
          </div>
          <div class="min-h-0 flex-1 overflow-hidden rounded-md border border-border/80 bg-card">
            {#if seatingViewMode === "waiting"}
              {#if waitingRows.length === 0}
                <EmptyState
                  title={seating.length > 0 ? m.exams_seating_all_seated() : m.exams_seating_candidates_title()}
                  description={schedules.length === 0 ? m.exams_seating_empty_no_schedules() : m.exams_seating_empty_no_enrollments()}
                />
              {:else}
                <OrbisGrid
                  columns={waitingColumns}
                  source={waitingRows}
                  rowIdKey="id"
                  height="100%"
                  rowSize={36}
                  headerRowSize={34}
                  rtl={isArabic}
                  readonly
                  fixedRows
                  toolbar={false}
                />
              {/if}
            {:else if seating.length === 0}
              <EmptyState
                title={m.exams_seating_empty()}
                description={m.exams_seating_candidates_title()}
                actionLabel={canManageSeating ? m.common_exams_actions_generate_seating() : ""}
                onaction={canManageSeating ? openGenerateSeatingSheet : undefined}
              />
            {:else}
              <OrbisGrid
                columns={seatingColumns}
                source={seatingRows}
                rowIdKey="id"
                height="100%"
                rowSize={36}
                headerRowSize={34}
                rtl={isArabic}
                readonly
                fixedRows
                selectedRowIds={selectedSeatingIdSet}
                toolbar={false}
                onaction={handleSeatingGridAction}
              />
            {/if}
          </div>
        </section>
      {:else if activeTab === "proctors"}
        <section class="flex min-h-0 flex-1 flex-col gap-3 overflow-hidden">
          <div class="flex shrink-0 flex-wrap items-center justify-between gap-2">
            <div class="flex flex-wrap items-center gap-2">
              <h2 class="text-sm font-medium text-foreground">
                {m.common_exams_stat_proctors()}
              </h2>
              <Badge variant="outline" class="tabular-nums">
                {proctors.length}
              </Badge>
              {#if schedules.length > 0}
                <div class="w-60">
                  <Select type="single" bind:value={selectedProctorScheduleId}>
                    <SelectTrigger class="h-8 bg-card text-xs">
                      {(() => {
                        const sched = schedules.find(
                          (s) => s.id === selectedProctorScheduleId,
                        );
                        return sched
                          ? proctorScheduleLabel(sched)
                          : m.exams_secret_select_schedule();
                      })()}
                    </SelectTrigger>
                    <SelectContent>
                      {#each schedules as sched (sched.id)}
                        <SelectItem value={sched.id}>
                          {proctorScheduleLabel(sched)}
                        </SelectItem>
                      {/each}
                    </SelectContent>
                  </Select>
                </div>
              {/if}
            </div>
            {#if canManageProctors}
              {#if proctorSplitActions.length > 0}
                <SplitActionMenu
                  label={m.exams_action_assign()}
                  menuLabel={m.operations_ui_actions()}
                  icon={Plus}
                  variant="lime"
                  size="sm"
                  disabled={schedules.length === 0}
                  actions={proctorSplitActions}
                  onprimary={() => (isAssignProctorOpen = true)}
                />
              {:else}
                <Button
                  variant="lime"
                  size="sm"
                  onclick={() => (isAssignProctorOpen = true)}
                  disabled={schedules.length === 0}
                >
                  <Plus class="size-3.5" />
                  {m.exams_action_assign()}
                </Button>
              {/if}
            {/if}
          </div>
          <div class="min-h-0 flex-1 overflow-hidden rounded-md border border-border/80 bg-card">
            {#if proctors.length === 0}
              <EmptyState
                title={m.common_dt_empty()}
                description={m.common_exams_stat_proctors()}
                actionLabel={canManageProctors && schedules.length > 0 ? m.exams_action_assign() : ""}
                onaction={canManageProctors && schedules.length > 0 ? () => (isAssignProctorOpen = true) : undefined}
              />
            {:else}
              <OrbisGrid
                columns={proctorColumns}
                source={proctorRows}
                rowIdKey="id"
                height="100%"
                rowSize={36}
                headerRowSize={34}
                rtl={isArabic}
                readonly
                fixedRows
                selectedRowIds={selectedProctorIdSet}
                toolbar={false}
                onaction={handleProctorGridAction}
              />
            {/if}
          </div>
        </section>
      {:else if activeTab === "secret_control"}
        <SecretGradeGrid
          {schedules}
          {sectionSubjects}
          {subjects}
          {enrollments}
          {students}
          canWrite={canGradeWrite}
          {canGenerateSecrets}
          {canRevealSecrets}
          canApproveImport={canApproveGrades}
        />
      {:else}
        <div class="min-h-0 flex-1 overflow-y-auto">
          <ExamReports
            {orgId}
            initialSessionId={sessionId}
            initialPeriodId={session.period_id}
          />
        </div>
      {/if}
    </main>
  </div>
{/if}

{#if session}
  <SessionCreateSheet
    bind:open={isEditSessionOpen}
    {orgId}
    {session}
    onSuccess={() => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.session(sessionId),
      });
    }}
  />

  <SubjectAddSheet
    bind:open={isAddSubjectOpen}
    {orgId}
    {sessionId}
    periodId={session.period_id}
    examStartDate={session.start_date}
    examEndDate={session.end_date}
    onSuccess={() => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.schedules(sessionId),
      });
    }}
  />

  <BulkSubjectAddSheet
    bind:open={isBulkSubjectOpen}
    {orgId}
    {sessionId}
    periodId={session.period_id}
    examStartDate={session.start_date}
    examEndDate={session.end_date}
    onSuccess={() => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.schedules(sessionId),
      });
    }}
  />

  <ExamProctorAssignSheet
    bind:open={isAssignProctorOpen}
    {orgId}
    {schedules}
    onSuccess={() => {
      if (selectedProctorScheduleId) {
        queryClient.invalidateQueries({
          queryKey: queryKeys.exam.proctors(selectedProctorScheduleId),
        });
      }
    }}
  />

  <!-- Side Sheet: Manual Seating Assignment -->
  <Sheet bind:open={isAssignSeatingOpen}>
    <SheetContent
      contentClass="data-[side=end]:sm:!max-w-md"
      class="flex h-full flex-col overflow-hidden"
    >
      <SheetHeader class="select-none border-b border-border/40 pb-4 text-start">
        <SheetTitle class="text-lg font-bold text-foreground">
          {m.exams_action_assign()} — {m.common_exams_detail_seating()}
        </SheetTitle>
      </SheetHeader>
      <form
        onsubmit={handleAssignSeatingSubmit}
        class="flex flex-1 flex-col justify-between gap-4 overflow-hidden py-4"
      >
        <div class="flex flex-col gap-4 px-1">
          <FormField id="seating-student" label={m.exams_col_student()} required>
            {#snippet children()}
              <Select type="single" bind:value={assignSeatingStudentId}>
                <SelectTrigger id="seating-student" class="text-sm">
                  {assignSeatingStudentId
                    ? (() => {
                        const st = studentMap.get(assignSeatingStudentId);
                        const fullNameAr = (st as { full_name_ar?: string | null } | undefined)?.full_name_ar;
                        return st ? (isArabic ? fullNameAr || st.full_name : st.full_name) : assignSeatingStudentId;
                      })()
                    : m.exams_col_student()}
                </SelectTrigger>
                <SelectContent>
                  {#each students as st (st.id)}
                    {@const fullNameAr = (st as { full_name_ar?: string | null }).full_name_ar}
                    <SelectItem value={st.id}>
                      {isArabic ? fullNameAr || st.full_name : st.full_name}
                    </SelectItem>
                  {/each}
                </SelectContent>
              </Select>
            {/snippet}
          </FormField>

          <FormField id="seating-room" label={m.exams_col_room()}>
            {#snippet children()}
              <Select type="single" bind:value={assignSeatingRoomId}>
                <SelectTrigger id="seating-room" class="text-sm">
                  {assignSeatingRoomId
                    ? displayName(roomMap.get(assignSeatingRoomId))
                    : m.exams_col_room()}
                </SelectTrigger>
                <SelectContent>
                  {#each activeExamHalls as r (r.id)}
                    <SelectItem value={r.id}>{r.name}</SelectItem>
                  {/each}
                </SelectContent>
              </Select>
            {/snippet}
          </FormField>

          <FormField
            id="seating-number-input"
            label={m.common_exams_detail_seating()}
            required
          >
            {#snippet children()}
              <Input
                id="seating-number-input"
                bind:value={assignSeatingNumber}
                placeholder="SIT-1001"
                required
              />
            {/snippet}
          </FormField>
        </div>

        <div class="flex items-center justify-end gap-2 border-t border-border/40 pt-4">
          <Button
            type="button"
            variant="outline"
            onclick={() => (isAssignSeatingOpen = false)}
          >
            {m.common_action_cancel()}
          </Button>
          <Button
            type="submit"
            disabled={isAssigningSeating || !assignSeatingStudentId || !assignSeatingNumber.trim()}
          >
            {#if isAssigningSeating}
              <LoadingIndicator size={12} />
            {/if}
            {m.common_action_save()}
          </Button>
        </div>
      </form>
    </SheetContent>
  </Sheet>

  <!-- Side Sheet: Smart Seating Generation & Hall Distribution -->
  <Sheet bind:open={isGenerateSeatingOpen}>
    <SheetContent
      contentClass="data-[side=end]:sm:!max-w-md"
      class="flex h-full flex-col overflow-hidden"
    >
      <SheetHeader class="select-none border-b border-border/40 pb-4 text-start">
        <SheetTitle class="text-lg font-bold text-foreground">
          {m.exams_seating_generate_sheet_title()}
        </SheetTitle>
      </SheetHeader>
      <form
        onsubmit={handleGenerateSeatingSubmit}
        class="flex flex-1 flex-col justify-between gap-4 overflow-hidden py-4"
      >
        <div class="flex flex-1 flex-col gap-4 overflow-y-auto px-1">
          <div class="grid grid-cols-2 gap-3">
            <FormField id="generate-seating-prefix" label={m.exams_seating_prefix_label()}>
              {#snippet children()}
                <Input
                  id="generate-seating-prefix"
                  bind:value={generatePrefix}
                  placeholder="SIT-"
                />
              {/snippet}
            </FormField>
            <FormField id="generate-seating-start" label={m.exams_seating_start_number_label()}>
              {#snippet children()}
                <Input
                  id="generate-seating-start"
                  type="number"
                  min={1}
                  bind:value={generateStartNumber}
                />
              {/snippet}
            </FormField>
          </div>

          <div class="flex flex-col gap-2">
            <div class="flex items-center justify-between gap-2 text-xs">
              <span class="font-medium text-foreground">{m.exams_seating_select_halls_label()}</span>
              <span class="text-muted-foreground tabular-nums">
                {m.exams_seating_capacity_summary({
                  capacity: selectedHallsRemainingCapacity,
                  waiting: waitingRows.length,
                })}
              </span>
            </div>

            {#if activeExamHalls.length === 0}
              <p class="rounded-md border border-dashed border-border px-3 py-3 text-xs text-muted-foreground">
                {m.operations_ui_proctor_no_exam_halls()}
              </p>
            {:else}
              <div class="flex flex-col divide-y divide-border/50 rounded-md border border-border/60">
                {#each activeExamHalls as hall (hall.id)}
                  <label class="flex cursor-pointer items-center justify-between gap-3 px-3 py-2 text-xs">
                    <div class="min-w-0">
                      <p class="truncate font-medium text-foreground">{hall.name}</p>
                      <p class="font-mono text-[11px] text-muted-foreground tabular-nums">
                        {m.academic_calendar_remaining()}: {hall.remaining} / {hall.capacity}
                      </p>
                    </div>
                    <Switch
                      checked={selectedGenerateHallIds.has(hall.id)}
                      onCheckedChange={(checked) => toggleGenerateHall(hall.id, checked)}
                    />
                  </label>
                {/each}
              </div>
            {/if}
          </div>
        </div>

        <div class="flex items-center justify-end gap-2 border-t border-border/40 pt-4">
          <Button
            type="button"
            variant="outline"
            onclick={() => (isGenerateSeatingOpen = false)}
          >
            {m.common_action_cancel()}
          </Button>
          <Button
            type="submit"
            variant="lime"
            disabled={isGeneratingSeating || waitingRows.length === 0}
          >
            {#if isGeneratingSeating}
              <LoadingIndicator size={12} />
            {/if}
            {m.common_exams_actions_generate_seating()}
          </Button>
        </div>
      </form>
    </SheetContent>
  </Sheet>
{/if}
