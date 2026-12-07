<!--
  @component ResultsLifecycleForm
  Form inside ResultsLifecycleSheet managing approval/freezing, publishing,
  and opening/closing revisions for academic results.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { api, extractErrorMessage } from "$lib/api";
import { formatNumber } from "$lib/core/i18n";
import { confirmStore } from "$lib/stores";
import { toast } from "@orbis/ui";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import { Textarea } from "@orbis/ui/textarea";

type SnapshotSummary = {
  state: "draft" | "approved" | "published";
  maxRevision: number;
  count: number;
} | null;

let {
  viewMode,
  selectedClassId,
  selectedPeriodId,
  selectedYearId,
  activeResultType,
  totalStudents,
  snapshotSummary,
  onSuccess,
  onCancel,
}: {
  viewMode: "period" | "annual";
  selectedClassId: string;
  selectedPeriodId: string;
  selectedYearId: string;
  activeResultType: string;
  totalStudents: number;
  snapshotSummary: SnapshotSummary;
  onSuccess: (reloadResults: boolean) => Promise<void> | void;
  onCancel: () => void;
} = $props();

let isWorking = $state(false);
let revisionReason = $state("");

const isDraftOrEmpty = $derived(
  !snapshotSummary || snapshotSummary.state === "draft",
);
const isRevisionOpen = $derived(
  snapshotSummary?.state === "draft" && snapshotSummary.maxRevision > 1,
);
const canApproveClass = $derived(
  Boolean(selectedClassId) && totalStudents > 0 && isDraftOrEmpty,
);
const canPublish = $derived(snapshotSummary?.state === "approved");
const canOpenRevision = $derived(
  snapshotSummary?.state === "approved" ||
    snapshotSummary?.state === "published",
);

async function handleApprove(closingRevision: boolean) {
  if (!selectedClassId || isWorking) return;
  const confirmed = await confirmStore.prompt({
    title: closingRevision
      ? m.academics_results_close_revision_dialog_title()
      : m.academics_results_approve_dialog_title(),
    description: closingRevision
      ? m.academics_results_close_revision_dialog_desc({
          count: formatNumber(totalStudents),
        })
      : m.academics_results_approve_dialog_desc({
          count: formatNumber(totalStudents),
        }),
    confirmText: closingRevision
      ? m.academics_results_close_revision()
      : m.academics_results_approve_freeze(),
  });
  if (!confirmed) return;

  isWorking = true;
  try {
    await api.approveResultSnapshots({
      section_id: selectedClassId,
      period_id:
        viewMode === "period" ? selectedPeriodId || undefined : undefined,
      calendar_id:
        viewMode === "annual" ? selectedYearId || undefined : undefined,
    });
    toast.success(
      closingRevision
        ? m.academics_results_close_revision_success()
        : m.academics_results_approve_freeze_success(),
    );
    await onSuccess(true);
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isWorking = false;
  }
}

async function handlePublish() {
  if (isWorking) return;
  const confirmed = await confirmStore.prompt({
    title: m.academics_results_publish_dialog_title(),
    description: m.academics_results_publish_dialog_desc(),
    confirmText: m.academics_results_publish(),
  });
  if (!confirmed) return;

  isWorking = true;
  try {
    await api.publishResultSnapshots({
      period_id:
        viewMode === "period" ? selectedPeriodId || undefined : undefined,
      calendar_id:
        viewMode === "annual" ? selectedYearId || undefined : undefined,
      result_type: activeResultType,
    });
    toast.success(m.academics_results_publish_success());
    await onSuccess(false);
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isWorking = false;
  }
}

async function handleOpenRevision(e: SubmitEvent) {
  e.preventDefault();
  if (!canOpenRevision || isWorking) return;
  const trimmed = revisionReason.trim();
  if (!trimmed) {
    toast.error(m.academics_results_revision_reason_required());
    return;
  }

  isWorking = true;
  try {
    await api.reviseResultSnapshots({
      period_id:
        viewMode === "period" ? selectedPeriodId || undefined : undefined,
      calendar_id:
        viewMode === "annual" ? selectedYearId || undefined : undefined,
      result_type: activeResultType,
      reason: trimmed,
    });
    toast.success(m.academics_results_revision_opened());
    revisionReason = "";
    await onSuccess(true);
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isWorking = false;
  }
}
</script>

<form
  onsubmit={handleOpenRevision}
  class="flex h-full flex-col gap-0 overflow-hidden"
