<!-- @component Live classroom. Session and device state stay here while the media stage and sidebar manage their own rendering. -->
<script lang="ts">
import { onDestroy, onMount } from "svelte";
import { api, isDesktopApp, extractErrorMessage } from "#lib/api";
import {
  ConnectionQuality,
  DisconnectReason,
  Room,
  RoomEvent,
  Track,
  type Participant,
  type RemoteParticipant,
  type RemoteTrack,
  type RemoteTrackPublication,
} from "livekit-client";
import * as m from "#lib/paraglide/messages";
import {
  loadWebLivePreferences,
  saveWebLivePreferences,
} from "#lib/features/live/preferences";
import LiveSidebar from "./live-sidebar.svelte";
import LiveMediaStage from "./live-media-stage.svelte";
import { createLiveWindow } from "../live-window.svelte";
import { registerTrayStop } from "../tray-sharing";
import { formatDate } from "#lib/core/i18n/format";
import {
  ArrowUpCircle,
  Camera,
  ChatBubble,
  Computer,
  Grid,
  Settings,
  Collapse,
  Expand,
  Mic,
  Phone,
  Users,
} from "@orbis/icons";
import { toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogFooter,
  DialogDescription,
} from "@orbis/ui/dialog";

let {
  sessionId,
  serverUrl,
  token,
  roomTitle,
  role,
  canPublishAudio: initialCanPublishAudio = role === "host",
  canPublishVideo: initialCanPublishVideo = role === "host",
  canPublishScreen = role === "host",
  initialMicOn = false,
  initialCamOn = false,
  onLeave,
}: {
  sessionId?: string;
  serverUrl: string;
  token: string;
  roomTitle: string;
  role: string;
  canPublishAudio?: boolean;
  canPublishVideo?: boolean;
  canPublishScreen?: boolean;
  initialMicOn?: boolean;
  initialCamOn?: boolean;
  onLeave: () => void;
} = $props();

interface ChatMessage {
  id: string;
  sender: string;
  text: string;
  at: string;
  mine: boolean;
}

const isHost = $derived(role === "host");
let canPublishAudio = $state(false);
let canPublishVideo = $state(false);
$effect(() => {
  canPublishAudio = initialCanPublishAudio;
  canPublishVideo = initialCanPublishVideo;
});
let audioOnlyMode = $state(false);
let chatLocked = $state(false);
let slowModeSeconds = $state(0);
let handRaisedAt = 0;

let room = $state.raw<Room | null>(null);
let isConnected = $state(false);
let isConnecting = $state(true);
let micEnabled = $state(false);
let camEnabled = $state(false);
let screenEnabled = $state(false);
const initialWebPrefs = loadWebLivePreferences();
let handRaised = $state(false);
let handPending = $state(false);
let chatOpen = $state(initialWebPrefs.chatOpen);
let classroomWidth = $state(0);
let openedByUser = $state(false);
let audioBlocked = $state(false);
let participantCount = $state(1);
let participantList = $state<
  {
    identity: string;
    name: string;
    isLocal: boolean;
    isSpeaking: boolean;
    micOn: boolean;
    canPublish?: boolean;
  }[]
>([]);
let sidebarTab = $state<"chat" | "participants">(initialWebPrefs.sidebarTab);
let layoutMode = $state<"grid" | "speaker">(initialWebPrefs.layoutMode);
let connectionQuality = $state<ConnectionQuality>(ConnectionQuality.Excellent);
let lastPoorToastAt = 0;
let deviceMenuOpen = $state(false);
let audioInputs = $state<MediaDeviceInfo[]>([]);
let videoInputs = $state<MediaDeviceInfo[]>([]);
let selectedAudioId = $state(initialWebPrefs.audioInputId ?? "");
let selectedVideoId = $state(initialWebPrefs.videoInputId ?? "");
let raisedHands = $state<Record<string, number>>({});
let chatMessages = $state<ChatMessage[]>([]);
let published = $state.raw<
  { track: Track; identity: string; name: string; local: boolean }[]
>([]);
let micBusy = $state(false);
let camBusy = $state(false);
let sharingBusy = $state(false);
let sharingPrompt = $state(false);
let leavePrompt = $state(false);
let pendingSend = $state(false);
let canCapture = $state(false);
let unread = $state(0);
let disposed = false;
let tray: ReturnType<typeof registerTrayStop>;
const liveWindow = createLiveWindow();
const sidebarVisible = $derived(
  chatOpen && !liveWindow.compact && (openedByUser || classroomWidth >= 688),
);
let chatInput = $state("");
let stageEl = $state<HTMLDivElement>();
let pipSupported = $state(false);

