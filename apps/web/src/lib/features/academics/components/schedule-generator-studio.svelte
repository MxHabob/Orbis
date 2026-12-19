<script lang="ts">
import { goto } from "$app/navigation";
import { resolve } from "$app/paths";
import { page } from "$app/state";
import { formatDate, getWeekdayOptions } from "#lib/core/i18n";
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
} from "#lib/api";
import SolverRulesPanel from "./solver-rules-panel.svelte";
import * as m from "#lib/paraglide/messages";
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
import {
  Card,
  CardAction,
  CardContent,
  CardHeader,
  CardTitle,
} from "@orbis/ui/card";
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
  Sheet,
  SheetContent,
  SheetFooter,
  SheetHeader,
  SheetTitle,
} from "@orbis/ui/sheet";
import { Skeleton } from "@orbis/ui/skeleton";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@orbis/ui/tabs";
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
import { confirmStore } from "#lib/stores/confirm.svelte";
import { academicContext } from "#lib/stores";
import SettingsBottomBar from "#lib/shared/components/settings-bottom-bar.svelte";
import AssignmentsWorkspace from "../assignments-workspace.svelte";
import SectionSubjectSheet from "./section-subject-sheet.svelte";
import { createAllEmployeesQuery } from "#lib/features/employees/queries";
import { getTeacherDisplayName } from "./teacher-select.svelte";
import SolverGeneratorSheet from "./solver-generator-sheet.svelte";
import StudioOverviewGrid from "./studio-overview-grid.svelte";
import StudioScheduleGrid from "./studio-schedule-grid.svelte";
import StudioSidebar, { type StudioTab } from "./studio-sidebar.svelte";
import TimeSlotSheet from "./time-slot-sheet.svelte";

interface Props {
  orgId: string;
}

let { orgId }: Props = $props();
const queryClient = useQueryClient();

let activeTab = $state<StudioTab>("overview");
let isGeneratorSheetOpen = $state(false);
let activeYearId = $state(page.url.searchParams.get("yearId") ?? "");
let activePeriodId = $state(page.url.searchParams.get("periodId") ?? "");
let selectedSectionId = $state("all");
let selectedSubjectIds = $state<string[]>([]);
let isTimeSlotSheetOpen = $state(false);
let isAssignmentSheetOpen = $state(false);
let editingAssignment = $state<SectionSubjectDto | null>(null);
let isSolving = $state(false);
let isApplying = $state(false);
let activeJobId = $state("");
let activeJobApplied = $state(false);

function createDefaultEmploymentRules(
  institutionType?: string | null,
): EmploymentTypeRuleDto[] {
  const kind = (institutionType ?? "").trim().toLowerCase();
  if (kind === "university" || kind === "college") {
    return [
      {
        employment_type: "full_time",
        prefer_last_slots: false,
        max_daily_hours: 4,
        max_weekly_hours: 12,
        max_consecutive_hours: 2,
      },
      {
        employment_type: "contract",
        prefer_last_slots: false,
        max_daily_hours: 3,
        max_weekly_hours: 9,
        max_consecutive_hours: 2,
      },
      {
        employment_type: "part_time",
        prefer_last_slots: true,
        max_daily_hours: 3,
        max_weekly_hours: 6,
        max_consecutive_hours: 2,
      },
      {
        employment_type: "hourly",
        prefer_last_slots: true,
        max_daily_hours: 3,
        max_weekly_hours: 6,
        max_consecutive_hours: 2,
      },
      {
        employment_type: "volunteer",
        prefer_last_slots: true,
        max_daily_hours: 2,
        max_weekly_hours: 4,
        max_consecutive_hours: 2,
      },
    ];
  }
  if (
    kind === "institute" ||
    kind === "vocational" ||
    kind === "training_center"
  ) {
    return [
      {
        employment_type: "full_time",
        prefer_last_slots: false,
        max_daily_hours: 5,
        max_weekly_hours: 20,
        max_consecutive_hours: 3,
      },
      {
        employment_type: "contract",
        prefer_last_slots: false,
        max_daily_hours: 4,
        max_weekly_hours: 15,
        max_consecutive_hours: 3,
      },
      {
        employment_type: "part_time",
        prefer_last_slots: true,
        max_daily_hours: 4,
        max_weekly_hours: 12,
        max_consecutive_hours: 2,
      },
      {
        employment_type: "hourly",
        prefer_last_slots: true,
        max_daily_hours: 4,
        max_weekly_hours: 10,
        max_consecutive_hours: 2,
      },
      {
        employment_type: "volunteer",
        prefer_last_slots: true,
        max_daily_hours: 2,
        max_weekly_hours: 6,
        max_consecutive_hours: 2,
      },
    ];
  }
  return [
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
    {
      employment_type: "part_time",
      prefer_last_slots: true,
      max_daily_hours: 4,
      max_weekly_hours: 16,
      max_consecutive_hours: 3,
    },
    {
      employment_type: "hourly",
      prefer_last_slots: true,
      max_daily_hours: 4,
      max_weekly_hours: 12,
      max_consecutive_hours: 2,
    },
    {
      employment_type: "volunteer",
      prefer_last_slots: true,
      max_daily_hours: 3,
      max_weekly_hours: 8,
      max_consecutive_hours: 2,
    },
  ];
}

