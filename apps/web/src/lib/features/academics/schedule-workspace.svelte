<!--
  @component ScheduleWorkspace
  Feature component for Timetable and Schedule workspace.
  Supports Class, Teacher, Room, Subject, and Matrix perspectives.
-->
<script lang="ts">
import { goto } from "$app/navigation";
import { resolve } from "$app/paths";
import {
  api,
  extractErrorMessage,
  queryKeys,
  type ScheduleLessonRequest,
  type OrgUnitDto,
} from "$lib/api";
import { getLocale } from "$lib/paraglide/runtime";
import { toast } from "@orbis/ui";
import { createQuery, useQueryClient } from "@tanstack/svelte-query";
import { TimetableGrid } from "@orbis/ui";
import { Skeleton } from "@orbis/ui/skeleton";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import {
  BookOpen,
  Calendar,
  ClockRotateRight,
  Pin,
  Printer,
  Sparkles,
  User,
  UserPlus,
  Users,
} from "@orbis/icons";
import * as m from "$lib/paraglide/messages";
import SettingsBottomBar from "$lib/shared/components/settings-bottom-bar.svelte";
import LessonSubstitutionsSheet from "./components/lesson-substitutions-sheet.svelte";

import {
  ScheduleToolbar,
  ScheduleMatrix,
  LessonSheet,
  TimeSlotSheet,
  SolverDrawer,
} from "$lib/features/academics";
import ErrorState from "$lib/shared/components/error-state.svelte";
import EmptyState from "$lib/shared/components/empty-state.svelte";
import { l, getWeekdayOptions } from "$lib/core/i18n";
import { createAllEmployeesQuery } from "$lib/features/employees/queries";
import { academicContext, effectiveContext } from "$lib/stores";
import { Permissions } from "$lib/core/iam/permissions";
import { openPrintDialog } from "$lib/stores/print.svelte";

let { orgId }: { orgId: string } = $props();

const queryClient = useQueryClient();

// Selection & View State
let activePeriodId = $state<string>("");
let viewMode = $state<"class" | "teacher" | "room" | "subject" | "matrix">(
  "class",
);
let selectedSectionId = $state<string>("");
let selectedTeacherId = $state<string>("");
let selectedRoomId = $state<string>("");
let selectedSubjectId = $state<string>("");
let searchTerm = $state("");
let compactView = $state(false);
let selectedMatrixDay = $state(0);

// Dialog & Sheet States
let isLessonSheetOpen = $state(false);
let isTimeSlotsSheetOpen = $state(false);
let isSolverDrawerOpen = $state(false);
let isSubstitutionsSheetOpen = $state(false);

// Active Lesson for editing / creating
let targetLesson = $state<any | null>(null);
let activeCellDay = $state(0);
let activeCellSlotId = $state("");

// AI Solver Draft State
let previewDraft = $state(false);
let activeSolveJob = $state<any>(null);

// ── Queries ───────────────────────────────────────────────

const periodsQuery = createQuery(() => ({
  queryKey: ["periods", orgId],
  queryFn: () => api.listAcademicPeriods(),
  enabled: !!orgId,
  staleTime: 10 * 60 * 1000,
}));

const classesQuery = createQuery(() => ({
  queryKey: ["classes", orgId],
  queryFn: () => api.listSections(),
  enabled: !!orgId,
  staleTime: 5 * 60 * 1000,
}));

const subjectsQuery = createQuery(() => ({
  queryKey: ["subjects", orgId],
  queryFn: () => api.listSubjects(),
  enabled: !!orgId,
  staleTime: 10 * 60 * 1000,
}));

const teachersQuery = createAllEmployeesQuery(
  () => orgId,
  () => ({ employee_type: "teacher", status: "active" }),
);

const roomsQuery = createQuery(() => ({
  queryKey: ["rooms", orgId],
  queryFn: () => api.listRooms(),
  enabled: !!orgId,
  staleTime: 10 * 60 * 1000,
}));

const orgUnitsQuery = createQuery<OrgUnitDto[]>(() => ({
  queryKey: queryKeys.org.units(orgId),
  queryFn: () => api.listOrgUnits(),
  enabled: !!orgId,
  staleTime: 5 * 60 * 1000,
}));