function showSidebar(tab: "chat" | "participants") {
  if (sidebarTab !== tab) togglePanel(tab);
}

function setLayout() {
  layoutMode = layoutMode === "grid" ? "speaker" : "grid";
  saveWebLivePreferences({ ...loadWebLivePreferences(), layoutMode });
}

function handleShare() {
  if (screenEnabled) stopSharing();
  else if (!canCapture) toast.info(m.live_share_unavailable());
  else sharingPrompt = true;
}

function togglePanel(tab: "participants" | "chat", close = false) {
  chatOpen = !close && (!sidebarVisible || sidebarTab !== tab);
  openedByUser = chatOpen;
  sidebarTab = tab;
  if (chatOpen && tab === "chat") unread = 0;
  saveWebLivePreferences({
    ...loadWebLivePreferences(),
    chatOpen,
    sidebarTab,
    layoutMode,
  });
}

function addMessage(sender: string, text: string, mine = false) {
  if (!text.trim() || disposed || !room) return;
  const participant = room.remoteParticipants.get(sender);
  chatMessages.push({
    id: crypto.randomUUID(),
    sender: mine ? m.live_me() : participant?.name || sender,
    text,
    mine,
    at: formatDate(new Date(), "time"),
  });
  if (!mine && !isChat) unread++;
}

function syncParticipants(lkRoom: Room) {
  const local = lkRoom.localParticipant;
  const list = [
    {
      identity: local.identity,
      name: local.name || local.identity,
      isLocal: true,
      isSpeaking: local.isSpeaking,
      micOn: local.isMicrophoneEnabled,
      canPublish: local.permissions?.canPublish ?? false,
    },
    ...Array.from(lkRoom.remoteParticipants.values()).map((p) => ({
      identity: p.identity,
      name: p.name || p.identity,
      isLocal: false,
      isSpeaking: p.isSpeaking,
      micOn: p.isMicrophoneEnabled,
      canPublish: p.permissions?.canPublish ?? false,
    })),
  ];
  participantList = list;
  participantCount = list.length;
}

function syncRoomMetadata(raw?: string) {
  if (!raw) return;
  try {
    const parsed = JSON.parse(raw) as {
      chatLocked?: boolean;
      slowModeSeconds?: number;
    };
    if (typeof parsed.chatLocked === "boolean") chatLocked = parsed.chatLocked;
    if (typeof parsed.slowModeSeconds === "number")
      slowModeSeconds = parsed.slowModeSeconds;
  } catch {
    // Ignore non-JSON metadata
  }
}

const ready = $derived(isConnected && !isConnecting);
const isChat = $derived(sidebarVisible && sidebarTab === "chat");
const showingPeople = $derived(sidebarVisible && sidebarTab === "participants");
const windowLabel = $derived(
  liveWindow.compact ? m.live_restore_window() : m.live_floating_window(),
);
const status = $derived(
  isConnecting
    ? m.live_connecting()
    : isConnected
      ? m.live_connected({ count: String(participantCount) })
      : m.live_disconnected(),
);
function publishTrack(track: Track, participant: Participant) {
  if (
    disposed ||
    !room ||
    track.isMuted ||
    published.some((entry) => entry.track === track)
  )
    return;
  if (
    participant.isLocal &&
    (track.kind === Track.Kind.Audio ||
      track.source === Track.Source.ScreenShare)
  )
    return;
  published = [
    ...published,
    {
      track,
      identity: participant.identity,
      name: participant.name || participant.identity,
      local: participant.isLocal,
    },
  ];
}

function removeTrack(track: Track) {
  published = published.filter((entry) => entry.track !== track);
}

function syncLocal(lkRoom: Room) {
  if (disposed || room !== lkRoom) return;
  const local = lkRoom.localParticipant;
  const capture = local.getTrackPublication(Track.Source.ScreenShare)?.track;
  screenEnabled =
    local.isScreenShareEnabled &&
    capture?.mediaStreamTrack.readyState === "live";
  void tray?.report(screenEnabled);
  camEnabled = local.isCameraEnabled;
  micEnabled = local.isMicrophoneEnabled;
  const camera = local.getTrackPublication(Track.Source.Camera)?.track;
  const previousCamera = published.find((entry) => entry.local)?.track;
  if ((camEnabled ? camera : undefined) === previousCamera) {
    syncParticipants(lkRoom);
    return;
  }
  const rest = published.filter((entry) => !entry.local);
  if (camEnabled && camera) {
    rest.push({
      track: camera,
      identity: local.identity,
      name: m.live_me(),
      local: true,
    });
  }
  published = rest;
  syncParticipants(lkRoom);
}

