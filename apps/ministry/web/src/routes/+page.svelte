<script lang="ts">
import { onMount, onDestroy } from "svelte";
import { quadOut } from "svelte/easing";
import { fly } from "svelte/transition";
import { goto } from "$app/navigation";
import * as m from "#lib/paraglide/messages";
import { localizeHref } from "#lib/paraglide/runtime";
import { authStore } from "#lib/stores/auth.svelte";
import { useMinistryOffice } from "#lib/features/ministry/office-state.svelte";
import { formatNumber, l } from "#lib/core/i18n";
import { Button } from "@orbis/ui/button";
import { Badge } from "@orbis/ui/badge";
import {
  AcademicCap,
  DocumentCheck,
  Download,
  Logo,
  Search,
} from "@orbis/icons";

const office = useMinistryOffice();

const pendingCount = $derived(
  office.batches.filter(
    (b) => b.status !== "approved" && b.status !== "rejected",
  ).length,
);
const approvedCount = $derived(
  office.batches.filter((b) => b.status === "approved").length,
);

const firstName = $derived.by(() => {
  if (!authStore.user) return "";
  const full = l(authStore.user.full_name_ar, authStore.user.full_name_en);
  return full.trim().split(/\s+/)[0] ?? "";
});

let hourState = $state(new Date().getHours());
let minuteInterval: ReturnType<typeof setInterval> | undefined;

const greeting = $derived.by(() => {
  if (hourState < 12) return m.common_greeting_morning();
  if (hourState < 18) return m.common_greeting_afternoon();
  return m.common_greeting_evening();
});

const TICK_DURATION = 5000;
let tickerIndex = $state(0);
let tickerProgress = $state(0);
let isTickerHovered = $state(false);
let tickerStart = $state(Date.now());
let rafId = 0;

const tickerSubtitles = $derived([
  `${m.ministry_kpi_schools()}: ${formatNumber(office.schools.length)} · ${m.ministry_kpi_pending()}: ${formatNumber(pendingCount)}`,
  `${m.ministry_kpi_batches()}: ${formatNumber(office.batches.length)} · ${m.ministry_kpi_approved()}: ${formatNumber(approvedCount)}`,
  m.greeting_rotating_copilot(),
]);

function goToSubtitle(idx: number) {
  tickerIndex = idx;
  tickerProgress = 0;
  tickerStart = Date.now();
}

function tick() {
  if (!isTickerHovered && tickerSubtitles.length > 1) {
    const elapsed = Date.now() - tickerStart;
    tickerProgress = Math.min(1, elapsed / TICK_DURATION);
    if (elapsed >= TICK_DURATION) {
      tickerIndex = (tickerIndex + 1) % tickerSubtitles.length;
      tickerProgress = 0;
      tickerStart = Date.now();
    }
  }
  rafId = requestAnimationFrame(tick);
}

onMount(() => {
  minuteInterval = setInterval(() => {
    hourState = new Date().getHours();
  }, 60_000);
  tickerStart = Date.now();
  rafId = requestAnimationFrame(tick);
});

onDestroy(() => {
  clearInterval(minuteInterval);
  if (rafId) cancelAnimationFrame(rafId);
});

async function handleImport() {
  const imported = await office.importOfflineBundle();
  if (imported) await goto(localizeHref("/batches"));
}
</script>

