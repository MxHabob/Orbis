<script lang="ts">
import { goto } from "$app/navigation";
import { resolve } from "$app/paths";
import { page } from "$app/state";
import { formatDate, getWeekdayOptions } from "$lib/core/i18n";
import {
  api,
  extractErrorMessage,
  isDesktopApp,
  type BatchUpdateSectionSubjectsRequest,
  type EmploymentTypeRuleDto,
  type SectionSubjectDto,
  type SolverPreferencesDto,
  type TeacherConstraintDto,
  type TimetableProblem,
  type TimetableSolveStatusDto,
} from "$lib/api";
import SolverRulesPanel from "./solver-rules-panel.svelte";
import * as m from "$lib/paraglide/messages";
import { createQuery, useQueryClient } from "@tanstack/svelte-query";
import {
  createPeriodsQuery,
  createRoomsQuery,
  createSectionsQuery,
  createSubjectsQuery,
  createacademicCalendarsQuery,
} from "../queries";
import { toast } from "@orbis/ui";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Checkbox } from "@orbis/ui/checkbox";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@orbis/ui/dialog";
import { Input } from "@orbis/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import {
  AcademicCap,
  AdjustmentsHorizontal,
  BookOpen,
  Calendar,
  Check,
  ClockRotateRight,
  DocumentDuplicate,
  Eye,
  EyeSlash,
  InfoCircle,
  Pencil,
  Plus,
  Search,
  Sparkles,
  Trash,
  User,
  UserMinus,
  UserPlus,
  XMark,
} from "@orbis/icons";
import { confirmStore } from "$lib/stores/confirm.svelte";
import { academicContext } from "$lib/stores";
import AssignmentsWorkspace from "../assignments-workspace.svelte";
import SectionSubjectSheet from "./class-subject-sheet.svelte";
import { createAllEmployeesQuery } from "$lib/features/employees/queries";
import { getTeacherDisplayName } from "./teacher-select.svelte";
import TimeSlotSheet from "./time-slot-sheet.svelte";

interface Props {
  orgId: string;
}

type StudioTab = "overview" | "curriculum" | "schedule" | "generator";

let { orgId }: Props = $props();
const queryClient = useQueryClient();

let activeTab = $state<StudioTab>("overview");
let activeYearId = $state(page.url.searchParams.get("yearId") ?? "");
let activePeriodId = $state(page.url.searchParams.get("periodId") ?? "");
let selectedClassId = $state("all");
let selectedSubjectIds = $state<string[]>([]);
let showClassesLane = $state(true);
let showTeachersLane = $state(true);
let showCurriculumLane = $state(true);
let isTimeSlotSheetOpen = $state(false);
let isAssignmentSheetOpen = $state(false);
let editingAssignment = $state<SectionSubjectDto | null>(null);
let isSolving = $state(false);
let isApplying = $state(false);
let activeJobId = $state("");
let activeJobApplied = $state(false);

function createDefaultEmploymentRules(): EmploymentTypeRuleDto[] {
  return [
    {
      employment_type: "part_time",
      prefer_last_slots: true,
      max_daily_hours: 4,
      max_weekly_hours: 16,
      max_consecutive_hours: 3,
    },
    {
      employment_type: "full_time",
      prefer_last_slots: false,
      max_daily_hours: 6,
      max_weekly_hours: 24,
      max_consecutive_hours: 4,
    },
    {
      employment_type: "contract",
      prefer_last_slots: false,
      max_daily_hours: 5,
      max_weekly_hours: 18,
      max_consecutive_hours: 3,
    },
  ];
}

function createDefaultSolverPreferences(): SolverPreferencesDto {
  return {
    minimize_teacher_gaps: true,
    minimize_section_gaps: true,
    spread_subject_across_days: true,
    max_same_subject_per_day: 1,
    enforce_room_type_match: true,
    prefer_core_in_morning: false,
    enforce_room_capacity: true,
  };
}

let employmentTypeRules = $state<EmploymentTypeRuleDto[]>(
  createDefaultEmploymentRules(),
);
let teacherConstraints = $state<Record<string, TeacherConstraintDto>>({});
let solverPreferences = $state<SolverPreferencesDto>(
  createDefaultSolverPreferences(),
);

function resetSolverRules() {
  employmentTypeRules = createDefaultEmploymentRules();
  teacherConstraints = {};
  solverPreferences = createDefaultSolverPreferences();
}

const yearsQuery = createacademicCalendarsQuery(() => orgId);
const periodsQuery = createPeriodsQuery(() => orgId);
const classesQuery = createSectionsQuery(() => orgId);
const subjectsQuery = createSubjectsQuery(() => orgId);

const teachersQuery = createAllEmployeesQuery(
  () => orgId,
  () => ({ employee_type: "teacher", status: "active" }),
);

const roomsQuery = createRoomsQuery(() => orgId);

const sidecarQuery = createQuery(() => ({
  queryKey: ["solver-sidecar-status", orgId],
  queryFn: () => api.getSolverSidecarStatus(),
  enabled: !!orgId && isDesktopApp,
  refetchInterval: 10_000,
}));

const years = $derived(yearsQuery.data ?? []);
const periods = $derived(periodsQuery.data ?? []);
const classes = $derived(classesQuery.data ?? []);
const subjects = $derived(subjectsQuery.data ?? []);
const teachers = $derived(teachersQuery.data?.items ?? []);
const rooms = $derived(roomsQuery.data ?? []);

const effectiveYearId = $derived(
  (years.some((year) => year.id === activeYearId) ? activeYearId : "") ||
    periods.find((period) => period.id === activePeriodId)?.year_id ||
    years.find((year) => year.is_active)?.id ||
    years[0]?.id ||
    "",
);
const periodsForYear = $derived(
  periods.filter((period) => period.year_id === effectiveYearId),
);
const effectiveActivePeriodId = $derived(
  periodsForYear.some((period) => period.id === activePeriodId)
    ? activePeriodId
    : (periodsForYear.find((period) => period.status === "active")?.id ??
        periodsForYear[0]?.id ??
        ""),
);
const activeYear = $derived(years.find((year) => year.id === effectiveYearId));
const activePeriod = $derived(
  periods.find((period) => period.id === effectiveActivePeriodId),
);

const timeSlotsQuery = createQuery(() => ({
  queryKey: ["time-slots", orgId, effectiveActivePeriodId],
  queryFn: () => api.listTimeSlots(effectiveActivePeriodId),
  enabled: !!orgId && !!effectiveActivePeriodId,
  staleTime: 60 * 1000,
}));

const lessonsQuery = createQuery(() => ({
  queryKey: ["period-schedule", orgId, effectiveActivePeriodId],
  queryFn: () =>
    api.listScheduledLessons({ periodId: effectiveActivePeriodId }),
  enabled: !!orgId && !!effectiveActivePeriodId,
  staleTime: 30 * 1000,
}));

const sectionSubjectsQuery = createQuery(() => ({
  queryKey: ["all-class-subjects-matrix", orgId, effectiveActivePeriodId],
  queryFn: () =>
    effectiveActivePeriodId
      ? api.listSectionSubjects(undefined, effectiveActivePeriodId)
      : Promise.resolve([]),
  enabled: !!orgId && !!effectiveActivePeriodId,
  staleTime: 30 * 1000,
}));

