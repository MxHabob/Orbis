<!-- @component Pre-join green room for testing camera/mic and preferences before entering a live classroom. -->
<script lang="ts">
import { onDestroy, onMount } from "svelte";
import { createLocalVideoTrack, type LocalVideoTrack } from "livekit-client";
import * as m from "#lib/paraglide/messages";
import {
  loadWebLivePreferences,
  saveWebLivePreferences,
} from "#lib/features/live/preferences";
import { Camera, Mic } from "@orbis/icons";
import { Button } from "@orbis/ui/button";

let {
  roomTitle,
  isHost,
  onJoin,
  onCancel,
}: {
  roomTitle: string;
  isHost: boolean;
  onJoin: (opts: { micOn: boolean; camOn: boolean }) => void;
  onCancel: () => void;
} = $props();

const prefs = loadWebLivePreferences();
let micOn = $state(prefs.joinMicOn);
let camOn = $state(prefs.joinCamOn);
let previewEl = $state<HTMLDivElement>();
let videoTrack: LocalVideoTrack | null = null;

async function startPreview() {
  if (!isHost || !camOn || !previewEl) return;
  try {
    videoTrack = await createLocalVideoTrack({
      deviceId: prefs.videoInputId || undefined,
    });
    const el = videoTrack.attach();
    el.className = "h-full w-full object-cover";
    previewEl.innerHTML = "";
    previewEl.appendChild(el);
  } catch {
    camOn = false;
  }
}

function stopPreview() {
  if (videoTrack) {
    videoTrack.stop();
    videoTrack.detach().forEach((el) => el.remove());
    videoTrack = null;
  }
  if (previewEl) previewEl.innerHTML = "";
}

async function toggleCam() {
  camOn = !camOn;
  saveWebLivePreferences({ ...loadWebLivePreferences(), joinCamOn: camOn });
  if (camOn) {
    await startPreview();
  } else {
    stopPreview();
  }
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

<div class="flex h-full w-full items-center justify-center bg-background p-6">
  <div class="w-full max-w-lg space-y-5 rounded-xl border border-border bg-card p-6 shadow-sm">
    <div class="space-y-1 text-center">
      <h1 class="text-lg font-semibold text-foreground">{roomTitle}</h1>
      <p class="text-xs text-muted-foreground">{m.live_title()}</p>
    </div>

    {#if isHost}
      <div
        bind:this={previewEl}
        class="flex aspect-video w-full items-center justify-center overflow-hidden rounded-lg bg-black text-xs text-muted-foreground"
      >
        {#if !camOn}
          <span>{m.live_stop_camera()}</span>
        {/if}
      </div>

      <div class="flex items-center justify-center gap-3">
        <Button
          variant={micOn ? "default" : "outline"}
          size="icon"
          class="h-11 w-11 rounded-full"
          title={micOn ? m.live_mute() : m.live_mic()}
          aria-label={micOn ? m.live_mute() : m.live_mic()}
          onclick={toggleMic}
        >
          <Mic size={18} />
        </Button>
        <Button
          variant={camOn ? "default" : "outline"}
          size="icon"
          class="h-11 w-11 rounded-full"
          title={camOn ? m.live_stop_camera() : m.live_camera()}
          aria-label={camOn ? m.live_stop_camera() : m.live_camera()}
          onclick={() => void toggleCam()}
        >
          <Camera size={18} />
        </Button>
      </div>
    {/if}

    <div class="flex items-center justify-end gap-2 pt-2">
      <Button variant="outline" onclick={onCancel}>
        {m.live_leave()}
      </Button>
      <Button
        onclick={() => {
          stopPreview();
          onJoin({ micOn: isHost ? micOn : false, camOn: isHost ? camOn : false });
        }}
      >
        {m.live_join()}
      </Button>
    </div>
  </div>
</div>
