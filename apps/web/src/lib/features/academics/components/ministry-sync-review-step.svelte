<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import { LoadingIndicator } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
import {
  ChevronLeft,
  ChevronRight,
  DocumentArrowUp,
  Download,
} from "@orbis/icons";
import type { MinistrySyncState } from "../ministry-sync-state.svelte";

let { syncState }: { syncState: MinistrySyncState } = $props();
const isAr = $derived(getLocale() === "ar");
const preview = $derived(syncState.previewData);
</script>

{#if preview}
  <Card>
    <CardHeader class="border-b border-border/60 px-4 py-4 sm:px-6">
      <CardTitle class="text-base">{m.ministry_sync_step_review()}</CardTitle>
    </CardHeader>
    <CardContent class="flex flex-col gap-5 p-4 sm:p-6">
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
        <div class="rounded-md border border-border/70 bg-muted/20 p-4">
          <p class="text-xs text-muted-foreground">{m.ministry_sync_approved_count()}</p>
          <p class="mt-1 font-mono text-2xl font-bold text-foreground">
            {preview.approved_grades_count}
          </p>
        </div>
        <div class="rounded-md border border-border/70 bg-muted/20 p-4">
          <p class="text-xs text-muted-foreground">{m.ministry_sync_unapproved_count()}</p>
          <p class="mt-1 font-mono text-2xl font-bold text-amber-600 dark:text-amber-400">
            {preview.unapproved_grades_count}
          </p>
        </div>
        <div class="rounded-md border border-border/70 bg-muted/20 p-4">
          <p class="text-xs text-muted-foreground">{m.ministry_sync_reports_ready()}</p>
          <p class="mt-1 font-mono text-2xl font-bold text-foreground">
            {preview.available_reports.length}
          </p>
        </div>
      </div>

      {#if preview.warnings.length > 0}
        <div class="rounded-md border border-amber-500/30 bg-amber-500/10 p-3 text-xs text-amber-700 dark:text-amber-300">
          {#each preview.warnings as warning}
            <p>• {warning}</p>
          {/each}
        </div>
      {/if}

      <div class="flex flex-wrap items-center justify-between gap-2 pt-2">
        <Button
          type="button"
          variant="outline"
          size="sm"
          onclick={() => (syncState.step = "setup")}
        >
          {#if isAr}
            <ChevronRight size={14} />
          {:else}
            <ChevronLeft size={14} />
          {/if}
          {m.ministry_sync_back_setup()}
        </Button>

        <div class="flex flex-wrap items-center gap-2">
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={syncState.isExporting || syncState.isSyncing || preview.approved_grades_count === 0}
            onclick={() => (syncState.confirmMode = "export")}
          >
            {#if syncState.isExporting}
              <LoadingIndicator size={14} />
            {:else}
              <Download size={14} />
            {/if}
            {m.ministry_sync_export_btn()}
          </Button>

          <Button
            type="button"
            variant="lime"
            size="sm"
            disabled={syncState.isSyncing || syncState.isExporting || preview.approved_grades_count === 0}
            onclick={() => (syncState.confirmMode = "send")}
          >
            {#if syncState.isSyncing}
              <LoadingIndicator size={14} />
            {:else}
              <DocumentArrowUp size={14} />
            {/if}
            {m.ministry_sync_send_btn()}
          </Button>
        </div>
      </div>
    </CardContent>
  </Card>
{/if}
