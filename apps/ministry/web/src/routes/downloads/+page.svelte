<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { formatDate } from "#lib/core/i18n";
import { downloadsStore } from "#lib/stores/downloads.svelte";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Card } from "@orbis/ui/card";
import { Progress } from "@orbis/ui/progress";
import {
  ArrowDownTray,
  ArrowPath,
  CheckCircle,
  Document,
  Trash,
  XMark,
} from "@orbis/icons";

function getStatusLabel(status: string): string {
  if (status === "completed") return m.ministry_downloads_status_completed();
  if (status === "failed") return m.ministry_downloads_status_failed();
  if (status === "queued") return m.ministry_downloads_status_queued();
  return m.ministry_downloads_status_downloading();
}

function getKindLabel(kind: string): string {
  if (kind === "bundle") return m.ministry_downloads_kind_bundle();
  if (kind === "update") return m.ministry_downloads_kind_update();
  return m.ministry_downloads_kind_report();
}

function formatBytes(bytes: number): string {
  if (!bytes) return "—";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}
</script>

<div class="flex h-full flex-col gap-5 overflow-y-auto p-6">
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div>
      <h2 class="text-lg font-bold tracking-tight text-foreground">
        {m.ministry_downloads_title()}
      </h2>
    </div>
    {#if downloadsStore.completedCount > 0}
      <Button
        variant="outline"
        size="sm"
        onclick={() => downloadsStore.clearCompleted()}
      >
        <Trash size={14} />
        {m.ministry_downloads_clear_completed()}
      </Button>
    {/if}
  </div>

  <div class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
    <Card class="flex items-center justify-between p-4">
      <div>
        <p class="text-xs text-muted-foreground">{m.ministry_downloads_total()}</p>
        <p class="mt-1 font-mono text-2xl font-bold text-foreground">
          {downloadsStore.items.length}
        </p>
      </div>
      <div class="flex size-9 items-center justify-center rounded-md bg-muted text-foreground">
        <ArrowDownTray size={18} />
      </div>
    </Card>

    <Card class="flex items-center justify-between p-4">
      <div>
        <p class="text-xs text-muted-foreground">{m.ministry_downloads_active()}</p>
        <p class="mt-1 font-mono text-2xl font-bold text-primary">
          {downloadsStore.activeCount}
        </p>
      </div>
      <div class="flex size-9 items-center justify-center rounded-md bg-primary/10 text-primary">
        <ArrowPath size={18} />
      </div>
    </Card>

    <Card class="flex items-center justify-between p-4">
      <div>
        <p class="text-xs text-muted-foreground">{m.ministry_downloads_completed()}</p>
        <p class="mt-1 font-mono text-2xl font-bold text-success">
          {downloadsStore.completedCount}
        </p>
      </div>
      <div class="flex size-9 items-center justify-center rounded-md bg-success/10 text-success">
        <CheckCircle size={18} />
      </div>
    </Card>

    <Card class="flex items-center justify-between p-4">
      <div>
        <p class="text-xs text-muted-foreground">{m.ministry_downloads_failed()}</p>
        <p class="mt-1 font-mono text-2xl font-bold text-destructive">
          {downloadsStore.failedCount}
        </p>
      </div>
      <div class="flex size-9 items-center justify-center rounded-md bg-destructive/10 text-destructive">
        <XMark size={18} />
      </div>
    </Card>
  </div>

  <Card class="min-h-0 flex-1 overflow-y-auto p-0">
    {#if downloadsStore.items.length === 0}
      <div class="flex h-64 flex-col items-center justify-center gap-2 text-xs text-muted-foreground">
        <ArrowDownTray size={28} class="opacity-40" />
        <p>{m.ministry_downloads_empty()}</p>
      </div>
    {:else}
      <div class="divide-y divide-border/60">
        {#each downloadsStore.items as item (item.id)}
          <div class="flex items-center justify-between gap-4 px-4 py-3">
            <div class="flex min-w-0 flex-1 items-start gap-3">
              <div class="mt-0.5 flex size-8 shrink-0 items-center justify-center rounded-md bg-muted text-foreground">
                <Document size={16} />
              </div>
              <div class="min-w-0 flex-1 space-y-1">
                <div class="flex flex-wrap items-center gap-2">
                  <span class="truncate text-xs font-semibold text-foreground">
                    {item.name}
                  </span>
                  <Badge variant="outline" class="text-[10px]">
                    {getKindLabel(item.kind)}
                  </Badge>
                  <Badge
                    variant={item.status === "completed"
                      ? "default"
                      : item.status === "failed"
                        ? "destructive"
                        : "secondary"}
                    class="text-[10px]"
                  >
                    {getStatusLabel(item.status)}
                  </Badge>
                </div>
                <div class="flex flex-wrap items-center gap-3 text-[11px] text-muted-foreground">
                  <span class="font-mono">{formatBytes(item.bytesTotal)}</span>
                  <span>{formatDate(item.updatedAt, "datetime")}</span>
                  {#if item.savedPath}
                    <span class="truncate font-mono max-w-md" dir="ltr">
                      {item.savedPath}
                    </span>
                  {/if}
                </div>
                {#if item.status === "downloading"}
                  <Progress value={item.progress} max={100} class="h-1 w-full max-w-xs" />
                {/if}
                {#if item.error}
                  <p class="text-[11px] text-destructive">{item.error}</p>
                {/if}
              </div>
            </div>

            {#if item.status !== "downloading"}
              <Button
                variant="ghost"
                size="icon-sm"
                title={m.common_action_close()}
                aria-label={m.common_action_close()}
                onclick={() => downloadsStore.dismiss(item.id)}
              >
                <XMark size={14} />
              </Button>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  </Card>
</div>