const allPeriods = $derived(periodsQuery.data ?? []);
const periods = $derived.by(() => {
  const yearId = academicContext.currentYear?.id;
  if (!yearId) return allPeriods;
  const scoped = allPeriods.filter(
    (p: any) => String(p?.year_id ?? "") === String(yearId),
  );
  return scoped.length > 0 ? scoped : allPeriods;
});
const classes = $derived(classesQuery.data ?? []);
const subjects = $derived(subjectsQuery.data ?? []);
const rooms = $derived(roomsQuery.data ?? []);
const orgUnits = $derived(orgUnitsQuery.data ?? []);
const teachers = $derived(teachersQuery.data?.items ?? []);

// Auto-select the first available item for the active view mode so the timetable opens immediately
$effect(() => {
  if (viewMode === "class" && !selectedSectionId && classes.length > 0) {
    selectedSectionId = String(classes[0].id);
  } else if (
    viewMode === "teacher" &&
    !selectedTeacherId &&
    teachers.length > 0
  ) {
    selectedTeacherId = String(teachers[0].id);
  } else if (viewMode === "room" && !selectedRoomId && rooms.length > 0) {
    selectedRoomId = String(rooms[0].id);
  } else if (
    viewMode === "subject" &&
    !selectedSubjectId &&
    subjects.length > 0
  ) {
    selectedSubjectId = String(subjects[0].id);
  }
});

const effectiveActivePeriodId = $derived(
  (activePeriodId &&
  periods.some((p: any) => String(p.id) === String(activePeriodId))
    ? activePeriodId
    : "") ||
    String(
      periods.find(
        (p: any) =>
          (p.status === "active" || p.is_active) &&
          p.parent_id &&
          p.period_kind === "teaching",
      )?.id ||
        periods.find((p: any) => p.status === "active" || p.is_active)?.id ||
        periods[0]?.id ||
        "",
    ),
);
// Time Slots & Lessons Query for active period
const timeSlotsQuery = createQuery(() => ({
  queryKey: ["time-slots", orgId, effectiveActivePeriodId],
  queryFn: () => api.listTimeSlots(effectiveActivePeriodId),
  enabled: !!orgId && !!effectiveActivePeriodId,
  staleTime: 5 * 60 * 1000,
}));

const todayIso = new Date().toISOString().slice(0, 10);
const canReadSubstitutions = $derived(
  effectiveContext.hasPermission(Permissions.ScheduleSubstitutionRead) ||
    effectiveContext.hasPermission(Permissions.ScheduleRead),
);
const substitutionsQuery = createQuery(() => ({
  queryKey: ["lesson-substitutions", orgId, effectiveActivePeriodId, todayIso],
  queryFn: () => api.listLessonSubstitutions(effectiveActivePeriodId, todayIso),
  enabled: !!orgId && !!effectiveActivePeriodId && canReadSubstitutions,
  staleTime: 60 * 1000,
}));
const todaySubstitutionsByLessonId = $derived(
  new Map(
    (substitutionsQuery.data ?? [])
      .filter((s) => s.status !== "cancelled")
      .map((s) => [String(s.scheduled_lesson_id), s]),
  ),
);

const periodScheduleQuery = createQuery(() => ({
  queryKey: ["period-schedule", orgId, effectiveActivePeriodId],
  queryFn: () => api.listScheduledLessons(effectiveActivePeriodId),
  enabled: !!orgId && !!effectiveActivePeriodId,
  staleTime: 2 * 60 * 1000,
}));

const sectionSubjectsQuery = createQuery(() => ({
  queryKey: [
    "all-class-subjects-matrix",
    orgId,
    effectiveActivePeriodId,
    classes.map((section) => section.id).join(","),
  ],
  queryFn: async () => {
    const offerings = await Promise.all(
      classes.map((section) =>
        api.listSectionSubjects(String(section.id), effectiveActivePeriodId),
      ),
    );
    return offerings.flat();
  },
  enabled: !!orgId && !!effectiveActivePeriodId && classes.length > 0,
  staleTime: 2 * 60 * 1000,
}));

