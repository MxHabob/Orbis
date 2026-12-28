<script lang="ts">
import { onMount } from "svelte";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import * as m from "#lib/paraglide/messages";
import { localizeHref } from "#lib/paraglide/runtime";
import { api } from "#lib/api";
import type { JoinTokenResponseDto, LiveJoinMode } from "#lib/api/domains/live";
import { localizedTitle } from "#lib/features/learning/queries";
import LivePrejoin from "#lib/features/live/components/live-prejoin.svelte";
import LiveRoomStage from "#lib/features/live/components/live-room-stage.svelte";
import { toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Skeleton } from "@orbis/ui/skeleton";

const orgId = $derived(page.params.orgId || "");
const sessionId = $derived(page.params.sessionId || "");

let isLoading = $state(true);
let errorMessage = $state<string | null>(null);
let activeRoom = $state<JoinTokenResponseDto | null>(null);
let roomTitle = $state<string>("");
let prejoinConfirmed = $state(false);
let joinMicOn = $state(false);
let joinCamOn = $state(false);
const webrtcSupported =
  typeof window !== "undefined" &&
  typeof window.RTCPeerConnection !== "undefined";

function backToSessions() {
  void goto(localizeHref(`/${orgId}/live`));
}

async function initSession() {
  if (!sessionId) {
    backToSessions();
    return;
  }

  isLoading = true;
  errorMessage = null;

  try {
    const modeParam = page.url.searchParams.get("mode");
    const joinMode: LiveJoinMode | undefined =
      modeParam === "observer_hidden" || modeParam === "observer_visible"
        ? modeParam
        : undefined;
    const [tokenRes, sessions] = await Promise.all([
      api.getLiveJoinToken(sessionId, joinMode),
      api.listLiveSessions().catch(() => []),
    ]);

    const matched = sessions.find((s) => s.id === sessionId);
    roomTitle = matched
      ? localizedTitle(matched.title, matched.title_ar)
      : m.live_room_title();

    if (
      tokenRes.provider === "livekit" &&
      tokenRes.server_url &&
      tokenRes.token
    ) {
      activeRoom = tokenRes;
    } else if (tokenRes.external_join_url) {
      window.open(tokenRes.external_join_url, "_blank", "noopener,noreferrer");
      toast.success(m.live_external_opened());
      backToSessions();
    } else {
      errorMessage = m.live_join_failed();
    }
  } catch (err) {
    errorMessage = m.live_join_failed();
    toast.error(m.live_join_failed());
    console.error(err);
  } finally {
    isLoading = false;
  }
}

onMount(() => {
  void initSession();
});
</script>

<svelte:head>
  <title>{roomTitle || m.live_title()} | Orbis</title>
</svelte:head>

{#if isLoading}
  <div class="flex h-full w-full flex-col justify-between bg-background p-6">
    <div class="flex items-center justify-between border-b border-border pb-3">
      <Skeleton class="h-4 w-48" />
      <Skeleton class="h-4 w-24" />
    </div>
    <div class="grid flex-1 grid-cols-1 gap-4 py-6 sm:grid-cols-2">
      <Skeleton class="h-full min-h-56 w-full rounded-md" />
      <Skeleton class="h-full min-h-56 w-full rounded-md" />
    </div>
  </div>
{:else if errorMessage || !activeRoom?.server_url || !activeRoom?.token}
  <div class="flex h-full w-full flex-col items-center justify-center gap-4 bg-background p-6 text-center">
    <p class="text-sm font-medium text-foreground">
      {errorMessage || m.live_join_failed()}
    </p>
    <Button variant="outline" size="sm" onclick={backToSessions}>
      {m.live_leave()}
    </Button>
  </div>
{:else if !webrtcSupported}
  <div class="flex h-full w-full items-center justify-center bg-background p-6">
    <div class="w-full max-w-md space-y-4 rounded-xl border border-border bg-card p-6 text-center shadow-sm">
      <h1 class="text-lg font-semibold text-foreground">
        {roomTitle || m.live_room_title()}
      </h1>
      <p class="text-sm leading-relaxed text-muted-foreground">
        {m.live_webrtc_unsupported()}
      </p>
      <div class="flex items-center justify-center pt-2">
        <Button variant="outline" onclick={backToSessions}>
          {m.live_leave()}
        </Button>
      </div>
    </div>
  </div>
{:else if !prejoinConfirmed}
  <LivePrejoin
    {roomTitle}
    isHost={activeRoom.role === "host"}
    canPublishAudio={activeRoom.can_publish_audio ?? activeRoom.role === "host"}
    canPublishVideo={activeRoom.can_publish_video ?? activeRoom.role === "host"}
    onCancel={backToSessions}
    onJoin={(opts) => {
      joinMicOn = opts.micOn;
      joinCamOn = opts.camOn;
      prejoinConfirmed = true;
    }}
  />
{:else}
  <LiveRoomStage
    {sessionId}
    serverUrl={activeRoom.server_url}
    token={activeRoom.token}
    {roomTitle}
    role={activeRoom.role}
    canPublishAudio={activeRoom.can_publish_audio ?? activeRoom.role === "host"}
    canPublishVideo={activeRoom.can_publish_video ?? activeRoom.role === "host"}
    canPublishScreen={activeRoom.can_publish_screen ?? activeRoom.role === "host"}
    initialMicOn={joinMicOn}
    initialCamOn={joinCamOn}
    onLeave={backToSessions}
  />
{/if}