>
  <SheetHeader class="shrink-0 select-none border-b border-border/40 px-6 py-4 text-start">
    <SheetTitle class="text-xl font-bold text-foreground">
      {m.academics_results_manage_lifecycle()}
    </SheetTitle>
  </SheetHeader>

  <div class="scrollbar-hide flex flex-1 flex-col gap-5 overflow-y-auto p-6 text-start">
    <!-- Current Lifecycle State -->
    <div class="flex items-center justify-between rounded-md border border-border bg-muted/20 px-4 py-3">
      <span class="text-sm font-medium text-foreground">
        {m.academics_results_current_status_label()}
      </span>
      {#if snapshotSummary}
        <Badge
          variant={snapshotSummary.state === "published"
            ? "default"
            : snapshotSummary.state === "approved"
              ? "secondary"
              : "outline"}
          class={`text-xs font-medium ${
            isRevisionOpen
              ? "border-warning/40 bg-warning/10 text-warning"
              : ""
          }`}
        >
          {snapshotSummary.state === "published"
            ? m.academics_results_state_published()
            : snapshotSummary.state === "approved"
              ? m.academics_results_state_approved()
              : isRevisionOpen
                ? m.academics_results_state_revision_open()
                : m.academics_results_state_draft()}
          · v{snapshotSummary.maxRevision}
        </Badge>
      {:else}
        <Badge variant="outline" class="text-xs font-medium">
          {m.academics_results_state_draft()} · v1
        </Badge>
      {/if}
    </div>

    {#if canApproveClass}
      <div class="flex flex-col gap-3 rounded-md border border-border p-4">
        <p class="text-sm font-medium text-foreground">
          {isRevisionOpen
            ? m.academics_results_close_revision_dialog_title()
            : m.academics_results_approve_dialog_title()}
        </p>
        <p class="text-xs leading-relaxed text-muted-foreground">
          {isRevisionOpen
            ? m.academics_results_close_revision_dialog_desc({
                count: formatNumber(totalStudents),
              })
            : m.academics_results_approve_dialog_desc({
                count: formatNumber(totalStudents),
              })}
        </p>
        <div class="flex justify-end">
          <Button
            type="button"
            variant="lime"
            class="font-semibold"
            disabled={isWorking}
            onclick={() => void handleApprove(isRevisionOpen)}
          >
            {isRevisionOpen
              ? m.academics_results_close_revision()
              : m.academics_results_approve_freeze()}
          </Button>
        </div>
      </div>
    {/if}

    {#if canPublish}
      <div class="flex flex-col gap-3 rounded-md border border-border p-4">
        <p class="text-sm font-medium text-foreground">
          {m.academics_results_publish_dialog_title()}
        </p>
        <p class="text-xs leading-relaxed text-muted-foreground">
          {m.academics_results_publish_dialog_desc()}
        </p>
        <div class="flex justify-end">
          <Button
            type="button"
            variant="outline"
            class="font-medium"
            disabled={isWorking}
            onclick={() => void handlePublish()}
          >
            {m.academics_results_publish()}
          </Button>
        </div>
      </div>
    {/if}

    {#if canOpenRevision}
      <div class="flex flex-col gap-3 rounded-md border border-border p-4">
        <p class="text-sm font-medium text-foreground">
          {m.academics_results_open_revision_dialog_title()}
        </p>
        <p class="text-xs leading-relaxed text-muted-foreground">
          {m.academics_results_open_revision_dialog_desc()}
        </p>
        <div class="flex flex-col gap-2">
          <label
            for="results-revision-reason"
            class="text-sm font-medium text-foreground"
          >
            {m.academics_results_revision_reason_label()}
          </label>
          <Textarea
            id="results-revision-reason"
            bind:value={revisionReason}
            rows={3}
            placeholder={m.academics_results_revision_reason_placeholder()}
            disabled={isWorking}
          />
        </div>
        <div class="flex justify-end">
          <Button
            type="submit"
            variant="lime"
            class="font-semibold"
            disabled={isWorking || !revisionReason.trim()}
          >
            {m.academics_results_open_revision()}
          </Button>
        </div>
      </div>
    {/if}
  </div>

  <div class="flex shrink-0 justify-end gap-2 border-t border-border/40 bg-background/50 px-6 py-3">
    <Button
      type="button"
      variant="ghost"
      disabled={isWorking}
      onclick={onCancel}
    >
      {m.common_btn_cancel()}
    </Button>
  </div>
</form>