async function connectRoom() {
  isConnecting = true;
  const lkRoom = new Room({
    adaptiveStream: true,
    dynacast: true,
    audioCaptureDefaults: { deviceId: selectedAudioId || undefined },
    videoCaptureDefaults: { deviceId: selectedVideoId || undefined },
  });

  room = lkRoom;
  lkRoom.on(RoomEvent.Connected, async () => {
    if (disposed || room !== lkRoom) return;
    isConnected = true;
    isConnecting = false;
    syncRoomMetadata(lkRoom.metadata);
    syncLocal(lkRoom);
    await Promise.all([
      canPublishAudio && initialMicOn && toggleMic(),
      canPublishVideo && initialCamOn && toggleCam(),
    ]);
  });

  lkRoom.on(RoomEvent.RoomMetadataChanged, (metadata: string) => {
    syncRoomMetadata(metadata);
  });

  lkRoom.on(RoomEvent.ParticipantPermissionsChanged, (_prev, participant) => {
    if (participant.isLocal) {
      const allowed = Boolean(participant.permissions?.canPublish);
      canPublishAudio = isHost || allowed;
      if (!canPublishAudio) {
        canPublishVideo = false;
      }
      toast.info(allowed ? m.live_allow_speak() : m.live_revoke_speak());
    }
    syncParticipants(lkRoom);
  });

  lkRoom.on(RoomEvent.LocalTrackPublished, () => syncLocal(lkRoom));
  lkRoom.on(RoomEvent.LocalTrackUnpublished, () => syncLocal(lkRoom));
  lkRoom.on(RoomEvent.ConnectionQualityChanged, (quality, participant) => {
    if (participant.isLocal) {
      connectionQuality = quality;
      if (
        quality === ConnectionQuality.Poor &&
        Date.now() - lastPoorToastAt > 30_000
      ) {
        lastPoorToastAt = Date.now();
        toast.warning(m.live_connecting());
      }
    }
  });

  lkRoom.on(RoomEvent.AudioPlaybackStatusChanged, () => {
    audioBlocked = !lkRoom.canPlaybackAudio;
  });

  lkRoom.on(RoomEvent.Reconnecting, () => {
    isConnecting = true;
    isConnected = false;
  });

  lkRoom.on(RoomEvent.Reconnected, () => {
    isConnecting = false;
    isConnected = true;
    syncLocal(lkRoom);
  });

  lkRoom.on(RoomEvent.Disconnected, (reason) => {
    if (reason === DisconnectReason.DUPLICATE_IDENTITY)
      toast.info(m.live_transferred());
    isConnected = false;
    isConnecting = false;
    screenEnabled = false;
    void tray?.report(false);
    published = [];
    audioBlocked = false;
    void liveWindow
      .restore()
      .catch((error: unknown) =>
        console.warn("Cannot restore classroom", error),
      );
  });

  lkRoom.on(RoomEvent.ParticipantConnected, () => {
    syncParticipants(lkRoom);
    if (handRaisedAt > 0) {
      const bytes = new TextEncoder().encode(
        JSON.stringify({ type: "hand", raised: true, ts: handRaisedAt }),
      );
      void lkRoom.localParticipant
        .publishData(bytes, { reliable: true })
        .catch(() => {});
    }
  });

  lkRoom.on(RoomEvent.ParticipantDisconnected, (p: RemoteParticipant) => {
    if (raisedHands[p.identity]) {
      const next = { ...raisedHands };
      delete next[p.identity];
      raisedHands = next;
    }
    syncParticipants(lkRoom);
  });

  lkRoom.on(RoomEvent.TrackMuted, (publication, participant) => {
    if (participant.isLocal) syncLocal(lkRoom);
    else {
      if (publication.track) removeTrack(publication.track);
      syncParticipants(lkRoom);
    }
  });
  lkRoom.on(RoomEvent.TrackUnmuted, (publication, participant) => {
    if (participant.isLocal) syncLocal(lkRoom);
    else {
      if (publication.track) publishTrack(publication.track, participant);
      syncParticipants(lkRoom);
    }
  });
  lkRoom.on(RoomEvent.ActiveSpeakersChanged, () => syncParticipants(lkRoom));

  lkRoom.registerTextStreamHandler(
    "lk.chat",
    async (reader, participantInfo) => {
      try {
        const text = await reader.readAll();
        if (room === lkRoom) addMessage(participantInfo.identity, text);
      } catch (error) {
        if (!disposed)
          console.warn("Chat stream interrupted", extractErrorMessage(error));
      }
    },
  );

  lkRoom.on(
    RoomEvent.TrackSubscribed,
    (
      track: RemoteTrack,
      _pub: RemoteTrackPublication,
      participant: RemoteParticipant,
    ) => {
      publishTrack(track, participant);
    },
  );

  lkRoom.on(RoomEvent.TrackUnsubscribed, removeTrack);

  lkRoom.on(
    RoomEvent.DataReceived,
    (payload: Uint8Array, participant?: RemoteParticipant) => {
      try {
        const msg = JSON.parse(new TextDecoder().decode(payload));
        const sender = participant?.identity;
        if (!sender || room !== lkRoom) return;
        if (msg.type === "lower_all_hands") {
          handRaisedAt = 0;
          handRaised = false;
          raisedHands = {};
          return;
        }
        if (msg.type === "chat" && typeof msg.text === "string") {
          addMessage(sender, msg.text);
        } else if (msg.type === "hand") {
          if (msg.raised) {
            raisedHands = {
              ...raisedHands,
              [sender]: typeof msg.ts === "number" ? msg.ts : Date.now(),
            };
          } else if (raisedHands[sender]) {
            const next = { ...raisedHands };
            delete next[sender];
            raisedHands = next;
          }
        }
      } catch {
        // Ignore malformed data channel messages
      }
    },
  );

  try {
    await lkRoom.connect(serverUrl, token);
    if (disposed || room !== lkRoom) await lkRoom.disconnect();
  } catch (err) {
    if (disposed || room !== lkRoom) return;
    isConnected = false;
    isConnecting = false;
    const rawDetail = extractErrorMessage(err);
    const lower = rawDetail.toLowerCase();
    if (
      lower.includes("doesn't seem to be supported") ||
      lower.includes("webrtc")
    ) {
      toast.error(m.live_webrtc_unsupported());
    } else {
      const sanitized = rawDetail.replace(/livekit/gi, "Orbis Live").trim();
      toast.error(
        sanitized
          ? `${m.live_connect_failed()}: ${sanitized}`
          : m.live_connect_failed(),
      );
    }
    console.warn("Live classroom connection failed", extractErrorMessage(err));
  }
}

