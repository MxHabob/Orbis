<script lang="ts">
import { untrack } from "svelte";
import { createQuery, useQueryClient } from "@tanstack/svelte-query";
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import { LoadingIndicator, FormField, toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Switch } from "@orbis/ui/switch";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import {
  Sheet,
  SheetContent,
  SheetFooter,
  SheetHeader,
  SheetTitle,
} from "@orbis/ui/sheet";
import { Check, Sparkles } from "@orbis/icons";
import {
  api,
  extractErrorMessage,
  type EnrollmentDto,
  type ExamAssignmentDto,
  type ExamProblem,
  type ExamRoomDto,
  type ExamScheduleDto,
  type ExamSessionDto,
  type ExamSolveStatusDto,
  type ExamSolverPreferencesDto,
  type ExamTimeSlotDto,
  type ExamUnavailableSlotDto,
  type SectionSubjectDto,
  type SubjectDto,
} from "#lib/api";
import {
  createBulkScheduleExamsMutation,
  createDeleteScheduleMutation,
  createExamSolveStatusQuery,
  createSubmitExamSolveMutation,
} from "#lib/features/exams/queries";
import { academicContext } from "#lib/stores/academic-context.svelte";

let {
  open = $bindable(false),
  orgId,
  session,
  schedules,
  sectionSubjects,
  subjects,
  enrollments,
  examHalls,
  totalHallCapacity,
  onApplied,
  onDraftReady,
}: {
  open: boolean;
  orgId: string;
  session: ExamSessionDto;
  schedules: ExamScheduleDto[];
  sectionSubjects: SectionSubjectDto[];
  subjects: SubjectDto[];
  enrollments: EnrollmentDto[];
  examHalls: Array<{ id: string; name: string; capacity: number }>;
  totalHallCapacity: number;
  onApplied: () => void | Promise<void>;
  onDraftReady?: (payload: {
    items: Array<{
      section_subject_id: string;
      exam_date: string;
      start_time: string;
      end_time: string;
    }>;
    replaceAll: boolean;
  }) => void;
} = $props();

const isAr = $derived(getLocale() === "ar");
const queryClient = useQueryClient();
const institutionType = $derived(
  academicContext.entityProfile?.institution_type ??
    session.institution_scope ??
    "school",
);

function createDefaultExamSolverPrefs(
  instType?: string | null,
): ExamSolverPreferencesDto {
  const kind = (instType ?? "").trim().toLowerCase();
  const hallCapacityOk = !(
    totalHallCapacity > 0 && enrollments.length > totalHallCapacity
  );
  if (
    kind === "university" ||
    kind === "college" ||
    kind === "higher_education"
  ) {
    return {
      scope: "unscheduled",
      max_exams_per_day: 1,
      min_days_between_exams: 1,
      morning_start: "08:00",
      morning_end: "10:00",
      afternoon_enabled: true,
      afternoon_start: "10:30",
      afternoon_end: "12:30",
      exclude_weekends: true,
      unify_same_subject: false,
      enforce_capacity: hallCapacityOk,
      conflict_same_subject: true,
      prefer_core_in_morning: false,
    };
  }
  if (
    kind === "institute" ||
    kind === "vocational" ||
    kind === "training_center"
  ) {
    return {
      scope: "unscheduled",
      max_exams_per_day: 1,
      min_days_between_exams: 0,
      morning_start: "08:00",
      morning_end: "10:00",
      afternoon_enabled: true,
      afternoon_start: "14:00",
      afternoon_end: "16:00",
      exclude_weekends: true,
      unify_same_subject: false,
      enforce_capacity: hallCapacityOk,
      conflict_same_subject: false,
      prefer_core_in_morning: false,
    };
  }
  return {
    scope: "unscheduled",
    max_exams_per_day: 1,
    min_days_between_exams: 0,
    morning_start: "08:00",
    morning_end: "10:00",
    afternoon_enabled: false,
    afternoon_start: "10:30",
    afternoon_end: "12:30",
    exclude_weekends: true,
    unify_same_subject: true,
    enforce_capacity: hallCapacityOk,
    conflict_same_subject: false,
    prefer_core_in_morning: true,
  };
}