const timeSlots = $derived(timeSlotsQuery.data ?? []);
const regularSlots = $derived(timeSlots.filter((slot) => !slot.is_break));
const availableSolverDays = $derived.by(() => {
  const days = new Set<number>();
  for (const slot of regularSlots) {
    days.add(slot.day_of_week);
  }
  return days.size > 0 ? [...days] : [7, 1, 2, 3, 4];
});
const minSolverSlotNumber = $derived(
  regularSlots.length > 0
    ? Math.min(...regularSlots.map((s) => s.slot_index))
    : 1,
);
const maxSolverSlotNumber = $derived(
  regularSlots.length > 0
    ? Math.max(...regularSlots.map((s) => s.slot_index))
    : 7,
);
const teacherAssignedHours = $derived.by(() => {
  const map = new Map<string, number>();
  for (const item of sectionSubjects) {
    if (!item.instructor_id) continue;
    map.set(
      item.instructor_id,
      (map.get(item.instructor_id) ?? 0) + (Number(item.weekly_hours) || 0),
    );
  }
  return map;
});
const lessons = $derived(lessonsQuery.data ?? []);
const allSectionSubjects = $derived(sectionSubjectsQuery.data ?? []);
const sectionSubjects = $derived(
  allSectionSubjects.filter((item) => item.is_active),
);
const classesWithCurriculum = $derived(
  classes.filter((section) =>
    sectionSubjects.some((item) => item.section_id === section.id),
  ),
);
const subjectById = $derived(
  new Map(subjects.map((subject) => [subject.id, subject])),
);
const sectionSubjectById = $derived(
  new Map(sectionSubjects.map((item) => [item.id, item])),
);
const roomIds = $derived(new Set(rooms.map((room) => room.id)));
const timeSlotById = $derived(
  new Map(timeSlots.map((slot) => [slot.id, slot])),
);
const totalWeeklyQuota = $derived(
  sectionSubjects.reduce(
    (total, item) => total + Math.max(0, Number(item.weekly_hours) || 0),
    0,
  ),
);
const pendingLessonCount = $derived(
  sectionSubjects.reduce((total, item) => {
    const scheduled = lessons.filter(
      (lesson) => lesson.section_subject_id === item.id,
    ).length;
    return total + Math.max(0, (Number(item.weekly_hours) || 0) - scheduled);
  }, 0),
);
const overAssignedSubjects = $derived(
  sectionSubjects.filter((item) => {
    const scheduled = lessons.filter(
      (lesson) => lesson.section_subject_id === item.id,
    ).length;
    return scheduled > (Number(item.weekly_hours) || 0);
  }),
);
const teachersById = $derived(
  new Map(teachers.map((teacher) => [teacher.id, teacher])),
);
const missingTeachers = $derived(
  sectionSubjects.filter((item) => {
    const pending =
      (Number(item.weekly_hours) || 0) -
      lessons.filter((lesson) => lesson.section_subject_id === item.id).length;
    return (
      pending > 0 &&
      (!item.instructor_id || !teachersById.has(item.instructor_id))
    );
  }),
);
const invalidPinnedLessons = $derived(
  lessons.filter((lesson) => {
    const item = sectionSubjectById.get(lesson.section_subject_id);
    const slot = timeSlotById.get(lesson.time_slot_id);
    return (
      !item ||
      !slot ||
      slot.is_break ||
      !(lesson.teacher_id || item.instructor_id) ||
      (lesson.room_id != null && !roomIds.has(lesson.room_id))
    );
  }),
);
const capacityIssues = $derived.by(() => {
  const quotaByClass = new Map<string, number>();
  for (const item of sectionSubjects) {
    quotaByClass.set(
      item.section_id,
      (quotaByClass.get(item.section_id) ?? 0) +
        Math.max(0, Number(item.weekly_hours) || 0),
    );
  }
  return [...quotaByClass.entries()]
    .filter(([, weeklyQuota]) => weeklyQuota > regularSlots.length)
    .map(([sectionId]) => sectionId);
});

const isPeriodReadOnly = $derived(
  !!activePeriod &&
    (activePeriod.is_locked ||
      activePeriod.status === "closed" ||
      activePeriod.status === "archived"),
);
const hasSetupData = $derived(
  yearsQuery.isSuccess &&
    periodsQuery.isSuccess &&
    classesQuery.isSuccess &&
    subjectsQuery.isSuccess &&
    teachersQuery.isSuccess &&
    roomsQuery.isSuccess,
);
const isLoading = $derived(
  yearsQuery.isLoading ||
    periodsQuery.isLoading ||
    classesQuery.isLoading ||
    subjectsQuery.isLoading ||
    teachersQuery.isLoading ||
    roomsQuery.isLoading ||
    (!!effectiveActivePeriodId &&
      (timeSlotsQuery.isLoading ||
        lessonsQuery.isLoading ||
        sectionSubjectsQuery.isLoading)),
);
const readinessIssues = $derived.by(() => {
  const issues: string[] = [];
  if (!activePeriod) return issues;
  if (regularSlots.length === 0) {
    issues.push(m.academics_studio_no_time_slots());
  }
  if (sectionSubjects.length === 0) {
    issues.push(m.academics_studio_no_curriculum());
  }
  if (missingTeachers.length > 0) {
    issues.push(
      m.academics_studio_missing_teachers({
        count: missingTeachers.length,
      }),
    );
  }
  if (overAssignedSubjects.length > 0) {
    issues.push(m.academics_studio_over_assigned());
  }
  if (invalidPinnedLessons.length > 0) {
    issues.push(
      m.academics_studio_invalid_pinned_lessons({
        count: invalidPinnedLessons.length,
      }),
    );
  }
  for (const sectionId of capacityIssues) {
    issues.push(
      m.academics_studio_capacity_exceeded({
        name: getClassName(sectionId),
      }),
    );
  }
  if (isPeriodReadOnly) {
    issues.push(m.academics_studio_locked_period());
  }
  return issues;
});
const solveStatusQuery = createQuery(() => ({
  queryKey: ["timetable-solve-status", orgId, activeJobId],
  queryFn: () => api.getTimetableSolveStatus(activeJobId),
  enabled: isDesktopApp && !!activeJobId,
  refetchInterval: (query) => {
    const status = query.state.data?.status;
    return status === "completed" ||
      status === "failed" ||
      status === "cancelled"
      ? false
      : 2000;
  },
}));
const solveStatus = $derived(
  (solveStatusQuery.data ?? null) as TimetableSolveStatusDto | null,
);
const hasFeasibleSolution = $derived(
  /^0hard(?:\/|$)/.test(solveStatus?.score ?? ""),
);
const solutionAssignments = $derived(
  solveStatus?.best_solution?.assignments ?? [],
);
const unplacedAssignmentCount = $derived(
  solutionAssignments.filter((assignment) => !assignment.time_slot_id).length,
);
const newSolutionAssignments = $derived(
  solutionAssignments.filter((assignment) => {
    if (!assignment.time_slot_id) return false;
    return !lessons.some(
      (lesson) =>
        lesson.section_subject_id === assignment.section_subject_id &&
        lesson.time_slot_id === assignment.time_slot_id,
    );
  }),
);
const isSolveRunning = $derived(
  solveStatus?.status === "pending" || solveStatus?.status === "running",
);
const canGenerate = $derived(
  isDesktopApp &&
    sidecarQuery.data?.is_healthy === true &&
    hasSetupData &&
    !isLoading &&
    !yearsQuery.error &&
    !periodsQuery.error &&
    !classesQuery.error &&
    !subjectsQuery.error &&
    !teachersQuery.error &&
    !roomsQuery.error &&
    !timeSlotsQuery.error &&
    !lessonsQuery.error &&
    !sectionSubjectsQuery.error &&
    !isSolveRunning &&
    !!activePeriod &&
    !isPeriodReadOnly &&
    readinessIssues.length === 0 &&
    pendingLessonCount > 0 &&
    !isSolving,
);
const canApplySolution = $derived(
  solveStatus?.status === "completed" &&
    hasFeasibleSolution &&
    unplacedAssignmentCount === 0 &&
    newSolutionAssignments.length > 0 &&
    !activeJobApplied &&
    !isPeriodReadOnly,
);
const slotIndexes = $derived(
  [...new Set(timeSlots.map((slot) => slot.slot_index))].sort(
    (left, right) => left - right,
  ),
);
const weekdays = $derived.by(() => {
  const order = new Map(
    getWeekdayOptions(academicContext.weekStartsOn).map((weekday, index) => [
      weekday.value,
      index,
    ]),
  );
  return [...new Set(timeSlots.map((slot) => slot.day_of_week))]
    .filter((day) => Number.isInteger(day) && day >= 1 && day <= 7)
    .sort((left, right) => (order.get(left) ?? 0) - (order.get(right) ?? 0));
});
const selectedScheduleClassId = $derived(
  (selectedClassId !== "all" ? selectedClassId : "") ||
    classesWithCurriculum[0]?.id ||
    "",
);
const visibleDays = $derived(weekdays);
const visibleSubjects = $derived(
  subjects.filter(
    (subject) =>
      selectedSubjectIds.length === 0 ||
      selectedSubjectIds.includes(subject.id),
  ),
);
const visibleSectionSubjects = $derived(
  sectionSubjects.filter(
    (item) =>
      (selectedClassId === "all" || item.section_id === selectedClassId) &&
      visibleSubjects.some((subject) => subject.id === item.subject_id),
  ),
);
const assignedCount = $derived(
  sectionSubjects.filter((item) => Boolean(item.instructor_id)).length,
);
const unassignedCount = $derived(
  sectionSubjects.filter((item) => !item.instructor_id).length,
);
const visiblePlannerLessons = $derived(
  lessons.filter((lesson) => {
    const item = sectionSubjectById.get(lesson.section_subject_id);
    return (
      item &&
      (selectedClassId === "all" ||
        item.section_id === selectedScheduleClassId) &&
      visibleSubjects.some((subject) => subject.id === item.subject_id)
    );
  }),
);
const visiblePlannerTeachers = $derived(
  [
    ...new Set(
      visibleSectionSubjects
        .map((item) => item.instructor_id)
        .filter((id): id is string => !!id),
    ),
  ]
    .map((id) => teachersById.get(id))
    .filter((teacher) => !!teacher),
);

