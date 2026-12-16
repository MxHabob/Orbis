<script lang="ts">
import { onDestroy, onMount } from "svelte";
import {
  Room,
  RoomEvent,
  Track,
  type RemoteParticipant,
  type RemoteTrack,
  type RemoteTrackPublication,
} from "livekit-client";
import * as m from "$lib/paraglide/messages";
import { toast } from "@orbis/ui";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Card } from "@orbis/ui/card";
import { Input } from "@orbis/ui/input";

let {
  serverUrl,
  token,
  roomName,
  role,
  onLeave,
}: {
  serverUrl: string;
  token: string;
  roomName: string;
  role: string;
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
let handRaised = $state(false);
let participantCount = $state(1);
let raisedHands = $state<string[]>([]);
let chatMessages = $state<ChatMessage[]>([]);
let chatInput = $state("");
let videoStageEl = $state<HTMLDivElement>();

const isHost = $derived(role === "host");

function attachMediaTrack(track: Track, participantIdentity: string) {
  if (!videoStageEl) return;
  const el = track.attach();
  el.dataset.lkParticipant = participantIdentity;
  el.dataset.lkKind = track.kind;
  if (track.kind === Track.Kind.Video) {
    el.className = "w-full h-full object-contain rounded-md bg-black";
    const wrapper = document.createElement("div");
    wrapper.className =
      "relative aspect-video rounded-md overflow-hidden border border-border bg-black";
    wrapper.dataset.lkTrackSid = track.sid ?? participantIdentity;
    const badge = document.createElement("span");
    badge.className =
      "absolute bottom-2 start-2 px-2 py-0.5 text-xs rounded bg-black/70 text-white";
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

  lkRoom.on(RoomEvent.Connected, () => {
    isConnected = true;
    isConnecting = false;
    participantCount = lkRoom.remoteParticipants.size + 1;
  });

  lkRoom.on(RoomEvent.Disconnected, () => {
    isConnected = false;
  });

  lkRoom.on(RoomEvent.ParticipantConnected, () => {
    participantCount = lkRoom.remoteParticipants.size + 1;
  });

  lkRoom.on(RoomEvent.ParticipantDisconnected, (p: RemoteParticipant) => {
    participantCount = lkRoom.remoteParticipants.size + 1;
    raisedHands = raisedHands.filter((id) => id !== p.identity);
  });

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
    toast.error(m.live_connect_failed());
    console.error("LiveKit connect error:", err);
  }
}

async function toggleMic() {
  if (!room) return;
  const next = !micEnabled;
  await room.localParticipant.setMicrophoneEnabled(next);
  micEnabled = next;
}

async function toggleCam() {
  if (!room) return;
  const next = !camEnabled;
  const pub = await room.localParticipant.setCameraEnabled(next);
  camEnabled = next;
  if (next && pub?.track) {
    attachMediaTrack(pub.track, room.localParticipant.identity);
  } else if (!next && pub?.track) {
    detachMediaTrack(pub.track);
  }
}

async function toggleScreen() {
  if (!room) return;
  const next = !screenEnabled;
  const pub = await room.localParticipant.setScreenShareEnabled(next);
  screenEnabled = next;
  if (next && pub?.track) {
    attachMediaTrack(pub.track, room.localParticipant.identity);
  } else if (!next && pub?.track) {
    detachMediaTrack(pub.track);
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
  const bytes = new TextEncoder().encode(
    JSON.stringify({ type: "chat", text }),
  );
  await room.localParticipant.publishData(bytes, { reliable: true });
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

onMount(() => {
  void connectRoom();
});

onDestroy(() => {
  if (room) {
    void room.disconnect();
  }
});
</script>

<Card class="flex flex-col gap-4 p-4">
  <div class="flex flex-wrap items-center justify-between gap-2 border-b border-border pb-3">
    <div>
      <h2 class="text-base font-semibold text-foreground">
        {m.live_room_title()} · {roomName}
      </h2>
      <p class="text-xs text-muted-foreground">
        {#if isConnecting}
          {m.live_connecting()}
        {:else if isConnected}
          {m.live_connected({ count: String(participantCount) })}
        {:else}
          {m.live_disconnected()}
        {/if}
      </p>
    </div>

    <div class="flex flex-wrap items-center gap-2">
      {#if isHost}
        <Button variant={micEnabled ? "default" : "outline"} size="sm" onclick={toggleMic}>
          {micEnabled ? m.live_mute() : m.live_mic()}
        </Button>
        <Button variant={camEnabled ? "default" : "outline"} size="sm" onclick={toggleCam}>
          {camEnabled ? m.live_stop_camera() : m.live_camera()}
        </Button>
        <Button variant={screenEnabled ? "default" : "outline"} size="sm" onclick={toggleScreen}>
          {screenEnabled ? m.live_stop_share() : m.live_share_screen()}
        </Button>
      {:else}
        <Button variant={handRaised ? "default" : "outline"} size="sm" onclick={toggleHand}>
          {handRaised ? m.live_lower_hand() : m.live_raise_hand()}
        </Button>
      {/if}
      <Button variant="destructive" size="sm" onclick={leaveRoom}>
        {m.live_leave()}
      </Button>
    </div>
  </div>

  <div class="grid grid-cols-1 gap-4 lg:grid-cols-3">
    <div
      bind:this={videoStageEl}
      class="lg:col-span-2 grid grid-cols-1 sm:grid-cols-2 gap-3 min-h-[300px] rounded-md border border-border bg-muted/30 p-3"
    >
      {#if isConnecting}
        <div class="col-span-full flex items-center justify-center text-sm text-muted-foreground">
          {m.live_initializing()}
        </div>
      {/if}
    </div>

    <Card class="flex flex-col justify-between p-3 gap-3 bg-background">
      <div>
        <h3 class="text-sm font-medium text-foreground mb-2">
          {m.live_chat_title()}
        </h3>
        {#if raisedHands.length > 0}
          <div class="mb-2 flex flex-wrap gap-1">
            <Badge variant="secondary">
              {m.live_raised_hands()} {raisedHands.join(", ")}
            </Badge>
          </div>
        {/if}
        <div class="max-h-60 overflow-y-auto space-y-2 text-xs">
          {#each chatMessages as item (item.id)}
            <div class="rounded border border-border/60 bg-card p-2">
              <div class="flex justify-between text-muted-foreground mb-0.5">
                <span class="font-medium text-foreground">{item.sender}</span>
                <span>{item.at}</span>
              </div>
              <p class="text-foreground">{item.text}</p>
            </div>
          {/each}
        </div>
      </div>

      <form
        class="flex gap-2"
        onsubmit={(e) => {
          e.preventDefault();
          void sendChat();
        }}
      >
        <Input
          type="text"
          bind:value={chatInput}
          placeholder={m.live_chat_placeholder()}
          class="flex-1 h-8 text-xs"
        />
        <Button type="submit" size="sm">
          {m.live_send()}
        </Button>
      </form>
    </Card>
  </div>
</Card>