const initialDefaults = untrack(() =>
  createDefaultExamSolverPrefs(
    academicContext.entityProfile?.institution_type ??
      session.institution_scope,
  ),
);
let scope = $state<"unscheduled" | "all">(initialDefaults.scope);
let maxExamsPerDay = $state(String(initialDefaults.max_exams_per_day));
let minDaysBetween = $state(String(initialDefaults.min_days_between_exams));
let preferCoreInMorning = $state(initialDefaults.prefer_core_in_morning);
let excludeWeekends = $state(initialDefaults.exclude_weekends);
let unifySameSubject = $state(initialDefaults.unify_same_subject);
let conflictSameSubject = $state(initialDefaults.conflict_same_subject);
let enforceCapacity = $state(initialDefaults.enforce_capacity);
let isPollingDraft = $state(false);
let morningStart = $state(initialDefaults.morning_start);
let morningEnd = $state(initialDefaults.morning_end);
let afternoonEnabled = $state(initialDefaults.afternoon_enabled);
let afternoonStart = $state(initialDefaults.afternoon_start);
let afternoonEnd = $state(initialDefaults.afternoon_end);
let activeJobId = $state("");
let prefsHydrated = $state(false);
let isSavingPrefs = $state(false);

function applyPrefsToForm(prefs: ExamSolverPreferencesDto) {
  scope = prefs.scope === "all" ? "all" : "unscheduled";
  maxExamsPerDay = String(prefs.max_exams_per_day || 1);
  minDaysBetween = String(prefs.min_days_between_exams ?? 0);
  morningStart = prefs.morning_start || "08:00";
  morningEnd = prefs.morning_end || "10:00";
  afternoonEnabled = Boolean(prefs.afternoon_enabled);
  afternoonStart = prefs.afternoon_start || "10:30";
  afternoonEnd = prefs.afternoon_end || "12:30";
  excludeWeekends = Boolean(prefs.exclude_weekends);
  unifySameSubject = Boolean(prefs.unify_same_subject);
  enforceCapacity = Boolean(prefs.enforce_capacity);
  conflictSameSubject = Boolean(prefs.conflict_same_subject);
  preferCoreInMorning = Boolean(prefs.prefer_core_in_morning);
}

function collectPrefsFromForm(): ExamSolverPreferencesDto {
  const parsedMax = Number.parseInt(maxExamsPerDay, 10);
  const parsedMin = Number.parseInt(minDaysBetween, 10);
  return {
    scope,
    max_exams_per_day:
      Number.isFinite(parsedMax) && parsedMax > 0 ? parsedMax : 1,
    min_days_between_exams:
      Number.isFinite(parsedMin) && parsedMin >= 0 ? parsedMin : 0,
    morning_start: morningStart || "08:00",
    morning_end: morningEnd || "10:00",
    afternoon_enabled: afternoonEnabled,
    afternoon_start: afternoonStart || "10:30",
    afternoon_end: afternoonEnd || "12:30",
    exclude_weekends: excludeWeekends,
    unify_same_subject: unifySameSubject,
    enforce_capacity: enforceCapacity,
    conflict_same_subject: conflictSameSubject,
    prefer_core_in_morning: preferCoreInMorning,
  };
}

const orgSettingsQuery = createQuery(() => ({
  queryKey: ["org", "settings", orgId],
  enabled: Boolean(orgId),
  queryFn: async () => {
    const settings = await api.getSettings();
    const resolvedType =
      settings.entity_profile?.institution_type ?? institutionType;
    if (!prefsHydrated) {
      const saved = settings.timetable_rules?.exam_solver_preferences;
      applyPrefsToForm(saved ?? createDefaultExamSolverPrefs(resolvedType));
      prefsHydrated = true;
    }
    return settings;
  },
}));

