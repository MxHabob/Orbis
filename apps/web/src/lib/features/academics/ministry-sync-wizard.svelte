<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { Badge } from "@orbis/ui/badge";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@orbis/ui/alert-dialog";
import { createMinistrySyncState } from "./ministry-sync-state.svelte";
import MinistrySyncSetupStep from "./components/ministry-sync-setup-step.svelte";
import MinistrySyncReviewStep from "./components/ministry-sync-review-step.svelte";
import MinistrySyncCompleteStep from "./components/ministry-sync-complete-step.svelte";
import MinistrySyncHistory from "./components/ministry-sync-history.svelte";

let { orgId }: { orgId: string } = $props();

const syncState = createMinistrySyncState(() => orgId);
</script>

<div class="min-h-full w-full overflow-y-auto bg-background">
  <div class="mx-auto flex w-full max-w-7xl flex-col gap-6 px-4 py-5 sm:px-6 lg:px-8">
    <header class="flex flex-wrap items-center justify-between gap-3 border-b border-border/60 pb-4">
      <div class="flex items-center gap-3">
        <h1 class="text-xl font-semibold text-foreground">{m.ministry_sync_title()}</h1>
        <Badge variant={syncState.configQuery.data ? "default" : "secondary"}>
          {syncState.configQuery.data
            ? m.ministry_sync_connected()
            : m.ministry_sync_not_configured()}
        </Badge>
      </div>
      {#if syncState.step !== "complete"}
        <div class="flex items-center gap-2 text-xs text-muted-foreground">
          <span
            class:font-semibold={syncState.step === "setup"}
            class:text-foreground={syncState.step === "setup"}
          >
            1
          </span>
          <span aria-hidden="true">/</span>
          <span
            class:font-semibold={syncState.step === "review"}
            class:text-foreground={syncState.step === "review"}
          >
            2
          </span>
        </div>
      {/if}
    </header>

    {#if syncState.step === "setup"}
      <MinistrySyncSetupStep {orgId} {syncState} />
    {:else if syncState.step === "review"}
      <MinistrySyncReviewStep {syncState} />
    {:else}
      <MinistrySyncCompleteStep {syncState} />
    {/if}

    <MinistrySyncHistory {syncState} />
  </div>
</div>

<AlertDialog
  open={syncState.confirmMode !== null}
  onOpenChange={(open) => {
    if (!open) syncState.confirmMode = null;
  }}
>
  <AlertDialogContent>
    <AlertDialogHeader>
      <AlertDialogTitle>
        {syncState.confirmMode === "export"
          ? m.ministry_sync_confirm_export_title()
          : m.ministry_sync_confirm_send_title()}
      </AlertDialogTitle>
      <AlertDialogDescription>
        {m.ministry_sync_confirm_desc({
          count: syncState.previewData?.approved_grades_count ?? 0,
          period: syncState.selectedPeriodLabel,
          office: syncState.selectedOfficeLabel,
        })}
      </AlertDialogDescription>
    </AlertDialogHeader>
    <AlertDialogFooter>
      <AlertDialogCancel>{m.common_action_cancel()}</AlertDialogCancel>
      <AlertDialogAction onclick={() => void syncState.confirmAndExecute()}>
        {syncState.confirmMode === "export"
          ? m.ministry_sync_export_btn()
          : m.ministry_sync_send_btn()}
      </AlertDialogAction>
    </AlertDialogFooter>
  </AlertDialogContent>
</AlertDialog>
