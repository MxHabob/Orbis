<!-- @component Pre-join green room for testing camera/mic and preferences before entering a live classroom. -->
<script lang="ts">
import { onDestroy, onMount, untrack } from "svelte";
import { createLocalVideoTrack, type LocalVideoTrack } from "livekit-client";
import * as m from "#lib/paraglide/messages";
import {
  loadWebLivePreferences,
  saveWebLivePreferences,
} from "#lib/features/live/preferences";
import { Camera, Mic } from "@orbis/icons";
import { toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";

let {
  roomTitle,
  isHost,
  canPublishAudio = isHost,
  canPublishVideo = isHost,
  onJoin,
  onCancel,
}: {
  roomTitle: string;
  isHost: boolean;
  canPublishAudio?: boolean;
  canPublishVideo?: boolean;
  onJoin: (opts: { micOn: boolean; camOn: boolean }) => void;
  onCancel: () => void;
} = $props();

const prefs = loadWebLivePreferences();
let micOn = $state(untrack(() => (canPublishAudio ? prefs.joinMicOn : false)));
let camOn = $state(untrack(() => (canPublishVideo ? prefs.joinCamOn : false)));
let videoTrack = $state.raw<LocalVideoTrack | null>(null);
let previewGeneration = 0;

function attachPreview(element: HTMLVideoElement) {
  const track = videoTrack;
  if (!track) return;
  track.attach(element);
  return () => {
    track.detach(element);
  };
}

async function startPreview() {
  if (!canPublishVideo || !camOn) return;
  const generation = ++previewGeneration;
  try {
    const track = await createLocalVideoTrack({
      deviceId: prefs.videoInputId || undefined,
    });
    if (generation !== previewGeneration || !camOn) {
      track.stop();
      return;
    }
    videoTrack = track;
  } catch {
    if (generation !== previewGeneration) return;
    camOn = false;
    toast.error(m.live_device_error());
  }
}

function stopPreview() {
  previewGeneration++;
  videoTrack?.stop();
  videoTrack = null;
}

async function toggleCam() {
  camOn = !camOn;
  if (camOn) {
    await startPreview();
  } else {
    stopPreview();
  }
  saveWebLivePreferences({ ...loadWebLivePreferences(), joinCamOn: camOn });
}

function toggleMic() {
  micOn = !micOn;
  saveWebLivePreferences({ ...loadWebLivePreferences(), joinMicOn: micOn });
}

onMount(() => {
  void startPreview();
});

onDestroy(() => {
  stopPreview();
});
</script>

<div class="flex h-full min-h-0 w-full items-center justify-center overflow-y-auto bg-background p-4">
  <div class="my-auto w-full max-w-lg space-y-5 rounded-xl border border-border bg-card p-6 shadow-sm">
    <div class="space-y-1 text-center">
      <h1 class="text-lg font-semibold text-foreground">{roomTitle}</h1>
      <p class="text-xs text-muted-foreground">{m.live_title()}</p>
    </div>

    {#if canPublishAudio || canPublishVideo}
      {#if canPublishVideo}
        <div
          class="flex aspect-video max-h-[42dvh] w-full items-center justify-center overflow-hidden rounded-lg bg-black text-xs text-muted-foreground"
        >
          {#if videoTrack}
            <video {@attach attachPreview} class="h-full w-full object-cover -scale-x-100" autoplay muted playsinline></video>
          {:else if !camOn}
            <span>{m.live_camera_off()}</span>
          {/if}
        </div>
      {/if}

      <div class="flex items-center justify-center gap-3">
        {#if canPublishAudio}
          <Button
            variant={micOn ? "default" : "outline"}
            aria-pressed={micOn}
            size="icon"
            class="h-11 w-11 rounded-full"
            title={micOn ? m.live_mute() : m.live_mic()}
            aria-label={micOn ? m.live_mute() : m.live_mic()}
            onclick={toggleMic}
          >
            <Mic size={18} />
          </Button>
        {/if}
        {#if canPublishVideo}
          <Button
            variant={camOn ? "default" : "outline"}
            aria-pressed={camOn}
            size="icon"
            class="h-11 w-11 rounded-full"
            title={camOn ? m.live_stop_camera() : m.live_camera()}
            aria-label={camOn ? m.live_stop_camera() : m.live_camera()}
            onclick={() => void toggleCam()}
          >
            <Camera size={18} />
          </Button>
        {/if}
      </div>
    {/if}

    <div class="flex items-center justify-end gap-2 pt-2">
      <Button variant="outline" onclick={onCancel}>
        {m.live_leave()}
      </Button>
      <Button
        onclick={() => {
          stopPreview();
          onJoin({
            micOn: canPublishAudio ? micOn : false,
            camOn: canPublishVideo ? camOn : false,
          });
        }}
      >
        {m.live_join()}
      </Button>
    </div>
  </div>
</div>
