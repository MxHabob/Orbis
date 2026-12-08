<script lang="ts">
import { goto } from "$app/navigation";
import { useQueryClient } from "@tanstack/svelte-query";
import * as m from "$lib/paraglide/messages";
import { localizeHref } from "$lib/paraglide/runtime";
import { Button } from "@orbis/ui/button";
import { Skeleton } from "@orbis/ui/skeleton";
import { Lock, Pencil, Plus, Sparkles } from "@orbis/icons";
import SplitActionMenu from "$lib/shared/components/split-action-menu.svelte";
import SettingsBottomBar from "$lib/shared/components/settings-bottom-bar.svelte";
import EmptyState from "$lib/shared/components/empty-state.svelte";
import { extractErrorMessage, queryKeys } from "$lib/api";
import { createExamSessionStudioState } from "$lib/features/exams/exam-session-studio.svelte";
import ControlStudioSidebar, {
  type ControlStudioTab,
} from "$lib/features/exams/components/control-studio-sidebar.svelte";
import ExamScheduleStudio from "$lib/features/exams/components/exam-schedule-studio.svelte";
import ExamHallsPanel from "$lib/features/exams/components/exam-halls-panel.svelte";
import ExamSeatingPanel from "$lib/features/exams/components/exam-seating-panel.svelte";
import ExamProctorsPanel from "$lib/features/exams/components/exam-proctors-panel.svelte";
import SecretGradeGrid from "$lib/features/exams/components/secret-grade-grid.svelte";
import ExamReports from "$lib/features/exams/exam-reports.svelte";
import SessionCreateSheet from "$lib/features/exams/components/session-create-sheet.svelte";
import SubjectAddSheet from "$lib/features/exams/components/subject-add-sheet.svelte";
import BulkSubjectAddSheet from "$lib/features/exams/components/bulk-subject-add-sheet.svelte";
import ExamProctorAssignSheet from "$lib/features/exams/components/exam-proctor-assign-sheet.svelte";
import ExamSolverSheet from "$lib/features/exams/components/exam-solver-sheet.svelte";

let { orgId, sessionId }: { orgId: string; sessionId: string } = $props();

const queryClient = useQueryClient();
const studio = createExamSessionStudioState(
  () => orgId,
  () => sessionId,
);

let activeTab = $state<ControlStudioTab>("schedules");
let isEditSessionOpen = $state(false);
let isAddSubjectOpen = $state(false);
let isBulkSubjectOpen = $state(false);
let isExamSolverOpen = $state(false);
let isGenerateSeatingOpen = $state(false);
let isAssignProctorOpen = $state(false);

const statusActions = $derived(
  studio.buildStatusActions(() => (isEditSessionOpen = true)),
);
</script>