const timeSlots = $derived(timeSlotsQuery.data ?? []);
const allLessons = $derived(periodScheduleQuery.data ?? []);
const sectionSubjects = $derived(sectionSubjectsQuery.data ?? []);
const timeSlotsById = $derived(
  new Map(timeSlots.map((slot) => [String(slot.id), slot])),
);
const sectionSubjectsById = $derived(
  new Map(sectionSubjects.map((item) => [String(item.id), item])),
);

const weekStartsOn = $derived(academicContext.weekStartsOn);
const weekdayOptions = $derived(getWeekdayOptions(weekStartsOn));
const weekdayOrder = $derived(
  new Map(weekdayOptions.map((weekday, index) => [weekday.value, index])),
);
const weekdays = $derived(
  [...new Set(timeSlots.map((slot) => Number(slot.day_of_week)))]
    .filter((day) => Number.isInteger(day) && day >= 1 && day <= 7)
    .sort(
      (left, right) =>
        (weekdayOrder.get(left) ?? 0) - (weekdayOrder.get(right) ?? 0),
    )
    .map((day) => ({
      value: day,
      day,
      label:
        weekdayOptions.find((weekday) => weekday.value === day)?.label ?? "",
    })),
);

async function handleWeekStartChange(day: number) {
  try {
    await academicContext.updateWeekStartsOn(day);
    toast.success(m.schedule_week_starts_updated());
  } catch (e: unknown) {
    toast.error(extractErrorMessage(e));
  }
}
const activeMatrixDay = $derived(
  weekdays.some((day) => day.value === selectedMatrixDay)
    ? selectedMatrixDay
    : (weekdays[0]?.value ?? 0),
);

const scheduledLessons = $derived.by(() =>
  allLessons.flatMap((lesson) => {
    const sectionSubject = sectionSubjectsById.get(
      String(lesson.section_subject_id),
    );
    const timeSlot = timeSlotsById.get(String(lesson.time_slot_id));
    if (!sectionSubject || !timeSlot) return [];
    const todaySub = todaySubstitutionsByLessonId.get(String(lesson.id));

    return [
      {
        ...lesson,
        section_id: sectionSubject.section_id,
        class_id: sectionSubject.section_id,
        subject_id: sectionSubject.subject_id,
        day_of_week: timeSlot.day_of_week,
        teacher_id:
          todaySub?.substitute_teacher_id ??
          lesson.teacher_id ??
          sectionSubject.instructor_id ??
          undefined,
        original_teacher_id:
          lesson.teacher_id ?? sectionSubject.instructor_id ?? undefined,
        is_substituted: Boolean(todaySub),
        time_slot_start: timeSlot.start_time,
        time_slot_end: timeSlot.end_time,
      },
    ];
  }),
);

// Conflict Detection (supports overlapping time slots on the same day)
function parseHhmm(value?: string | null): number | null {
  if (!value) return null;
  const parts = String(value).trim().split(":");
  if (parts.length < 2) return null;
  const h = Number(parts[0]);
  const m = Number(parts[1]);
  if (!Number.isFinite(h) || !Number.isFinite(m)) return null;
  return h * 60 + m;
}

const conflictLessonIds = $derived.by(() => {
  const ids = new Set<string>();
  const byDay = new Map<
    number,
    Array<{
      id: string;
      slotId: string;
      startMin: number | null;
      endMin: number | null;
      teacherId: string;
      roomId: string;
      sectionId: string;
    }>
  >();

  for (const lesson of scheduledLessons) {
    const day = Number(lesson.day_of_week);
    let list = byDay.get(day);
    if (!list) {
      list = [];
      byDay.set(day, list);
    }
    list.push({
      id: String(lesson.id),
      slotId: String(lesson.time_slot_id),
      startMin: parseHhmm(lesson.time_slot_start),
      endMin: parseHhmm(lesson.time_slot_end),
      teacherId: lesson.teacher_id ? String(lesson.teacher_id) : "",
      roomId: lesson.room_id ? String(lesson.room_id) : "",
      sectionId: lesson.section_id ? String(lesson.section_id) : "",
    });
  }

  for (const entries of byDay.values()) {
    for (let i = 0; i < entries.length; i++) {
      const a = entries[i];
      for (let j = i + 1; j < entries.length; j++) {
        const b = entries[j];
        const overlaps =
          a.slotId === b.slotId ||
          (a.startMin !== null &&
            a.endMin !== null &&
            b.startMin !== null &&
            b.endMin !== null &&
            a.startMin < b.endMin &&
            b.startMin < a.endMin);
        if (!overlaps) continue;

        const sameTeacher = a.teacherId !== "" && a.teacherId === b.teacherId;
        const sameRoom = a.roomId !== "" && a.roomId === b.roomId;
        const sameSection = a.sectionId !== "" && a.sectionId === b.sectionId;
        if (sameTeacher || sameRoom || sameSection) {
          ids.add(a.id);
          ids.add(b.id);
        }
      }
    }
  }

  return ids;
});

