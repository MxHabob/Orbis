<script lang="ts">
import { goto } from "$app/navigation";
import { createQuery, useQueryClient } from "@tanstack/svelte-query";
import * as m from "$lib/paraglide/messages";
import { getLocale, localizeHref } from "$lib/paraglide/runtime";
import { formatDate } from "$lib/core/i18n";
import { Button } from "@orbis/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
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

const canEditSession = $derived(effectiveContext.hasPermission("exam:write"));
const canGradeWrite = $derived(effectiveContext.hasPermission("grade:write"));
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

const sectionSubjectsQuery = createQuery(() => ({
  queryKey: [...queryKeys.academic.all, "section-subjects", session?.period_id],
  queryFn: () => api.listSectionSubjects(undefined, session?.period_id),
  enabled: !!session?.period_id,
  staleTime: 5 * 60 * 1000,
}));
const sectionSubjects = $derived(
  (sectionSubjectsQuery.data ?? []) as SectionSubjectDto[],
);

const periodChain = $derived.by(() =>
  session?.period_id && periods.length > 0
    ? academicPeriodChain(session.period_id, periods)
    : [],
);
const periodIds = $derived(periodChain.map((p) => p.id));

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

const enrollments = $derived.by(() => {
  if (periodIds.length === 0 || scheduledSectionIds.length === 0) return [];
  return resolveEffectiveEnrollments(
    allPeriodEnrollments,
    periodIds,
    scheduledSectionIds,
  ).filter((e) => e.status === "active");
});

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
  ...(canEditSession ? [selectionColumn()] : []),
  { prop: "subject", name: m.exams_col_subject(), size: 240, readonly: true },
  { prop: "section", name: m.exams_col_section(), size: 180, readonly: true },
  { prop: "exam_date", name: m.exams_col_date(), size: 150, readonly: true },
  { prop: "time", name: m.exams_col_time(), size: 160, readonly: true },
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
  ...(canEditSession ? [selectionColumn()] : []),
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
      role: p.is_chief ? m.common_phase_active() : m.academics_exams_proctor(),
    };
  }),
);