{#if studio.sessionQuery.isPending}
  <div class="flex h-full w-full flex-col gap-4 p-6">
    <Skeleton class="h-12 w-full" />
    <Skeleton class="h-96 w-full" />
  </div>
{:else if studio.sessionQuery.isError || !studio.session}
  <div class="flex h-full w-full items-center justify-center p-6">
    <EmptyState
      title={m.common_exams_sessions_title()}
      description={studio.sessionQuery.error ? extractErrorMessage(studio.sessionQuery.error) : ""}
      actionLabel={m.common_action_back()}
      onaction={() => goto(localizeHref(`/${orgId}/academics/exams`))}
    />
  </div>
{:else}
  {@const session = studio.session}
  <div class="@container/workspace flex h-full w-full flex-col overflow-hidden bg-background font-sans text-start select-none @min-[52rem]/workspace:flex-row">
    <ControlStudioSidebar
      bind:activeTab
      {session}
      sessionTitle={studio.sessionTitle}
      schedulesCount={studio.schedules.length}
      hallsCount={studio.activeExamHallsCount}
      seatingCount={studio.seating.length}
      proctorsCount={studio.proctors.length}
      candidatesCount={studio.enrollments.length}
      pendingEnrollmentCount={studio.pendingEnrollmentCount}
      readinessPct={studio.readinessPct}
      canWriteSession={studio.canWriteSession}
      onEdit={() => (isEditSessionOpen = true)}
      onBack={() => goto(localizeHref(`/${orgId}/academics/exams`))}
    />

    <main class="flex min-w-0 flex-1 flex-col gap-3 overflow-hidden bg-background p-4 pb-20">
      {#if activeTab === "schedules"}
        {#if !studio.isScheduleUnlocked}
          <div class="flex shrink-0 items-center gap-2 rounded-md border border-border/70 bg-muted/40 px-3 py-2 text-xs text-muted-foreground">
            <Lock size={14} class="shrink-0" />
            <span>{m.exams_lock_schedule_notice()}</span>
          </div>
        {/if}
        <ExamScheduleStudio
          {orgId}
          {session}
          schedules={studio.schedules}
          sections={studio.sections}
          sectionSubjects={studio.sectionSubjects}
          subjects={studio.subjects}
          canEdit={studio.canWriteSchedule && studio.isScheduleUnlocked}
          canActivate={false}
          onAddSubject={() => (isAddSubjectOpen = true)}
          onBulkAdd={() => (isBulkSubjectOpen = true)}
          onInspectSchedule={() => (activeTab = "secret_control")}
        />
      {:else if activeTab === "halls"}
        <ExamHallsPanel
          rows={studio.allRoomRows}
          activeCount={studio.activeExamHallsCount}
          totalCapacity={studio.totalHallCapacity}
          candidatesCount={studio.enrollments.length}
          canManageRooms={studio.canManageRooms}
          togglingRoomIds={studio.togglingRoomIds}
          onToggleHall={studio.toggleExamHall}
        />
      {:else if activeTab === "seating"}
        <ExamSeatingPanel
          seatingRows={studio.seatingRows}
          waitingRows={studio.waitingRows}
          students={studio.students}
          activeExamHalls={studio.activeExamHalls}
          hasSchedules={studio.schedules.length > 0}
          canManageSeating={studio.canManageSeating}
          isScheduleUnlocked={studio.isScheduleUnlocked}
          isNumbersUnlocked={studio.isNumbersUnlocked}
          isGeneratingSeating={studio.isGeneratingSeating}
          isAssigningSeating={studio.isAssigningSeating}
          bind:isGenerateOpen={isGenerateSeatingOpen}
          onAssignManual={studio.assignSeating}
          onGenerate={studio.generateSeating}
          onDeleteSelected={studio.deleteSeatingIds}
        />
      {:else if activeTab === "proctors"}
        <ExamProctorsPanel
          schedules={studio.schedules}
          bind:selectedScheduleId={studio.selectedProctorScheduleId}
          proctorRows={studio.proctorRows}
          canManageProctors={studio.canManageProctors}
          scheduleLabel={studio.proctorScheduleLabel}
          onOpenAssign={() => (isAssignProctorOpen = true)}
          onDeleteSelected={studio.deleteProctorIds}
        />
      {:else if activeTab === "secret_control"}
        {#if !studio.isNumbersUnlocked}
          <div class="flex shrink-0 items-center gap-2 rounded-md border border-border/70 bg-muted/40 px-3 py-2 text-xs text-muted-foreground">
            <Lock size={14} class="shrink-0" />
            <span>{m.exams_lock_numbers_notice()}</span>
          </div>
        {/if}
        <SecretGradeGrid
          schedules={studio.schedules}
          sectionSubjects={studio.sectionSubjects}
          subjects={studio.subjects}
          enrollments={studio.enrollments}
          students={studio.students}
          canWrite={studio.canGradeWrite}
          canGenerateSecrets={studio.canGenerateSecrets && studio.isNumbersUnlocked}
          canRevealSecrets={studio.canRevealSecrets}
          canApproveImport={studio.canApproveGrades}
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

  {#if studio.canActivateSession || studio.canWriteSession || (studio.canWriteSchedule && studio.isScheduleUnlocked) || (studio.canManageSeating && studio.isNumbersUnlocked) || (studio.canManageProctors && activeTab === "proctors")}
    <SettingsBottomBar
      visible
      isDirty
      statusVariant={session.status === "active" || session.status === "completed"
        ? "emerald"
        : session.status === "grading"
          ? "amber"
          : "primary"}
      message={`${studio.sessionTitle} · ${m.exams_count_schedules({ count: studio.schedules.length })} · ${m.exams_count_seating({ seated: studio.seating.length, total: studio.enrollments.length })}`}
    >
      {#snippet actions()}
        {#if activeTab === "schedules" && studio.canWriteSchedule && studio.isScheduleUnlocked}
          <Button
            type="button"
            variant="outline"
            size="xs"
            class="h-7 gap-1 px-2.5 text-xs"
            onclick={() => (isExamSolverOpen = true)}
          >
            <Sparkles size={12} />
            <span>{m.exams_solver_run_btn()}</span>
          </Button>
          <Button
            type="button"
            variant="outline"
            size="xs"
            class="h-7 gap-1 px-2.5 text-xs"
            onclick={() => (isBulkSubjectOpen = true)}
          >
            <Plus size={12} />
            <span>{m.exams_action_bulk_add()}</span>
          </Button>
          <Button
            type="button"
            variant="outline"
            size="xs"
            class="h-7 gap-1 px-2.5 text-xs"
            onclick={() => (isAddSubjectOpen = true)}
          >
            <Plus size={12} />
            <span>{m.common_exams_subjects_add()}</span>
          </Button>
        {:else if activeTab === "seating" && studio.canManageSeating && studio.isNumbersUnlocked}
          <Button
            type="button"
            variant="outline"
            size="xs"
            class="h-7 gap-1 px-2.5 text-xs"
            disabled={studio.isGeneratingSeating || studio.waitingRows.length === 0}
            onclick={() => (isGenerateSeatingOpen = true)}
          >
            <Plus size={12} />
            <span>{m.common_exams_actions_generate_seating()}</span>
          </Button>
        {:else if activeTab === "proctors" && studio.canManageProctors}
          <Button
            type="button"
            variant="outline"
            size="xs"
            class="h-7 gap-1 px-2.5 text-xs"
            disabled={studio.schedules.length === 0}
            onclick={() => (isAssignProctorOpen = true)}
          >
            <Plus size={12} />
            <span>{m.exams_action_assign()}</span>
          </Button>
        {/if}

        {#if studio.canActivateSession && studio.primaryStatusAction.target}
          <SplitActionMenu
            label={studio.primaryStatusAction.label}
            menuLabel={m.operations_ui_actions()}
            icon={studio.primaryStatusAction.icon}
            variant="lime"
            size="sm"
            disabled={studio.isUpdatingStatus}
            actions={statusActions}
            onprimary={() => {
              if (studio.primaryStatusAction.target) {
                void studio.requestStatusTransition(studio.primaryStatusAction.target);
              }
            }}
          />
        {:else if studio.canWriteSession}
          <Button
            type="button"
            variant="outline"
            size="xs"
            class="h-7 gap-1 px-2.5 text-xs"
            onclick={() => (isEditSessionOpen = true)}
          >
            <Pencil size={12} />
            <span>{m.common_action_edit()}</span>
          </Button>
        {/if}
      {/snippet}
    </SettingsBottomBar>
  {/if}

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
    schedules={studio.schedules}
    onSuccess={() => {
      if (studio.selectedProctorScheduleId) {
        queryClient.invalidateQueries({
          queryKey: queryKeys.exam.proctors(studio.selectedProctorScheduleId),
        });
      }
    }}
  />

  <ExamSolverSheet
    bind:open={isExamSolverOpen}
    {orgId}
    {session}
    schedules={studio.schedules}
    sectionSubjects={studio.sectionSubjects}
    subjects={studio.subjects}
    enrollments={studio.enrollments}
    examHalls={studio.activeExamHalls}
    totalHallCapacity={studio.totalHallCapacity}
    onApplied={() => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.schedules(sessionId),
      });
    }}
  />
{/if}