// Filtered Lessons by View Mode
const filteredLessons = $derived.by(() => {
  if (viewMode === "class") {
    if (!selectedSectionId) return [];
    return scheduledLessons.filter(
      (l) => String(l.section_id) === String(selectedSectionId),
    );
  }

  if (viewMode === "teacher") {
    if (!selectedTeacherId) return [];
    return scheduledLessons.filter(
      (l) => String(l.teacher_id) === String(selectedTeacherId),
    );
  }

  if (viewMode === "room") {
    if (!selectedRoomId) return [];
    return scheduledLessons.filter(
      (l) => String(l.room_id) === String(selectedRoomId),
    );
  }

  if (viewMode === "subject") {
    if (!selectedSubjectId) return [];
    return scheduledLessons.filter(
      (l) => String(l.subject_id) === String(selectedSubjectId),
    );
  }

  return scheduledLessons;
});

const searchedLessons = $derived.by(() => {
  const query = searchTerm.trim().toLocaleLowerCase();
  if (!query) return filteredLessons;

  return filteredLessons.filter((lesson) =>
    [
      getSubjectName(lesson.subject_id),
      getTeacherName(lesson.teacher_id),
      getClassName(lesson.section_id),
      getRoomName(lesson.room_id),
    ].some((value) => value.toLocaleLowerCase().includes(query)),
  );
});

// Draft Lessons for AI Scheduler Preview
const draftLessons = $derived.by(() => {
  if (!previewDraft || !activeSolveJob?.solution) return [];
  try {
    const sol =
      typeof activeSolveJob.solution === "string"
        ? JSON.parse(activeSolveJob.solution)
        : activeSolveJob.solution;
    const assignments = sol.assignments || [];
    return assignments.map((a: any) => ({
      ...a,
      isDraft: true,
    }));
  } catch {
    return [];
  }
});

// Name Resolution Helpers
function getSubjectName(subjectId?: string | null): string {
  if (!subjectId) return m.common_search_group_subjects();
  const sub = subjects.find((s) => String(s.id) === String(subjectId));
  return sub ? sub.name_ar || sub.name : m.common_search_group_subjects();
}

function getTeacherName(teacherId?: string | null): string {
  if (!teacherId) return "";
  const teach = teachers.find((t) => String(t.id) === String(teacherId));
  return teach ? teach.full_name_ar || teach.full_name : "";
}

function getClassName(clsId?: string | null): string {
  if (!clsId) return "";
  const cls = classes.find((c) => String(c.id) === String(clsId));
  return cls ? cls.name_ar || cls.name : "";
}

function getRoomName(roomId?: string | null): string {
  if (!roomId) return "";
  const rm = rooms.find((r) => String(r.id) === String(roomId));
  return rm ? rm.name_ar || rm.name : "";
}

function getSubjectColor(subjectId: string): string {
  const sub = subjects.find((s) => String(s.id) === String(subjectId));
  if (sub && "color" in sub && sub.color) return String(sub.color);
  return "var(--primary)";
}

// Workload summary for Teacher view
const teacherWorkload = $derived.by(() => {
  if (viewMode !== "teacher" || !selectedTeacherId) return null;
  const teacherLessons = scheduledLessons.filter(
    (l) => String(l.teacher_id) === selectedTeacherId,
  );
  const nonBreakSlotsCount = timeSlots.filter((s) => !s.is_break).length;
  const totalWeeklySlots = nonBreakSlotsCount * weekdays.length;
  const teachingCount = teacherLessons.length;
  const freeCount = Math.max(0, totalWeeklySlots - teachingCount);
  const assignedRooms = new Set(
    teacherLessons.map((l) => l.room_id).filter(Boolean),
  ).size;
  return { teachingCount, freeCount, assignedRooms, totalWeeklySlots };
});

