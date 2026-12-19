<script lang="ts">
import { goto } from "$app/navigation";
import { page } from "$app/state";
import { useQueryClient } from "@tanstack/svelte-query";
import * as m from "#lib/paraglide/messages";
import { getLocale, localizeHref } from "#lib/paraglide/runtime";
import { toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Skeleton } from "@orbis/ui/skeleton";
import { Lock, Pencil, Plus, Sparkles } from "@orbis/icons";
import SplitActionMenu from "#lib/shared/components/split-action-menu.svelte";
import SettingsBottomBar from "#lib/shared/components/settings-bottom-bar.svelte";
import EmptyState from "#lib/shared/components/empty-state.svelte";
import { extractErrorMessage, queryKeys, type ExamScheduleDto } from "#lib/api";
import {
  createBulkScheduleExamsMutation,
  createDeleteScheduleMutation,
} from "#lib/features/exams/queries";
import { createExamSessionStudioState } from "#lib/features/exams/exam-session-studio.svelte";
import ControlStudioSidebar, {
  type ControlStudioTab,
} from "#lib/features/exams/components/control-studio-sidebar.svelte";
import ExamScheduleStudio from "#lib/features/exams/components/exam-schedule-studio.svelte";
import ExamSeatingPanel from "#lib/features/exams/components/exam-seating-panel.svelte";
import ExamCommitteesPanel from "#lib/features/exams/components/exam-committees-panel.svelte";
import ExamProctorsPanel from "#lib/features/exams/components/exam-proctors-panel.svelte";
import SecretGradeGrid from "#lib/features/exams/components/secret-grade-grid.svelte";
import ControlAuditPanel from "#lib/features/exams/components/control-audit-panel.svelte";
import ExamReports from "#lib/features/exams/exam-reports.svelte";
import SessionCreateSheet from "#lib/features/exams/components/session-create-sheet.svelte";
import BulkSubjectAddSheet from "#lib/features/exams/components/bulk-subject-add-sheet.svelte";
import ExamProctorAssignSheet from "#lib/features/exams/components/exam-proctor-assign-sheet.svelte";
import ExamSolverSheet from "#lib/features/exams/components/exam-solver-sheet.svelte";

let { orgId, sessionId }: { orgId: string; sessionId: string } = $props();

const queryClient = useQueryClient();
const studio = createExamSessionStudioState(
  () => orgId,
  () => sessionId,
);

const VALID_TABS: ControlStudioTab[] = [
  "schedules",
  "committees",
  "seating",
  "proctors",
  "secret_control",
  "audit",
  "reports",
];
const initialTabParam = page.url.searchParams.get(
  "tab",
) as ControlStudioTab | null;
const scheduledSectionIds = $derived.by(() => {
  const ssMap = new Map(
    studio.sectionSubjects.map((ss) => [ss.id, ss.section_id]),
  );
  const ids = new Set<string>();
  for (const sch of studio.schedules) {
    if (sch.section_id) ids.add(sch.section_id);
    else if (sch.section_subject_id) {
      const secId = ssMap.get(sch.section_subject_id);
      if (secId) ids.add(secId);
    }
  }
  return ids;
});

const committeeSections = $derived(
  scheduledSectionIds.size > 0
    ? studio.sections.filter((sec) => scheduledSectionIds.has(sec.id))
    : studio.sections,
);

let activeTab = $state<ControlStudioTab>(
  initialTabParam && VALID_TABS.includes(initialTabParam)
    ? initialTabParam
    : "schedules",
);
function handleTabChange(nextTab: ControlStudioTab) {
  activeTab = nextTab;
  const url = new URL(page.url.href);
  if (url.searchParams.get("tab") !== nextTab) {
    url.searchParams.set("tab", nextTab);
    history.replaceState(history.state, "", url.toString());
  }
}
let isEditSessionOpen = $state(false);
let isBulkSubjectOpen = $state(false);
let isExamSolverOpen = $state(false);
let isGenerateSeatingOpen = $state(false);
let isAssignProctorOpen = $state(false);
let draftSolverPayload = $state<{
  items: Array<{
    section_subject_id: string;
    exam_date: string;
    start_time: string;
    end_time: string;
  }>;
  replaceAll: boolean;
} | null>(null);

const isAr = $derived(getLocale() === "ar");
const bulkScheduleMut = createBulkScheduleExamsMutation();
const deleteScheduleMut = createDeleteScheduleMutation();

const displayedSchedules = $derived.by<ExamScheduleDto[]>(() => {
  if (!draftSolverPayload) return studio.schedules;
  const draftBySs = new Set(
    draftSolverPayload.items.map((i) => i.section_subject_id),
  );
  const kept = draftSolverPayload.replaceAll
    ? []
    : studio.schedules.filter(
        (s) => !draftBySs.has(s.section_subject_id ?? ""),
      );
  const draftDtos: ExamScheduleDto[] = draftSolverPayload.items.map(
    (item, idx) =>
      ({
        id: `draft-${idx}-${item.section_subject_id}`,
        exam_session_id: sessionId,
        section_subject_id: item.section_subject_id,
        exam_date: item.exam_date,
        start_time: item.start_time,
        end_time: item.end_time,
        exam_type: "written",
      }) as ExamScheduleDto,
  );
  return [...kept, ...draftDtos];
});

