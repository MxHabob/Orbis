<!--
  @component DashboardGreeting
  Dedicated, time-aware greeting component for the Dashboard.
  Features localized user names via `l()`, random avatar hats, interactive moods,
  and conversational chat/copilot style subtitles.
-->
<script lang="ts">
import { onMount, onDestroy } from "svelte";
import { quadOut } from "svelte/easing";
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
  if (tickerSubtitles.length > 1) {
    goToSubtitle((tickerIndex + 1) % tickerSubtitles.length);
  }
}

// Time-aware greeting calculations
let hourState = $state(new Date().getHours());
let minuteInterval: ReturnType<typeof setInterval> | undefined;
let hatInterval: ReturnType<typeof setInterval> | undefined;

const TICK_DURATION = 5000;
let tickerIndex = $state(0);
let tickerProgress = $state(0);
let isTickerHovered = $state(false);
let tickerStart = $state(Date.now());
let rafId = 0;

function tick() {
  if (!isTickerHovered && tickerSubtitles.length > 1) {
    const elapsed = Date.now() - tickerStart;
    tickerProgress = Math.min(elapsed / TICK_DURATION, 1);
    if (elapsed >= TICK_DURATION) {
      tickerIndex = (tickerIndex + 1) % tickerSubtitles.length;
      tickerStart = Date.now();
      tickerProgress = 0;
    }
  }
  rafId = requestAnimationFrame(tick);
}

function goToSubtitle(i: number) {
  tickerIndex = i;
  tickerStart = Date.now();
  tickerProgress = 0;
}

$effect(() => {
  if (showSubtitle && tickerSubtitles.length > 1 && !rafId) {
    tickerStart = Date.now();
    rafId = requestAnimationFrame(tick);
  }
  return () => {
    if (rafId) cancelAnimationFrame(rafId);
    rafId = 0;
  };
});

onMount(() => {
  minuteInterval = setInterval(() => {
    hourState = new Date().getHours();
  }, 60000);
  hatInterval = setInterval(randomizeHat, 12000);
});

onDestroy(() => {
  if (minuteInterval) clearInterval(minuteInterval);
  if (hatInterval) clearInterval(hatInterval);
  if (rafId) cancelAnimationFrame(rafId);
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

const subtitle = $derived.by(() => {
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
const tickerSubtitles = $derived.by(() => {
  const items: string[] = [subtitle];
  if (!isNewOrg && stats && (stats.total_students ?? 0) > 0) {
    items.push(
      m.greeting_rotating_summary({
        students: formatNumber(stats.total_students ?? 0),
        classes: formatNumber(
          stats.active_sections ?? stats.total_classes ?? 0,
        ),
      }),
    );
  }
  items.push(m.greeting_rotating_copilot());
  return items;
});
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

  <!-- Modern Chat / Copilot style conversational subtitle (matches AcademicsOverview ticker) -->
  {#if showSubtitle && tickerSubtitles.length > 0}
    {@const currentText = tickerSubtitles[tickerIndex % tickerSubtitles.length]}
    <div
      role="region"
      aria-live="polite"
      class="flex flex-col items-center gap-2 w-full max-w-md mx-auto mt-0.5"
      onmouseenter={() => (isTickerHovered = true)}
      onmouseleave={() => {
        isTickerHovered = false;
        tickerStart = Date.now();
      }}
    >
      <div class="relative h-12 w-full overflow-hidden flex items-center justify-center">
        {#key tickerIndex}
          <p
            in:fly={{ y: 5, opacity: 0, duration: 160, easing: quadOut }}
            out:fly={{ y: -5, opacity: 0, duration: 160, easing: quadOut }}
            class="absolute inset-0 flex items-center justify-center text-sm font-medium text-muted-foreground leading-relaxed text-center px-2"
          >
            <span class="line-clamp-2">{currentText}</span>
          </p>
        {/key}
      </div>

      {#if tickerSubtitles.length > 1}
        <div class="flex items-center justify-center gap-1.5">
          {#each tickerSubtitles as text, i (i)}
            <button
              type="button"
              class="cursor-pointer py-1.5 -my-1.5 focus:outline-none"
              aria-label={text}
              onclick={() => {
                goToSubtitle(i);
                avatarController.tapReaction();
              }}
              onmouseenter={() => goToSubtitle(i)}
            >
              <div class="relative h-[2px] w-4 rounded-full bg-primary/15 overflow-hidden">
                <div
                  class="absolute inset-0 bg-primary/60 rounded-full origin-left rtl:origin-right"
                  style="transform: scaleX({i === tickerIndex ? tickerProgress : 0});"
                ></div>
              </div>
            </button>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
</div>