function createDefaultSolverPreferences(
  institutionType?: string | null,
): SolverPreferencesDto {
  const kind = (institutionType ?? "").trim().toLowerCase();
  const quota_unit =
    kind === "university" || kind === "college" ? "clock_hours" : "periods";
  return {
    quota_unit,
    minimize_teacher_gaps: true,
    minimize_section_gaps: true,
    spread_subject_across_days: true,
    max_same_subject_per_day: 1,
    enforce_room_type_match: true,
    prefer_core_in_morning: false,
    enforce_room_capacity: true,
  };
}

const institutionType = $derived(
  academicContext.entityProfile?.institution_type ?? null,
);
let employmentTypeRules = $state<EmploymentTypeRuleDto[]>(
  createDefaultEmploymentRules(academicContext.entityProfile?.institution_type),
);
let teacherConstraints = $state<Record<string, TeacherConstraintDto>>({});
let unavailableSlots = $state<TimetableProblem["unavailable_slots"]>([]);
let solverPreferences = $state<SolverPreferencesDto>(
  createDefaultSolverPreferences(
    academicContext.entityProfile?.institution_type,
  ),
);
let rulesHydratedFromServer = $state(false);
let isSavingRules = $state(false);

const orgSettingsQuery = createQuery(() => ({
  queryKey: ["org", "settings", orgId],
  enabled: Boolean(orgId),
  queryFn: async () => {
    const settings = await api.getSettings();
    const resolvedType =
      settings.entity_profile?.institution_type ?? institutionType;
    if (!rulesHydratedFromServer) {
      const saved = settings.timetable_rules;
      employmentTypeRules =
        saved?.employment_type_rules && saved.employment_type_rules.length > 0
          ? saved.employment_type_rules
          : createDefaultEmploymentRules(resolvedType);
      solverPreferences =
        saved?.solver_preferences ??
        createDefaultSolverPreferences(resolvedType);
      teacherConstraints = saved?.teacher_constraints ?? {};
      unavailableSlots = saved?.unavailable_slots ?? [];
      rulesHydratedFromServer = true;
    }
    return settings;
  },
}));

async function saveTimetableRules(silent = false) {
  if (!orgId) return;
  isSavingRules = true;
  try {
    const currentSettings = orgSettingsQuery.data ?? (await api.getSettings());
    const updated = await api.updateSettings({
      ...currentSettings,
      timetable_rules: {
        employment_type_rules: employmentTypeRules,
        solver_preferences: solverPreferences,
        teacher_constraints: teacherConstraints,
        unavailable_slots: unavailableSlots,
      },
    });
    queryClient.setQueryData(["org", "settings", orgId], updated);
    if (!silent) {
      toast.success(m.studio_rules_saved());
    }
  } catch (error) {
    if (!silent) {
      toast.error(extractErrorMessage(error));
    }
  } finally {
    isSavingRules = false;
  }
}

