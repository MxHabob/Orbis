<!--
  @component DashboardGreeting
  Dedicated, time-aware greeting component for the Dashboard.
  Features localized user names via `l()`, random avatar hats, interactive moods,
  and conversational chat/copilot style subtitles.
-->
<script lang="ts">
import { onMount, onDestroy } from "svelte";
import { fly } from "svelte/transition";
import * as m from "$lib/paraglide/messages";
import { authStore, orgContext } from "$lib/stores";
import { formatNumber, l } from "$lib/core/i18n";
import type { DashboardCountsDto } from "$lib/api/types";
import {
  Avatar,
  AvatarController,
  type AvatarHat,
  pickNextAvatarHat,
} from "@orbis/avatar-engine";

let {
  showSubtitle = true,
  stats = null,
}: {
  showSubtitle?: boolean;
  stats?: DashboardCountsDto | null;
} = $props();

const avatarController = new AvatarController();

// Random Initial Hat from available hats
let currentHat = $state<AvatarHat>(pickNextAvatarHat());

function randomizeHat() {
  currentHat = pickNextAvatarHat(currentHat);
}

function handleAvatarClick() {
  randomizeHat();
  avatarController.tapReaction();
}

// Time-aware greeting calculations
let hourState = $state(new Date().getHours());
let subtitleIndex = $state(0);
let minuteInterval: ReturnType<typeof setInterval> | undefined;
let hatInterval: ReturnType<typeof setInterval> | undefined;
let subtitleInterval: ReturnType<typeof setInterval> | undefined;

onMount(() => {
  minuteInterval = setInterval(() => {
    hourState = new Date().getHours();
  }, 60000);
  hatInterval = setInterval(randomizeHat, 12000);
  subtitleInterval = setInterval(() => {
    subtitleIndex = (subtitleIndex + 1) % Math.max(1, subtitles.length);
  }, 6500);
});

onDestroy(() => {
  if (minuteInterval) clearInterval(minuteInterval);
  if (hatInterval) clearInterval(hatInterval);
  if (subtitleInterval) clearInterval(subtitleInterval);
  avatarController.destroy();
});

// Localized user name via `l()`
const fullName = $derived(
  l(authStore.user?.full_name_ar, authStore.user?.full_name) || "",
);
const firstName = $derived(fullName ? fullName.trim().split(" ")[0] : "");

// Institution differentiation from orgContext
const instType = $derived(orgContext.institutionType);

// Real operational status: Is the organization newly initialized / in setup phase?
const isNewOrg = $derived(
  stats != null
    ? (stats.total_students ?? 0) === 0 && (stats.total_classes ?? 0) === 0
    : false,
);

// Dynamic time-based Greeting & Conversational Subtitle
const greeting = $derived.by(() => {
  if (hourState >= 4 && hourState < 12) return m.common_greeting_morning();
  if (hourState >= 12 && hourState < 17) return m.common_greeting_afternoon();
  return m.common_greeting_evening();
});

const primarySubtitle = $derived.by(() => {
  // 1. Initial setup / onboarding phase (meaningful operational directive)
  if (isNewOrg) {
    if (instType === "university") return m.greeting_university_setup_sub();
    if (instType === "institute") return m.greeting_institute_setup_sub();
    return m.greeting_school_setup_sub();
  }

  // 2. Active morning operations (04:00 - 12:00)
  if (hourState >= 4 && hourState < 12) {
    if (instType === "university") return m.greeting_university_morning_sub();
    if (instType === "institute") return m.greeting_institute_morning_sub();
    return m.greeting_school_morning_sub();
  }

  // 3. Active afternoon operations (12:00 - 17:00)
  if (hourState >= 12 && hourState < 17) {
    if (instType === "university") return m.greeting_university_afternoon_sub();
    if (instType === "institute") return m.greeting_institute_afternoon_sub();
    return m.greeting_school_afternoon_sub();
  }

  // 4. Evening wrap-up & reconciliations (17:00 - 04:00)
  if (instType === "university") return m.greeting_university_evening_sub();
  if (instType === "institute") return m.greeting_institute_evening_sub();
  return m.greeting_school_evening_sub();
});

const subtitles = $derived.by(() => {
  const list = [primarySubtitle];
  if (!isNewOrg && stats && (stats.total_students ?? 0) > 0) {
    list.push(
      m.greeting_rotating_summary({
        students: formatNumber(stats.total_students ?? 0),
        classes: formatNumber(stats.total_classes ?? 0),
      }),
    );
  }
  list.push(m.greeting_rotating_copilot());
  list.push(m.greeting_rotating_operations());
  return list;
});

const activeSubtitle = $derived(
  subtitles[subtitleIndex % Math.max(1, subtitles.length)] ?? primarySubtitle,
);
</script>

<div class="flex flex-col items-center justify-center text-center select-none gap-2">
  <!-- Avatar & Greeting Heading -->
  <div class="flex flex-col sm:flex-row items-center justify-center gap-1 sm:gap-2 text-center sm:text-start">
    <button
      type="button"
      onclick={handleAvatarClick}
      class="cursor-pointer focus:outline-none transition-all duration-150 ease-out -translate-y-1 hover:-translate-y-2 active:translate-y-0 shrink-0"
      aria-label="Interactive Avatar"
      title="Click to change hat & mood"
    >
      <Avatar
        controller={avatarController}
        hat={currentHat}
        width="90px"
        height="90px"
      />
    </button>

    <h1 class="text-[34px] sm:text-[38px] font-serif leading-tight text-foreground tracking-tight rtl:font-sans rtl:font-semibold rtl:tracking-normal">
      {greeting}{#if firstName}, <span class="text-foreground font-sans font-medium">{firstName}</span>{/if}
    </h1>
  </div>

  <!-- Modern Chat / Copilot style rotating conversational subtitle -->
  {#if showSubtitle}
    <div class="relative min-h-[2.75rem] w-full max-w-md mx-auto flex items-center justify-center overflow-hidden mt-0.5">
      {#key activeSubtitle}
        <p
          in:fly={{ y: 8, duration: 320, delay: 100 }}
          out:fly={{ y: -8, duration: 220 }}
          class="text-sm font-medium text-muted-foreground leading-relaxed text-center"
        >
          {activeSubtitle}
        </p>
      {/key}
    </div>
  {/if}
</div>
