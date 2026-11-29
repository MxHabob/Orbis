<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { onMount } from "svelte";
import { api } from "$lib/api/client";
import type { ReleaseChangelogItem } from "$lib/api/types";
import { Badge } from "@orbis/ui/badge";
import { MULVERSE_URLS } from "@orbis/utils";

const BANNER_TONES = [
  {
    bar: "bg-primary/12 border-primary/20 text-foreground",
    dot: "bg-primary",
    link: "text-primary",
  },
  {
    bar: "bg-lime-500/12 border-lime-500/25 text-foreground",
    dot: "bg-lime-500",
    link: "text-lime-700 dark:text-lime-400",
  },
  {
    bar: "bg-violet-500/12 border-violet-500/25 text-foreground",
    dot: "bg-violet-500",
    link: "text-violet-700 dark:text-violet-400",
  },
  {
    bar: "bg-sky-500/12 border-sky-500/25 text-foreground",
    dot: "bg-sky-500",
    link: "text-sky-700 dark:text-sky-400",
  },
  {
    bar: "bg-emerald-500/12 border-emerald-500/25 text-foreground",
    dot: "bg-emerald-500",
    link: "text-emerald-700 dark:text-emerald-400",
  },
  {
    bar: "bg-pink-500/12 border-pink-500/25 text-foreground",
    dot: "bg-pink-500",
    link: "text-pink-700 dark:text-pink-400",
  },
] as const;

const STORAGE_KEY = "orbis:login_banner_tone_idx";

let latestRelease = $state<ReleaseChangelogItem | null>(null);
let toneIndex = $state(0);

const tone = $derived(BANNER_TONES[toneIndex % BANNER_TONES.length]!);
const MULVERSE_WEBSITE = MULVERSE_URLS.website;

const versionTag = $derived(
  latestRelease?.version
    ? latestRelease.version.startsWith("v")
      ? latestRelease.version
      : `v${latestRelease.version}`
    : "",
);

const distinctTitle = $derived.by(() => {
  if (!latestRelease?.title) return "";
  const title = latestRelease.title.trim();
  const normalizedTitle = title.toLowerCase().replace(/^v/, "");
  const normalizedVersion = (latestRelease.version || "")
    .trim()
    .toLowerCase()
    .replace(/^v/, "");
  if (!normalizedTitle || normalizedTitle === normalizedVersion) return "";
  return title;
});

onMount(async () => {
  try {
    const prev = Number.parseInt(localStorage.getItem(STORAGE_KEY) ?? "-1", 10);
    const next = Number.isNaN(prev) ? 0 : (prev + 1) % BANNER_TONES.length;
    toneIndex = next;
    localStorage.setItem(STORAGE_KEY, String(next));
  } catch {
    toneIndex = 0;
  }

  try {
    const releases = await api.systemGetChangelog();
    latestRelease =
      releases.find((release) => release.is_latest) ?? releases[0] ?? null;
  } catch (error) {
    console.warn("Failed to load the login announcement release:", error);
  }
});

function openMulverseWebsite() {
  window.open(MULVERSE_WEBSITE, "_blank", "noopener,noreferrer");
}
</script>

<!-- Top Release Strip with Rotating Orbis Brand Tone -->
<div
  class="z-10 flex w-full shrink-0 flex-wrap items-center justify-center gap-x-2.5 gap-y-1 border-b px-4 py-1.5 text-center text-xs transition-colors duration-300 select-none {tone.bar}"
>
  {#if latestRelease}
    <span class="inline-flex items-center gap-1.5 text-foreground/85">
      <span class="h-1.5 w-1.5 rounded-full {tone.dot}"></span>
      <span>{m.ui_onboarding_intro_latest_release()}</span>
    </span>
    {#if versionTag}
      <Badge
        variant="secondary"
        class="h-5 shrink-0 bg-background/70 px-2 font-mono text-[10px] font-semibold text-foreground"
      >
        {versionTag}
      </Badge>
    {/if}
    {#if distinctTitle}
      <span class="max-w-xs truncate font-medium text-foreground">
        {distinctTitle}
      </span>
    {/if}
  {:else}
    <span class="text-foreground/85">{m.auth_login_banner_text()}</span>
  {/if}

  <span class="text-foreground/25" aria-hidden="true">·</span>

  <button
    type="button"
    onclick={openMulverseWebsite}
    class="inline-flex items-center gap-1 text-xs font-semibold transition-opacity hover:underline cursor-pointer {tone.link}"
  >
    <span>{m.ui_system_about_website()}</span>
    <span class="inline-block rtl:rotate-180" aria-hidden="true">→</span>
  </button>
</div>
