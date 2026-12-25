<script lang="ts">
import { onMount } from "svelte";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import * as m from "#lib/paraglide/messages";
import { localizeHref } from "#lib/paraglide/runtime";
import { api } from "#lib/api";
import type { LiveSessionDto } from "#lib/api/domains/live";
import { localizedTitle } from "#lib/features/learning/queries";
import LiveSessionCreateSheet from "#lib/features/live/components/live-session-create-sheet.svelte";
import SearchField from "#lib/shared/components/search-field.svelte";
import { confirmStore, effectiveContext } from "#lib/stores";
import { Pencil, Plus, Trash } from "@orbis/icons";
import { toast } from "@orbis/ui";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import {
  Card,
  CardContent,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@orbis/ui/card";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { Skeleton } from "@orbis/ui/skeleton";

const orgId = $derived(page.params.orgId || "");
const canManageLive = $derived(
  !effectiveContext.permissionsLoaded ||
    effectiveContext.hasPermission("live:session:manage"),
);
const canObserveLive = $derived(
  !effectiveContext.permissionsLoaded ||
    effectiveContext.hasPermission("live:session:observe"),
);

let sessions = $state<LiveSessionDto[]>([]);
let isLoading = $state(true);
let searchQuery = $state("");
let filterStatus = $state<string>("all");
let sheetOpen = $state(false);
let editingSession = $state<LiveSessionDto | null>(null);

const filteredSessions = $derived.by(() => {
  const q = searchQuery.trim().toLowerCase();
  return sessions.filter((s) => {
    if (filterStatus !== "all" && s.status !== filterStatus) return false;
    if (!q) return true;
    const title = s.title.toLowerCase();
    const titleAr = (s.title_ar ?? "").toLowerCase();
    return title.includes(q) || titleAr.includes(q);
  });
});

function statusLabel(status: string): string {
  switch (status) {
    case "scheduled":
      return m.live_status_scheduled();
    case "live":
      return m.live_status_live();
    case "ended":
      return m.live_status_ended();
    case "cancelled":
      return m.live_status_cancelled();
    default:
      return status;
  }
}

function statusBadgeVariant(
  status: string,
): "success" | "secondary" | "outline" {
  if (status === "live") return "success";
  if (status === "scheduled") return "secondary";
  return "outline";
}

function providerLabel(provider: string): string {
  switch (provider) {
    case "livekit":
      return m.live_provider_livekit();
    case "external_zoom":
      return m.live_provider_zoom();
    case "external_meet":
      return m.live_provider_meet();
    case "external_jitsi":
      return m.live_provider_jitsi();
    default:
      return m.live_provider_url();
  }
}

async function loadData() {
  isLoading = true;
  try {
    sessions = await api.listLiveSessions();
  } catch (err) {
    toast.error(m.live_load_failed());
    console.error(err);
  } finally {
    isLoading = false;
  }
}

function openCreate() {
  editingSession = null;
  sheetOpen = true;
}

function openEdit(session: LiveSessionDto) {
  editingSession = session;
  sheetOpen = true;
}

async function handleStart(id: string) {
  try {
    await api.startLiveSession(id);
    await loadData();
  } catch (err) {
    toast.error(m.live_start_failed());
    console.error(err);
  }
}

async function handleEnd(id: string) {
  try {
    await api.endLiveSession(id);
    await loadData();
  } catch (err) {
    toast.error(m.live_end_failed());
    console.error(err);
  }
}

async function handleCancel(id: string) {
  try {
    await api.cancelLiveSession(id);
    await loadData();
  } catch (err) {
    toast.error(m.live_end_failed());
    console.error(err);
  }
}

async function confirmDelete(session: LiveSessionDto) {
  const confirmed = await confirmStore.prompt({
    title: m.common_action_delete(),
    description: localizedTitle(session.title, session.title_ar),
    confirmText: m.common_action_delete(),
    variant: "destructive",
  });
  if (!confirmed) return;

  try {
    await api.deleteLiveSession(session.id);
    await loadData();
  } catch (err) {
    toast.error(m.live_load_failed());
    console.error(err);
  }
}

function openSessionRoom(sessionId: string, mode?: "observer_hidden") {
  const path = mode
    ? `/${orgId}/live/${sessionId}?mode=${mode}`
    : `/${orgId}/live/${sessionId}`;
  void goto(localizeHref(path));
}

onMount(() => {
  void loadData();
});
</script>

<svelte:head>
  <title>{m.live_title()} | Orbis</title>
</svelte:head>

<div class="h-full w-full overflow-y-auto bg-background/30 scrollbar-hide">
  <div class="flex w-full flex-col gap-6 px-6 pb-6 pt-3 md:px-8 md:pb-8 md:pt-4">
    <div class="flex flex-wrap items-center justify-between gap-4">
      <div class="flex flex-wrap items-center gap-3">
        <div class="w-full sm:w-72">
          <SearchField
            bind:value={searchQuery}
            placeholder={m.common_exams_sessions_search()}
          />
        </div>

        <Select type="single" bind:value={filterStatus}>
          <SelectTrigger class="w-40">
            {filterStatus === "all"
              ? m.common_filter_all()
              : statusLabel(filterStatus)}
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="all">{m.common_filter_all()}</SelectItem>
            <SelectItem value="live">{m.live_status_live()}</SelectItem>
            <SelectItem value="scheduled">{m.live_status_scheduled()}</SelectItem>
            <SelectItem value="ended">{m.live_status_ended()}</SelectItem>
            <SelectItem value="cancelled">{m.live_status_cancelled()}</SelectItem>
          </SelectContent>
        </Select>
      </div>

      {#if canManageLive}
        <Button onclick={openCreate}>
          <Plus size={15} />
          {m.live_new_session()}
        </Button>
      {/if}
    </div>

    {#if isLoading}
      <div class="grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-5">
        {#each Array.from({ length: 6 }) as _, idx (idx)}
          <Skeleton class="h-36 w-full rounded-md" />
        {/each}
      </div>
    {:else if filteredSessions.length === 0}
      <div class="flex flex-col items-center justify-center gap-3 rounded-md border border-dashed border-border bg-card/40 px-6 py-16 text-center">
        <p class="text-sm font-medium text-foreground">{m.live_empty_title()}</p>
        {#if canManageLive}
          <Button size="sm" variant="outline" onclick={openCreate}>
            <Plus size={14} />
            {m.live_new_session()}
          </Button>
        {/if}
      </div>
    {:else}
      <div class="grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-5">
        {#each filteredSessions as session, idx (`${session.id}-${idx}`)}
          <Card class="group flex h-full min-w-0 flex-col justify-between transition-all hover:border-border-hover">
            <CardHeader class="px-4 py-3">
              <div class="flex w-full min-w-0 items-center justify-between gap-2">
                <CardTitle
                  class="min-w-0 truncate text-sm font-bold leading-snug text-foreground"
                  title={localizedTitle(session.title, session.title_ar)}
                >
                  {localizedTitle(session.title, session.title_ar)}
                </CardTitle>
                <Badge
                  variant={statusBadgeVariant(session.status)}
                  class="h-5 shrink-0 px-1.5 text-[10px] leading-none"
                >
                  {statusLabel(session.status)}
                </Badge>
              </div>
            </CardHeader>

            <CardContent class="flex-1 justify-between gap-3 p-4">
              <div class="flex flex-wrap items-center gap-2">
                <Badge
                  variant="secondary"
                  class="h-5 bg-muted/50 px-2 text-[11px] font-normal hover:bg-muted/50"
                >
                  {providerLabel(session.provider)}
                </Badge>
                {#if session.scheduled_start_at}
                  <span class="text-xs text-muted-foreground">
                    {new Date(session.scheduled_start_at).toLocaleString()}
                  </span>
                {/if}
              </div>
            </CardContent>

            <CardFooter class="flex flex-wrap items-center justify-between gap-2 px-4 py-2.5">
              {#if canManageLive}
                <Button
                  variant="destructive"
                  size="icon-xs"
                  class="h-7 w-7 shrink-0 rounded-md"
                  onclick={() => confirmDelete(session)}
                  title={m.common_action_delete()}
                >
                  <Trash size={13} />
                </Button>
              {:else}
                <span></span>
              {/if}

              <div class="flex min-w-0 flex-wrap items-center gap-1.5">
                {#if canManageLive}
                  <Button
                    variant="outline"
                    size="icon-xs"
                    class="h-7 w-7 shrink-0 rounded-md"
                    onclick={() => openEdit(session)}
                    title={m.common_action_edit_simple()}
                  >
                    <Pencil size={13} />
                  </Button>
                {/if}

                {#if canManageLive && session.status === "scheduled"}
                  <Button
                    variant="outline"
                    size="xs"
                    class="h-7 shrink-0 rounded-md px-2 text-xs"
                    onclick={() => handleCancel(session.id)}
                  >
                    {m.common_action_cancel()}
                  </Button>
                  <Button
                    variant="outline"
                    size="xs"
                    class="h-7 shrink-0 rounded-md px-2 text-xs"
                    onclick={() => handleStart(session.id)}
                  >
                    {m.live_start()}
                  </Button>
                {/if}

                {#if canManageLive && session.status === "live"}
                  <Button
                    variant="destructive"
                    size="xs"
                    class="h-7 shrink-0 rounded-md px-2 text-xs"
                    onclick={() => handleEnd(session.id)}
                  >
                    {m.live_end()}
                  </Button>
                {/if}

                {#if session.status !== "ended" && session.status !== "cancelled"}
                  {#if canObserveLive && session.status === "live" && session.provider === "livekit"}
                    <Button
                      variant="outline"
                      size="xs"
                      class="h-7 shrink-0 rounded-md px-2 text-xs"
                      onclick={() => openSessionRoom(session.id, "observer_hidden")}
                    >
                      {m.live_observe_silent()}
                    </Button>
                  {/if}
                  <Button
                    size="xs"
                    class="h-7 shrink-0 rounded-md px-2.5 text-xs"
                    onclick={() => openSessionRoom(session.id)}
                  >
                    {m.live_join()}
                  </Button>
                {/if}
              </div>
            </CardFooter>
          </Card>
        {/each}
      </div>
    {/if}
  </div>
</div>

<LiveSessionCreateSheet
  bind:open={sheetOpen}
  {orgId}
  session={editingSession}
  onSuccess={loadData}
/>