function getClassName(sectionId: string): string {
  const section = classes.find((item) => item.id === sectionId);
  return section?.name_ar || section?.name || section?.code || "";
}

function getSubjectName(subjectId: string): string {
  const subject = subjectById.get(subjectId);
  return (
    subject?.name_ar || subject?.name || m.academics_studio_unknown_subject()
  );
}

function getTeacherName(teacherId?: string | null): string {
  if (!teacherId) return m.academics_studio_unassigned();
  return (
    getTeacherDisplayName(teachersById.get(teacherId)) ||
    m.academics_studio_unassigned()
  );
}

function getRoomName(roomId?: string | null): string {
  if (!roomId) return "";
  const room = rooms.find((item) => item.id === roomId);
  return room?.name_ar || room?.name || "";
}

function getDayName(day: number): string {
  return (
    getWeekdayOptions().find((weekday) => weekday.value === day)?.label ??
    String(day)
  );
}

function lessonsForDay(day: number) {
  return visiblePlannerLessons
    .flatMap((lesson) => {
      const slot = timeSlotById.get(lesson.time_slot_id);
      const item = sectionSubjectById.get(lesson.section_subject_id);
      if (!slot || !item || slot.day_of_week !== day) return [];
      return [{ lesson, slot, item }];
    })
    .sort((left, right) => left.slot.slot_index - right.slot.slot_index);
}

function curriculumForDay(day: number) {
  const dayLessons = lessonsForDay(day);
  return visibleSectionSubjects.filter((item) =>
    dayLessons.some((entry) => entry.item.id === item.id),
  );
}

function teacherLessonsForDay(day: number, teacherId: string) {
  return lessonsForDay(day).filter(
    ({ lesson, item }) =>
      (lesson.teacher_id || item.instructor_id) === teacherId,
  );
}

function toggleSubjectFilter(subjectId: string) {
  const current =
    selectedSubjectIds.length === 0
      ? subjects.map((subject) => subject.id)
      : selectedSubjectIds;
  const next = current.includes(subjectId)
    ? current.filter((id) => id !== subjectId)
    : [...current, subjectId];
  selectedSubjectIds = next.length === subjects.length ? [] : next;
}

function dateRange(start: string, end: string): string {
  return `${formatDate(start, "date")} – ${formatDate(end, "date")}`;
}

function handleYearChange(value: string | undefined) {
  activeYearId = value ?? "";
  selectedClassId = "all";
  const yearPeriods = periods.filter(
    (period) => period.year_id === activeYearId,
  );
  activePeriodId =
    yearPeriods.find((period) => period.status === "active")?.id ??
    yearPeriods[0]?.id ??
    "";
  activeJobId = "";
  activeJobApplied = false;
}

function handlePeriodChange(value: string | undefined) {
  activePeriodId = value ?? "";
  selectedClassId = "all";
  activeJobId = "";
  activeJobApplied = false;
}

async function invalidateAssignments() {
  await Promise.all([
    queryClient.invalidateQueries({
      queryKey: ["all-class-subjects-matrix", orgId],
    }),
    queryClient.invalidateQueries({
      queryKey: ["class-subjects", orgId],
    }),
    queryClient.invalidateQueries({
      queryKey: ["period-schedule", orgId, effectiveActivePeriodId],
    }),
  ]);
}

function openCreateAssignmentSheet() {
  editingAssignment = null;
  isAssignmentSheetOpen = true;
}

function buildTimetableProblem(): TimetableProblem {
  const jobId = crypto.randomUUID();
  const classMap = new Map(classes.map((c) => [c.id, c]));
  const hourAssignments: TimetableProblem["assignments"] = [];
  for (const item of sectionSubjects) {
    const subject = subjectById.get(item.subject_id);
    const section = classMap.get(item.section_id);
    const scheduled = lessons.filter(
      (lesson) => lesson.section_subject_id === item.id,
    ).length;
    const outstanding = Math.max(
      0,
      (Number(item.weekly_hours) || 0) - scheduled,
    );
    for (let hourIndex = 0; hourIndex < outstanding; hourIndex += 1) {
      hourAssignments.push({
        id: `${item.id}-${hourIndex}`,
        section_subject_id: item.id,
        section_id: item.section_id,
        subject_id: item.subject_id,
        teacher_id: item.instructor_id ?? "",
        hour_index: hourIndex,
        requires_lab: Boolean(subject?.is_lab_required),
        is_core: Boolean(subject?.is_core),
        student_count: section?.current_students ?? section?.capacity ?? null,
      });
    }
  }

  const pinnedLessons = lessons.flatMap((lesson) => {
    const item = sectionSubjectById.get(lesson.section_subject_id);
    const slot = timeSlotById.get(lesson.time_slot_id);
    const teacherId = lesson.teacher_id || item?.instructor_id;
    if (!item || !slot || slot.is_break || !teacherId) return [];
    return [
      {
        id: lesson.id,
        section_id: item.section_id,
        teacher_id: teacherId,
        subject_id: item.subject_id,
        section_subject_id: item.id,
        time_slot_id: slot.id,
        day_of_week: slot.day_of_week,
        room_id: lesson.room_id ?? null,
      },
    ];
  });

  return {
    job_id: jobId,
    org_id: orgId,
    period_id: effectiveActivePeriodId,
    mode: pinnedLessons.length > 0 ? "incremental" : "full",
    time_slots: timeSlots.map((slot) => ({
      id: slot.id,
      slot_number: slot.slot_index,
      start_time: slot.start_time.slice(0, 5),
      end_time: slot.end_time.slice(0, 5),
      is_break: slot.is_break,
      applicable_days: [slot.day_of_week],
    })),
    rooms: rooms.map((room) => ({
      id: room.id,
      name: room.name_ar || room.name,
      capacity: room.capacity,
      room_type: room.room_type,
    })),
    assignments: hourAssignments,
    pinned_lessons: pinnedLessons,
    unavailable_slots: [],
    teacher_constraints: teachers.map((teacher) => {
      const override = teacherConstraints[teacher.id];
      return {
        teacher_id: teacher.id,
        employment_type:
          teacher.employment_type ?? override?.employment_type ?? null,
        allowed_days: override?.allowed_days ?? null,
        min_slot_number: override?.min_slot_number ?? null,
        max_slot_number: override?.max_slot_number ?? null,
        max_weekly_hours: override?.max_weekly_hours ?? null,
        min_weekly_hours: override?.min_weekly_hours ?? null,
        max_daily_hours: override?.max_daily_hours ?? null,
        max_consecutive_hours: override?.max_consecutive_hours ?? null,
        preferred_period: override?.preferred_period ?? null,
      };
    }),
    employment_type_rules: employmentTypeRules,
    solver_preferences: solverPreferences,
  };
}

async function handleGenerate() {
  if (!canGenerate) return;
  isSolving = true;
  activeJobId = "";
  activeJobApplied = false;
  activeTab = "generator";

  try {
    const problem = buildTimetableProblem();
    await api.submitTimetable(problem);
    activeJobId = problem.job_id;
    toast.success(m.academics_schedule_solver_started());
    await queryClient.invalidateQueries({
      queryKey: ["solver-sidecar-status", orgId],
    });
  } catch (error) {
    toast.error(extractErrorMessage(error));
  } finally {
    isSolving = false;
  }
}