// Occupancy summary for Room view
const roomOccupancy = $derived.by(() => {
  if (viewMode !== "room" || !selectedRoomId) return null;
  const roomLessons = scheduledLessons.filter(
    (l) => String(l.room_id) === selectedRoomId,
  );
  const nonBreakSlotsCount = timeSlots.filter((s) => !s.is_break).length;
  const totalWeeklySlots = nonBreakSlotsCount * weekdays.length;
  const occupancyRate =
    totalWeeklySlots > 0
      ? Math.round((roomLessons.length / totalWeeklySlots) * 100)
      : 0;
  const rm = rooms.find((r) => String(r.id) === selectedRoomId);
  return {
    occupiedCount: roomLessons.length,
    totalSlots: totalWeeklySlots,
    occupancyRate,
    capacity: rm?.capacity || null,
  };
});

// Action Handlers
function refetchSchedule() {
  queryClient.invalidateQueries({
    queryKey: ["period-schedule", orgId, effectiveActivePeriodId],
  });
  queryClient.invalidateQueries({
    queryKey: ["time-slots", orgId, effectiveActivePeriodId],
  });
}

function openNewLessonSheet(day?: number, slotId?: string) {
  targetLesson = null;
  const selectedSlot =
    timeSlots.find((slot) => String(slot.id) === String(slotId)) ??
    timeSlots.find(
      (slot) => !slot.is_break && Number(slot.day_of_week) === day,
    ) ??
    timeSlots.find((slot) => !slot.is_break);
  activeCellDay = Number(
    selectedSlot?.day_of_week ?? day ?? weekdays[0]?.value ?? 0,
  );
  activeCellSlotId = selectedSlot ? String(selectedSlot.id) : "";
  isLessonSheetOpen = true;
}

function openEditLessonSheet(lesson: any) {
  targetLesson = lesson;
  activeCellDay = Number(lesson?.day_of_week) || 0;
  activeCellSlotId = String(lesson?.time_slot_id || "");
  isLessonSheetOpen = true;
}

function openLessonAttendance(lesson: any) {
  if (!lesson.section_id || !lesson.id) return;

  const date = new Date();
  const dayOffset = (Number(lesson.day_of_week) - 1 - date.getDay() + 7) % 7;
  date.setDate(date.getDate() + dayOffset);
  const dateValue = [
    date.getFullYear(),
    String(date.getMonth() + 1).padStart(2, "0"),
    String(date.getDate()).padStart(2, "0"),
  ].join("-");
  const params = new URLSearchParams({
    sectionId: String(lesson.section_id),
    lessonId: String(lesson.id),
    date: dateValue,
  });

  goto(
    `${resolve("/(app)/[orgId]/academics/attendance", { orgId })}?${params.toString()}`,
  );
}

async function handleMoveLesson(
  lesson: any,
  _targetDay: number,
  targetSlotId: string,
) {
  try {
    const request: ScheduleLessonRequest = {
      section_subject_id: lesson.section_subject_id,
      time_slot_id: targetSlotId,
      room_id: lesson.room_id || undefined,
      teacher_id: lesson.teacher_id || undefined,
    };
    await api.updateScheduledLesson(lesson.id, request);

    toast.success(m.academics_schedule_lesson_moved());
    refetchSchedule();
  } catch (err) {
    toast.error(extractErrorMessage(err));
    refetchSchedule();
  }
}