function resetSolverRules() {
  const resolvedType =
    orgSettingsQuery.data?.entity_profile?.institution_type ?? institutionType;
  employmentTypeRules = createDefaultEmploymentRules(resolvedType);
  teacherConstraints = {};
  unavailableSlots = [];
  solverPreferences = createDefaultSolverPreferences(resolvedType);
  void saveTimetableRules(true);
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

const solverHealthy = true;
const solverStatusPending = false;

const years = $derived(yearsQuery.data ?? []);
const periods = $derived(periodsQuery.data ?? []);
const classes = $derived(classesQuery.data ?? []);
const subjects = $derived(subjectsQuery.data ?? []);
const teachers = $derived(teachersQuery.data?.items ?? []);
const rooms = $derived(roomsQuery.data ?? []);

const effectiveYearId = $derived(
  (years.some((year) => year.id === activeYearId) ? activeYearId : "") ||
    periods.find((period) => period.id === activePeriodId)?.year_id ||
    (academicContext.currentYear?.id &&
    years.some((year) => year.id === academicContext.currentYear?.id)
      ? academicContext.currentYear.id
      : "") ||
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
    : (periodsForYear.find(
        (period) =>
          period.status === "active" &&
          period.period_kind === "teaching" &&
          period.parent_id,
      )?.id ??
        periodsForYear.find((period) => period.status === "active")?.id ??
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
const regularSlots = $derived.by(() => {
  const seen = new Set<string>();
  const unique: typeof timeSlots = [];
  for (const slot of timeSlots) {
    if (slot.is_break) continue;
    const key = `${slot.day_of_week}:${slot.slot_index}`;
    if (!seen.has(key)) {
      seen.add(key);
      unique.push(slot);
    }
  }
  return unique;
});
const availableSolverDays = $derived.by(() => {
  const order = new Map(
    getWeekdayOptions(academicContext.weekStartsOn).map((weekday, index) => [
      weekday.value,
      index,
    ]),
  );
  const days = new Set<number>();
  for (const slot of regularSlots) {
    days.add(slot.day_of_week);
  }
  const list = days.size > 0 ? [...days] : [7, 1, 2, 3, 4];
  return list.sort(
    (left, right) => (order.get(left) ?? 99) - (order.get(right) ?? 99),
  );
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
  const activeTeacherIds = new Set(teachers.map((t) => String(t.id)));
  const map = new Map<string, number>();
  for (const item of sectionSubjects) {
    const primaryId = item.instructor_id ?? "";
    const primaryInactiveOrExcluded =
      Boolean(primaryId) &&
      (!activeTeacherIds.has(primaryId) ||
        teacherConstraints[primaryId]?.allowed_days?.length === 0);
    const subId = item.substitute_instructor_id ?? "";
    const effectiveTeacherId =
      primaryInactiveOrExcluded && subId && activeTeacherIds.has(subId)
        ? subId
        : primaryId;
    if (!effectiveTeacherId) continue;
    map.set(
      effectiveTeacherId,
      (map.get(effectiveTeacherId) ?? 0) + (Number(item.weekly_hours) || 0),
    );
  }
  return map;
});
const lessons = $derived(lessonsQuery.data ?? []);
const allSectionSubjects = $derived(sectionSubjectsQuery.data ?? []);
const sectionSubjects = $derived(
  allSectionSubjects.filter((item) => item.is_active),
);
const sectionIdsWithCurriculum = $derived(
  new Set(sectionSubjects.map((item) => item.section_id)),
);
const classesWithCurriculum = $derived(
  classes.filter((section) => sectionIdsWithCurriculum.has(section.id)),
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
const scheduledCountBySectionSubject = $derived.by(() => {
  const counts = new Map<string, number>();
  for (const lesson of lessons) {
    counts.set(
      lesson.section_subject_id,
      (counts.get(lesson.section_subject_id) ?? 0) + 1,
    );
  }
  return counts;
});
const totalWeeklyQuota = $derived(
  sectionSubjects.reduce(
    (total, item) => total + Math.max(0, Number(item.weekly_hours) || 0),
    0,
  ),
);
const pendingLessonCount = $derived(
  sectionSubjects.reduce((total, item) => {
    const scheduled = scheduledCountBySectionSubject.get(item.id) ?? 0;
    return total + Math.max(0, (Number(item.weekly_hours) || 0) - scheduled);
  }, 0),
);
const overAssignedSubjects = $derived(
  sectionSubjects.filter((item) => {
    const scheduled = scheduledCountBySectionSubject.get(item.id) ?? 0;
    return scheduled > (Number(item.weekly_hours) || 0);
  }),
);
const teachersById = $derived(
  new Map(teachers.map((teacher) => [teacher.id, teacher])),
);
const missingTeachers = $derived(
  sectionSubjects.filter((item) => {
    const scheduled = scheduledCountBySectionSubject.get(item.id) ?? 0;
    const pending = (Number(item.weekly_hours) || 0) - scheduled;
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
    .map(([sectionId, weeklyQuota]) => ({ sectionId, weeklyQuota }));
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
  activeTab !== "curriculum" &&
    ((periodsQuery.isLoading && !periodsQuery.data) ||
      (Boolean(effectiveActivePeriodId) &&
        timeSlotsQuery.isLoading &&
        !timeSlotsQuery.data)),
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
  for (const { sectionId, weeklyQuota } of capacityIssues) {
    issues.push(
      `${m.academics_studio_capacity_exceeded({ name: getClassName(sectionId) })} (${weeklyQuota}/${regularSlots.length})`,
    );
  }
  if (isPeriodReadOnly) {
    issues.push(m.academics_studio_locked_period());
  }
  return issues;
});
const readinessWarnings = $derived.by(() => {
  const warnings: string[] = [];
  if (missingTeachers.length > 0) {
    warnings.push(
      m.academics_studio_missing_teachers({ count: missingTeachers.length }),
    );
  }
  for (const teacher of teachers) {
    const assigned = teacherAssignedHours.get(teacher.id) ?? 0;
    if (assigned <= 0) continue;
    const override = teacherConstraints[teacher.id];
    const empType = teacher.employment_type ?? override?.employment_type;
    const empRule = empType
      ? employmentTypeRules.find((r) => r.employment_type === empType)
      : undefined;
    const maxWeekly = override?.max_weekly_hours ?? empRule?.max_weekly_hours;
    if (maxWeekly != null && maxWeekly > 0 && assigned > maxWeekly) {
      warnings.push(
        m.exams_studio_teacher_quota_exceeded({
          name: getTeacherDisplayName(teacher),
          assigned,
          max: maxWeekly,
        }),
      );
    }
  }
  if (rooms.length > 0 && classesWithCurriculum.length > rooms.length) {
    warnings.push(
      m.exams_studio_rooms_shortage({
        rooms: rooms.length,
        sections: classesWithCurriculum.length,
      }),
    );
  }
  return warnings;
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
  solverHealthy &&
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
const hasDraftSolution = $derived(
  Boolean(activeJobId && !activeJobApplied && solutionAssignments.length > 0),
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
const selectedScheduleSectionId = $derived(
  (selectedSectionId !== "all" ? selectedSectionId : "") ||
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
      (selectedSectionId === "all" || item.section_id === selectedSectionId) &&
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
      (selectedSectionId === "all" ||
        item.section_id === selectedScheduleSectionId) &&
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
      return [
        {
          id: lesson.id,
          teacherId: lesson.teacher_id || item.instructor_id,
          roomId: lesson.room_id,
          slot,
          item,
          isDraft: false,
        },
      ];
    })
    .sort((left, right) => left.slot.slot_index - right.slot.slot_index);
}

function overviewLessonsForDay(day: number) {
  const saved = lessonsForDay(day);
  if (!hasDraftSolution) return saved;

  const draft = solutionAssignments.flatMap((assignment) => {
    if (!assignment.time_slot_id) return [];
    const slot = timeSlotById.get(assignment.time_slot_id);
    const item = sectionSubjectById.get(assignment.section_subject_id);
    if (!slot || !item || slot.day_of_week !== day) return [];
    if (selectedSectionId !== "all" && item.section_id !== selectedSectionId)
      return [];
    if (!visibleSubjects.some((subject) => subject.id === item.subject_id))
      return [];
    return [
      {
        id: `draft-${assignment.id}`,
        teacherId: assignment.teacher_id || item.instructor_id,
        roomId: assignment.room_id,
        slot,
        item,
        isDraft: true,
      },
    ];
  });

  return [...saved, ...draft].sort(
    (left, right) => left.slot.slot_index - right.slot.slot_index,
  );
}

function curriculumForDay(day: number) {
  const dayLessons = overviewLessonsForDay(day);
  return visibleSectionSubjects.filter((item) =>
    dayLessons.some((entry) => entry.item.id === item.id),
  );
}

function scheduledCountForItem(sectionSubjectId: string): number {
  const saved = lessons.filter(
    (l) => l.section_subject_id === sectionSubjectId,
  ).length;
  if (!hasDraftSolution) return saved;
  const draft = solutionAssignments.filter(
    (a) => a.section_subject_id === sectionSubjectId && a.time_slot_id,
  ).length;
  return saved + draft;
}

function teacherLessonsForDay(day: number, teacherId: string) {
  return lessonsForDay(day).filter((entry) => entry.teacherId === teacherId);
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

function handleYearChange(value: string | null | undefined) {
  activeYearId = value ?? "";
  selectedSectionId = "all";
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

function handlePeriodChange(value: string | null | undefined) {
  activePeriodId = value ?? "";
  selectedSectionId = "all";
  activeJobId = "";
  activeJobApplied = false;
}

async function invalidateAssignments() {
  await Promise.all([
    queryClient.invalidateQueries({
      queryKey: ["all-class-subjects-matrix"],
      refetchType: "all",
    }),
    queryClient.invalidateQueries({
      queryKey: ["class-subjects"],
      refetchType: "all",
    }),
    queryClient.invalidateQueries({
      queryKey: ["period-schedule"],
      refetchType: "all",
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
  const activeTeacherIds = new Set(teachers.map((t) => String(t.id)));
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
      const primaryId = item.instructor_id ?? "";
      const primaryInactiveOrExcluded =
        Boolean(primaryId) &&
        (!activeTeacherIds.has(primaryId) ||
          teacherConstraints[primaryId]?.allowed_days?.length === 0);
      const subId = item.substitute_instructor_id ?? "";
      const effectiveTeacherId =
        primaryInactiveOrExcluded && subId && activeTeacherIds.has(subId)
          ? subId
          : primaryId;
      hourAssignments.push({
        id: `${item.id}-${hourIndex}`,
        section_subject_id: item.id,
        section_id: item.section_id,
        subject_id: item.subject_id,
        teacher_id: effectiveTeacherId,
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
    const teacherId = lesson.teacher_id || item?.instructor_id || "";
    if (!item || !slot || slot.is_break) return [];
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
    unavailable_slots: unavailableSlots.filter((entry) =>
      regularSlots.some(
        (slot) =>
          slot.id === entry.time_slot_id &&
          slot.day_of_week === entry.day_of_week,
      ),
    ),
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

  try {
    await saveTimetableRules(true);
    const problem = buildTimetableProblem();
    await api.submitTimetable(problem);
    activeJobId = problem.job_id;
    isGeneratorSheetOpen = false;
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

function getSubjectColor(subjectId: string): string {
  return subjectById.get(subjectId)?.color || "var(--color-primary)";
}

const generatorErrorMessage = $derived(
  solveStatusQuery.isError
    ? extractErrorMessage(solveStatusQuery.error)
    : solveStatus?.error || null,
);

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

<div class="@container/workspace flex h-full min-h-0 w-full flex-col overflow-hidden text-start">
  <div class="flex min-h-0 flex-1 flex-col overflow-hidden @min-[52rem]/workspace:flex-row">
    <StudioSidebar
      {orgId}
      bind:activeTab
      {years}
      {periodsForYear}
      {effectiveYearId}
      {effectiveActivePeriodId}
      classes={classesWithCurriculum}
      {subjects}
      {selectedSectionId}
      {selectedSubjectIds}
      {unassignedCount}
      {hasDraftSolution}
      {totalWeeklyQuota}
      scheduledCount={lessons.length}
      {pendingLessonCount}
      teachersCount={visiblePlannerTeachers.length}
      onYearChange={handleYearChange}
      onPeriodChange={handlePeriodChange}
      onSelectClass={(sectionId) => (selectedSectionId = sectionId)}
      onToggleSubject={toggleSubjectFilter}
      onBack={openSchedule}
    />

    <!-- Main Connected Workspace -->
    <main class="min-h-0 min-w-0 flex-1 overflow-y-auto bg-background p-4 pb-20">
      {#if pageError}
        <div class="mb-4 rounded-md border border-destructive/30 bg-destructive/5 p-3 text-xs text-destructive" role="alert">
          {extractErrorMessage(pageError)}
        </div>
      {/if}

      {#if isLoading}
        <div
          class="flex h-full min-h-0 flex-col overflow-hidden rounded-md border border-border/60 bg-card"
          aria-busy="true"
        >
          <div class="flex shrink-0 items-center justify-between gap-3 border-b border-border/60 px-4 py-3">
            <Skeleton class="h-5 w-36 rounded" />
            <Skeleton class="h-7 w-28 rounded-md" />
          </div>
          <div class="grid min-h-0 flex-1 grid-cols-1 divide-y divide-border/50 sm:grid-cols-2 sm:divide-x sm:divide-y-0 lg:grid-cols-5">
            {#each [1, 2, 3, 4, 5] as col (col)}
              <div class="flex flex-col bg-background">
                <div class="flex items-center justify-between border-b border-border/50 bg-muted/20 px-3 py-2.5">
                  <Skeleton class="h-3.5 w-16 rounded" />
                  <Skeleton class="h-3 w-10 rounded" />
                </div>
                <div class="flex flex-1 flex-col justify-between gap-3 p-2.5">
                  <div class="space-y-2">
                    <Skeleton class="h-14 w-full rounded-md" />
                    <Skeleton class="h-14 w-full rounded-md" />
                  </div>
                  <div class="space-y-1.5 border-t border-border/40 pt-2">
                    <Skeleton class="h-3 w-full rounded" />
                    <Skeleton class="h-3 w-4/5 rounded" />
                  </div>
                </div>
              </div>
            {/each}
          </div>
        </div>
      {:else if activeTab === "overview"}
        <div class="flex h-full min-h-0 flex-col">
          <StudioOverviewGrid
            periodTitle={activePeriod?.name_ar || activePeriod?.name || m.academics_studio_select_period()}
            hasActivePeriod={Boolean(effectiveActivePeriodId)}
            {timeSlots}
            {visibleDays}
            {unassignedCount}
            {hasDraftSolution}
            draftCount={solutionAssignments.length}
            solveScore={solveStatus?.score}
            unplacedCount={unplacedAssignmentCount}
            {hasFeasibleSolution}
            {canApplySolution}
            {isApplying}
            entriesForDay={overviewLessonsForDay}
            {curriculumForDay}
            {scheduledCountForItem}
            {getDayName}
            {getSubjectName}
            {getSubjectColor}
            {getClassName}
            {getTeacherName}
            {getRoomName}
            onApplySolution={handleApplySolution}
            onOpenCurriculum={() => (activeTab = "curriculum")}
            onOpenPeriodSettings={openPeriodSettings}
            onOpenSlots={() => (isTimeSlotSheetOpen = true)}
          />
        </div>
    {:else if activeTab === "curriculum"}
        <AssignmentsWorkspace
          {orgId}
          embedded
          bind:selectedYearId={activeYearId}
          bind:selectedPeriodId={activePeriodId}
        />
      {:else}
        <StudioScheduleGrid
          {orgId}
          classes={classesWithCurriculum}
          selectedSectionId={selectedScheduleSectionId}
          hasActivePeriod={Boolean(effectiveActivePeriodId)}
          {timeSlots}
          {weekdays}
          {lessons}
          {solutionAssignments}
          {hasDraftSolution}
          solveScore={solveStatus?.score}
          unplacedCount={unplacedAssignmentCount}
          {hasFeasibleSolution}
          {canApplySolution}
          {isApplying}
          {sectionSubjectById}
          {getDayName}
          {getClassName}
          {getSubjectName}
          {getSubjectColor}
          {getTeacherName}
          {getRoomName}
          onSelectClass={(sectionId) => (selectedSectionId = sectionId || "all")}
          onOpenGenerator={() => (isGeneratorSheetOpen = true)}
          onApplySolution={handleApplySolution}
          onOpenSlots={() => (isTimeSlotSheetOpen = true)}
        />
      {/if}
    </main>
  </div>

  <SettingsBottomBar
    visible
    isDirty
    statusVariant={hasDraftSolution ? "emerald" : canGenerate ? "primary" : "amber"}
    message={hasDraftSolution
      ? m.academics_studio_draft({ count: solutionAssignments.length })
      : isSolveRunning || isSolving
        ? m.academics_schedule_computing()
        : `${pendingLessonCount} ${m.academics_studio_pending_hours()}`}
  >
    {#snippet actions()}
      <Button
        variant="outline"
        size="xs"
        class="h-7 gap-1 px-2.5 text-xs"
        onclick={() => (isGeneratorSheetOpen = true)}
      >
        <AdjustmentsHorizontal size={12} />
        <span>{m.studio_rules_title()}</span>
      </Button>
      {#if hasDraftSolution && canApplySolution}
        <Button
          variant="outline"
          size="xs"
          class="h-7 gap-1 px-2.5 text-xs"
          disabled={isApplying}
          onclick={() => void handleApplySolution()}
        >
          <Check size={12} />
          <span>{isApplying ? m.academics_schedule_applying() : m.academics_schedule_apply_proposed()}</span>
        </Button>
      {/if}
      <Button
        variant="lime"
        size="xs"
        class="h-7 gap-1 px-3 text-xs font-semibold"
        disabled={isSolving || isSolveRunning}
        onclick={() => {
          if (canGenerate) {
            void handleGenerate();
          } else {
            isGeneratorSheetOpen = true;
          }
        }}
      >
        <Sparkles size={12} />
        <span>{isSolving || isSolveRunning ? m.academics_schedule_computing() : m.academics_schedule_generate()}</span>
      </Button>
    {/snippet}
  </SettingsBottomBar>

  <SolverGeneratorSheet
    bind:open={isGeneratorSheetOpen}
    {teachers}
    {teacherAssignedHours}
    availableDays={availableSolverDays}
    {regularSlots}
    minSlotNumber={minSolverSlotNumber}
    maxSlotNumber={maxSolverSlotNumber}
    bind:employmentTypeRules
    bind:teacherConstraints
    bind:unavailableSlots
    bind:solverPreferences
    solverHealthy={solverHealthy}
    solverStatusPending={solverStatusPending}
    {isDesktopApp}
    slotsReady={timeSlots.some((s) => !s.is_break)}
    assignmentsReady={sectionSubjects.length > 0 && unassignedCount === 0}
    sectionSubjectsCount={sectionSubjects.length}
    {pendingLessonCount}
    {readinessIssues}
    {readinessWarnings}
    {canGenerate}
    {canApplySolution}
    {isSolving}
    {isApplying}
    {isSavingRules}
    hasActivePeriod={Boolean(effectiveActivePeriodId)}
    errorMessage={generatorErrorMessage}
    onResetRules={resetSolverRules}
    onSaveRules={() => void saveTimetableRules(false)}
    onRecheckSolver={() => {}}
    onOpenIntegrations={openIntegrations}
    onOpenSlots={() => (isTimeSlotSheetOpen = true)}
    onOpenCurriculum={() => (activeTab = "curriculum")}
    onGenerate={handleGenerate}
    onApplySolution={handleApplySolution}
  />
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
    sectionId={selectedSectionId !== "all" ? selectedSectionId : ""}
    periodId={effectiveActivePeriodId}
    editData={editingAssignment}
    onSuccess={() => {
      void invalidateAssignments();
    }}
  />

</div>