async function handleApplySolution() {
  if (!canApplySolution) return;
  isApplying = true;
  try {
    const requests = newSolutionAssignments.flatMap((assignment) => {
      if (!assignment.time_slot_id) return [];
      return [
        {
          section_subject_id: assignment.section_subject_id,
          time_slot_id: assignment.time_slot_id,
          teacher_id: assignment.teacher_id || undefined,
          room_id: assignment.room_id || undefined,
        },
      ];
    });
    await api.bulkScheduleLessons({ lessons: requests });
    activeJobApplied = true;
    await Promise.all([
      queryClient.invalidateQueries({
        queryKey: ["period-schedule", orgId, effectiveActivePeriodId],
      }),
      queryClient.invalidateQueries({
        queryKey: ["class-schedule"],
      }),
    ]);
    toast.success(m.academics_schedule_solver_applied());
    activeTab = "schedule";
  } catch (error) {
    toast.error(extractErrorMessage(error));
  } finally {
    isApplying = false;
  }
}

function openSchedule() {
  goto(resolve("/(app)/[orgId]/academics/schedule", { orgId }));
}

function openYearSettings() {
  goto(resolve("/(app)/[orgId]/settings/academic-calendars", { orgId }));
}

function openPeriodSettings() {
  goto(resolve("/(app)/[orgId]/settings/periods", { orgId }));
}

function openIntegrations() {
  goto(resolve("/(app)/[orgId]/ai-center/integrations", { orgId }));
}

const pageError = $derived(
  yearsQuery.error ||
    periodsQuery.error ||
    classesQuery.error ||
    subjectsQuery.error ||
    teachersQuery.error ||
    roomsQuery.error ||
    timeSlotsQuery.error ||
    lessonsQuery.error ||
    sectionSubjectsQuery.error ||
    solveStatusQuery.error,
);
</script>

