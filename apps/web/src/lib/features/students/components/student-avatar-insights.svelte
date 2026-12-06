<!--
  @component StudentAvatarInsights
  Interactive @orbis/avatar-engine hero with dynamic student insight ticker
  and automated evaluation badge.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { localizeHref } from "$lib/paraglide/runtime";
import { onDestroy } from "svelte";
import { quadOut } from "svelte/easing";
import { fly } from "svelte/transition";
import {
  Avatar,
  AvatarController,
  type AvatarHat,
  pickNextAvatarHat,
} from "@orbis/avatar-engine";
import type { StudentInsight } from "$lib/features/students/student-details-state.svelte";

let {
  insights,
}: {
  insights: StudentInsight[];
} = $props();

const avatarController = new AvatarController();
let currentHat = $state<AvatarHat>(pickNextAvatarHat());

const TICK_DURATION = 5000;
let tickerIndex = $state(0);
let tickerProgress = $state(0);
let isTickerHovered = $state(false);
let tickerStart = $state(Date.now());
let rafId = 0;

function tick() {
  if (!isTickerHovered && insights.length > 1) {
    const elapsed = Date.now() - tickerStart;
    tickerProgress = Math.min(elapsed / TICK_DURATION, 1);
    if (elapsed >= TICK_DURATION) {
      tickerIndex = (tickerIndex + 1) % insights.length;
      tickerStart = Date.now();
      tickerProgress = 0;
    }
  }
  rafId = requestAnimationFrame(tick);
}

function goToInsight(i: number) {
  tickerIndex = i;
  tickerStart = Date.now();
  tickerProgress = 0;
}

function handleAvatarClick() {
  currentHat = pickNextAvatarHat(currentHat);
  avatarController.tapReaction();
  if (insights.length > 1) {
    goToInsight((tickerIndex + 1) % insights.length);
  }
}

$effect(() => {
  if (insights.length > 1 && !rafId) {
    tickerStart = Date.now();
    rafId = requestAnimationFrame(tick);
  }
  return () => {
    if (rafId) cancelAnimationFrame(rafId);
    rafId = 0;
  };
});

onDestroy(() => {
  avatarController.destroy();
});
</script>

{#if insights.length > 0}
  {@const current = insights[tickerIndex % insights.length]}
  <div
    role="region"
    aria-label={m.academics_student_evaluation_recommendation_title()}
    class="flex items-center justify-start gap-4 py-2 lg:w-[330px] xl:w-[370px] shrink-0"
    onmouseenter={() => (isTickerHovered = true)}
    onmouseleave={() => {
      isTickerHovered = false;
      tickerStart = Date.now();
    }}
  >
    <button
      type="button"
      onclick={handleAvatarClick}
      class="cursor-pointer focus:outline-none transition-transform duration-150 ease-out hover:-translate-y-1 active:translate-y-0 shrink-0"
      aria-label="Interactive Avatar"
    >
      <Avatar
        controller={avatarController}
        hat={currentHat}
        width="112px"
        height="112px"
      />
    </button>

    <div class="flex flex-col items-start gap-2.5 min-w-0 flex-1">
      <div class="relative h-12 w-full overflow-hidden flex items-center justify-start">
        {#key tickerIndex}
          <a
            href={localizeHref(current.href)}
            in:fly={{ y: 5, opacity: 0, duration: 160, easing: quadOut }}
            out:fly={{ y: -5, opacity: 0, duration: 160, easing: quadOut }}
            class="absolute inset-0 flex items-center justify-start gap-2.5 text-sm sm:text-base font-medium text-foreground/90 hover:text-primary transition-colors leading-snug"
          >
            <span
              class="h-2 w-2 rounded-full shrink-0 {current.variant === 'warning'
                ? 'bg-amber-500'
                : current.variant === 'success'
                  ? 'bg-emerald-500'
                  : 'bg-muted-foreground/40'}"
            ></span>
            <span class="line-clamp-2">{current.text}</span>
          </a>
        {/key}
      </div>

      {#if insights.length > 1}
        <div class="flex items-center justify-start gap-1.5">
          {#each insights as insight, i (insight.id)}
            <button
              type="button"
              class="cursor-pointer py-1.5 -my-1.5 focus:outline-none"
              aria-label={insight.text}
              onclick={() => {
                goToInsight(i);
                avatarController.tapReaction();
              }}
              onmouseenter={() => goToInsight(i)}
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
  </div>
{/if}
