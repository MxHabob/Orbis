<script lang="ts">
import * as m from "$lib/paraglide/messages";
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
  extractErrorMessage,
  type EnrollmentDto,
  type ExamAssignmentDto,
  type ExamProblem,
  type ExamRoomDto,
  type ExamScheduleDto,
  type ExamSessionDto,
  type ExamSolveStatusDto,
  type ExamTimeSlotDto,
  type ExamUnavailableSlotDto,
  type SectionSubjectDto,
  type SubjectDto,
} from "$lib/api";
import {
  createBulkScheduleExamsMutation,
  createDeleteScheduleMutation,
  createExamSolveStatusQuery,
  createSubmitExamSolveMutation,
} from "$lib/features/exams/queries";
import { academicContext } from "$lib/stores/academic-context.svelte";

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
} = $props();

let scope = $state<"unscheduled" | "all">("unscheduled");
let maxExamsPerDay = $state("2");
let minDaysBetween = $state("1");
let preferCoreInMorning = $state(true);
let excludeWeekends = $state(true);
let conflictSameSubject = $state(false);
let morningStart = $state("08:00");
let morningEnd = $state("10:00");
let afternoonEnabled = $state(false);
let afternoonStart = $state("10:30");
let afternoonEnd = $state("12:30");
let activeJobId = $state("");

const submitMutation = createSubmitExamSolveMutation();
const bulkScheduleMutation = createBulkScheduleExamsMutation();
const deleteScheduleMutation = createDeleteScheduleMutation();

const subjectById = $derived(new Map(subjects.map((s) => [s.id, s])));
const scheduledOfferingIds = $derived(
  new Set(schedules.map((s) => s.section_subject_id)),
);
const targetOfferings = $derived(
  scope === "all"
    ? sectionSubjects
    : sectionSubjects.filter((ss) => !scheduledOfferingIds.has(ss.id)),
);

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
    isSolveRunning,
);

const weekendUtcDays = $derived.by(() => {
  const start = academicContext.weekStartsOn;
  if (start === 2) return new Set([0, 6]); // Mon-Fri workweek -> Sun, Sat
  if (start === 7) return new Set([5]); // Sat-Thu workweek -> Fri
  return new Set([5, 6]); // Sun-Thu workweek -> Fri, Sat
});

function buildExamProblem(): ExamProblem {
  const jobId = crypto.randomUUID();
  const slots: ExamTimeSlotDto[] = [];
  const unavailableSlots: ExamUnavailableSlotDto[] = [];

  for (const date of sessionDates) {
    const dayOfWeek = new Date(`${date}T00:00:00Z`).getUTCDay();
    if (excludeWeekends && weekendUtcDays.has(dayOfWeek)) {
      unavailableSlots.push({ date, period: null, section_id: null });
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

  const rooms: ExamRoomDto[] = examHalls.map((h) => ({
    id: h.id,
    name: h.name,
    capacity: h.capacity,
  }));

  const pinnedAssignments: ExamAssignmentDto[] =
    scope === "all"
      ? []
      : schedules.flatMap((sched) => {
          const ss = ssMap.get(sched.section_subject_id);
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
    const problem = buildExamProblem();
    await submitMutation.mutateAsync(problem);
    activeJobId = problem.job_id;
    toast.success(m.exams_solver_started());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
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
        (sched) => !replacedOfferings.has(sched.section_subject_id),
      );
      if (stale.length > 0) {
        await Promise.all(
          stale.map((sched) =>
            deleteScheduleMutation.mutateAsync({
              id: sched.id,
              sessionId: session.id,
            }),
          ),
        );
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
    contentClass="data-[side=end]:sm:!max-w-md"
    class="flex h-full flex-col overflow-hidden p-0 text-start select-none"
  >
    <SheetHeader class="shrink-0 border-b border-border px-5 py-4">
      <SheetTitle class="text-sm font-semibold text-foreground">
        {m.exams_solver_sheet_title()}
      </SheetTitle>
    </SheetHeader>

    <form onsubmit={handleRunSolver} class="flex flex-1 flex-col overflow-hidden">
      <div class="flex flex-1 flex-col gap-4 overflow-y-auto p-5">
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
          <span class="text-foreground">{m.exams_solver_exclude_weekends()}</span>
          <Switch bind:checked={excludeWeekends} />
        </label>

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

      <SheetFooter class="shrink-0 flex-row items-center justify-end gap-2 border-t border-border px-5 py-3.5">
        <Button
          type="button"
          variant="ghost"
          size="sm"
          onclick={() => (open = false)}
        >
          {m.common_action_cancel()}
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
      </SheetFooter>
    </form>
  </SheetContent>
</Sheet>
