<!--
  @component SolverGeneratorForm
  Form for configuring scheduling constraints, checking readiness, and launching timetable generation.
-->
<script lang="ts">
import type {
  EmploymentTypeRuleDto,
  SolverPreferencesDto,
  TeacherConstraintDto,
  TimetableProblem,
} from "#lib/api";
import * as m from "#lib/paraglide/messages";
import { InfoCircle } from "@orbis/icons";
import { Button } from "@orbis/ui/button";
import { SheetFooter, SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import SolverRulesPanel, {
  type StudioRegularSlotItem,
  type StudioTeacherItem,
} from "./solver-rules-panel.svelte";

interface Props {
  open?: boolean;
  teachers: StudioTeacherItem[];
  teacherAssignedHours: ReadonlyMap<string, number>;
  availableDays: number[];
  regularSlots?: StudioRegularSlotItem[];
  minSlotNumber: number;
  maxSlotNumber: number;
  employmentTypeRules: EmploymentTypeRuleDto[];
  teacherConstraints: Record<string, TeacherConstraintDto>;
  unavailableSlots?: TimetableProblem["unavailable_slots"];
  solverPreferences: SolverPreferencesDto;
  solverHealthy: boolean;
  solverStatusPending?: boolean;
  isDesktopApp: boolean;
  slotsReady: boolean;
  assignmentsReady: boolean;
  sectionSubjectsCount: number;
  pendingLessonCount: number;
  readinessIssues: string[];
  readinessWarnings?: string[];
  canGenerate: boolean;
  canApplySolution: boolean;
  isSolving: boolean;
  isApplying: boolean;
  isSavingRules?: boolean;
  hasActivePeriod: boolean;
  errorMessage?: string | null;
  onResetRules: () => void;
  onSaveRules?: () => void | Promise<void>;
  onRecheckSolver: () => void;
  onOpenIntegrations: () => void;
  onOpenSlots: () => void;
  onOpenCurriculum: () => void;
  onGenerate: () => void | Promise<void>;
  onApplySolution: () => void | Promise<void>;
  onCancel: () => void;
}

let {
  teachers,
  teacherAssignedHours,
  availableDays,
  regularSlots = [],
  minSlotNumber,
  maxSlotNumber,
  employmentTypeRules = $bindable<EmploymentTypeRuleDto[]>(),
  teacherConstraints = $bindable<Record<string, TeacherConstraintDto>>(),
  unavailableSlots = $bindable<TimetableProblem["unavailable_slots"]>([]),
  solverPreferences = $bindable<SolverPreferencesDto>(),
  solverHealthy,
  solverStatusPending = false,
  isDesktopApp,
  slotsReady,
  assignmentsReady,
  sectionSubjectsCount,
  pendingLessonCount,
  readinessIssues,
  readinessWarnings = [],
  canGenerate,
  canApplySolution,
  isSolving,
  isApplying,
  isSavingRules = false,
  hasActivePeriod,
  errorMessage = null,
  onResetRules,
  onSaveRules,
  onRecheckSolver,
  onOpenIntegrations,
  onOpenSlots,
  onOpenCurriculum,
  onGenerate,
  onApplySolution,
  onCancel,
}: Props = $props();

function handleSubmit(event: SubmitEvent) {
  event.preventDefault();
  if (!canGenerate) return;
  void onGenerate();
}
</script>

<form class="flex h-full flex-col overflow-hidden gap-0 text-start" onsubmit={handleSubmit}>
  <SheetHeader class="shrink-0 border-b border-border/40 px-6 py-4 text-start select-none">
    <SheetTitle class="text-xl font-bold text-foreground">
      {m.academics_schedule_solver_title()}
    </SheetTitle>
  </SheetHeader>

  <div class="flex-1 overflow-y-auto p-6 scrollbar-hide">
    <div class="flex flex-col gap-5">
      {#if !solverHealthy && !solverStatusPending}
        <div class="flex flex-wrap items-center justify-between gap-2 border-b border-border/40 pb-4 text-xs">
          <span class="flex items-center gap-2 font-medium text-amber-600 dark:text-amber-400">
            <InfoCircle size={15} class="shrink-0" />
            {m.studio_solver_inactive_title()}
          </span>
          <div class="flex items-center gap-2">
            {#if isDesktopApp}
              <Button
                type="button"
                variant="ghost"
                size="sm"
                class="h-7 px-2.5 text-xs"
                onclick={onRecheckSolver}
              >
                {m.studio_recheck_solver()}
              </Button>
            {/if}
            <Button
              type="button"
              variant="outline"
              size="sm"
              class="h-7 px-3 text-xs"
              onclick={onOpenIntegrations}
            >
              {m.studio_open_integrations()}
            </Button>
          </div>
        </div>
      {/if}

      {#if !slotsReady || !assignmentsReady || readinessIssues.length > 0 || readinessWarnings.length > 0}
        <div class="space-y-2 border-b border-border/40 pb-4 text-xs">
          {#if !slotsReady}
            <div class="flex items-center justify-between gap-2">
              <span class="text-amber-600 dark:text-amber-400">{m.studio_step_slots_title()}</span>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                class="h-7 text-xs"
                disabled={!hasActivePeriod}
                onclick={onOpenSlots}
              >
                {m.academics_studio_manage_slots()}
              </Button>
            </div>
          {/if}
          {#if !assignmentsReady}
            <div class="flex items-center justify-between gap-2">
              <span class="text-amber-600 dark:text-amber-400">
                {m.studio_step_assignments_title()} ({sectionSubjectsCount} · {pendingLessonCount})
              </span>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                class="h-7 text-xs"
                onclick={onOpenCurriculum}
              >
                {m.academics_studio_quotas()}
              </Button>
            </div>
          {/if}
          {#each readinessIssues as issue (issue)}
            <p class="flex items-center gap-2 text-muted-foreground">
              <InfoCircle size={13} class="shrink-0 text-amber-500" />
              <span>{issue}</span>
            </p>
          {/each}
          {#each readinessWarnings as warning (warning)}
            <p class="flex items-center gap-2 text-amber-600 dark:text-amber-400">
              <InfoCircle size={13} class="shrink-0 text-amber-500" />
              <span>{warning}</span>
            </p>
          {/each}
        </div>
      {/if}

      <SolverRulesPanel
        {teachers}
        {teacherAssignedHours}
        {availableDays}
        {regularSlots}
        {minSlotNumber}
        {maxSlotNumber}
        bind:employmentTypeRules
        bind:teacherConstraints
        bind:unavailableSlots
        bind:solverPreferences
        onReset={onResetRules}
      />

      {#if errorMessage}
        <p class="text-xs text-destructive" role="alert">
          {errorMessage}
        </p>
      {/if}
    </div>
  </div>

  <!-- Actions -->
  <SheetFooter class="flex shrink-0 flex-row items-center justify-between gap-2 border-t border-border/40 bg-background/50 px-6 py-3">
    <Button
      type="button"
      variant="ghost"
      class="h-9 text-sm"
      onclick={onCancel}
    >
      {m.common_action_close()}
    </Button>
    <div class="flex items-center gap-2">
      {#if onSaveRules}
        <Button
          type="button"
          variant="outline"
          class="h-9 text-sm"
          disabled={isSavingRules || isSolving}
          onclick={() => void onSaveRules()}
        >
          {isSavingRules ? m.studio_rules_saving() : m.studio_rules_save()}
        </Button>
      {/if}
      {#if canApplySolution}
        <Button
          type="button"
          variant="outline"
          class="h-9 text-sm"
          disabled={isApplying}
          onclick={() => void onApplySolution()}
        >
          {isApplying ? m.academics_schedule_applying() : m.academics_schedule_apply_proposed()}
        </Button>
      {/if}
      <Button
        type="submit"
        variant="lime"
        class="h-9 text-sm font-semibold"
        disabled={!canGenerate}
      >
        {isSolving ? m.academics_schedule_computing() : m.academics_schedule_generate()}
      </Button>
    </div>
  </SheetFooter>
</form>