async function handleApproveDraftSchedule() {
  if (!draftSolverPayload) return;
  try {
    await bulkScheduleMut.mutateAsync({
      exam_session_id: sessionId,
      items: draftSolverPayload.items,
    });
    if (draftSolverPayload.replaceAll && studio.schedules.length > 0) {
      const replaced = new Set(
        draftSolverPayload.items.map((i) => i.section_subject_id),
      );
      const stale = studio.schedules.filter(
        (s) => !replaced.has(s.section_subject_id ?? ""),
      );
      if (stale.length > 0) {
        for (const s of stale) {
          await deleteScheduleMut.mutateAsync({ id: s.id, sessionId });
        }
      }
    }
    draftSolverPayload = null;
    await queryClient.invalidateQueries({
      queryKey: queryKeys.exam.schedules(sessionId),
    });
    toast.success(m.exams_solver_applied());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}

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
      {activeTab}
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
      onSelectTab={handleTabChange}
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
          schedules={displayedSchedules}
          sections={studio.sections}
          sectionSubjects={studio.sectionSubjects}
          subjects={studio.subjects}
          canEdit={studio.canWriteSchedule && studio.isScheduleUnlocked}
          canActivate={false}
          onBulkAdd={() => (isBulkSubjectOpen = true)}
          onInspectSchedule={() => (activeTab = "secret_control")}
        />
      {:else if activeTab === "committees"}
        <div class="min-h-0 flex-1 overflow-y-auto">
          <ExamCommitteesPanel
            {session}
            sections={committeeSections}
            roomRows={studio.allRoomRows}
            canManageRooms={studio.canManageRooms}
            togglingRoomIds={studio.togglingRoomIds}
            onToggleHall={studio.toggleExamHall}
            canEdit={studio.canManageSeating && studio.isNumbersUnlocked}
          />
        </div>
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
          sectionSubjects={studio.sectionSubjects}
          subjects={studio.subjects}
          sections={studio.sections}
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
          period={studio.periods.find((p) => p.id === session.period_id)}
          sections={studio.sections}
          sectionSubjects={studio.sectionSubjects}
          subjects={studio.subjects}
          enrollments={studio.enrollments}
          students={studio.students}
          canWrite={studio.canGradeWrite}
          canGenerateSecrets={studio.canGenerateSecrets && studio.isNumbersUnlocked}
          canRevealSecrets={studio.canRevealSecrets}
          canApproveImport={studio.canApproveGrades}
        />
      {:else if activeTab === "audit"}
        <div class="min-h-0 flex-1 overflow-y-auto">
          <ControlAuditPanel
            {session}
            schedules={studio.schedules}
            sectionSubjects={studio.sectionSubjects}
            subjects={studio.subjects}
            sections={studio.sections}
            canApprove={studio.canApproveGrades}
          />
        </div>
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
      statusVariant={draftSolverPayload
        ? "amber"
        : session.status === "active" || session.status === "completed"
          ? "emerald"
          : session.status === "grading"
            ? "amber"
            : "primary"}
      message={draftSolverPayload
        ? m.exams_draft_pending_msg({ count: draftSolverPayload.items.length })
        : `${studio.sessionTitle} · ${m.exams_count_schedules({ count: studio.schedules.length })} · ${m.exams_count_seating({ seated: studio.seating.length, total: studio.enrollments.length })}`}
    >
      {#snippet actions()}
        {#if draftSolverPayload && activeTab === "schedules"}
          <Button
            type="button"
            variant="ghost"
            size="xs"
            class="h-7 px-2.5 text-xs"
            disabled={bulkScheduleMut.isPending}
            onclick={() => (draftSolverPayload = null)}
          >
            {m.exams_draft_discard()}
          </Button>
          <Button
            type="button"
            variant="lime"
            size="xs"
            class="h-7 gap-1 px-3 text-xs font-semibold"
            disabled={bulkScheduleMut.isPending}
            onclick={handleApproveDraftSchedule}
          >
            {m.exams_draft_approve()}
          </Button>
        {:else if activeTab === "schedules" && studio.canWriteSchedule && studio.isScheduleUnlocked}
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
    sectionSubjects={studio.sectionSubjects}
    subjects={studio.subjects}
    sections={studio.sections}
    onSuccess={() => {
      queryClient.invalidateQueries({
        queryKey: [...queryKeys.exam.all, "proctors-view"],
      });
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
    onDraftReady={(payload) => {
      draftSolverPayload = payload;
    }}
    onApplied={() => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.schedules(sessionId),
      });
    }}
  />
{/if}
