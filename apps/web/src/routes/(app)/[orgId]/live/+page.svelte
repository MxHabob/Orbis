<script lang="ts">
import { onMount } from "svelte";
import { page } from "$app/state";
import * as m from "$lib/paraglide/messages";
import { api } from "$lib/api";
import type {
  JoinTokenResponseDto,
  LiveModuleStatusDto,
  LiveSessionDto,
} from "$lib/api/domains/live";
import { localizedTitle } from "$lib/features/learning/queries";
import LiveRoomStage from "$lib/features/live/components/live-room-stage.svelte";
import LiveSessionCreateSheet from "$lib/features/live/components/live-session-create-sheet.svelte";
import ConnectedIntegrationsBar from "$lib/shared/components/connected-integrations-bar.svelte";
import { effectiveContext } from "$lib/stores";
import { Plus } from "@orbis/icons";
import { toast } from "@orbis/ui";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Card } from "@orbis/ui/card";
import { Skeleton } from "@orbis/ui/skeleton";

const orgId = $derived(page.params.orgId || "");
const canManageLive = $derived(
  !effectiveContext.permissionsLoaded ||
    effectiveContext.hasPermission("live:session:manage"),
);

let statusInfo = $state<LiveModuleStatusDto | null>(null);
let sessions = $state<LiveSessionDto[]>([]);
let isLoading = $state(true);
let activeRoom = $state<JoinTokenResponseDto | null>(null);
let createSheetOpen = $state(false);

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

async function loadData() {
  isLoading = true;
  try {
    const [st, list] = await Promise.all([
      api.getLiveStatus(),
      api.listLiveSessions(),
    ]);
    statusInfo = st;
    sessions = list;
  } catch (err) {
    toast.error(m.live_load_failed());
    console.error(err);
  } finally {
    isLoading = false;
  }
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
    if (activeRoom?.session_id === id) {
      activeRoom = null;
    }
    await loadData();
  } catch (err) {
    toast.error(m.live_end_failed());
    console.error(err);
  }
}

async function handleJoin(id: string) {
  try {
    const res = await api.getLiveJoinToken(id);
    if (res.provider === "livekit" && res.server_url && res.token) {
      activeRoom = res;
    } else if (res.external_join_url) {
      window.open(res.external_join_url, "_blank", "noopener,noreferrer");
      toast.success(m.live_external_opened());
    }
  } catch (err) {
    toast.error(m.live_join_failed());
    console.error(err);
  }
}

onMount(() => {
  void loadData();
});
</script>

<div class="flex flex-col gap-6 p-6">
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div class="space-y-1">
      <h1 class="text-xl font-semibold text-foreground">
        {m.live_title()} — {m.live_subtitle()}
      </h1>
      {#if statusInfo}
        <p class="text-sm text-muted-foreground">
          {statusInfo.livekit_configured
            ? m.live_sfu_ready()
            : m.live_external_mode()}
        </p>
      {/if}
      <ConnectedIntegrationsBar
        {orgId}
        providerIds={["zoom", "google-meet", "jitsi-meet"]}
      />
    </div>

    {#if canManageLive}
      <Button onclick={() => (createSheetOpen = true)}>
        <Plus size={15} />
        {m.live_new_session()}
      </Button>
    {/if}
  </div>

  {#if activeRoom && activeRoom.server_url && activeRoom.token}
    <LiveRoomStage
      serverUrl={activeRoom.server_url}
      token={activeRoom.token}
      roomName={activeRoom.room_name}
      role={activeRoom.role}
      onLeave={() => (activeRoom = null)}
    />
  {/if}

  {#if isLoading}
    <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
      <Skeleton class="h-32 w-full" />
      <Skeleton class="h-32 w-full" />
      <Skeleton class="h-32 w-full" />
    </div>
  {:else if sessions.length === 0}
    <Card class="p-8 text-center space-y-2">
      <p class="text-sm font-medium text-foreground">{m.live_empty_title()}</p>
      <p class="text-xs text-muted-foreground">{m.live_empty_desc()}</p>
    </Card>
  {:else}
    <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
      {#each sessions as session (session.id)}
        <Card class="flex flex-col justify-between gap-3 p-4">
          <div class="space-y-1">
            <div class="flex items-center justify-between gap-2">
              <span class="text-xs font-mono uppercase text-muted-foreground">
                {session.provider}
              </span>
              <Badge variant={session.status === "live" ? "default" : "secondary"}>
                {statusLabel(session.status)}
              </Badge>
            </div>
            <h3 class="text-base font-medium text-foreground">
              {localizedTitle(session.title, session.title_ar)}
            </h3>
            <p class="text-xs text-muted-foreground font-mono">
              {session.room_name}
            </p>
          </div>

          <div class="flex flex-wrap gap-2 pt-2 border-t border-border">
            {#if session.status !== "ended" && session.status !== "cancelled"}
              <Button size="sm" onclick={() => handleJoin(session.id)}>
                {m.live_join()}
              </Button>
            {/if}
            {#if canManageLive && session.status === "scheduled"}
              <Button size="sm" variant="outline" onclick={() => handleStart(session.id)}>
                {m.live_start()}
              </Button>
            {/if}
            {#if canManageLive && session.status === "live"}
              <Button size="sm" variant="destructive" onclick={() => handleEnd(session.id)}>
                {m.live_end()}
              </Button>
            {/if}
          </div>
        </Card>
      {/each}
    </div>
  {/if}
</div>

<LiveSessionCreateSheet
  bind:open={createSheetOpen}
  {orgId}
  onSuccess={loadData}
/>