async function saveExamSolverPrefs(silent = false) {
  if (!orgId) return;
  isSavingPrefs = true;
  try {
    const currentSettings = orgSettingsQuery.data ?? (await api.getSettings());
    const updated = await api.updateSettings({
      ...currentSettings,
      timetable_rules: {
        employment_type_rules:
          currentSettings.timetable_rules?.employment_type_rules ?? [],
        solver_preferences:
          currentSettings.timetable_rules?.solver_preferences ?? null,
        teacher_constraints:
          currentSettings.timetable_rules?.teacher_constraints ?? {},
        unavailable_slots:
          currentSettings.timetable_rules?.unavailable_slots ?? [],
        exam_solver_preferences: collectPrefsFromForm(),
      },
    });
    queryClient.setQueryData(["org", "settings", orgId], updated);
    if (!silent) {
      toast.success(m.studio_rules_saved());
    }
  } catch (err) {
    if (!silent) {
      toast.error(extractErrorMessage(err));
    }
  } finally {
    isSavingPrefs = false;
  }
}

function resetExamSolverPrefs() {
  const resolvedType =
    orgSettingsQuery.data?.entity_profile?.institution_type ?? institutionType;
  applyPrefsToForm(createDefaultExamSolverPrefs(resolvedType));
  void saveExamSolverPrefs(true);
}

const submitMutation = createSubmitExamSolveMutation();
const bulkScheduleMutation = createBulkScheduleExamsMutation();
const deleteScheduleMutation = createDeleteScheduleMutation();

const subjectById = $derived(new Map(subjects.map((s) => [s.id, s])));
const sectionSubjectById = $derived(
  new Map(sectionSubjects.map((ss) => [ss.id, ss])),
);
const scheduledOfferingIds = $derived(
  new Set(schedules.map((s) => s.section_subject_id)),
);
const sessionSectionIds = $derived(
  new Set(
    schedules
      .map(
        (s) =>
          s.section_id ??
          sectionSubjectById.get(s.section_subject_id ?? "")?.section_id,
      )
      .filter((id): id is string => Boolean(id)),
  ),
);
const targetOfferings = $derived.by(() => {
  if (schedules.length === 0) {
    return sectionSubjects;
  }
  if (scope === "all") {
    return sectionSubjects.filter((ss) => scheduledOfferingIds.has(ss.id));
  }
  return sectionSubjects.filter(
    (ss) =>
      !scheduledOfferingIds.has(ss.id) && sessionSectionIds.has(ss.section_id),
  );
});

const sessionDates = $derived.by(() => {
  const dates: string[] = [];
  if (!session.start_date || !session.end_date) return dates;
  const start = new Date(`${session.start_date}T00:00:00Z`);
  const end = new Date(`${session.end_date}T00:00:00Z`);
  if (Number.isNaN(start.getTime()) || Number.isNaN(end.getTime()))
    return dates;
  for (
    let cursor = start.getTime();
    cursor <= end.getTime() && dates.length < 90;
    cursor += 86_400_000
  ) {
    dates.push(new Date(cursor).toISOString().slice(0, 10));
  }
  return dates;
});

const solveStatusQuery = createExamSolveStatusQuery(
  () => orgId,
  () => session.id,
  () => activeJobId,
  () => open,
);

const solveStatus = $derived(
  (solveStatusQuery.data ?? null) as ExamSolveStatusDto | null,
);
const isSolveRunning = $derived(
  solveStatus?.status === "pending" || solveStatus?.status === "running",
);
const proposedAssignments = $derived(
  (solveStatus?.best_solution?.assignments ?? []).filter(
    (a) => !a.pinned && !!a.slot_id,
  ),
);

const isBusy = $derived(
  submitMutation.isPending ||
    bulkScheduleMutation.isPending ||
    deleteScheduleMutation.isPending ||
    isPollingDraft ||
    isSolveRunning,
);

// EntityProfile working_days uses 1=Sun .. 7=Sat; JS getUTCDay() uses 0=Sun .. 6=Sat.
const weekendUtcDays = $derived.by(() => {
  const workingSet = new Set(academicContext.workingDays);
  const weekends = new Set<number>();
  for (let utc = 0; utc < 7; utc += 1) {
    if (!workingSet.has(utc + 1)) {
      weekends.add(utc);
    }
  }
  return weekends;
});