<div class="flex h-full w-full flex-col overflow-hidden text-start">
  <header class="flex shrink-0 flex-wrap items-center justify-between gap-3 border-b border-border/50 px-6 py-3">
    <div class="flex min-w-0 items-center gap-2.5">
      <button
        type="button"
        class="text-xs font-medium text-muted-foreground transition-colors hover:text-foreground cursor-pointer"
        onclick={openSchedule}
      >
        {m.academics_studio_back()}
      </button>
      <span class="text-muted-foreground/40">/</span>
      <h1 class="truncate text-sm font-semibold text-foreground">
        {m.academics_planning_studio_title()}
      </h1>
    </div>
    <div class="flex items-center gap-2">
      <Button variant="outline" size="sm" class="h-8 gap-1.5 text-xs" onclick={openSchedule}>
        <Eye size={13} />
        {m.academics_studio_preview()}
      </Button>
      <Button
        size="sm"
        class="h-8 gap-1.5 text-xs"
        disabled={!canGenerate}
        onclick={handleGenerate}
      >
        <Sparkles size={13} />
        {m.academics_schedule_generate()}
      </Button>
    </div>
  </header>

  <div class="flex min-h-0 flex-1 flex-col overflow-hidden @min-[46rem]/workspace:flex-row">
    <aside class="flex max-h-[30dvh] w-full shrink-0 flex-col overflow-y-auto scrollbar-hide border-b border-border/60 bg-card @min-[46rem]/workspace:max-h-none @min-[46rem]/workspace:w-64 @min-[46rem]/workspace:border-e @min-[46rem]/workspace:border-b-0">
      <details open class="border-b border-border/50">
        <summary class="cursor-pointer px-4 py-3 text-xs font-semibold text-foreground">
          {m.academics_studio_data_filters()}
        </summary>
        <div class="space-y-3 px-4 pb-4">
          <label class="block space-y-1.5">
            <span class="text-[11px] text-muted-foreground">{m.academics_studio_academic_year()}</span>
            <Select type="single" value={effectiveYearId} onValueChange={handleYearChange}>
              <SelectTrigger class="h-9 w-full bg-background text-xs">
                <span class="truncate">{activeYear?.name_ar || activeYear?.name || m.academics_studio_manage_years()}</span>
              </SelectTrigger>
              <SelectContent class="text-start">
                {#each years as year (year.id)}
                  <SelectItem value={year.id} class="text-xs">{year.name_ar || year.name}</SelectItem>
                {/each}
              </SelectContent>
            </Select>
          </label>
          <label class="block space-y-1.5">
            <span class="text-[11px] text-muted-foreground">{m.academics_studio_select_period()}</span>
            <Select type="single" value={effectiveActivePeriodId} onValueChange={handlePeriodChange}>
              <SelectTrigger class="h-9 w-full bg-background text-xs">
                <span class="truncate">{activePeriod?.name_ar || activePeriod?.name || m.academics_studio_select_period()}</span>
              </SelectTrigger>
              <SelectContent class="text-start">
                {#each periodsForYear as period (period.id)}
                  <SelectItem value={period.id} class="text-xs">{period.name_ar || period.name}</SelectItem>
                {/each}
              </SelectContent>
            </Select>
          </label>
          <label class="block space-y-1.5">
            <span class="text-[11px] text-muted-foreground">{m.academics_studio_classes()}</span>
            <Select
              type="single"
              value={selectedClassId}
              onValueChange={(value) => (selectedClassId = value ?? "all")}
            >
              <SelectTrigger class="h-9 w-full bg-background text-xs">
                <span class="truncate">
                  {selectedClassId !== "all" && selectedScheduleClassId
                    ? getClassName(selectedScheduleClassId)
                    : m.academics_studio_all_sections()}
                </span>
              </SelectTrigger>
              <SelectContent class="text-start">
                <SelectItem value="all" class="text-xs">{m.academics_studio_all_sections()}</SelectItem>
                {#each classesWithCurriculum as section (section.id)}
                  <SelectItem value={section.id} class="text-xs">{getClassName(section.id)}</SelectItem>
                {/each}
              </SelectContent>
            </Select>
          </label>
          <div class="grid grid-cols-1 gap-1.5">
            <Button variant="outline" size="sm" class="h-8 w-full justify-start gap-1.5 px-2.5 text-[11px]" onclick={openYearSettings}>
              <Calendar size={12} class="shrink-0" />
              <span class="truncate">{m.academics_studio_manage_years()}</span>
            </Button>
            <Button variant="outline" size="sm" class="h-8 w-full justify-start gap-1.5 px-2.5 text-[11px]" onclick={openPeriodSettings}>
              <AdjustmentsHorizontal size={12} class="shrink-0" />
              <span class="truncate">{m.academics_studio_manage_periods()}</span>
            </Button>
          </div>
        </div>
      </details>

      <details class="border-b border-border/50">
        <summary class="cursor-pointer px-4 py-3 text-xs font-semibold text-foreground">
          {m.academics_studio_annual_periods()}
        </summary>
        <div class="space-y-1 px-3 pb-3">
          {#each periodsForYear as period (period.id)}
            <button
              type="button"
              class="flex w-full items-start justify-between gap-2 rounded-md px-2 py-2 text-start hover:bg-muted/40 {period.id === effectiveActivePeriodId ? 'bg-primary/5' : ''}"
              onclick={() => handlePeriodChange(period.id)}
            >
              <span class="min-w-0">
                <span class="block truncate text-[11px] font-medium text-foreground">{period.name_ar || period.name}</span>
                <span class="mt-0.5 block text-[9px] text-muted-foreground">{dateRange(period.start_date, period.end_date)}</span>
              </span>
              {#if period.is_locked}
                <Badge variant="outline" class="shrink-0 px-1.5 py-0 text-[9px]">{m.academics_studio_locked_period()}</Badge>
              {/if}
            </button>
          {/each}
        </div>
      </details>

      <details open class="border-b border-border/50">
        <summary class="cursor-pointer px-4 py-3 text-xs font-semibold text-foreground">
          {m.academics_studio_subject_filter()}
        </summary>
        <div class="space-y-1 px-4 pb-3">
          {#each subjects as subject (subject.id)}
            <label class="flex cursor-pointer items-center gap-2 rounded-md px-1 py-1.5 text-xs text-foreground hover:bg-muted/40">
              <input
                type="checkbox"
                checked={selectedSubjectIds.length === 0 || selectedSubjectIds.includes(subject.id)}
                class="size-3.5 accent-primary"
                onchange={() => toggleSubjectFilter(subject.id)}
              />
              <span class="size-2 rounded-full" style={`background-color:${subject.color || 'var(--primary)'}`}></span>
              <span class="min-w-0 flex-1 truncate">{subject.name_ar || subject.name}</span>
            </label>
          {/each}
        </div>
      </details>

      <details open class="border-b border-border/50">
        <summary class="cursor-pointer px-4 py-3 text-xs font-semibold text-foreground">
          {m.academics_studio_content_types()}
        </summary>
        <div class="space-y-1 px-4 pb-3">
          <label class="flex cursor-pointer items-center gap-2 rounded-md px-1 py-1.5 text-xs text-foreground hover:bg-muted/40">
            <input type="checkbox" bind:checked={showClassesLane} class="size-3.5 accent-primary" />
            <AcademicCap size={13} class="text-primary" />
            <span>{m.academics_studio_classes()}</span>
          </label>
          <label class="flex cursor-pointer items-center gap-2 rounded-md px-1 py-1.5 text-xs text-foreground hover:bg-muted/40">
            <input type="checkbox" bind:checked={showTeachersLane} class="size-3.5 accent-primary" />
            <User size={13} class="text-sky-600" />
            <span>{m.academics_studio_teachers()}</span>
          </label>
          <label class="flex cursor-pointer items-center gap-2 rounded-md px-1 py-1.5 text-xs text-foreground hover:bg-muted/40">
            <input type="checkbox" bind:checked={showCurriculumLane} class="size-3.5 accent-primary" />
            <BookOpen size={13} class="text-emerald-600" />
            <span>{m.academics_studio_quotas()}</span>
          </label>
        </div>
      </details>

      <section class="border-b border-border/50 px-4 py-3">
        <h2 class="mb-2 text-xs font-semibold text-foreground">{m.academics_studio_week_summary()}</h2>
        <div class="space-y-2.5 text-[11px]">
          <div class="flex items-center justify-between gap-2">
            <span class="text-muted-foreground">{m.academics_studio_weekly_hours()}</span>
            <strong class="text-foreground">{totalWeeklyQuota}</strong>
          </div>
          <div class="flex items-center justify-between gap-2">
            <span class="text-muted-foreground">{m.academics_studio_current_schedule({ count: lessons.length })}</span>
            <strong class="text-foreground">{lessons.length}</strong>
          </div>
          <div class="flex items-center justify-between gap-2">
            <span class="text-muted-foreground">{m.academics_studio_pending_hours()}</span>
            <strong class="text-primary">{pendingLessonCount}</strong>
          </div>
          <div class="flex items-center justify-between gap-2">
            <span class="text-muted-foreground">{m.academics_studio_teachers()}</span>
            <strong class="text-foreground">{visiblePlannerTeachers.length}</strong>
          </div>
        </div>
      </section>

      <nav class="mt-auto space-y-1 p-3">
        <p class="px-2 pb-1 text-[10px] font-semibold text-muted-foreground">{m.academics_studio_workspaces()}</p>
        {#each [
          { id: "overview" as const, label: m.academics_studio_overview_tab(), icon: Calendar },
          { id: "curriculum" as const, label: m.academics_studio_quotas(), icon: BookOpen },
          { id: "schedule" as const, label: m.academics_studio_schedule_tab(), icon: Eye },
          { id: "generator" as const, label: m.academics_studio_generator_tab(), icon: Sparkles },
        ] as item (item.id)}
          <button
            type="button"
            class="flex w-full items-center gap-2 rounded-md px-2.5 py-2 text-start text-xs font-medium transition-colors {activeTab === item.id
              ? 'bg-primary/10 text-primary'
              : 'text-muted-foreground hover:bg-muted/50 hover:text-foreground'}"
            aria-current={activeTab === item.id ? "page" : undefined}
            onclick={() => (activeTab = item.id)}
          >
            <item.icon size={14} />
            {item.label}
          </button>
        {/each}
      </nav>
    </aside>

    <main class="min-h-0 min-w-0 flex-1 overflow-auto bg-background p-4">
      {#if pageError}
        <div class="mb-4 rounded-lg border border-destructive/30 bg-destructive/5 p-3 text-xs text-destructive" role="alert">
          {extractErrorMessage(pageError)}
        </div>
      {/if}

      {#if isLoading}
        <div class="grid gap-3 sm:grid-cols-2 xl:grid-cols-4" aria-busy="true">
          {#each [1, 2, 3, 4] as item (item)}
            <div class="h-24 animate-pulse rounded-xl border border-border/60 bg-muted/30"></div>
          {/each}
          <div class="col-span-full h-64 animate-pulse rounded-xl border border-border/60 bg-muted/30"></div>
        </div>
      {:else if activeTab === "overview"}
        <div class="flex min-h-full min-w-0 flex-col overflow-hidden rounded-lg border border-border/70 bg-card">
          <div class="flex flex-wrap items-center justify-between gap-3 border-b border-border/60 px-3 py-2">
            <div class="flex items-center gap-2">
              <Badge variant="secondary" class="text-[10px]">{m.academics_studio_schedule_tab()}</Badge>
              <span class="text-xs font-medium text-foreground">{activePeriod?.name_ar || activePeriod?.name || m.academics_studio_select_period()}</span>
              {#if activeYear}
                <span class="text-[10px] text-muted-foreground">· {dateRange(activeYear.start_date, activeYear.end_date)}</span>
              {/if}
            </div>
            <div class="flex flex-wrap items-center gap-2">
              {#if unassignedCount > 0}
                <Button
                  variant="outline"
                  size="sm"
                  class="h-7 gap-1 border-amber-500/40 bg-amber-500/10 text-[10px] text-amber-700 hover:bg-amber-500/20 dark:text-amber-300"
                  onclick={() => {
                    activeTab = "curriculum";
                  }}
                >
                  <UserMinus size={12} />
                  {m.academics_studio_unassigned_count({ count: unassignedCount })}
                </Button>
              {/if}
              <Button variant="outline" size="sm" class="h-7 gap-1 text-[10px]" disabled={!effectiveActivePeriodId} onclick={openCreateAssignmentSheet}>
                <UserPlus size={12} />
                {m.academics_studio_new_assignment()}
              </Button>
              <Button variant="outline" size="sm" class="h-7 gap-1 text-[10px]" disabled={!effectiveActivePeriodId} onclick={() => (isTimeSlotSheetOpen = true)}>
                <ClockRotateRight size={12} />
                {m.academics_studio_manage_slots()}
              </Button>
              <Button variant="outline" size="sm" class="h-7 gap-1 text-[10px]" onclick={() => (activeTab = "curriculum")}>
                <BookOpen size={12} />
                {m.academics_studio_quotas()}
              </Button>
            </div>
          </div>

          {#if !effectiveActivePeriodId}
            <div class="flex flex-1 flex-col items-center justify-center gap-3 p-10 text-center">
              <Calendar size={26} class="text-muted-foreground" />
              <p class="text-sm font-semibold text-foreground">{m.academics_studio_no_periods()}</p>
              <Button variant="outline" size="sm" onclick={openPeriodSettings}>{m.academics_studio_manage_periods()}</Button>
            </div>
          {:else if timeSlots.length === 0}
            <div class="flex flex-1 flex-col items-center justify-center gap-3 p-10 text-center">
              <ClockRotateRight size={26} class="text-muted-foreground" />
              <p class="max-w-md text-sm font-semibold text-foreground">{m.academics_studio_no_time_slots()}</p>
              <Button size="sm" onclick={() => (isTimeSlotSheetOpen = true)}>{m.academics_studio_manage_slots()}</Button>
            </div>
          {:else}
            <div class="min-w-0 flex-1 overflow-auto">
              <div class="w-full" style:min-width={`max(100%, calc(104px + ${visibleDays.length} * 130px))`}>
                <div
                  class="sticky top-0 z-10 grid border-b border-border/60 bg-card"
                  style={`grid-template-columns: 104px repeat(${visibleDays.length}, minmax(130px, 1fr))`}
                >
                  <div class="border-e border-border/60 p-2"></div>
                  {#each visibleDays as day (day)}
                    {@const daySlotCount = timeSlots.filter((slot) => slot.day_of_week === day).length}
                    <div class="border-e border-border/60 p-2 text-center last:border-e-0">
                      <p class="text-[10px] text-muted-foreground">{daySlotCount} {m.academics_studio_slots_label()}</p>
                      <p class="mt-0.5 text-xs font-semibold text-foreground">{getDayName(day)}</p>
                    </div>
                  {/each}
                </div>

                {#if showClassesLane}
                  <section
                    class="grid border-b border-border/60"
                    style={`grid-template-columns: 104px repeat(${visibleDays.length}, minmax(130px, 1fr))`}
                  >
                    <div class="flex flex-col items-center justify-center gap-1 border-e border-border/60 bg-violet-50/70 px-2 py-2 text-center text-violet-700 dark:bg-violet-500/10 dark:text-violet-300">
                      <AcademicCap size={14} class="shrink-0 opacity-80" />
                      <span class="text-[11px] font-semibold leading-tight">{m.academics_studio_classes()}</span>
                    </div>
                    {#each visibleDays as day (day)}
                      <div class="min-h-36 space-y-1.5 border-e border-border/50 p-1.5 last:border-e-0">
                        {#each lessonsForDay(day) as entry (entry.lesson.id)}
                          <article class="rounded-md border border-violet-200 bg-violet-50 p-2 text-violet-950 shadow-sm dark:border-violet-400/20 dark:bg-violet-500/10 dark:text-violet-100">
                            <div class="flex items-start justify-between gap-1">
                              <span class="min-w-0 truncate text-[10px] font-bold">{getClassName(entry.item.section_id)}</span>
                              <span class="shrink-0 font-mono text-[9px] opacity-70">{entry.slot.start_time.slice(0, 5)}</span>
                            </div>
                            <p class="mt-1 truncate text-[10px]">{getSubjectName(entry.item.subject_id)}</p>
                            <div class="mt-1 flex flex-wrap gap-x-2 text-[9px] opacity-75">
                              <span>{getTeacherName(entry.lesson.teacher_id || entry.item.instructor_id)}</span>
                              {#if entry.lesson.room_id}<span>{getRoomName(entry.lesson.room_id)}</span>{/if}
                            </div>
                          </article>
                        {:else}
                          <div class="flex min-h-32 items-center justify-center rounded-md border border-dashed border-border/40 text-[10px] text-muted-foreground/60">—</div>
                        {/each}
                      </div>
                    {/each}
                  </section>
                {/if}

                {#if showTeachersLane}
                  <section
                    class="grid border-b border-border/60"
                    style={`grid-template-columns: 104px repeat(${visibleDays.length}, minmax(130px, 1fr))`}
                  >
                    <div class="flex flex-col items-center justify-center gap-1 border-e border-border/60 bg-sky-50/70 px-2 py-2 text-center text-sky-700 dark:bg-sky-500/10 dark:text-sky-300">
                      <User size={14} class="shrink-0 opacity-80" />
                      <span class="text-[11px] font-semibold leading-tight">{m.academics_studio_teachers()}</span>
                    </div>
                    {#each visibleDays as day (day)}
                      <div class="min-h-32 space-y-1.5 border-e border-border/50 p-1.5 last:border-e-0">
                        {#each lessonsForDay(day) as entry (entry.lesson.id)}
                          <article class="rounded-md border border-sky-200 bg-sky-50 p-2 text-sky-950 shadow-sm dark:border-sky-400/20 dark:bg-sky-500/10 dark:text-sky-100">
                            <div class="flex items-start justify-between gap-1">
                              <span class="min-w-0 truncate text-[10px] font-semibold">{getTeacherName(entry.lesson.teacher_id || entry.item.instructor_id)}</span>
                              <span class="shrink-0 font-mono text-[9px] opacity-70">{entry.slot.start_time.slice(0, 5)}</span>
                            </div>
                            <p class="mt-1 truncate text-[9px] opacity-80">{getClassName(entry.item.section_id)} · {getSubjectName(entry.item.subject_id)}</p>
                          </article>
                        {:else}
                          <div class="flex min-h-28 items-center justify-center rounded-md border border-dashed border-border/40 text-[10px] text-muted-foreground/60">—</div>
                        {/each}
                      </div>
                    {/each}
                  </section>
                {/if}

                {#if showCurriculumLane}
                  <section
                    class="grid"
                    style={`grid-template-columns: 104px repeat(${visibleDays.length}, minmax(130px, 1fr))`}
                  >
                    <div class="flex flex-col items-center justify-center gap-1 border-e border-border/60 bg-emerald-50/70 px-2 py-2 text-center text-emerald-700 dark:bg-emerald-500/10 dark:text-emerald-300">
                      <BookOpen size={14} class="shrink-0 opacity-80" />
                      <span class="text-[11px] font-semibold leading-tight">{m.academics_studio_quotas()}</span>
                    </div>
                    {#each visibleDays as day (day)}
                      <div class="min-h-28 space-y-1.5 border-e border-border/50 p-1.5 last:border-e-0">
                        {#each curriculumForDay(day) as item (`${day}-${item.id}`)}
                          {@const scheduled = lessons.filter((lesson) => lesson.section_subject_id === item.id).length}
                          <article class="rounded-md border border-emerald-200 bg-emerald-50 p-2 text-emerald-950 shadow-sm dark:border-emerald-400/20 dark:bg-emerald-500/10 dark:text-emerald-100">
                            <p class="truncate text-[10px] font-semibold">{getSubjectName(item.subject_id)}</p>
                            <p class="mt-1 truncate text-[9px] opacity-80">{getClassName(item.section_id)}</p>
                            <p class="mt-1 text-[9px] opacity-70">{scheduled}/{Number(item.weekly_hours) || 0} {m.academics_studio_hours()}</p>
                          </article>
                        {:else}
                          <div class="flex min-h-24 items-center justify-center rounded-md border border-dashed border-border/40 text-[10px] text-muted-foreground/60">—</div>
                        {/each}
                      </div>
                    {/each}
                  </section>
                {/if}
              </div>
            </div>
          {/if}
        </div>
      {:else if activeTab === "curriculum"}
        <AssignmentsWorkspace
          {orgId}
          embedded
          bind:selectedYearId={activeYearId}
          bind:selectedPeriodId={activePeriodId}
          bind:selectedClassId
        />
      {:else if activeTab === "schedule"}
        <div class="flex h-full min-h-[420px] flex-col gap-4">
          <div class="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h2 class="text-base font-bold text-foreground">{m.academics_studio_schedule_tab()}</h2>
              <p class="mt-1 text-xs text-muted-foreground">
                {m.academics_studio_current_schedule({ count: lessons.length })}
              </p>
            </div>
            <div class="flex flex-wrap gap-2">
              {#if classesWithCurriculum.length > 0}
                <Select
                  type="single"
                  value={selectedScheduleClassId}
                  onValueChange={(value) => (selectedClassId = value ?? "")}
                >
                  <SelectTrigger class="h-9 w-52 bg-card text-xs">
                    <span class="truncate">{getClassName(selectedScheduleClassId)}</span>
                  </SelectTrigger>
                  <SelectContent class="max-h-60 text-start">
                    {#each classesWithCurriculum as section (section.id)}
                      <SelectItem value={section.id} class="text-xs">{getClassName(section.id)}</SelectItem>
                    {/each}
                  </SelectContent>
                </Select>
              {/if}
            </div>
          </div>

          {#if timeSlots.length === 0}
            <div class="flex flex-1 flex-col items-center justify-center gap-3 rounded-md border border-dashed border-border/70 p-8 text-center">
              <ClockRotateRight size={24} class="text-muted-foreground" />
              <p class="max-w-md text-sm text-muted-foreground">{m.academics_studio_no_time_slots()}</p>
              <Button
                variant="outline"
                size="sm"
                disabled={!effectiveActivePeriodId}
                onclick={() => (isTimeSlotSheetOpen = true)}
              >
                {m.academics_studio_manage_slots()}
              </Button>
            </div>
          {:else}
            <div class="flex-1 overflow-auto scrollbar-hide rounded-md border border-border/60 bg-card">
              <table class="w-full min-w-[680px] border-separate border-spacing-0 text-xs">
                <thead class="sticky top-0 z-10 bg-card">
                  <tr class="bg-muted/25">
                    <th class="w-32 border-b border-e border-border/60 px-3 py-2.5 text-start text-[11px] font-semibold text-muted-foreground">
                      {m.academics_studio_slots_label()}
                    </th>
                    {#each weekdays as day (day)}
                      <th class="border-b border-e border-border/50 px-3 py-2.5 text-center text-xs font-semibold text-foreground last:border-e-0">
                        {getDayName(day)}
                      </th>
                    {/each}
                  </tr>
                </thead>
                <tbody>
                  {#each slotIndexes as slotIndex (slotIndex)}
                    {@const firstSlot = timeSlots.find((slot) => slot.slot_index === slotIndex)}
                    {@const isBreakRow = Boolean(firstSlot?.is_break)}
                    {#if isBreakRow}
                      <tr class="bg-amber-500/[0.06]">
                        <th class="border-b border-e border-border/50 px-3 py-2 text-start font-medium text-amber-600 dark:text-amber-400">
                          <span class="block text-xs font-semibold">{firstSlot?.name_ar || firstSlot?.name || m.common_onboarding_break_recess()}</span>
                          <span class="mt-0.5 block whitespace-nowrap font-mono text-[10px] opacity-80">
                            {firstSlot?.start_time.slice(0, 5)} – {firstSlot?.end_time.slice(0, 5)}
                          </span>
                        </th>
                        <td colspan={weekdays.length} class="border-b border-border/50 px-3 py-2 text-center text-[11px] font-medium text-amber-600/80 dark:text-amber-400/80">
                          {firstSlot?.name_ar || firstSlot?.name || m.common_onboarding_break_recess()}
                        </td>
                      </tr>
                    {:else}
                      <tr class="transition-colors hover:bg-muted/10">
                        <th class="border-b border-e border-border/50 px-3 py-2.5 text-start font-medium text-foreground">
                          <span class="block text-xs font-semibold">{firstSlot?.name_ar || firstSlot?.name || slotIndex}</span>
                          <span class="mt-0.5 block whitespace-nowrap font-mono text-[10px] text-muted-foreground">
                            {firstSlot?.start_time.slice(0, 5)} – {firstSlot?.end_time.slice(0, 5)}
                          </span>
                        </th>
                        {#each weekdays as day (day)}
                          {@const slot = timeSlots.find((item) => item.day_of_week === day && item.slot_index === slotIndex)}
                          {@const lesson = slot
                            ? lessons.find((item) => item.time_slot_id === slot.id && sectionSubjectById.get(item.section_subject_id)?.section_id === selectedScheduleClassId)
                            : undefined}
                          {@const link = lesson ? sectionSubjectById.get(lesson.section_subject_id) : undefined}
                          {@const subjectColor = link ? (subjects.find((s) => s.id === link.subject_id)?.color || "var(--color-primary)") : "var(--color-primary)"}
                          <td class="min-w-32 border-b border-e border-border/40 p-1.5 align-top last:border-e-0">
                            {#if lesson && link}
                              <div
                                class="relative min-h-14 overflow-hidden rounded-md border border-border/60 bg-background/80 p-2 text-start"
                              >
                                <div
                                  class="absolute inset-s-0 top-0 bottom-0 w-1"
                                  style={`background-color: ${subjectColor};`}
                                ></div>
                                <div class="ps-1.5">
                                  <p class="truncate text-xs font-semibold text-foreground">{getSubjectName(link.subject_id)}</p>
                                  <p class="mt-0.5 truncate text-[10px] text-muted-foreground">
                                    {getTeacherName(lesson.teacher_id || link.instructor_id)}
                                  </p>
                                  {#if lesson.room_id}
                                    <p class="mt-0.5 truncate text-[10px] font-medium text-primary">{getRoomName(lesson.room_id)}</p>
                                  {/if}
                                </div>
                              </div>
                            {:else}
                              <div class="min-h-14"></div>
                            {/if}
                          </td>
                        {/each}
                      </tr>
                    {/if}
                  {/each}
                </tbody>
              </table>
            </div>
          {/if}
        </div>
      {:else}
        {@const solverHealthy = Boolean(sidecarQuery.data?.is_healthy)}
        {@const teachableSlotCount = timeSlots.filter((s) => !s.is_break).length}
        {@const slotsReady = teachableSlotCount > 0}
        {@const assignmentsReady = sectionSubjects.length > 0 && unassignedCount === 0}
        <div class="mx-auto flex w-full max-w-4xl flex-col gap-4">
          <!-- Slim Integration Guidance Banner (only when inactive) -->
          {#if !solverHealthy && !sidecarQuery.isPending}
            <div class="flex flex-wrap items-center justify-between gap-3 rounded-md border border-amber-500/30 bg-amber-500/[0.06] px-4 py-3">
              <div class="flex items-center gap-2.5 min-w-0">
                <InfoCircle size={16} class="shrink-0 text-amber-500" />
                <div class="min-w-0">
                  <p class="text-xs font-semibold text-foreground">
                    {m.studio_solver_inactive_title()}
                  </p>
                  <p class="text-[11px] text-muted-foreground">
                    {isDesktopApp
                      ? m.studio_solver_inactive_desc()
                      : m.studio_solver_desktop_only_desc()}
                  </p>
                </div>
              </div>
              <div class="flex shrink-0 items-center gap-2">
                {#if isDesktopApp}
                  <Button
                    variant="ghost"
                    size="sm"
                    class="h-7 px-2.5 text-xs text-muted-foreground hover:text-foreground"
                    onclick={() => sidecarQuery.refetch()}
                  >
                    {m.studio_recheck_solver()}
                  </Button>
                {/if}
                <Button
                  variant="lime"
                  size="sm"
                  class="h-7 gap-1.5 px-3 text-xs font-semibold"
                  onclick={openIntegrations}
                >
                  {m.studio_open_integrations()}
                </Button>
              </div>
            </div>
          {/if}

          <!-- Unified Clean Generator Surface -->
          <section class="divide-y divide-border/50 overflow-hidden rounded-md border border-border/60 bg-card">
            <!-- Header -->
            <div class="flex flex-wrap items-center justify-between gap-3 px-5 py-4">
              <div class="min-w-0">
                <div class="flex items-center gap-2">
                  <Sparkles size={15} class="text-primary" />
                  <h2 class="text-sm font-semibold text-foreground">
                    {m.academics_schedule_solver_title()}
                  </h2>
                </div>
                <p class="mt-1 text-xs text-muted-foreground">
                  {m.academics_schedule_generate_desc()}
                </p>
              </div>
              {#if solverHealthy}
                <Button
                  variant="lime"
                  size="sm"
                  disabled={!canGenerate}
                  onclick={handleGenerate}
                  class="h-8 shrink-0 gap-1.5 px-4 text-xs font-semibold"
                >
                  <Sparkles size={13} />
                  {isSolving ? m.academics_schedule_computing() : m.academics_schedule_generate()}
                </Button>
              {/if}
            </div>

            <!-- Step 1: Time Slots -->
            <div class="flex items-center justify-between gap-4 px-5 py-3.5">
              <div class="flex items-start gap-3 min-w-0">
                <span
                  class="mt-1 h-2 w-2 shrink-0 rounded-full {slotsReady ? 'bg-emerald-500' : 'bg-amber-500'}"
                ></span>
                <div class="min-w-0">
                  <p class="text-xs font-medium text-foreground">
                    {m.studio_step_slots_title()}
                  </p>
                  <p class="mt-0.5 text-[11px] text-muted-foreground">
                    {m.studio_step_slots_desc()}
                  </p>
                </div>
              </div>
              <Button
                variant="ghost"
                size="sm"
                class="h-7 shrink-0 gap-1.5 px-2.5 text-xs text-muted-foreground hover:text-foreground"
                disabled={!effectiveActivePeriodId}
                onclick={() => (isTimeSlotSheetOpen = true)}
              >
                <ClockRotateRight size={13} />
                <span>{m.academics_studio_manage_slots()}</span>
              </Button>
            </div>

            <!-- Step 2: Quotas & Teachers -->
            <div class="flex items-center justify-between gap-4 px-5 py-3.5">
              <div class="flex items-start gap-3 min-w-0">
                <span
                  class="mt-1 h-2 w-2 shrink-0 rounded-full {assignmentsReady ? 'bg-emerald-500' : 'bg-amber-500'}"
                ></span>
                <div class="min-w-0">
                  <div class="flex flex-wrap items-center gap-2">
                    <p class="text-xs font-medium text-foreground">
                      {m.studio_step_assignments_title()}
                    </p>
                    <span class="font-mono text-[11px] text-muted-foreground">
                      ({m.academics_studio_assigned_subjects({ count: sectionSubjects.length })} · {pendingLessonCount})
                    </span>
                  </div>
                  <p class="mt-0.5 text-[11px] text-muted-foreground">
                    {m.studio_step_assignments_desc()}
                  </p>
                </div>
              </div>
              <Button
                variant="ghost"
                size="sm"
                class="h-7 shrink-0 gap-1.5 px-2.5 text-xs text-muted-foreground hover:text-foreground"
                onclick={() => (activeTab = "curriculum")}
              >
                <BookOpen size={13} />
                <span>{m.academics_studio_quotas()}</span>
              </Button>
            </div>

            <!-- Step 3: Solver Engine -->
            <div class="flex items-center justify-between gap-4 px-5 py-3.5">
              <div class="flex items-start gap-3 min-w-0">
                <span
                  class="mt-1 h-2 w-2 shrink-0 rounded-full {solverHealthy ? 'bg-emerald-500' : 'bg-amber-500'}"
                ></span>
                <div class="min-w-0">
                  <p class="text-xs font-medium text-foreground">
                    {m.studio_step_engine_title()}
                  </p>
                  <p class="mt-0.5 text-[11px] text-muted-foreground">
                    {m.studio_step_engine_desc()}
                  </p>
                </div>
              </div>
              <Badge
                variant={solverHealthy ? "info" : "secondary"}
                class="h-5 shrink-0 px-2 text-[10px] {solverHealthy ? 'border-emerald-500/20 bg-emerald-500/10 text-emerald-600 dark:text-emerald-400' : ''}"
              >
                {solverHealthy ? m.studio_step_ready() : m.studio_step_needs_action()}
              </Badge>
            </div>

            <!-- Readiness Warnings (inline inside the same surface) -->
            {#if readinessIssues.length > 0}
              <div class="bg-muted/20 px-5 py-3.5">
                <p class="mb-2 text-[11px] font-semibold text-amber-600 dark:text-amber-400">
                  {m.academics_studio_readiness()} ({readinessIssues.length})
                </p>
                <ul class="space-y-1.5">
                  {#each readinessIssues as issue (issue)}
                    <li class="flex items-center gap-2 text-xs text-muted-foreground">
                      <InfoCircle size={13} class="shrink-0 text-amber-500" />
                      <span>{issue}</span>
                    </li>
                  {/each}
                </ul>
              </div>
            {:else if pendingLessonCount === 0}
              <div class="flex items-center gap-2 bg-emerald-500/[0.04] px-5 py-3 text-xs text-emerald-600 dark:text-emerald-400">
                <Check size={14} />
                <span>{m.academics_studio_no_pending()}</span>
              </div>
            {/if}
          </section>

          <SolverRulesPanel
            {teachers}
            {teacherAssignedHours}
            availableDays={availableSolverDays}
            minSlotNumber={minSolverSlotNumber}
            maxSlotNumber={maxSolverSlotNumber}
            bind:employmentTypeRules
            bind:teacherConstraints
            bind:solverPreferences
            onReset={resetSolverRules}
          />

          {#if activeJobId}
            <section class="rounded-xl border border-border/60 bg-card p-4 shadow-xs">
              <div class="flex flex-wrap items-center justify-between gap-3">
                <div>
                  <h3 class="text-sm font-bold text-foreground">{m.academics_studio_generator_tab()}</h3>
                  <p class="mt-1 font-mono text-[10px] text-muted-foreground">{activeJobId}</p>
                </div>
                <Badge
                  variant={solveStatus?.status === "completed" ? "default" : solveStatus?.status === "failed" ? "destructive" : "secondary"}
                >
                  {solveStatus?.status === "completed"
                    ? m.academics_schedule_status_completed()
                    : solveStatus?.status === "failed"
                      ? m.academics_schedule_status_failed()
                      : isSolveRunning
                        ? m.academics_schedule_status_running()
                        : solveStatus?.status ?? m.academics_schedule_status_running()}
                </Badge>
              </div>

              {#if solveStatusQuery.isError}
                <p class="mt-3 rounded-lg bg-destructive/5 p-3 text-xs text-destructive" role="alert">
                  {extractErrorMessage(solveStatusQuery.error)}
                </p>
              {:else if solveStatus?.error}
                <p class="mt-3 rounded-lg bg-destructive/5 p-3 text-xs text-destructive" role="alert">
                  {solveStatus.error}
                </p>
              {:else if solveStatus?.status === "completed"}
                <div class="mt-3 flex flex-wrap items-center justify-between gap-3 rounded-lg border border-emerald-600/20 bg-emerald-600/5 p-3">
                  <div class="text-xs">
                    <p class="font-semibold text-foreground">{m.academics_studio_solution_ready()}</p>
                    <p class="mt-1 text-muted-foreground">
                      {m.academics_studio_draft({ count: solutionAssignments.length })}
                      {#if solveStatus.score}
                        · {m.academics_schedule_score()}: {solveStatus.score}
                      {/if}
                    </p>
                    {#if unplacedAssignmentCount > 0}
                      <p class="mt-1 text-destructive">
                        {m.academics_studio_unplaced_lessons({ count: unplacedAssignmentCount })}
                      </p>
                    {/if}
                    {#if !hasFeasibleSolution}
                      <p class="mt-1 text-destructive">
                        {m.academics_studio_infeasible_solution()}
                      </p>
                    {/if}
                  </div>
                  <div class="flex flex-wrap gap-2">
                    <Button variant="outline" size="sm" class="gap-1.5 text-xs" onclick={() => (activeTab = "schedule")}>
                      <Eye size={13} />
                      {m.academics_studio_preview()}
                    </Button>
                    <Button
                      size="sm"
                      class="gap-1.5 text-xs"
                      disabled={!canApplySolution || isApplying}
                      onclick={handleApplySolution}
                    >
                      <Check size={14} />
                      {isApplying ? m.academics_schedule_applying() : m.academics_schedule_apply_proposed()}
                    </Button>
                  </div>
                </div>
              {/if}

              {#if solutionAssignments.length > 0}
                <div class="mt-4 overflow-x-auto rounded-lg border border-border/50">
                  <table class="w-full min-w-[620px] border-collapse text-xs">
                    <thead class="bg-muted/30">
                      <tr class="border-b border-border/50">
                        <th class="p-2.5 text-start font-semibold">{m.academics_studio_class()}</th>
                        <th class="p-2.5 text-start font-semibold">{m.academics_studio_subject()}</th>
                        <th class="p-2.5 text-start font-semibold">{m.academics_studio_teacher()}</th>
                        <th class="p-2.5 text-start font-semibold">{m.academics_studio_schedule_tab()}</th>
                        <th class="p-2.5 text-start font-semibold">{m.academics_studio_rooms()}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {#each solutionAssignments as assignment (assignment.id)}
                        {@const item = sectionSubjectById.get(assignment.section_subject_id)}
                        {@const slot = assignment.time_slot_id ? timeSlotById.get(assignment.time_slot_id) : undefined}
                        <tr class="border-b border-border/40 last:border-b-0">
                          <td class="p-2.5">{item ? getClassName(item.section_id) : "—"}</td>
                          <td class="p-2.5">{item ? getSubjectName(item.subject_id) : "—"}</td>
                          <td class="p-2.5">{getTeacherName(assignment.teacher_id)}</td>
                          <td class="p-2.5">
                            {#if slot}
                              {getDayName(slot.day_of_week)} · {slot.start_time.slice(0, 5)}–{slot.end_time.slice(0, 5)}
                            {:else}
                              <span class="text-destructive">—</span>
                            {/if}
                          </td>
                          <td class="p-2.5">{getRoomName(assignment.room_id) || "—"}</td>
                        </tr>
                      {/each}
                    </tbody>
                  </table>
                </div>
              {/if}
            </section>
          {/if}

          {#if !isDesktopApp}
            <p class="rounded-lg border border-amber-500/20 bg-amber-500/5 p-3 text-xs text-muted-foreground">
              {m.academics_studio_solver_unavailable()}
            </p>
          {/if}
        </div>
      {/if}
    </main>
  </div>

  <TimeSlotSheet
    bind:open={isTimeSlotSheetOpen}
    periodId={effectiveActivePeriodId}
    {timeSlots}
    onSuccess={() => {
      queryClient.invalidateQueries({
        queryKey: ["time-slots", orgId, effectiveActivePeriodId],
      });
      queryClient.invalidateQueries({
        queryKey: ["period-schedule", orgId, effectiveActivePeriodId],
      });
    }}
  />

  <SectionSubjectSheet
    bind:open={isAssignmentSheetOpen}
    {orgId}
    classId={selectedClassId !== "all" ? selectedClassId : ""}
    periodId={effectiveActivePeriodId}
    editData={editingAssignment}
    onSuccess={() => {
      void invalidateAssignments();
    }}
  />

</div>
