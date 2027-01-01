<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { goto } from "$app/navigation";
import { localizeHref } from "#lib/paraglide/runtime";
import { officeState } from "#lib/features/ministry/office-state.svelte";
import { downloadsStore } from "#lib/stores/downloads.svelte";
import { l } from "#lib/core/i18n";
import { Button } from "@orbis/ui/button";
import { Progress } from "@orbis/ui/progress";
import { Popover, PopoverContent, PopoverTrigger } from "@orbis/ui/popover";
import {
  ArrowDownTray,
  ArrowPath,
  BuildingOffice,
  CheckCircle,
  XMark,
} from "@orbis/icons";
import SystemClock from "./system-clock.svelte";

let operationOpen = $state(false);

const officeName = $derived(
  officeState.office
    ? l(officeState.office.name_ar, officeState.office.name_en)
    : m.ministry_status_office_unconfigured(),
);

const listenPort = $derived(officeState.settings?.listen_port ?? 3100);
const recentDownloads = $derived(downloadsStore.items.slice(0, 8));
const hasDownloads = $derived(downloadsStore.items.length > 0);
const hasAttention = $derived(downloadsStore.failedCount > 0);

const operationLabel = $derived(
  hasAttention
    ? m.ui_shell_status_needs_attention()
    : downloadsStore.hasActive
      ? `${m.ministry_downloads_status_downloading()} (${downloadsStore.activeCount})`
      : hasDownloads
        ? `${m.ministry_nav_downloads()} (${downloadsStore.items.length})`
        : m.ui_shell_status_no_operations(),
);

function getDownloadStatusLabel(status: string): string {
  if (status === "completed") return m.ministry_downloads_status_completed();
  if (status === "failed") return m.ministry_downloads_status_failed();
  if (status === "queued") return m.ministry_downloads_status_queued();
  return m.ministry_downloads_status_downloading();
}
</script>

<footer
  class="flex h-7 w-full shrink-0 items-center justify-between border-t border-border/60 bg-muted/70 dark:bg-card text-xs text-muted-foreground select-none z-40"
  aria-label={m.ui_shell_status_bar()}
>
  <div class="flex min-w-0 items-center">
    <div
      class="flex h-7 max-w-56 items-center gap-1.5 border-e border-border/60 px-2.5 text-foreground"
      title={officeName}
    >
      <BuildingOffice size={13} class="shrink-0 text-primary" />
      <span class="truncate font-medium">{officeName}</span>
    </div>

    <div
      class="hidden sm:flex h-7 items-center gap-1.5 border-e border-border/60 px-2.5"
      title={m.ministry_status_receiver_active()}
    >
      <span class="size-1.5 rounded-full bg-success shrink-0"></span>
      <span class="tabular-nums">
        {m.ministry_status_receiver_port({ port: listenPort })}
      </span>
    </div>

    <Popover bind:open={operationOpen}>
      <PopoverTrigger>
        {#snippet child({ props }: { props: any })}
          <button
            {...props}
            type="button"
            class="flex h-7 min-w-0 max-w-[42vw] items-center gap-1.5 border-e border-border/60 px-2.5 transition-colors hover:bg-accent hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring"
            class:text-destructive={hasAttention}
            class:text-primary={downloadsStore.hasActive && !hasAttention}
            title={m.ui_shell_status_operations()}
            aria-label={`${m.ui_shell_status_operations()}: ${operationLabel}`}
          >
            {#if hasAttention}
              <XMark size={13} class="shrink-0" />
            {:else if downloadsStore.hasActive}
              <ArrowPath size={13} class="shrink-0 animate-spin" />
            {:else if hasDownloads}
              <ArrowDownTray size={13} class="shrink-0" />
            {:else}
              <CheckCircle size={13} class="shrink-0" />
            {/if}
            <span class="hidden truncate md:inline">{operationLabel}</span>
            {#if hasDownloads}
              <span class="shrink-0 rounded-sm bg-background/70 px-1 tabular-nums">
                {downloadsStore.items.length}
              </span>
            {/if}
          </button>
        {/snippet}
      </PopoverTrigger>

      <PopoverContent
        side="top"
        align="start"
        sideOffset={6}
        class="flex [--orbis-overlay-max-height:min(24rem,calc(100dvh-3rem))] w-[min(360px,calc(100dvw-1rem))] flex-col gap-0 overflow-y-auto rounded-md border border-border bg-card p-0 text-foreground shadow-md"
      >
        <div class="flex items-center justify-between border-b border-border px-3 py-2">
          <h2 class="text-xs font-semibold">{m.ministry_downloads_title()}</h2>
          <Button
            variant="ghost"
            size="sm"
            class="h-6 px-2 text-[11px]"
            onclick={() => {
              operationOpen = false;
              goto(localizeHref("/downloads"));
            }}
          >
            {m.ministry_nav_downloads()}
          </Button>
        </div>

        {#if !hasDownloads}
          <p class="px-3 py-4 text-xs text-muted-foreground">
            {m.ministry_downloads_empty()}
          </p>
        {:else}
          <div class="flex flex-col divide-y divide-border/60">
            {#each recentDownloads as item (item.id)}
              <div class="flex min-w-0 items-start gap-2.5 px-3 py-2.5">
                {#if item.status === "downloading" || item.status === "queued"}
                  <ArrowPath size={15} class="mt-0.5 shrink-0 animate-spin text-primary" />
                {:else if item.status === "completed"}
                  <CheckCircle size={15} class="mt-0.5 shrink-0 text-success" />
                {:else}
                  <XMark size={15} class="mt-0.5 shrink-0 text-destructive" />
                {/if}
                <div class="min-w-0 flex-1">
                  <div class="flex items-center justify-between gap-2">
                    <span class="truncate text-xs font-medium">{item.name}</span>
                    <span class="shrink-0 text-[11px] text-muted-foreground">
                      {getDownloadStatusLabel(item.status)}
                    </span>
                  </div>
                  {#if item.status === "downloading"}
                    <Progress value={item.progress} max={100} class="mt-1.5 h-1 w-full" />
                  {/if}
                  {#if item.error}
                    <p class="mt-1 truncate text-[11px] text-destructive">{item.error}</p>
                  {/if}
                </div>
                {#if item.status !== "downloading"}
                  <Button
                    variant="ghost"
                    size="icon-xs"
                    class="shrink-0"
                    title={m.common_action_close()}
                    aria-label={m.common_action_close()}
                    onclick={() => downloadsStore.dismiss(item.id)}
                  >
                    <XMark size={13} />
                  </Button>
                {/if}
              </div>
            {/each}
          </div>
        {/if}
      </PopoverContent>
    </Popover>
  </div>

  <SystemClock />
</footer>
