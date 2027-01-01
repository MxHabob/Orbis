<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { formatDate } from "#lib/core/i18n";
import type { MinistrySyncBatchDto } from "#lib/api";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Card } from "@orbis/ui/card";
import { Skeleton } from "@orbis/ui/skeleton";
import EmptyState from "#lib/shared/components/empty-state.svelte";
import { Refresh } from "@orbis/icons";
import type { MinistrySyncState } from "../ministry-sync-state.svelte";

let { syncState }: { syncState: MinistrySyncState } = $props();

function statusBadgeVariant(status: MinistrySyncBatchDto["status"]) {
  if (status === "approved") return "default" as const;
  if (status === "rejected" || status === "failed")
    return "destructive" as const;
  return "secondary" as const;
}
</script>

<Card class="flex flex-col gap-3 p-4 sm:p-5">
  <div class="flex items-center justify-between">
    <h2 class="text-sm font-semibold text-foreground">
      {m.ministry_sync_history_title()}
    </h2>
    <Button
      type="button"
      variant="ghost"
      size="sm"
      onclick={() => void syncState.refreshBatches()}
    >
      <Refresh size={13} />
    </Button>
  </div>

  {#if syncState.batchesQuery.isLoading}
    <div class="space-y-2">
      <Skeleton class="h-10 w-full" />
      <Skeleton class="h-10 w-full" />
    </div>
  {:else if syncState.batches.length === 0}
    <EmptyState title={m.ministry_sync_history_empty()} />
  {:else}
    <div class="overflow-x-auto rounded-md border border-border">
      <table class="w-full text-xs">
        <thead class="border-b border-border bg-muted/40 text-muted-foreground">
          <tr>
            <th class="px-3 py-2 text-start">{m.ministry_sync_period_label()}</th>
            <th class="px-3 py-2 text-start">{m.ministry_sync_office_label()}</th>
            <th class="px-3 py-2 text-center">{m.ministry_sync_approved_count()}</th>
            <th class="px-3 py-2 text-center">{m.common_word_status()}</th>
            <th class="px-3 py-2 text-start">{m.common_overview_date()}</th>
            <th class="px-3 py-2 text-end"></th>
          </tr>
        </thead>
        <tbody>
          {#each syncState.batches as batch (batch.id)}
            <tr class="border-b border-border/50 last:border-b-0">
              <td class="px-3 py-2 font-medium text-foreground">{batch.period_name}</td>
              <td class="px-3 py-2 text-muted-foreground">{batch.office_name_ar}</td>
              <td class="px-3 py-2 text-center font-mono">{batch.records_count}</td>
              <td class="px-3 py-2 text-center">
                <Badge variant={statusBadgeVariant(batch.status)}>{batch.status}</Badge>
              </td>
              <td class="px-3 py-2 text-muted-foreground">{formatDate(batch.synced_at)}</td>
              <td class="px-3 py-2 text-end">
                {#if batch.remote_batch_id}
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon-sm"
                    onclick={() => void syncState.refreshBatch(batch.id)}
                  >
                    <Refresh size={13} />
                  </Button>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</Card>