const weekendLabel = $derived.by(() => {
  const dayLabels = [
    m.studio_rules_day_sun,
    m.studio_rules_day_mon,
    m.studio_rules_day_tue,
    m.studio_rules_day_wed,
    m.studio_rules_day_thu,
    m.studio_rules_day_fri,
    m.studio_rules_day_sat,
  ];
  const list = [...weekendUtcDays].sort((a, b) => a - b);
  const formatted = list.map((u) => dayLabels[u]()).join("/");
  return m.exams_solver_exclude_weekends_dynamic({
    days: formatted || m.exams_solver_no_days(),
  });
});

function buildExamProblem(): ExamProblem {
  const jobId = crypto.randomUUID();
  const slots: ExamTimeSlotDto[] = [];
  const unavailableSlots: ExamUnavailableSlotDto[] = [];

  for (const date of sessionDates) {
    const dayOfWeek = new Date(`${date}T00:00:00Z`).getUTCDay();
    if (excludeWeekends && weekendUtcDays.has(dayOfWeek)) {
      continue;
    }
    slots.push({
      id: `${date}:morning`,
      date,
      period: "morning",
      start_time: morningStart,
      end_time: morningEnd,
    });
    if (afternoonEnabled) {
      slots.push({
        id: `${date}:afternoon`,
        date,
        period: "afternoon",
        start_time: afternoonStart,
        end_time: afternoonEnd,
      });
    }
  }

  const slotIds = new Set(slots.map((s) => s.id));
  const ssMap = new Map(sectionSubjects.map((ss) => [ss.id, ss]));
  const studentCountBySection = new Map<string, number>();
  for (const enr of enrollments) {
    if (enr.status === "active" && enr.section_id) {
      studentCountBySection.set(
        enr.section_id,
        (studentCountBySection.get(enr.section_id) ?? 0) + 1,
      );
    }
  }

  const subjectConflictGroup = new Map<string, number>();
  if (conflictSameSubject) {
    let idx = 1;
    for (const ss of sectionSubjects) {
      if (!subjectConflictGroup.has(ss.subject_id)) {
        subjectConflictGroup.set(ss.subject_id, idx++);
      }
    }
  }

  const rooms: ExamRoomDto[] = enforceCapacity
    ? examHalls.map((h) => ({
        id: h.id,
        name: h.name,
        capacity: h.capacity,
      }))
    : [];

  const pinnedAssignments: ExamAssignmentDto[] =
    scope === "all"
      ? []
      : schedules.flatMap((sched) => {
          const ss = ssMap.get(sched.section_subject_id ?? "");
          if (!ss) return [];
          const period =
            afternoonEnabled && sched.start_time >= afternoonStart
              ? "afternoon"
              : "morning";
          const slotId = `${sched.exam_date}:${period}`;
          if (!slotIds.has(slotId)) return [];
          const subject = subjectById.get(ss.subject_id);
          return [
            {
              id: sched.id,
              exam_subject_id: ss.id,
              subject_id: ss.subject_id,
              section_id: ss.section_id,
              conflict_group_id: conflictSameSubject
                ? (subjectConflictGroup.get(ss.subject_id) ?? null)
                : null,
              unify_group_id: unifySameSubject ? ss.subject_id : null,
              is_core: Boolean(subject?.is_core),
              student_count: studentCountBySection.get(ss.section_id) ?? null,
              pinned: true,
              slot_id: slotId,
            },
          ];
        });

  const openAssignments: ExamAssignmentDto[] = targetOfferings.map((ss) => {
    const subject = subjectById.get(ss.subject_id);
    return {
      id: ss.id,
      exam_subject_id: ss.id,
      subject_id: ss.subject_id,
      section_id: ss.section_id,
      conflict_group_id: conflictSameSubject
        ? (subjectConflictGroup.get(ss.subject_id) ?? null)
        : null,
      unify_group_id: unifySameSubject ? ss.subject_id : null,
      is_core: Boolean(subject?.is_core),
      student_count: studentCountBySection.get(ss.section_id) ?? null,
      pinned: false,
    };
  });

  const parsedMax = Number.parseInt(maxExamsPerDay, 10);
  const parsedMinDays = Number.parseInt(minDaysBetween, 10);

  return {
    job_id: jobId,
    org_id: orgId,
    exam_session_id: session.id,
    slots,
    rooms,
    assignments: [...pinnedAssignments, ...openAssignments],
    max_exams_per_day:
      Number.isFinite(parsedMax) && parsedMax > 0 ? parsedMax : 2,
    unavailable_slots: unavailableSlots,
    min_days_between_exams:
      Number.isFinite(parsedMinDays) && parsedMinDays > 0
        ? parsedMinDays
        : null,
    prefer_core_in_morning: preferCoreInMorning,
  };
}