async function resumeAudio() {
  if (!room || !isConnected) return;
  try {
    await room.startAudio();
    audioBlocked = !room.canPlaybackAudio;
  } catch (error) {
    console.warn("Playback blocked", extractErrorMessage(error));
    toast.error(m.live_device_error());
  }
}

async function toggleMic() {
  if (!room || !canPublishAudio || !isConnected || micBusy) return;
  micBusy = true;
  try {
    await room.localParticipant.setMicrophoneEnabled(!micEnabled);
  } catch (error) {
    console.error("Microphone change failed", extractErrorMessage(error));
    toast.error(m.live_device_error());
  } finally {
    micBusy = false;
  }
}

async function toggleCam() {
  if (!room || !canPublishVideo || !isConnected || camBusy) return;
  camBusy = true;
  try {
    await room.localParticipant.setCameraEnabled(!camEnabled);
  } catch (error) {
    console.error("Camera change failed", extractErrorMessage(error));
    toast.error(m.live_device_error());
  } finally {
    camBusy = false;
  }
}

async function changeScreen(enabled: boolean) {
  const current = room;
  if (
    !current ||
    sharingBusy ||
    (enabled && (!canPublishScreen || !isConnected))
  )
    return;
  sharingPrompt = false;
  sharingBusy = true;
  try {
    const publication =
      await current.localParticipant.setScreenShareEnabled(enabled);
    if (disposed || room !== current) {
      publication?.track?.stop();
      return;
    }
    syncLocal(current);
  } catch (error) {
    if (
      disposed ||
      room !== current ||
      (enabled &&
        error instanceof Error &&
        (error.name === "NotAllowedError" || error.name === "AbortError"))
    )
      return;
    if (!enabled) {
      // Stopping capture must not depend on a successful signaling round trip.
      current.localParticipant
        .getTrackPublication(Track.Source.ScreenShare)
        ?.track?.stop();
      current.localParticipant
        .getTrackPublication(Track.Source.ScreenShareAudio)
        ?.track?.stop();
      syncLocal(current);
    }
    toast.error(m.live_share_error());
  } finally {
    sharingBusy = false;
  }
}