const proctorColumns: OrbisColumnDef[] = $derived([
  ...(canEditSession ? [selectionColumn()] : []),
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

const activeExamHallsCount = $derived(
  allRoomRows.filter((r) => r.is_exam_hall).length,
);

const totalHallCapacity = $derived(
  allRoomRows
    .filter((r) => r.is_exam_hall)
    .reduce((sum, r) => sum + r.capacity, 0),
);

async function toggleExamHall(roomId: string, nextValue: boolean) {
  if (!canEditSession || togglingRoomIds.has(roomId)) return;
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
  const items: SplitActionItem[] = [
    {
      id: "edit",
      label: m.common_action_edit(),
      icon: Pencil,
      onSelect: () => (isEditSessionOpen = true),
    },
  ];
  if (session.status !== "draft") {
    items.push({
      id: "draft",
      label: m.common_status_draft(),
      onSelect: () => handleSessionStatusChange("draft"),
    });
  }
  if (session.status !== "completed") {
    items.push({
      id: "complete",
      label: m.common_exams_status_completed(),
      icon: Check,
      onSelect: () => handleSessionStatusChange("completed"),
    });
  }
  return items;
});

async function handleGenerateSeating() {
  if (!session) return;
  const studentIds = [...new Set(enrollments.map((e) => e.student_id))];
  if (studentIds.length === 0) {
    toast.error(m.exams_seating_empty_no_enrollments());
    return;
  }
  isGeneratingSeating = true;
  try {
    await api.generateSeating({
      exam_session_id: session.id,
      prefix: "SIT-",
      student_ids: studentIds,
    });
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
      {readinessPct}
      canEdit={canEditSession}
      isUpdatingStatus={isUpdatingSessionStatus}
      headerActions={sessionHeaderActions}
      onPrimaryAction={() => {
        if (session.status === "draft") {
          handleSessionStatusChange("scheduled");
        } else {
          isEditSessionOpen = true;
        }
      }}
      onEdit={() => (isEditSessionOpen = true)}
      onBack={() => goto(localizeHref(`/${orgId}/academics/exams`))}
    />

    <main class="flex min-w-0 flex-1 flex-col gap-4 overflow-y-auto p-6">
      {#if activeTab === "schedules"}
        <ExamScheduleStudio
          {orgId}
          {session}
          {schedules}
          {sections}
          {sectionSubjects}
          {subjects}
          canEdit={canEditSession}
          onAddSubject={() => (isAddSubjectOpen = true)}
          onBulkAdd={() => (isBulkSubjectOpen = true)}
          onInspectSchedule={() => (activeTab = "secret_control")}
        />
      {:else if activeTab === "halls"}
        <Card class="flex min-h-0 flex-1 flex-col">
          <CardHeader class="flex shrink-0 flex-row flex-wrap items-center justify-between gap-2 border-b border-border/60 px-4 py-2.5">
            <div class="flex items-center gap-2">
              <CardTitle class="text-sm font-medium">
                {m.common_exams_stat_halls()}
              </CardTitle>
              <Badge variant="outline" class="tabular-nums">
                {activeExamHallsCount} / {allRoomRows.length}
              </Badge>
            </div>
            <div class="flex items-center gap-3 text-xs text-muted-foreground tabular-nums">
              <span>{m.common_org_unit_capacity()}: {totalHallCapacity}</span>
              <span>·</span>
              <span>{m.exams_seating_candidates_title()}: {enrollments.length}</span>
            </div>
          </CardHeader>
          <CardContent class="min-h-0 flex-1 overflow-y-auto p-0">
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
                            disabled={!canEditSession || togglingRoomIds.has(room.id)}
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
          </CardContent>
        </Card>
      {:else if activeTab === "seating"}
        <Card class="flex min-h-0 flex-1 flex-col">
          <CardHeader class="flex shrink-0 flex-row items-center justify-between border-b border-border/60 px-4 py-2.5">
            <div class="flex items-center gap-2">
              <CardTitle class="text-sm font-medium">
                {m.exams_seating_issued_title()}
              </CardTitle>
              <Badge variant="outline" class="tabular-nums">
                {seating.length}
              </Badge>
            </div>
            {#if canEditSession}
              <SplitActionMenu
                label={m.common_exams_actions_generate_seating()}
                menuLabel={m.operations_ui_actions()}
                size="sm"
                disabled={isGeneratingSeating}
                actions={seatingSplitActions}
                onprimary={handleGenerateSeating}
              />
            {/if}
          </CardHeader>
          <CardContent class="min-h-0 flex-1 p-0">
            {#if seating.length === 0}
              <EmptyState
                title={m.exams_seating_empty()}
                description={m.exams_seating_candidates_title()}
                actionLabel={canEditSession ? m.common_exams_actions_generate_seating() : ""}
                onaction={canEditSession ? handleGenerateSeating : undefined}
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
          </CardContent>
        </Card>
      {:else if activeTab === "proctors"}
        <Card class="flex min-h-0 flex-1 flex-col">
          <CardHeader class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-border/60 px-4 py-2.5">
            <div class="flex flex-wrap items-center gap-2">
              <CardTitle class="text-sm font-medium">
                {m.common_exams_stat_proctors()}
              </CardTitle>
              <Badge variant="outline" class="tabular-nums">
                {proctors.length}
              </Badge>
              {#if schedules.length > 0}
                <div class="w-60">
                  <Select type="single" bind:value={selectedProctorScheduleId}>
                    <SelectTrigger class="h-8 text-xs">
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
            {#if canEditSession}
              {#if proctorSplitActions.length > 0}
                <SplitActionMenu
                  label={m.exams_action_assign()}
                  menuLabel={m.operations_ui_actions()}
                  icon={Plus}
                  variant="outline"
                  size="sm"
                  disabled={schedules.length === 0}
                  actions={proctorSplitActions}
                  onprimary={() => (isAssignProctorOpen = true)}
                />
              {:else}
                <Button
                  variant="outline"
                  size="sm"
                  onclick={() => (isAssignProctorOpen = true)}
                  disabled={schedules.length === 0}
                >
                  <Plus class="size-3.5" />
                  {m.exams_action_assign()}
                </Button>
              {/if}
            {/if}
          </CardHeader>
          <CardContent class="min-h-0 flex-1 p-0">
            {#if proctors.length === 0}
              <EmptyState
                title={m.common_dt_empty()}
                description={m.common_exams_stat_proctors()}
                actionLabel={canEditSession && schedules.length > 0 ? m.exams_action_assign() : ""}
                onaction={canEditSession && schedules.length > 0 ? () => (isAssignProctorOpen = true) : undefined}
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
          </CardContent>
        </Card>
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
          canApproveImport={canEditSession}
        />
      {:else}
        <ExamReports
          {orgId}
          initialSessionId={sessionId}
          initialPeriodId={session.period_id}
        />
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
                  {#each rooms as r (r.id)}
                    <SelectItem value={r.id}>{displayName(r)}</SelectItem>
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
{/if}
