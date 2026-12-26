<!-- @component Device selection dialog using @orbis/ui Dialog and Button primitives. -->
<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { Button } from "@orbis/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@orbis/ui/dialog";

let {
  open = $bindable(false),
  audioInputs,
  videoInputs,
  selectedAudioId,
  selectedVideoId,
  onSelectAudio,
  onSelectVideo,
}: {
  open?: boolean;
  audioInputs: MediaDeviceInfo[];
  videoInputs: MediaDeviceInfo[];
  selectedAudioId: string;
  selectedVideoId: string;
  onSelectAudio: (deviceId: string) => void;
  onSelectVideo: (deviceId: string) => void;
} = $props();
</script>

<Dialog bind:open>
  <DialogContent class="max-h-[85dvh] max-w-sm overflow-y-auto">
    <DialogHeader>
      <DialogTitle>{m.live_devices()}</DialogTitle>
    </DialogHeader>
    <div class="space-y-4 py-2 text-xs">
      {#if audioInputs.length > 0}
        <div class="space-y-1.5">
          <p class="font-semibold text-muted-foreground">{m.live_mic()}</p>
          <div class="space-y-1">
            {#each audioInputs as dev, idx (dev.deviceId || `audio-${idx}`)}
              <Button
                variant={selectedAudioId === dev.deviceId ? "default" : "outline"}
                size="sm"
                class="min-h-10 w-full justify-start truncate"
                onclick={() => {
                  onSelectAudio(dev.deviceId);
                  open = false;
                }}
              >
                <bdi class="truncate">{dev.label || `${m.live_mic()} ${idx + 1}`}</bdi>
              </Button>
            {/each}
          </div>
        </div>
      {/if}
      {#if videoInputs.length > 0}
        <div class="space-y-1.5">
          <p class="font-semibold text-muted-foreground">{m.live_camera()}</p>
          <div class="space-y-1">
            {#each videoInputs as dev, idx (dev.deviceId || `video-${idx}`)}
              <Button
                variant={selectedVideoId === dev.deviceId ? "default" : "outline"}
                size="sm"
                class="min-h-10 w-full justify-start truncate"
                onclick={() => {
                  onSelectVideo(dev.deviceId);
                  open = false;
                }}
              >
                <bdi class="truncate">{dev.label || `${m.live_camera()} ${idx + 1}`}</bdi>
              </Button>
            {/each}
          </div>
        </div>
      {/if}
    </div>
  </DialogContent>
</Dialog>