function stopSharing() {
  if (screenEnabled) void changeScreen(false);
}

async function toggleHand() {
  if (!room || !ready || handPending) return;
  handPending = true;
  const next = !handRaised;
  const ts = next ? Date.now() : 0;
  try {
    const bytes = new TextEncoder().encode(
      JSON.stringify({ type: "hand", raised: next, ts }),
    );
    await room.localParticipant.publishData(bytes, { reliable: true });
    handRaisedAt = ts;
    handRaised = next;
  } catch (error) {
    console.warn("Hand signal failed", extractErrorMessage(error));
    toast.error(m.live_send_error());
  } finally {
    handPending = false;
  }
}

async function handleMuteAll() {
  if (!sessionId) return;
  try {
    await api.muteAllLiveParticipants(sessionId);
    toast.info(m.live_mute_all());
  } catch (error) {
    toast.error(extractErrorMessage(error));
  }
}

async function handleLowerAllHands() {
  if (!room || !ready) return;
  handRaisedAt = 0;
  handRaised = false;
  raisedHands = {};
  const bytes = new TextEncoder().encode(
    JSON.stringify({ type: "lower_all_hands" }),
  );
  await room.localParticipant.publishData(bytes, { reliable: true });
  toast.info(m.live_lower_all_hands());
}

async function handleToggleChatLock() {
  if (!sessionId) return;
  try {
    const updated = await api.updateLiveRoomModeration(sessionId, {
      chat_locked: !chatLocked,
      slow_mode_seconds: slowModeSeconds,
    });
    chatLocked = updated.chat_locked;
    slowModeSeconds = updated.slow_mode_seconds;
    toast.info(updated.chat_locked ? m.live_lock_chat() : m.live_unlock_chat());
  } catch (error) {
    toast.error(extractErrorMessage(error));
  }
}

async function handleToggleParticipantMic(identity: string, allow: boolean) {
  if (!sessionId) return;
  try {
    await api.moderateLiveParticipant(sessionId, {
      identity,
      can_publish_audio: allow,
      can_publish_video: false,
    });
    toast.info(allow ? m.live_allow_speak() : m.live_revoke_speak());
  } catch (error) {
    toast.error(extractErrorMessage(error));
  }
}

async function handleRemoveParticipant(identity: string) {
  if (!sessionId) return;
  try {
    await api.moderateLiveParticipant(sessionId, {
      identity,
      remove: true,
    });
    toast.info(m.live_remove_participant());
  } catch (error) {
    toast.error(extractErrorMessage(error));
  }
}

async function sendChat(text: string) {
  if (!room || !ready || pendingSend || !text.trim()) return false;
  pendingSend = true;
  try {
    const local = room.localParticipant;
    await local.sendText(text, { topic: "lk.chat" });
    addMessage(local.identity, text, true);
    return true;
  } catch (error) {
    console.error("Message delivery failed", extractErrorMessage(error));
    toast.error(m.live_send_error());
    return false;
  } finally {
    pendingSend = false;
  }
}

async function disconnect() {
  const current = room;
  room = null;
  isConnected = false;
  screenEnabled = false;
  void tray?.report(false);
  published = [];
  if (!current) return;
  current.unregisterTextStreamHandler("lk.chat");
  for (const publication of current.localParticipant.trackPublications.values()) {
    publication.track?.stop();
  }
  try {
    await current.disconnect();
  } finally {
    current.removeAllListeners();
  }
}

async function leaveRoom() {
  leavePrompt = false;
  try {
    await disconnect();
  } catch (error) {
    console.warn("Live disconnect failed", extractErrorMessage(error));
  } finally {
    onLeave();
  }
}