async function handleRunSolver(event: SubmitEvent) {
  event.preventDefault();
  if (targetOfferings.length === 0) {
    toast.info(m.exams_solver_no_unscheduled());
    return;
  }
  activeJobId = "";
  try {
    await saveExamSolverPrefs(true);
    const problem = buildExamProblem();
    await submitMutation.mutateAsync(problem);
    activeJobId = problem.job_id;
    toast.success(m.exams_solver_started());

    if (onDraftReady) {
      isPollingDraft = true;
      try {
        for (let attempt = 0; attempt < 90; attempt += 1) {
          if (!open) break;
          await new Promise((r) => setTimeout(r, 800));
          const status = await api.getExamSolveStatus(problem.job_id);
          if (status.status === "completed") {
            const proposed = (status.best_solution?.assignments ?? []).filter(
              (a) => !a.pinned && !!a.slot_id,
            );
            const items = buildProposedItemsFrom(proposed);
            if (items.length > 0) {
              onDraftReady({ items, replaceAll: scope === "all" });
              activeJobId = "";
              open = false;
            }
            break;
          }
          if (status.status === "failed" || status.status === "cancelled") {
            if (status.error) toast.error(status.error);
            break;
          }
        }
      } finally {
        isPollingDraft = false;
      }
    }
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}

function buildProposedItemsFrom(assignments: typeof proposedAssignments) {
  return assignments.flatMap((a) => {
    if (!a.slot_id) return [];
    const [exam_date, period] = a.slot_id.split(":");
    if (!exam_date) return [];
    const isAfternoon = period === "afternoon";
    return [
      {
        section_subject_id: a.exam_subject_id,
        exam_date,
        start_time: isAfternoon ? afternoonStart : morningStart,
        end_time: isAfternoon ? afternoonEnd : morningEnd,
      },
    ];
  });
}

async function handleApplySolution() {
  if (proposedAssignments.length === 0) return;
  try {
    const items = proposedAssignments.flatMap((a) => {
      if (!a.slot_id) return [];
      const [exam_date, period] = a.slot_id.split(":");
      if (!exam_date) return [];
      const isAfternoon = period === "afternoon";
      return [
        {
          section_subject_id: a.exam_subject_id,
          exam_date,
          start_time: isAfternoon ? afternoonStart : morningStart,
          end_time: isAfternoon ? afternoonEnd : morningEnd,
        },
      ];
    });
    if (items.length === 0) return;
    await bulkScheduleMutation.mutateAsync({
      exam_session_id: session.id,
      items,
    });
    if (scope === "all" && schedules.length > 0) {
      const replacedOfferings = new Set(
        items.map((item) => item.section_subject_id),
      );
      const stale = schedules.filter(
        (sched) => !replacedOfferings.has(sched.section_subject_id ?? ""),
      );
      if (stale.length > 0) {
        for (const sched of stale) {
          await deleteScheduleMutation.mutateAsync({
            id: sched.id,
            sessionId: session.id,
          });
        }
      }
    }
    await onApplied();
    toast.success(m.exams_solver_applied());
    activeJobId = "";
    open = false;
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}
</script>

<Sheet bind:open>
  <SheetContent
    contentClass="data-[side=end]:sm:!max-w-lg"
    class="flex h-full flex-col overflow-hidden p-0 text-start select-none"
  >
    <SheetHeader class="shrink-0 border-b border-border px-5 py-4">
      <SheetTitle class="text-sm font-semibold text-foreground">
        {m.exams_solver_sheet_title()}
      </SheetTitle>
    </SheetHeader>

    <form onsubmit={handleRunSolver} class="flex min-h-0 flex-1 flex-col overflow-hidden">
      <div class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto overflow-x-hidden p-5 scrollbar-hide">
        <p class="text-xs text-muted-foreground tabular-nums">
          {m.exams_solver_ready_summary({
            unscheduled: targetOfferings.length,
            days: sessionDates.length,
            capacity: totalHallCapacity,
          })}
        </p>

        <FormField id="exam-solver-scope" label={m.exams_solver_scope_label()}>
          {#snippet children()}
            <Select
              type="single"
              value={scope}
              onValueChange={(v) => {
                if (v === "unscheduled" || v === "all") {
                  scope = v;
                  activeJobId = "";
                }
              }}
            >
              <SelectTrigger id="exam-solver-scope" class="h-9 w-full text-xs">
                <span class="truncate">
                  {scope === "all"
                    ? m.exams_solver_scope_all()
                    : m.exams_solver_scope_unscheduled()}
                </span>
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="unscheduled">{m.exams_solver_scope_unscheduled()}</SelectItem>
                <SelectItem value="all">{m.exams_solver_scope_all()}</SelectItem>
              </SelectContent>
            </Select>
          {/snippet}
        </FormField>

        <div class="grid grid-cols-2 gap-3">
          <FormField id="exam-solver-max-day" label={m.exams_solver_max_per_day()}>
            {#snippet children()}
              <Input
                id="exam-solver-max-day"
                type="number"
                min={1}
                max={6}
                bind:value={maxExamsPerDay}
                class="h-9 text-xs"
              />
            {/snippet}
          </FormField>

          <FormField id="exam-solver-min-days" label={m.exams_solver_min_days_between()}>
            {#snippet children()}
              <Input
                id="exam-solver-min-days"
                type="number"
                min={0}
                max={14}
                bind:value={minDaysBetween}
                class="h-9 text-xs"
              />
            {/snippet}
          </FormField>
        </div>

        <div class="grid grid-cols-2 gap-3">
          <FormField id="exam-solver-m-start" label={m.exams_solver_morning_start()}>
            {#snippet children()}
              <Input
                id="exam-solver-m-start"
                type="time"
                bind:value={morningStart}
                class="h-9 text-xs"
              />
            {/snippet}
          </FormField>

          <FormField id="exam-solver-m-end" label={m.exams_solver_morning_end()}>
            {#snippet children()}
              <Input
                id="exam-solver-m-end"
                type="time"
                bind:value={morningEnd}
                class="h-9 text-xs"
              />
            {/snippet}
          </FormField>
        </div>

        <label class="flex cursor-pointer items-center justify-between gap-4 border-t border-border/60 pt-3 text-xs">
          <span class="text-foreground">{m.exams_solver_afternoon_enabled()}</span>
          <Switch bind:checked={afternoonEnabled} />
        </label>

        {#if afternoonEnabled}
          <div class="grid grid-cols-2 gap-3">
            <FormField id="exam-solver-a-start" label={m.exams_solver_afternoon_start()}>
              {#snippet children()}
                <Input
                  id="exam-solver-a-start"
                  type="time"
                  bind:value={afternoonStart}
                  class="h-9 text-xs"
                />
              {/snippet}
            </FormField>

            <FormField id="exam-solver-a-end" label={m.exams_solver_afternoon_end()}>
              {#snippet children()}
                <Input
                  id="exam-solver-a-end"
                  type="time"
                  bind:value={afternoonEnd}
                  class="h-9 text-xs"
                />
              {/snippet}
            </FormField>
          </div>
        {/if}

        <label class="flex cursor-pointer items-center justify-between gap-4 border-t border-border/60 pt-3 text-xs">
          <span class="text-foreground">{weekendLabel}</span>
          <Switch bind:checked={excludeWeekends} />
        </label>

        <label class="flex cursor-pointer items-center justify-between gap-4 border-t border-border/60 pt-3 text-xs">
          <span class="text-foreground">{m.exams_solver_unify_shared()}</span>
          <Switch bind:checked={unifySameSubject} />
        </label>

        <label class="flex cursor-pointer items-center justify-between gap-4 border-t border-border/60 pt-3 text-xs">
          <span class="text-foreground">
            {m.exams_solver_enforce_capacity({ capacity: totalHallCapacity })}
          </span>
          <Switch bind:checked={enforceCapacity} />
        </label>

        {#if unifySameSubject && enforceCapacity && totalHallCapacity > 0 && enrollments.length > totalHallCapacity}
          <div class="rounded-md border border-warning/30 bg-warning/10 px-3 py-2 text-[11px] font-medium text-warning">
            {m.exams_solver_capacity_warning({
              capacity: totalHallCapacity,
              candidates: enrollments.length,
            })}
          </div>
        {/if}

        <label class="flex cursor-pointer items-center justify-between gap-4 border-t border-border/60 pt-3 text-xs">
          <span class="text-foreground">{m.exams_solver_conflict_same_subject()}</span>
          <Switch bind:checked={conflictSameSubject} />
        </label>

        <label class="flex cursor-pointer items-center justify-between gap-4 border-t border-border/60 pt-3 text-xs">
          <span class="text-foreground">{m.exams_solver_prefer_core_morning()}</span>
          <Switch bind:checked={preferCoreInMorning} />
        </label>

        {#if solveStatus}
          <div class="flex flex-col gap-2 border-t border-border/60 pt-3 text-xs">
            <div class="flex items-center justify-between">
              <span class="text-muted-foreground">{m.exams_secret_status()}</span>
              <span class="font-mono font-semibold text-foreground">{solveStatus.status}</span>
            </div>
            {#if solveStatus.score}
              <div class="flex items-center justify-between">
                <span class="text-muted-foreground">{m.exams_col_score()}</span>
                <span class="font-mono text-foreground">{solveStatus.score}</span>
              </div>
            {/if}
            {#if solveStatus.error}
              <p class="text-destructive" role="alert">{solveStatus.error}</p>
            {/if}
          </div>
        {/if}
      </div>

      <SheetFooter class="shrink-0 flex-row flex-wrap items-center justify-between gap-2 border-t border-border px-5 py-3.5">
        <div class="flex flex-wrap items-center gap-1.5">
          <Button
            type="button"
            variant="ghost"
            size="sm"
            onclick={() => (open = false)}
          >
            {m.common_action_cancel()}
          </Button>
          <Button
            type="button"
            variant="ghost"
            size="sm"
            disabled={isBusy || isSavingPrefs}
            onclick={resetExamSolverPrefs}
          >
            {m.studio_rules_reset()}
          </Button>
        </div>

        <div class="flex flex-wrap items-center gap-2 ms-auto">
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={isBusy || isSavingPrefs}
            onclick={() => void saveExamSolverPrefs(false)}
          >
            {isSavingPrefs ? m.studio_rules_saving() : m.studio_rules_save()}
          </Button>

          {#if solveStatus?.status === "completed" && proposedAssignments.length > 0}
            <Button
              type="button"
              variant="lime"
              size="sm"
              disabled={bulkScheduleMutation.isPending || deleteScheduleMutation.isPending}
              onclick={handleApplySolution}
            >
              {#if bulkScheduleMutation.isPending || deleteScheduleMutation.isPending}
                <LoadingIndicator size={12} />
              {:else}
                <Check size={13} />
              {/if}
              {m.exams_solver_apply_btn({ count: proposedAssignments.length })}
            </Button>
          {:else}
            <Button
              type="submit"
              variant="lime"
              size="sm"
              disabled={isBusy || targetOfferings.length === 0 || sessionDates.length === 0}
            >
              {#if isBusy}
                <LoadingIndicator size={12} />
              {:else}
                <Sparkles size={13} />
              {/if}
              {m.exams_solver_run_btn()}
            </Button>
          {/if}
        </div>
      </SheetFooter>
    </form>
  </SheetContent>
</Sheet>
