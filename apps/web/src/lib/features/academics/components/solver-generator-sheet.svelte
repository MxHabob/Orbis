<!--
  @component SolverGeneratorSheet
  Side panel wrapping SolverGeneratorForm for configuring and launching timetable generation.
-->
<script lang="ts">
import type {
  EmploymentTypeRuleDto,
  SolverPreferencesDto,
  TeacherConstraintDto,
  TimetableProblem,
} from "#lib/api";
import * as Sheet from "@orbis/ui/sheet";
import SolverGeneratorForm from "./solver-generator-form.svelte";
import type {
  StudioRegularSlotItem,
  StudioTeacherItem,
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
}

let {
  open = $bindable(false),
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
}: Props = $props();
</script>

<Sheet.Root bind:open>
  <Sheet.Content
    side="end"
    contentClass="data-[side=end]:sm:!max-w-2xl"
    class="flex h-full w-full flex-col gap-0 overflow-hidden p-0"
  >
    <SolverGeneratorForm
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
      {solverHealthy}
      {solverStatusPending}
      {isDesktopApp}
      {slotsReady}
      {assignmentsReady}
      {sectionSubjectsCount}
      {pendingLessonCount}
      {readinessIssues}
      {readinessWarnings}
      {canGenerate}
      {canApplySolution}
      {isSolving}
      {isApplying}
      {isSavingRules}
      {hasActivePeriod}
      {errorMessage}
      onResetRules={onResetRules}
      {onSaveRules}
      onRecheckSolver={onRecheckSolver}
      onOpenIntegrations={onOpenIntegrations}
      onOpenSlots={() => {
        open = false;
        onOpenSlots();
      }}
      onOpenCurriculum={() => {
        open = false;
        onOpenCurriculum();
      }}
      onGenerate={onGenerate}
      onApplySolution={() => {
        open = false;
        return onApplySolution();
      }}
      onCancel={() => (open = false)}
    />
  </Sheet.Content>
</Sheet.Root>