async function handleDeleteLesson(lessonId: string) {
  try {
    await api.deleteScheduledLesson(lessonId);
    toast.success(m.academics_schedule_lesson_deleted());
    refetchSchedule();
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}

const isLoading = $derived(
  periodsQuery.isLoading ||
    classesQuery.isLoading ||
    subjectsQuery.isLoading ||
    teachersQuery.isLoading ||
    roomsQuery.isLoading ||
    (Boolean(effectiveActivePeriodId) &&
      (timeSlotsQuery.isLoading ||
        periodScheduleQuery.isLoading ||
        sectionSubjectsQuery.isLoading)),
);

const error = $derived(
  periodsQuery.error ||
    classesQuery.error ||
    subjectsQuery.error ||
    teachersQuery.error ||
    roomsQuery.error ||
    timeSlotsQuery.error ||
    periodScheduleQuery.error ||
    sectionSubjectsQuery.error,
);

function handleDirectPrint() {
  if (!effectiveActivePeriodId) return;
  openPrintDialog("schedule", [], undefined, {
    documentType: "SCHEDULE",
    defaultTemplateCode: "academic.class-schedule",
    sourceKey: "academic.class_schedule",
    parameters: {
      period_id: effectiveActivePeriodId,
      section_id:
        viewMode === "class" ? selectedSectionId || undefined : undefined,
      teacher_id:
        viewMode === "teacher" ? selectedTeacherId || undefined : undefined,
      room_id: viewMode === "room" ? selectedRoomId || undefined : undefined,
      subject_id:
        viewMode === "subject" ? selectedSubjectId || undefined : undefined,
      week_starts_on: String(weekStartsOn),
    },
  });
}
</script>

<div class="h-full w-full flex flex-col items-stretch overflow-hidden font-sans">
  <!-- Top Horizontal Command & Toolbar -->
  <ScheduleToolbar
    activePeriodId={effectiveActivePeriodId}
    {periods}
    bind:viewMode
    bind:selectedSectionId
    bind:selectedTeacherId
    bind:selectedRoomId
    bind:selectedSubjectId
    bind:searchTerm
    bind:compactView
    {classes}
    {teachers}
    {rooms}
    {orgUnits}
    {subjects}
    onPeriodChange={(val) => {
      activePeriodId = val;
      refetchSchedule();
    }}
  />

  <!-- Main Body: Full-Width Workspace Canvas -->
  <div class="flex flex-1 min-h-0 min-w-0 w-full overflow-hidden">
    <!-- Central Schedule Workspace Canvas -->
    <main class="flex flex-1 min-h-0 min-w-0 flex-col p-1.5 sm:p-2 md:p-3 gap-2 overflow-hidden">
      {#if isLoading}
        <div class="flex flex-1 flex-col overflow-hidden rounded-xl border border-border/60 bg-card">
          <div class="flex h-12 shrink-0 items-center gap-3 border-b border-border/60 px-4">
            <Skeleton class="h-7 w-32 rounded-md" />
            <Skeleton class="h-7 w-56 rounded-md" />
            <Skeleton class="ms-auto h-7 w-40 rounded-md" />
          </div>
          <div class="grid shrink-0 grid-cols-6 border-b border-border/60">
            {#each Array(6) as _, index (index)}
              <Skeleton class="m-2 h-7 rounded-md" />
            {/each}
          </div>
          <div class="flex-1 space-y-3 overflow-hidden p-4">
            {#each Array(5) as _, rowIndex (rowIndex)}
              <div class="grid grid-cols-6 gap-3">
                {#each Array(6) as _, columnIndex (columnIndex)}
                  <Skeleton class="h-20 rounded-lg" />
                {/each}
              </div>
            {/each}
          </div>
        </div>
      {:else if error}
        <ErrorState
          title={m.academics_schedule_load_error()}
          message={error instanceof Error ? error.message : m.shared_ui_error()}
          onRetry={refetchSchedule}
        />
      {:else if !effectiveActivePeriodId}
        <EmptyState
          icon={Calendar}
          title={m.academics_studio_no_periods()}
          description={m.academics_schedule_no_periods_desc()}
          actionLabel={m.academics_studio_manage_periods()}
          onaction={() =>
            goto(resolve("/(app)/[orgId]/settings/periods", { orgId }))}
          class="mx-auto my-auto w-full max-w-xl rounded-xl border border-border/60 bg-card shadow-xs h-auto!"
        />
      {:else if timeSlots.length === 0}
        <EmptyState
          icon={ClockRotateRight}
          title={m.academics_schedule_no_slots()}
          description={m.academics_schedule_no_slots_desc()}
          actionLabel={m.academics_schedule_config_slots_btn()}
          onaction={() => (isTimeSlotsSheetOpen = true)}
          class="mx-auto my-auto w-full max-w-xl rounded-xl border border-border/60 bg-card shadow-xs h-auto!"
        />
      {:else if classes.length === 0}
        <EmptyState
          icon={Users}
          title={m.academics_schedule_no_classes()}
          description={m.academics_schedule_no_classes_desc()}
          class="mx-auto my-auto w-full max-w-xl rounded-xl border border-border/60 bg-card shadow-xs h-auto!"
        />
      {:else}
        <!-- Contextual Header Info Banner (For Teacher Workload / Room Occupancy) -->
        {#if teacherWorkload}
          <div class="flex flex-wrap items-center justify-between gap-2 px-2 sm:px-3 py-2 rounded-lg border border-blue-500/20 bg-blue-500/5 text-xs">
            <div class="flex items-center gap-2">
              <User size={14} class="text-blue-500" />
              <span class="font-bold text-foreground">{getTeacherName(selectedTeacherId)}</span>
            </div>
            <div class="flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-muted-foreground">
              <span>{m.common_schedule_teaching_load()}: <strong class="text-foreground">{teacherWorkload.teachingCount}</strong></span>
              <span>{m.common_schedule_free_periods()}: <strong class="text-emerald-600 dark:text-emerald-400">{teacherWorkload.freeCount}</strong></span>
              <span>{m.common_search_group_rooms()}: <strong class="text-foreground">{teacherWorkload.assignedRooms}</strong></span>
            </div>
          </div>
        {:else if roomOccupancy}
          <div class="flex flex-wrap items-center justify-between gap-2 px-2 sm:px-3 py-2 rounded-lg border border-emerald-500/20 bg-emerald-500/5 text-xs">
            <div class="flex items-center gap-2">
              <Pin size={14} class="text-emerald-500" />
              <span class="font-bold text-foreground">{getRoomName(selectedRoomId)}</span>
              {#if roomOccupancy.capacity}
                <Badge variant="outline" class="h-4 text-[9px]">{m.academics_class_label_capacity()}: {roomOccupancy.capacity}</Badge>
              {/if}
            </div>
            <div class="flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-muted-foreground">
              <span>{m.common_schedule_occupied_periods()}: <strong class="text-foreground">{roomOccupancy.occupiedCount}</strong></span>
              <span>{m.common_schedule_occupancy_rate()}: <strong class="text-primary">{roomOccupancy.occupancyRate}%</strong></span>
            </div>
          </div>
        {/if}

        <!-- Scheduling Grid View / Matrix View -->
        {#if viewMode === "matrix"}
          <ScheduleMatrix
            {timeSlots}
            {classes}
            selectedDay={activeMatrixDay}
            {weekStartsOn}
            onWeekStartChange={handleWeekStartChange}
            lessons={scheduledLessons}
            {conflictLessonIds}
            {getSubjectName}
            {getTeacherName}
            {getClassName}
            {getRoomName}
            {getSubjectColor}
            onDayChange={(day) => (selectedMatrixDay = day)}
            onLessonClick={openEditLessonSheet}
            onCellClick={(clsId, slotId, day) => {
              selectedSectionId = clsId;
              openNewLessonSheet(day, slotId);
            }}
          />
        {:else}
          {@const hasSelection =
            (viewMode === "class" && !!selectedSectionId) ||
            (viewMode === "teacher" && !!selectedTeacherId) ||
            (viewMode === "room" && !!selectedRoomId) ||
            (viewMode === "subject" && !!selectedSubjectId)}
          {#if !hasSelection}
            <EmptyState
              icon={viewMode === "class"
                ? Users
                : viewMode === "teacher"
                  ? User
                  : viewMode === "room"
                    ? Pin
                    : BookOpen}
              title={viewMode === "class"
                ? m.academics_studio_select_class()
                : viewMode === "teacher"
                  ? m.academics_studio_select_teacher()
                  : viewMode === "room"
                    ? m.academics_studio_select_room()
                    : m.academics_schedule_select_subject()}
              description={m.academics_schedule_choose_view_item()}
              class="mx-auto my-auto w-full max-w-xl rounded-xl border border-border/60 bg-card shadow-xs h-auto!"
            />
          {:else if searchTerm.trim() && searchedLessons.length === 0}
            <EmptyState
              icon={BookOpen}
              title={m.academics_schedule_no_search_results()}
              description={m.academics_schedule_no_search_results_desc()}
              class="mx-auto my-auto w-full max-w-xl rounded-md border border-border/60 bg-card h-auto!"
            />
          {:else}
            <TimetableGrid
              {timeSlots}
              {weekdays}
              lessons={searchedLessons}
              {conflictLessonIds}
              {draftLessons}
              {previewDraft}
              {viewMode}
              compact={compactView}
              locale={getLocale()}
              {getSubjectName}
              {getTeacherName}
              {getClassName}
              {getRoomName}
              {getSubjectColor}
              onCellClick={(day, slotId) => openNewLessonSheet(day, slotId)}
              onEditLesson={openEditLessonSheet}
              onLessonClick={openEditLessonSheet}
              onAttendanceClick={openLessonAttendance}
              onDeleteLesson={handleDeleteLesson}
              onMoveLesson={handleMoveLesson}
            />
          {/if}
        {/if}
      {/if}
    </main>
  </div>
</div>

<SettingsBottomBar
  visible={Boolean(effectiveActivePeriodId)}
  statusVariant="primary"
  message={m.academics_schedule_lessons_summary({ count: scheduledLessons.length })}
>
  {#snippet actions()}
    <div class="flex flex-wrap items-center gap-1.5">
      {#if canReadSubstitutions}
        <Button
          variant="outline"
          size="sm"
          class="h-8 gap-1.5 px-3 text-xs whitespace-nowrap"
          onclick={() => (isSubstitutionsSheetOpen = true)}
        >
          <UserPlus size={13} />
          <span>{m.academics_leaves_substitutions_title()}</span>
        </Button>
      {/if}
      <Button
        variant="outline"
        size="sm"
        class="h-8 gap-1.5 px-3 text-xs whitespace-nowrap"
        onclick={() => (isTimeSlotsSheetOpen = true)}
      >
        <ClockRotateRight size={13} />
        <span>{m.academics_schedule_time_slots_title()}</span>
      </Button>
      <Button
        variant="outline"
        size="sm"
        class="h-8 gap-1.5 px-3 text-xs whitespace-nowrap"
        onclick={handleDirectPrint}
      >
        <Printer size={13} />
        <span>{m.academics_schedule_export_title()}</span>
      </Button>
      <Button
        variant="lime"
        size="sm"
        class="h-8 gap-1.5 px-3.5 text-xs font-semibold whitespace-nowrap"
        onclick={() =>
          goto(
            `${resolve("/(app)/[orgId]/academics/schedule/generator", { orgId })}?periodId=${effectiveActivePeriodId}`,
          )}
      >
        <Sparkles size={13} />
        <span>{m.academics_schedule_year_planner()}</span>
      </Button>
    </div>
  {/snippet}
</SettingsBottomBar>

<!-- Lesson Create / Edit Side Sheet -->
<LessonSheet
  bind:open={isLessonSheetOpen}
  {orgId}
  periodId={effectiveActivePeriodId}
  sectionId={selectedSectionId}
  dayOfWeek={activeCellDay}
  timeSlotId={activeCellSlotId}
  lesson={targetLesson}
  {classes}
  {subjects}
  {teachers}
  {rooms}
  {timeSlots}
  onSuccess={refetchSchedule}
/>

<!-- Time Slots Management Sheet -->
<TimeSlotSheet
  bind:open={isTimeSlotsSheetOpen}
  periodId={effectiveActivePeriodId}
  {timeSlots}
  onSuccess={refetchSchedule}
/>

<!-- AI Scheduler Drawer -->
<SolverDrawer
  bind:open={isSolverDrawerOpen}
  periodId={effectiveActivePeriodId}
  bind:previewDraft
  bind:activeJob={activeSolveJob}
  onApply={refetchSchedule}
/>

<!-- Daily Lesson Substitutions Sheet (integrates with HR Employee status) -->
<LessonSubstitutionsSheet
  bind:open={isSubstitutionsSheetOpen}
  periodId={effectiveActivePeriodId}
  lessons={scheduledLessons}
  {timeSlots}
  {classes}
  {subjects}
  {teachers}
  onChanged={() => void substitutionsQuery.refetch()}
/>
