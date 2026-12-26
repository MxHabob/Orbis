<!-- @component LiveKit owns media streams. Svelte owns each tile and its lifetime. -->
<script lang="ts">
import { Track } from "livekit-client";
import { Pin, PinSlash, Mic, Users } from "@orbis/icons";
import * as m from "#lib/paraglide/messages";

interface MediaEntry {
  track: Track;
  identity: string;
  name: string;
  local: boolean;
}

let {
  published,
  participants,
  speakerMode,
  connecting,
  roomTitle,
}: {
  published: MediaEntry[];
  participants: { identity: string; isSpeaking: boolean }[];
  speakerMode: boolean;
  connecting: boolean;
  roomTitle: string;
} = $props();

let pinned = $state<Track | null>(null);
const videos = $derived(
  published.filter((item) => item.track.kind === Track.Kind.Video),
);
const audio = $derived(
  published.filter((item) => item.track.kind === Track.Kind.Audio),
);
const speaking = $derived(
  new Set(participants.filter((p) => p.isSpeaking).map((p) => p.identity)),
);
const primary = $derived(
  videos.find((item) => item.track === pinned) ??
    videos.find((item) => item.track.source === Track.Source.ScreenShare) ??
    (speakerMode
      ? (videos.find((item) => !item.local && speaking.has(item.identity)) ??
        videos[0])
      : undefined),
);

function media(track: Track) {
  return (element: HTMLMediaElement) => {
    track.attach(element);
    return () => {
      track.detach(element);
    };
  };
}
</script>

{#each audio as item (item.track)}
  <audio {@attach media(item.track)} autoplay></audio>
{/each}

<div class={["stage", { focused: primary != null, single: videos.length === 1 }]}>
  {#each videos as item (item.track)}
    {@const selected = pinned === item.track}
    {@const sharing = item.track.source === Track.Source.ScreenShare}
    <button
      type="button"
      class={[
        "group relative isolate overflow-hidden rounded-xl bg-black focus-visible:outline-2 focus-visible:outline-primary",
        { primary: primary === item, "ring-2 ring-success": speaking.has(item.identity) },
      ]}
      aria-pressed={selected}
      aria-label={`${selected ? m.live_unpin_video() : m.live_pin_video()} · ${item.name}`}
      onclick={() => (pinned = selected ? null : item.track)}
    >
      <video
        {@attach media(item.track)}
        class={["absolute inset-0 size-full object-contain", { "-scale-x-100": item.local }]}
        data-remote={!item.local}
        autoplay muted playsinline
      ></video>
      <span class="absolute bottom-2 start-2 flex max-w-[calc(100%-3rem)] items-center gap-1.5 rounded-md bg-black/70 px-2 py-1 text-xs text-white">
        {#if speaking.has(item.identity)}<Mic size={14} />{/if}
        <bdi class="truncate">{item.name}</bdi>
        {#if sharing}<span class="shrink-0">· {m.live_share_screen()}</span>{/if}
      </span>
      <span class="absolute end-2 top-2 rounded-full bg-black/60 p-1.5 text-white transition-opacity {selected ? '' : 'opacity-0 group-hover:opacity-100 group-focus-visible:opacity-100'}">
        {#if selected}<PinSlash size={16} />{:else}<Pin size={16} />{/if}
      </span>
    </button>
  {:else}
    <div class="col-span-full flex min-w-0 flex-col items-center justify-center gap-3 self-center px-4 text-center">
      <div class="rounded-full bg-primary/10 p-4 text-primary"><Users size={32}/></div>
      <h2 class="max-w-full truncate text-lg font-semibold">{roomTitle}</h2>
      <p class="text-sm text-muted-foreground">{connecting ? m.live_initializing() : m.live_audio_only()}</p>
    </div>
  {/each}
</div>

<style>
  .stage {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 16rem), 1fr));
    grid-auto-rows: minmax(min(100%, 10rem), 1fr);
    gap: .625rem;
    min-width: 0;
    min-height: 0;
    height: 100%;
    padding: .75rem;
    overflow: auto;
    overscroll-behavior: contain;
  }
  .stage.focused:not(.single) {
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 10rem), 1fr));
    grid-template-rows: minmax(min(100%, 10rem), 1fr);
    grid-auto-rows: minmax(5rem, 22%);
  }
  .primary { order: -1; grid-column: 1 / -1; }
  .single { grid-template-columns: 1fr; grid-template-rows: 1fr; }
  @container classroom (max-width: 35rem) {
    .stage { padding: .375rem; gap: .375rem; }
    .stage.focused:not(.single) { grid-template-rows: minmax(min(100%, 9rem), 1fr); }
  }
</style>