async function loadDevices() {
  try {
    const devices = await Room.getLocalDevices(undefined, false);
    audioInputs = devices.filter(
      (device) =>
        canPublishAudio && device.kind === "audioinput" && device.deviceId,
    );
    videoInputs = devices.filter(
      (device) =>
        canPublishVideo && device.kind === "videoinput" && device.deviceId,
    );
    if (!audioInputs.length && !videoInputs.length) {
      toast.info(m.live_no_devices());
      return;
    }
    deviceMenuOpen = true;
  } catch (error) {
    console.warn("Device enumeration failed", extractErrorMessage(error));
    toast.error(m.live_device_error());
  }
}

async function selectDevice(kind: "audioinput" | "videoinput", id: string) {
  if (!room || !isConnected) return;
  try {
    if (!(await room.switchActiveDevice(kind, id)))
      throw new Error("Device unavailable");
    if (kind === "audioinput") selectedAudioId = id;
    else selectedVideoId = id;
    saveWebLivePreferences({
      ...loadWebLivePreferences(),
      audioInputId: selectedAudioId || undefined,
      videoInputId: selectedVideoId || undefined,
    });
  } catch (error) {
    console.warn("Device selection failed", extractErrorMessage(error));
    toast.error(m.live_device_error());
  }
}

function toggleWindow() {
  void liveWindow.toggle(stageEl).catch((error: unknown) => {
    console.warn("Cannot change live window", extractErrorMessage(error));
    toast.error(m.live_floating_error());
  });
}

function handleWindowKeydown(e: KeyboardEvent) {
  if (e.defaultPrevented || e.repeat || e.isComposing) return;
  if (
    (e.ctrlKey || e.metaKey) &&
    e.shiftKey &&
    e.code === "KeyS" &&
    screenEnabled
  ) {
    e.preventDefault();
    stopSharing();
    return;
  }
  if (deviceMenuOpen || leavePrompt || sharingPrompt) return;
  if (e.key === "Escape" && liveWindow.compact) {
    e.preventDefault();
    toggleWindow();
    return;
  }
  if (e.key === "Escape" && sidebarVisible) {
    e.preventDefault();
    togglePanel(sidebarTab, true);
    return;
  }
  const target = e.target;
  if (
    target instanceof HTMLElement &&
    (target.isContentEditable || target.closest("input, textarea, select"))
  )
    return;
  if (!(e.ctrlKey || e.metaKey)) return;
  if (e.code === "KeyD" && canPublishAudio) {
    e.preventDefault();
    void toggleMic();
  } else if (e.code === "KeyE" && canPublishVideo) {
    e.preventDefault();
    void toggleCam();
  }
}

onMount(() => {
  canCapture = typeof navigator.mediaDevices?.getDisplayMedia === "function";
  pipSupported = isDesktopApp || document.pictureInPictureEnabled;
  tray = registerTrayStop(stopSharing);
  void connectRoom();
});

onDestroy(() => {
  disposed = true;
  tray?.destroy();
  void liveWindow
    .restore()
    .catch((err: unknown) => console.warn("Restore failed", err));
  void disconnect().catch((err: unknown) =>
    console.warn("Live disconnect failed", err),
  );
});
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#snippet shareButton()}
  <Button
    variant={screenEnabled ? "destructive" : "outline"}
    size="sm"
    class="min-h-9 shrink-0 gap-2 rounded-full px-3"
    aria-label={screenEnabled ? m.live_stop_share() : m.live_share_screen()}
    title={screenEnabled ? m.live_stop_share() : m.live_share_screen()}
    disabled={sharingBusy || (!screenEnabled && !ready)}
    onclick={handleShare}
  >
    <Computer size={17}/>
    <span>{screenEnabled ? m.live_stop_share() : m.live_share_screen()}</span>
  </Button>
{/snippet}

