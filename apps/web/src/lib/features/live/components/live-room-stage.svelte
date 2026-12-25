<!-- @component Educational virtual classroom stage with bottom control bar and toggleable chat panel. -->
<script lang="ts">
import { onDestroy, onMount } from "svelte";
import {
  ConnectionQuality,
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
import LiveDeviceDialog from "#lib/features/live/components/live-device-dialog.svelte";
import SettingsBottomBar from "#lib/shared/components/settings-bottom-bar.svelte";
import {
  ArrowUpCircle,
  Camera,
  ChatBubble,
  Computer,
  Mic,
  Phone,
  Users,
} from "@orbis/icons";
import { toast } from "@orbis/ui";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";

let {
  serverUrl,
  token,
  roomTitle,
  role,
  canPublishAudio = role === "host",
  canPublishVideo = role === "host",
  canPublishScreen = role === "host",
  initialMicOn = false,
  initialCamOn = false,
  onLeave,
}: {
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
}

let room = $state<Room | null>(null);
let isConnected = $state(false);
let isConnecting = $state(true);
let micEnabled = $state(false);
let camEnabled = $state(false);
let screenEnabled = $state(false);
const initialWebPrefs = loadWebLivePreferences();
let handRaised = $state(false);
let chatOpen = $state(initialWebPrefs.chatOpen);
let controlsAwake = $state(true);
let barHovered = $state(false);
let barFocused = $state(false);
let idleTimer: ReturnType<typeof setTimeout> | null = null;
let participantCount = $state(1);
let participantList = $state<
  {
    identity: string;
    name: string;
    isLocal: boolean;
    isSpeaking: boolean;
    micOn: boolean;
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
let raisedHands = $state<string[]>([]);
let chatMessages = $state<ChatMessage[]>([]);
let chatInput = $state("");
let videoStageEl = $state<HTMLDivElement>();

function syncParticipants(lkRoom: Room) {
  const local = lkRoom.localParticipant;
  const list = [
    {
      identity: local.identity,
      name: local.name || local.identity,
      isLocal: true,
      isSpeaking: local.isSpeaking,
      micOn: local.isMicrophoneEnabled,
    },
    ...Array.from(lkRoom.remoteParticipants.values()).map((p) => ({
      identity: p.identity,
      name: p.name || p.identity,
      isLocal: false,
      isSpeaking: p.isSpeaking,
      micOn: p.isMicrophoneEnabled,
    })),
  ];
  participantList = list;
  participantCount = list.length;
}

const isHost = $derived(role === "host");
const showBottomBar = $derived(
  !isConnected || isConnecting || controlsAwake || barHovered || barFocused,
);

function wakeControls() {
  controlsAwake = true;
  if (idleTimer) clearTimeout(idleTimer);
  idleTimer = setTimeout(() => {
    controlsAwake = false;
  }, 3500);
}

function attachMediaTrack(track: Track, participantIdentity: string) {
  if (!videoStageEl) return;
  const el = track.attach();
  el.dataset.lkParticipant = participantIdentity;
  el.dataset.lkKind = track.kind;
  if (track.kind === Track.Kind.Video) {
    el.className = "h-full w-full object-contain bg-black";
    const wrapper = document.createElement("div");
    wrapper.className =
      "relative aspect-video cursor-pointer overflow-hidden rounded-md border border-border bg-black transition-all";
    wrapper.dataset.lkTrackSid = track.sid ?? participantIdentity;
    wrapper.dataset.lkParticipantWrapper = participantIdentity;
    wrapper.onclick = () => {
      wrapper.classList.toggle("col-span-full");
    };
    const badge = document.createElement("span");
    badge.className =
      "absolute bottom-2 start-2 rounded bg-black/70 px-2 py-0.5 text-xs text-white";
    badge.textContent = participantIdentity;
    wrapper.appendChild(el);
    wrapper.appendChild(badge);
    videoStageEl.appendChild(wrapper);
  } else {
    el.className = "hidden";
    videoStageEl.appendChild(el);
  }
}

function detachMediaTrack(track: Track) {
  const elements = track.detach();
  for (const el of elements) {
    const parent = el.parentElement;
    el.remove();
    if (parent && parent.dataset.lkTrackSid) {
      parent.remove();
    }
  }
}

async function connectRoom() {
  isConnecting = true;
  const lkRoom = new Room({
    adaptiveStream: true,
    dynacast: true,
  });

  lkRoom.on(RoomEvent.Connected, async () => {
    isConnected = true;
    isConnecting = false;
    syncParticipants(lkRoom);
    if (canPublishAudio || canPublishVideo) {
      if (canPublishAudio && selectedAudioId) {
        await lkRoom
          .switchActiveDevice("audioinput", selectedAudioId)
          .catch(() => {});
      }
      if (canPublishVideo && selectedVideoId) {
        await lkRoom
          .switchActiveDevice("videoinput", selectedVideoId)
          .catch(() => {});
      }
      if (canPublishAudio && initialMicOn) {
        await lkRoom.localParticipant
          .setMicrophoneEnabled(true)
          .catch(() => {});
        micEnabled = lkRoom.localParticipant.isMicrophoneEnabled;
      }
      if (canPublishVideo && initialCamOn) {
        const pub = await lkRoom.localParticipant
          .setCameraEnabled(true)
          .catch(() => undefined);
        camEnabled = lkRoom.localParticipant.isCameraEnabled;
        if (pub?.track) {
          attachMediaTrack(pub.track, lkRoom.localParticipant.identity);
        }
      }
    }
  });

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

  lkRoom.on(RoomEvent.Reconnecting, () => {
    isConnecting = true;
  });

  lkRoom.on(RoomEvent.Reconnected, () => {
    isConnecting = false;
    isConnected = true;
  });

  lkRoom.on(RoomEvent.Disconnected, () => {
    isConnected = false;
  });

  lkRoom.on(RoomEvent.ParticipantConnected, () => {
    syncParticipants(lkRoom);
  });

  lkRoom.on(RoomEvent.ParticipantDisconnected, (p: RemoteParticipant) => {
    raisedHands = raisedHands.filter((id) => id !== p.identity);
    syncParticipants(lkRoom);
  });

  lkRoom.on(RoomEvent.TrackMuted, () => syncParticipants(lkRoom));
  lkRoom.on(RoomEvent.TrackUnmuted, () => syncParticipants(lkRoom));

  lkRoom.on(RoomEvent.ActiveSpeakersChanged, (speakers: Participant[]) => {
    syncParticipants(lkRoom);
    if (!videoStageEl) return;
    const speakerIds = new Set(speakers.map((s) => s.identity));
    for (const el of videoStageEl.querySelectorAll<HTMLElement>(
      "[data-lk-participant-wrapper]",
    )) {
      const id = el.dataset.lkParticipantWrapper ?? "";
      if (speakerIds.has(id)) {
        el.classList.add("ring-2", "ring-success");
      } else {
        el.classList.remove("ring-2", "ring-success");
      }
    }
  });

  lkRoom.registerTextStreamHandler(
    "lk.chat",
    async (reader, participantInfo) => {
      const text = await reader.readAll();
      if (!text.trim()) return;
      chatMessages = [
        ...chatMessages,
        {
          id: crypto.randomUUID(),
          sender: participantInfo.identity,
          text,
          at: new Date().toLocaleTimeString(),
        },
      ];
    },
  );

  lkRoom.on(
    RoomEvent.TrackSubscribed,
    (
      track: RemoteTrack,
      _pub: RemoteTrackPublication,
      participant: RemoteParticipant,
    ) => {
      attachMediaTrack(track, participant.identity);
    },
  );

  lkRoom.on(RoomEvent.TrackUnsubscribed, (track: RemoteTrack) => {
    detachMediaTrack(track);
  });

  lkRoom.on(
    RoomEvent.DataReceived,
    (payload: Uint8Array, participant?: RemoteParticipant) => {
      try {
        const msg = JSON.parse(new TextDecoder().decode(payload));
        const sender = participant?.identity ?? "System";
        if (msg.type === "chat" && typeof msg.text === "string") {
          chatMessages = [
            ...chatMessages,
            {
              id: crypto.randomUUID(),
              sender,
              text: msg.text,
              at: new Date().toLocaleTimeString(),
            },
          ];
        } else if (msg.type === "hand") {
          if (msg.raised) {
            if (!raisedHands.includes(sender)) {
              raisedHands = [...raisedHands, sender];
            }
          } else {
            raisedHands = raisedHands.filter((id) => id !== sender);
          }
        }
      } catch {
        // Ignore malformed data channel messages
      }
    },
  );

  try {
    await lkRoom.connect(serverUrl, token);
    room = lkRoom;
  } catch (err) {
    isConnecting = false;
    const rawDetail = err instanceof Error ? err.message : String(err ?? "");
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
    console.error("Orbis Live connect error:", serverUrl, err);
  }
}

async function toggleMic() {
  if (!room || !isConnected) {
    toast.info(m.live_connecting());
    return;
  }
  try {
    const next = !micEnabled;
    await room.localParticipant.setMicrophoneEnabled(next);
    micEnabled = next;
  } catch (err) {
    toast.error(err instanceof Error ? err.message : m.live_connect_failed());
  }
}

async function toggleCam() {
  if (!room || !isConnected) {
    toast.info(m.live_connecting());
    return;
  }
  try {
    const next = !camEnabled;
    const pub = await room.localParticipant.setCameraEnabled(next);
    camEnabled = next;
    if (next && pub?.track) {
      attachMediaTrack(pub.track, room.localParticipant.identity);
    } else if (!next && pub?.track) {
      detachMediaTrack(pub.track);
    }
  } catch (err) {
    toast.error(err instanceof Error ? err.message : m.live_connect_failed());
  }
}

async function toggleScreen() {
  if (!room || !isConnected) {
    toast.info(m.live_connecting());
    return;
  }
  try {
    const next = !screenEnabled;
    const pub = await room.localParticipant.setScreenShareEnabled(next);
    screenEnabled = next;
    if (next && pub?.track) {
      attachMediaTrack(pub.track, room.localParticipant.identity);
    } else if (!next && pub?.track) {
      detachMediaTrack(pub.track);
    }
  } catch (err) {
    toast.error(err instanceof Error ? err.message : m.live_connect_failed());
  }
}

async function toggleHand() {
  if (!room) return;
  const next = !handRaised;
  handRaised = next;
  const bytes = new TextEncoder().encode(
    JSON.stringify({ type: "hand", raised: next }),
  );
  await room.localParticipant.publishData(bytes, { reliable: true });
}

async function sendChat() {
  if (!room) return;
  const text = chatInput.trim();
  if (!text) return;
  await room.localParticipant.sendText(text, { topic: "lk.chat" });
  chatMessages = [
    ...chatMessages,
    {
      id: crypto.randomUUID(),
      sender: m.live_me(),
      text,
      at: new Date().toLocaleTimeString(),
    },
  ];
  chatInput = "";
}

async function leaveRoom() {
  if (room) {
    await room.disconnect();
    room = null;
  }
  onLeave();
}

async function loadDevices() {
  try {
    audioInputs = await Room.getLocalDevices("audioinput");
    videoInputs = await Room.getLocalDevices("videoinput");
  } catch {
    // Device enumeration unsupported or permission not granted yet
  }
}

async function selectAudioInput(deviceId: string) {
  selectedAudioId = deviceId;
  saveWebLivePreferences({
    ...loadWebLivePreferences(),
    chatOpen,
    sidebarTab,
    layoutMode,
    audioInputId: deviceId,
    videoInputId: selectedVideoId || undefined,
  });
  if (room) {
    await room.switchActiveDevice("audioinput", deviceId).catch(() => {});
  }
}

async function selectVideoInput(deviceId: string) {
  selectedVideoId = deviceId;
  saveWebLivePreferences({
    ...loadWebLivePreferences(),
    chatOpen,
    sidebarTab,
    layoutMode,
    audioInputId: selectedAudioId || undefined,
    videoInputId: deviceId,
  });
  if (room) {
    await room.switchActiveDevice("videoinput", deviceId).catch(() => {});
  }
}

function handleWindowKeydown(e: KeyboardEvent) {
  wakeControls();
  const target = e.target as HTMLElement | null;
  if (
    target &&
    (target.tagName === "INPUT" ||
      target.tagName === "TEXTAREA" ||
      target.isContentEditable)
  ) {
    return;
  }
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "d" && isHost) {
    e.preventDefault();
    void toggleMic();
  } else if (
    (e.ctrlKey || e.metaKey) &&
    e.key.toLowerCase() === "e" &&
    isHost
  ) {
    e.preventDefault();
    void toggleCam();
  }
}

onMount(() => {
  wakeControls();
  void loadDevices();
  void connectRoom();
});

onDestroy(() => {
  if (idleTimer) clearTimeout(idleTimer);
  if (room) {
    void room.disconnect();
  }
});
</script>

<svelte:window
  onpointermove={wakeControls}
  ontouchstart={wakeControls}
  onkeydown={handleWindowKeydown}
/>

<div class="flex h-full w-full flex-col overflow-hidden bg-background">
  <header class="flex shrink-0 items-center justify-between gap-3 px-5 py-2.5">
    <div class="flex min-w-0 items-center gap-2">
      <span
        class="h-2 w-2 shrink-0 rounded-full {isConnected
          ? 'bg-success'
          : isConnecting
            ? 'bg-warning'
            : 'bg-muted-foreground'}"
      ></span>
      <h1 class="truncate text-sm font-medium text-foreground/90">{roomTitle}</h1>
    </div>

    <div class="flex items-center gap-2">
      <span
        class="h-2 w-2 shrink-0 rounded-full {connectionQuality === ConnectionQuality.Poor
          ? 'bg-destructive'
          : connectionQuality === ConnectionQuality.Good
            ? 'bg-warning'
            : 'bg-success'}"
        title={String(connectionQuality)}
      ></span>
      <span class="shrink-0 rounded-full bg-muted/60 px-2.5 py-0.5 text-xs text-muted-foreground">
        {#if isConnecting}
          {m.live_connecting()}
        {:else if isConnected}
          {m.live_connected({ count: String(participantCount) })}
        {:else}
          {m.live_disconnected()}
        {/if}
      </span>
    </div>
  </header>

  <div class="flex min-h-0 flex-1 overflow-hidden">
    <div
      bind:this={videoStageEl}
      class="grid min-h-0 flex-1 content-center gap-3 overflow-y-auto bg-muted/20 p-3 sm:p-4 {layoutMode === 'speaker'
        ? 'grid-cols-1'
        : 'grid-cols-1 md:grid-cols-2 xl:grid-cols-3'}"
    >
      {#if isConnecting}
        <div class="col-span-full flex items-center justify-center py-12 text-sm text-muted-foreground">
          {m.live_initializing()}
        </div>
      {/if}
    </div>

    {#if chatOpen}
      <aside class="fixed inset-x-0 bottom-0 top-12 z-30 flex flex-col border-t border-border bg-card md:static md:inset-auto md:w-80 md:shrink-0 md:border-s md:border-t-0">
        <div class="flex items-center justify-between border-b border-border px-4 py-2.5">
          <div class="flex items-center gap-1.5">
            <Button
              size="xs"
              variant={sidebarTab === "chat" ? "default" : "ghost"}
              onclick={() => (sidebarTab = "chat")}
            >
              {m.live_chat_title()}
            </Button>
            <Button
              size="xs"
              variant={sidebarTab === "participants" ? "default" : "ghost"}
              onclick={() => (sidebarTab = "participants")}
            >
              {participantCount}
            </Button>
          </div>
          {#if raisedHands.length > 0}
            <Badge variant="secondary">
              {m.live_raised_hands()} {raisedHands.length}
            </Badge>
          {/if}
        </div>

        {#if raisedHands.length > 0}
          <div class="border-b border-border bg-muted/40 px-4 py-2 text-xs text-muted-foreground">
            {raisedHands.join(", ")}
          </div>
        {/if}

        {#if sidebarTab === "participants"}
          <div class="min-h-0 flex-1 space-y-2 overflow-y-auto p-3 text-xs">
            {#each participantList as p, idx (`${p.identity}-${p.isLocal ? "local" : "remote"}-${idx}`)}
              <div class="flex items-center justify-between rounded-md border border-border/60 bg-muted/20 px-3 py-2">
                <div class="flex min-w-0 items-center gap-2">
                  <span
                    class="h-2 w-2 shrink-0 rounded-full {p.isSpeaking
                      ? 'bg-success'
                      : 'bg-muted-foreground/40'}"
                  ></span>
                  <span class="truncate font-medium text-foreground">
                    {p.isLocal ? `${p.name} (${m.live_me()})` : p.name}
                  </span>
                </div>
                <div class="flex items-center gap-1.5">
                  {#if raisedHands.includes(p.identity)}
                    <Badge variant="secondary">{m.live_raised_hands()}</Badge>
                  {/if}
                  <span class="text-[11px] text-muted-foreground">
                    {p.micOn ? m.live_mic() : m.live_mute()}
                  </span>
                </div>
              </div>
            {/each}
          </div>
        {:else}
          <div class="min-h-0 flex-1 space-y-3 overflow-y-auto p-4 text-xs">
            {#each chatMessages as item (item.id)}
              <div class="space-y-0.5">
                <div class="flex items-center justify-between text-muted-foreground">
                  <span class="font-medium text-foreground">{item.sender}</span>
                  <span class="text-[11px]">{item.at}</span>
                </div>
                <p class="leading-relaxed text-foreground/90">{item.text}</p>
              </div>
            {/each}
          </div>

          <form
            class="flex gap-2 border-t border-border p-3"
            onsubmit={(e) => {
              e.preventDefault();
              void sendChat();
            }}
          >
            <Input
              type="text"
              bind:value={chatInput}
              placeholder={m.live_chat_placeholder()}
              class="h-8 flex-1 text-xs"
            />
            <Button type="submit" size="sm">
              {m.live_send()}
            </Button>
          </form>
        {/if}
      </aside>
    {/if}
  </div>

  <div
    role="presentation"
    class="transition-all duration-200 {showBottomBar
      ? 'opacity-100 translate-y-0'
      : 'pointer-events-none opacity-0 translate-y-3'}"
    onpointerenter={() => (barHovered = true)}
    onpointerleave={() => {
      barHovered = false;
      wakeControls();
    }}
    onfocusin={() => (barFocused = true)}
    onfocusout={() => {
      barFocused = false;
      wakeControls();
    }}
  >
    <SettingsBottomBar
      visible={true}
      isDirty={true}
      statusVariant={isConnected ? "emerald" : isConnecting ? "amber" : "rose"}
      message={isConnecting
        ? m.live_connecting()
        : isConnected
          ? m.live_connected({ count: String(participantCount) })
          : m.live_disconnected()}
    >
      {#snippet actions()}
        {#if canPublishAudio}
          <Button
            variant={micEnabled ? "default" : "outline"}
            size="icon"
            class="h-9 w-9 rounded-full"
            title={micEnabled ? m.live_mute() : m.live_mic()}
            aria-label={micEnabled ? m.live_mute() : m.live_mic()}
            onclick={toggleMic}
          >
            <Mic size={16} />
          </Button>
        {/if}
        {#if canPublishVideo}
          <Button
            variant={camEnabled ? "default" : "outline"}
            size="icon"
            class="h-9 w-9 rounded-full"
            title={camEnabled ? m.live_stop_camera() : m.live_camera()}
            aria-label={camEnabled ? m.live_stop_camera() : m.live_camera()}
            onclick={toggleCam}
          >
            <Camera size={16} />
          </Button>
        {/if}
        {#if canPublishScreen}
          <Button
            variant={screenEnabled ? "default" : "outline"}
            size="icon"
            class="h-9 w-9 rounded-full"
            title={screenEnabled ? m.live_stop_share() : m.live_share_screen()}
            aria-label={screenEnabled ? m.live_stop_share() : m.live_share_screen()}
            onclick={toggleScreen}
          >
            <Computer size={16} />
          </Button>
        {/if}
        {#if !isHost && role !== "observer"}
          <Button
            variant={handRaised ? "default" : "outline"}
            size="icon"
            class="h-9 w-9 rounded-full"
            title={handRaised ? m.live_lower_hand() : m.live_raise_hand()}
            aria-label={handRaised ? m.live_lower_hand() : m.live_raise_hand()}
            onclick={toggleHand}
          >
            <ArrowUpCircle size={16} />
          </Button>
        {/if}

        <Button
          variant={layoutMode === "speaker" ? "secondary" : "outline"}
          size="icon"
          class="h-9 w-9 rounded-full"
          title={layoutMode === "speaker" ? m.live_speaker_view() : m.live_grid_view()}
          aria-label={layoutMode === "speaker" ? m.live_speaker_view() : m.live_grid_view()}
          onclick={() => {
            layoutMode = layoutMode === "grid" ? "speaker" : "grid";
            saveWebLivePreferences({
              ...loadWebLivePreferences(),
              chatOpen,
              sidebarTab,
              layoutMode,
            });
          }}
        >
          <Computer size={16} />
        </Button>

        {#if (canPublishAudio || canPublishVideo) && (audioInputs.length > 0 || videoInputs.length > 0)}
          <Button
            variant={deviceMenuOpen ? "secondary" : "outline"}
            size="icon"
            class="h-9 w-9 rounded-full"
            title={m.live_devices()}
            aria-label={m.live_devices()}
            onclick={() => {
              deviceMenuOpen = !deviceMenuOpen;
              if (deviceMenuOpen) void loadDevices();
            }}
          >
            <ArrowUpCircle size={16} />
          </Button>
        {/if}

        <Button
          variant={chatOpen && sidebarTab === "participants" ? "secondary" : "outline"}
          size="icon"
          class="h-9 w-9 rounded-full"
          title={String(participantCount)}
          aria-label={String(participantCount)}
          onclick={() => {
            if (chatOpen && sidebarTab === "participants") {
              chatOpen = false;
            } else {
              sidebarTab = "participants";
              chatOpen = true;
            }
            saveWebLivePreferences({
              ...loadWebLivePreferences(),
              chatOpen,
              sidebarTab,
            });
          }}
        >
          <Users size={16} />
        </Button>

        <Button
          variant={chatOpen && sidebarTab === "chat" ? "secondary" : "outline"}
          size="icon"
          class="h-9 w-9 rounded-full"
          title={m.live_chat_title()}
          aria-label={m.live_chat_title()}
          onclick={() => {
            if (chatOpen && sidebarTab === "chat") {
              chatOpen = false;
            } else {
              sidebarTab = "chat";
              chatOpen = true;
            }
            saveWebLivePreferences({
              ...loadWebLivePreferences(),
              chatOpen,
              sidebarTab,
            });
          }}
        >
          <ChatBubble size={16} />
        </Button>

        <Button
          variant="destructive"
          size="sm"
          class="h-9 rounded-full px-4"
          title={m.live_leave()}
          aria-label={m.live_leave()}
          onclick={leaveRoom}
        >
          <Phone size={16} />
        </Button>
      {/snippet}
    </SettingsBottomBar>
  </div>
</div>

<LiveDeviceDialog
  bind:open={deviceMenuOpen}
  {audioInputs}
  {videoInputs}
  {selectedAudioId}
  {selectedVideoId}
  onSelectAudio={(id) => void selectAudioInput(id)}
  onSelectVideo={(id) => void selectVideoInput(id)}
/>