<div class="h-full min-h-0 flex-1 overflow-y-auto scrollbar-hide [container-type:size]">
  <div class="flex min-h-full w-full flex-col">
    <div class="mx-auto flex w-full max-w-3xl flex-col gap-[clamp(0.75rem,2.7cqh,1.5rem)] px-4 pt-[clamp(0.75rem,calc(12cqh-2.75rem),3.5rem)] pb-[clamp(0.75rem,3cqh,2rem)] sm:px-6">
      <!-- Greeting (without avatar-engine) -->
      <div class="flex w-full flex-col items-center text-center">
        <div class="flex flex-col items-center justify-center text-center select-none gap-2">
          <h1 class="text-[34px] sm:text-[38px] font-serif leading-tight text-foreground tracking-tight rtl:font-sans rtl:font-semibold rtl:tracking-normal">
            {greeting}{#if firstName}, <span class="text-foreground font-sans font-medium">{firstName}</span>{/if}
          </h1>

          {#if tickerSubtitles.length > 0}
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
                      onclick={() => goToSubtitle(i)}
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
      </div>

      <!-- Quick Actions (1:1 parity with apps/web QuickActions) -->
      <div class="flex w-full flex-wrap items-center justify-center gap-3">
        <Button onclick={handleImport}>
          <Download size={13} />
          <span>{m.ministry_import_bundle()}</span>
        </Button>
        <Button href={localizeHref("/schools")}>
          <AcademicCap size={13} />
          <span>{m.ministry_register_school_btn()}</span>
        </Button>
        <Button href={localizeHref("/batches")}>
          <DocumentCheck size={13} />
          <span>{m.ministry_nav_batches()}</span>
          {#if pendingCount > 0}
            <Badge variant="destructive" class="text-[10px] px-1.5 h-4 ms-1">{pendingCount}</Badge>
          {/if}
        </Button>
        <Button href={localizeHref("/search")}>
          <Search size={13} />
          <span>{m.ministry_nav_search()}</span>
        </Button>
      </div>

      <!-- Widget Cards (3-column responsive horizontal grid) -->
      <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3 w-full">
        <a
          href={localizeHref("/schools")}
          class="card-tactile flex min-w-0 flex-col justify-between cursor-pointer p-[clamp(0.75rem,3.7cqh,1.25rem)]"
        >
          <span class="text-sm font-medium text-muted-foreground font-sans">{m.ministry_kpi_schools()}</span>
          <div class="mt-2">
            <span class="text-xl font-semibold tracking-tight font-sans break-words">{formatNumber(office.schools.length)}</span>
          </div>
        </a>

        <a
          href={localizeHref("/batches")}
          class="card-tactile flex min-w-0 flex-col justify-between cursor-pointer p-[clamp(0.75rem,3.7cqh,1.25rem)]"
        >
          <span class="text-sm font-medium text-muted-foreground font-sans">{m.ministry_kpi_batches()}</span>
          <div class="mt-2">
            <span class="text-xl font-semibold tracking-tight font-sans break-words">{formatNumber(office.batches.length)}</span>
          </div>
        </a>

        <a
          href={localizeHref("/batches")}
          class="card-tactile flex min-w-0 flex-col justify-between cursor-pointer p-[clamp(0.75rem,3.7cqh,1.25rem)]"
        >
          <span class="text-sm font-medium text-muted-foreground font-sans">{m.ministry_kpi_pending()}</span>
          <div class="mt-2">
            <span class="text-xl font-semibold tracking-tight font-sans break-words">{formatNumber(pendingCount)}</span>
          </div>
        </a>

        <a
          href={localizeHref("/batches")}
          class="card-tactile flex min-w-0 flex-col justify-between cursor-pointer p-[clamp(0.75rem,3.7cqh,1.25rem)]"
        >
          <span class="text-sm font-medium text-muted-foreground font-sans">{m.ministry_kpi_approved()}</span>
          <div class="mt-2">
            <span class="text-xl font-semibold tracking-tight font-sans break-words">{formatNumber(approvedCount)}</span>
          </div>
        </a>

        <a
          href={localizeHref("/search")}
          class="card-tactile flex min-w-0 flex-col justify-between cursor-pointer p-[clamp(0.75rem,3.7cqh,1.25rem)]"
        >
          <span class="text-sm font-medium text-muted-foreground font-sans">{m.ministry_nav_search()}</span>
          <div class="mt-2">
            <span class="text-xl font-semibold tracking-tight font-sans break-words">{m.ministry_search_btn()}</span>
          </div>
        </a>

        <a
          href={localizeHref("/settings")}
          class="card-tactile flex min-w-0 flex-col justify-between cursor-pointer p-[clamp(0.75rem,3.7cqh,1.25rem)]"
        >
          <span class="text-sm font-medium text-muted-foreground font-sans">{m.ministry_nav_settings()}</span>
          <div class="mt-2">
            <span class="text-xl font-semibold tracking-tight font-sans break-words">{office.settings.listen_port}</span>
          </div>
        </a>
      </div>
    </div>

    <!-- OrbisBrandMark (1:1 parity with apps/web) -->
    <div class="mt-auto flex w-full items-center justify-end px-5 pt-4 pb-4 sm:px-6 sm:pb-5">
      <div
        class="group inline-flex items-center gap-3.5 text-foreground select-none"
        dir="ltr"
      >
        <Logo
          size={52}
          class="shrink-0"
          dotClass="fill-[#A821D9] transition-colors duration-300 group-hover:fill-primary"
        />
        <span class="text-2xl font-semibold tracking-tight">
          Orbis
          <span class="text-muted-foreground transition-colors duration-300 group-hover:text-primary">
            Ministry
          </span>
        </span>
      </div>
    </div>
  </div>
</div>