<section bind:clientWidth={classroomWidth} class="classroom flex h-full min-h-0 min-w-0 flex-1 flex-col overflow-hidden bg-background" aria-label={roomTitle}>
  <header class="flex shrink-0 items-center gap-2 border-b border-border px-3 py-2">
    <div class="min-w-0 flex-1">
      <h1 class="truncate text-sm font-semibold" title={roomTitle}>{roomTitle}</h1>
      <p role="status" class="flex items-center gap-1.5 truncate text-xs text-muted-foreground">
        <span class="size-2 shrink-0 rounded-full {!ready ? 'bg-muted-foreground' : connectionQuality === ConnectionQuality.Poor ? 'bg-warning' : 'bg-success'}"></span>
        <span class="truncate">{status}</span>
      </p>
    </div>
    {#if audioBlocked && ready}
      <Button size="sm" variant="outline" class="min-h-9 shrink-0 rounded-full" onclick={resumeAudio}>
        {m.live_enable_audio()}
      </Button>
    {/if}
    {#if screenEnabled}
      <span class="sharing-status hidden items-center gap-2 text-xs font-medium text-destructive">
        <span class="size-2 rounded-full bg-destructive"></span>{m.live_sharing_now()}
      </span>
      {@render shareButton()}
    {/if}
    {#if pipSupported && (isDesktopApp || liveWindow.compact || published.some((item) => item.track.kind === Track.Kind.Video))}
      <Button size="icon" variant="outline" class="size-9 rounded-full" disabled={liveWindow.busy}
        title={windowLabel} aria-label={windowLabel} onclick={toggleWindow}>
        {#if liveWindow.compact}<Expand size={18}/>{:else}<Collapse size={18}/>{/if}
      </Button>
    {/if}
  </header>

  <div class="relative flex min-h-0 min-w-0 flex-1 overflow-hidden">
    <div bind:this={stageEl} class="min-h-0 min-w-0 flex-1 bg-muted/25">
      <LiveMediaStage published={audioOnlyMode ? [] : published} participants={participantList} speakerMode={layoutMode === "speaker" || liveWindow.compact} connecting={isConnecting} {roomTitle}/>
    </div>
    {#if sidebarVisible}
      <LiveSidebar tab={sidebarTab} participants={participantList} messages={chatMessages} raised={raisedHands}
        {isHost} {chatLocked} {slowModeSeconds}
        bind:draft={chatInput} onSend={sendChat} sending={pendingSend} online={ready}
        onTab={showSidebar} onClose={() => togglePanel(sidebarTab, true)}
        onMuteAll={sessionId ? handleMuteAll : undefined}
        onLowerAllHands={handleLowerAllHands}
        onToggleChatLock={sessionId ? handleToggleChatLock : undefined}
        onToggleParticipantMic={sessionId ? handleToggleParticipantMic : undefined}
        onRemoveParticipant={sessionId ? handleRemoveParticipant : undefined} />
    {/if}
  </div>

  <footer class="flex shrink-0 flex-wrap items-center justify-center gap-1.5 border-t border-border bg-card px-2 py-2">
    {#if canPublishAudio}
      <Button variant={micEnabled ? "secondary" : "outline"} class="size-10 rounded-full" size="icon"
        disabled={!ready || micBusy} aria-pressed={micEnabled}
        title={micEnabled ? m.live_mute() : m.live_mic()} aria-label={micEnabled ? m.live_mute() : m.live_mic()} onclick={toggleMic}>
        <span class={{ off: !micEnabled }}><Mic size={19}/></span>
      </Button>
    {/if}
    {#if canPublishVideo}
      <Button variant={camEnabled ? "secondary" : "outline"} class="size-10 rounded-full" size="icon"
        disabled={!ready || camBusy} aria-pressed={camEnabled}
        title={camEnabled ? m.live_stop_camera() : m.live_camera()} aria-label={camEnabled ? m.live_stop_camera() : m.live_camera()} onclick={toggleCam}>
        <span class={{ off: !camEnabled }}><Camera size={19}/></span>
      </Button>
    {/if}
    {#if canPublishScreen && !screenEnabled && !liveWindow.compact}
      {@render shareButton()}
    {/if}
    {#if !isHost && role !== "observer"}
      <Button size="icon" variant={handRaised ? "default" : "outline"} class="size-10 rounded-full" disabled={!ready || handPending}
        title={handRaised ? m.live_lower_hand() : m.live_raise_hand()}
        aria-label={handRaised ? m.live_lower_hand() : m.live_raise_hand()} aria-pressed={handRaised} onclick={toggleHand}>
        <ArrowUpCircle size={19}/>
      </Button>
    {/if}
    {#if !isHost}
      <Button size="sm" variant={audioOnlyMode ? "default" : "ghost"} class="h-10 rounded-full px-2.5 text-xs"
        aria-pressed={audioOnlyMode} onclick={() => {
          audioOnlyMode = !audioOnlyMode;
          toast.info(audioOnlyMode ? m.live_audio_only_toggle() : m.live_video_enabled());
        }}>
        {m.live_audio_only_toggle()}
      </Button>
    {/if}
    {#if !liveWindow.compact}
      <Button size="icon" variant="ghost" class="size-10 rounded-full"
        title={layoutMode === "grid" ? m.live_speaker_view() : m.live_grid_view()}
        aria-label={layoutMode === "grid" ? m.live_speaker_view() : m.live_grid_view()} onclick={setLayout}>
        {#if layoutMode === "grid"}<Computer size={19}/>{:else}<Grid size={19}/>{/if}
      </Button>
      {#if canPublishAudio || canPublishVideo}
        <Button size="icon" variant="ghost" class="size-10 rounded-full" disabled={!ready} title={m.live_devices()} aria-label={m.live_devices()} onclick={loadDevices}>
          <Settings size={19}/>
        </Button>
      {/if}
      <span class="mx-0.5 h-5 w-px bg-border"></span>
      <Button size="sm" variant={showingPeople ? "secondary" : "ghost"} class="h-10 gap-1.5 rounded-full px-2.5"
        aria-pressed={showingPeople} title={m.live_participants_label()} aria-label={m.live_connected({count:String(participantCount)})} onclick={() => togglePanel("participants")}>
        <Users size={19}/>{participantCount}
        {#if Object.keys(raisedHands).length}<span class="text-primary"><ArrowUpCircle size={15}/></span>{Object.keys(raisedHands).length}{/if}
      </Button>
      <Button size="sm" variant={isChat ? "secondary" : "ghost"} class="h-10 gap-1.5 rounded-full px-2.5"
        title={m.live_messages_label()} aria-label={m.live_messages_label()} aria-pressed={isChat} onclick={() => togglePanel("chat")}>
        <ChatBubble size={19}/><span class="tool-label">{m.live_messages_label()}</span>
        {#if unread > 0}<span class="rounded-full bg-primary px-1.5 text-xs text-primary-foreground">{unread}</span>{/if}
      </Button>
    {/if}
    <Button variant="destructive" size="sm" class="h-10 gap-2 rounded-full px-3" title={m.live_leave()} aria-label={m.live_leave()}
      onclick={() => { if (isConnected) leavePrompt = true; else void leaveRoom(); }}>
      <span class="rotate-[135deg]"><Phone size={18}/></span>
      <span class="tool-label">{m.live_leave()}</span>
    </Button>
  </footer>
</section>

<Dialog bind:open={sharingPrompt}>
  <DialogContent class="max-w-sm">
    <DialogHeader><DialogTitle>{m.live_share_screen()}</DialogTitle></DialogHeader>
    <DialogDescription>
      {m.live_share_notice()}
      {#if isDesktopApp}
        <span class="mt-2 block">{m.live_background_share_notice()}</span>
      {/if}
    </DialogDescription>
    <DialogFooter>
      <Button variant="outline" onclick={() => (sharingPrompt = false)}>{m.common_action_cancel()}</Button>
      <Button disabled={!ready || sharingBusy} onclick={() => void changeScreen(true)}>
        <Computer size={17}/>{m.live_share_screen()}
      </Button>
    </DialogFooter>
  </DialogContent>
</Dialog>

<Dialog bind:open={leavePrompt}>
  <DialogContent class="max-w-sm">
    <DialogHeader><DialogTitle>{m.live_leave()}</DialogTitle></DialogHeader>
    <DialogDescription>{m.live_leave_notice()}</DialogDescription>
    <DialogFooter>
      <Button variant="outline" onclick={() => (leavePrompt = false)}>{m.common_action_cancel()}</Button>
      <Button variant="destructive" onclick={leaveRoom}>{m.live_leave()}</Button>
    </DialogFooter>
  </DialogContent>
</Dialog>

{#if deviceMenuOpen}
  {#await import("./live-device-dialog.svelte") then dialog}
    <dialog.default bind:open={deviceMenuOpen} {audioInputs} {videoInputs} {selectedAudioId} {selectedVideoId}
      onSelectAudio={(id) => void selectDevice("audioinput", id)} onSelectVideo={(id) => void selectDevice("videoinput", id)} />
  {/await}
{/if}

<style>
  .classroom { container: classroom / inline-size; }
  .off { position: relative; }
  .off::after { content: ""; position: absolute; inset-inline: -2px; top: 48%; height: 2px; background: currentColor; transform: rotate(-45deg); }
  @container classroom (min-width: 42rem) { .sharing-status { display: inline-flex; } }
  @container classroom (max-width: 46rem) { .tool-label { display: none; } }
</style>
