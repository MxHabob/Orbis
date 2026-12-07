<!--
@component AcademicCalendar
Clean, responsive visual Academic Calendar powered by TanStack Query.
Displays year progress, chronological timeline (Gantt) with today marker,
and structured term/sub-period breakdown.
-->
<script lang="ts">
import { extractErrorMessage } from "$lib/api";
import { isPeriodActive, isPeriodLocked } from "$lib/api/period-override";
import { formatDate, l } from "$lib/core/i18n";
import * as m from "$lib/paraglide/messages";
import {
  createacademicCalendarsQuery,
  createAcademicYearLifecycleMutations,
  createPeriodsQuery,
} from "$lib/features/academics/queries";
import type { AcademicCalendarDto, AcademicPeriodDto } from "@orbis/sdk";
import { LoadingIndicator } from "@orbis/ui";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Skeleton } from "@orbis/ui/skeleton";
import {
  Calendar,
  ClockRotateRight,
  Pencil,
  Plus,
  Refresh,
} from "@orbis/icons";
import { authStore, uiStore } from "$lib/stores";
import YearCreateSheet from "$lib/features/settings/year-create-sheet.svelte";
import PeriodCreateSheet from "$lib/features/academics/components/period-create-sheet.svelte";

let { orgId }: { orgId: string } = $props();

// ── Queries ──────────────────────────────────────────────────
const yearsQuery = createacademicCalendarsQuery(() => orgId);
const periodsQuery = createPeriodsQuery(() => orgId);
const { refresh } = createAcademicYearLifecycleMutations(() => orgId);

const years = $derived(yearsQuery.data ?? []);
const periods = $derived(periodsQuery.data ?? []);
const isLoading = $derived(yearsQuery.isLoading || periodsQuery.isLoading);
const isError = $derived(yearsQuery.isError || periodsQuery.isError);
const errorMessage = $derived(
  yearsQuery.error
    ? extractErrorMessage(yearsQuery.error)
    : periodsQuery.error
      ? extractErrorMessage(periodsQuery.error)
      : "",
);
const isRefreshing = $derived(yearsQuery.isFetching || periodsQuery.isFetching);

// ── Local UI State ───────────────────────────────────────────
let selectedYearId = $state("");
let viewMode = $state<"timeline" | "cards">("timeline");
let restoredPrefsScopeKey = $state("");
let isYearSheetOpen = $state(false);
let editingYear = $state<AcademicCalendarDto | null>(null);
let isPeriodSheetOpen = $state(false);
let editingPeriod = $state<AcademicPeriodDto | null>(null);

$effect(() => {
  const userId = authStore.userId;
  if (!userId || !orgId) return;
  const scopeKey = `${userId}:${orgId}`;
  if (restoredPrefsScopeKey === scopeKey) return;
  restoredPrefsScopeKey = scopeKey;
  const scope = { userId, organizationId: orgId };

  viewMode = uiStore.getPreference(
    scope,
    "calendar.viewMode",
    "timeline",
    (v): v is "timeline" | "cards" => v === "timeline" || v === "cards",
  );
  const savedYear = uiStore.getPreference(
    scope,
    "calendar.selectedYearId",
    "",
    (v): v is string => typeof v === "string",
  );
  if (savedYear) selectedYearId = savedYear;
});

$effect(() => {
  const userId = authStore.userId;
  if (!userId || !orgId || restoredPrefsScopeKey !== `${userId}:${orgId}`) {
    return;
  }
  const scope = { userId, organizationId: orgId };
  uiStore.setPreference(scope, "calendar.viewMode", viewMode);
  uiStore.setPreference(scope, "calendar.selectedYearId", selectedYearId);
});

$effect(() => {
  if (
    years.length > 0 &&
    (!selectedYearId || !years.some((y) => y.id === selectedYearId))
  ) {
    const active = years.find((y) => y.status === "active");
    selectedYearId = active ? active.id : (years[0]?.id ?? "");
  }
});

// ── Derived Calendar Data ────────────────────────────────────
const currentYear = $derived(
  years.find((y) => y.id === selectedYearId) ?? null,
);

const yearPeriods = $derived(
  periods
    .filter((p) => p.year_id === selectedYearId)
    .sort((a, b) => (a.start_date || "").localeCompare(b.start_date || "")),
);

const rootPeriods = $derived(
  yearPeriods.filter((p) => !p.parent_id || p.parent_id === ""),
);

const childrenByParent = $derived.by(() => {
  const map = new Map<string, AcademicPeriodDto[]>();
  for (const p of yearPeriods) {
    if (p.parent_id && p.parent_id !== p.id) {
      const list = map.get(p.parent_id) ?? [];
      list.push(p);
      map.set(p.parent_id, list);
    }
  }
  return map;
});

const yearProgress = $derived.by(() => {
  if (!currentYear?.start_date || !currentYear?.end_date) return null;
  const start = new Date(currentYear.start_date).getTime();
  const end = new Date(currentYear.end_date).getTime();
  if (Number.isNaN(start) || Number.isNaN(end) || end <= start) return null;

  const totalDays = Math.max(1, Math.ceil((end - start) / 86_400_000));
  const now = Date.now();

  if (now <= start) {
    return {
      percentage: 0,
      inProgress: false,
      totalDays,
      elapsedDays: 0,
      remainingDays: totalDays,
    };
  }
  if (now >= end) {
    return {
      percentage: 100,
      inProgress: false,
      totalDays,
      elapsedDays: totalDays,
      remainingDays: 0,
    };
  }

  const elapsed = now - start;
  const percentage = Math.min(
    100,
    Math.max(0, Math.round((elapsed / (end - start)) * 100)),
  );
  const elapsedDays = Math.ceil(elapsed / 86_400_000);
  const remainingDays = Math.max(0, totalDays - elapsedDays);

  return {
    percentage,
    inProgress: true,
    totalDays,
    elapsedDays,
    remainingDays,
  };
});

function getTimelineRange(
  startStr?: string | null,
  endStr?: string | null,
): { start: number; width: number } {
  if (
    !startStr ||
    !endStr ||
    !currentYear?.start_date ||
    !currentYear?.end_date
  ) {
    return { start: 0, width: 100 };
  }
  const yearStart = new Date(currentYear.start_date).getTime();
  const yearEnd = new Date(currentYear.end_date).getTime();
  const duration = Math.max(1, yearEnd - yearStart);

  const pStart = Math.max(yearStart, new Date(startStr).getTime());
  const pEnd = Math.min(yearEnd, new Date(endStr).getTime());

  const startPct = Math.max(
    0,
    Math.min(100, ((pStart - yearStart) / duration) * 100),
  );
  const widthPct = Math.max(
    3,
    Math.min(100 - startPct, ((pEnd - pStart) / duration) * 100),
  );
  return { start: startPct, width: widthPct };
}

// ── Handlers ─────────────────────────────────────────────────
function openCreateYear() {
  editingYear = null;
  isYearSheetOpen = true;
}

function openEditYear(year: AcademicCalendarDto) {
  editingYear = year;
  isYearSheetOpen = true;
}

function openCreatePeriod() {
  editingPeriod = null;
  isPeriodSheetOpen = true;
}

function openEditPeriod(period: AcademicPeriodDto) {
  editingPeriod = period;
  isPeriodSheetOpen = true;
}
</script>

<div class="flex h-full w-full flex-col gap-4 overflow-y-auto p-6 scrollbar-hide font-sans text-start">
  <!-- Clean Responsive Header -->
  <header class="shrink-0">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <!-- Year Switcher -->
      <div class="flex min-w-0 items-center gap-1.5 overflow-x-auto scrollbar-hide">
        {#each years as y (y.id)}
          {@const selected = selectedYearId === y.id}
          <button
            type="button"
            class="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-md border px-3 text-xs font-medium transition-colors cursor-pointer {selected
              ? 'border-primary/30 bg-primary/10 text-primary'
              : 'border-transparent bg-transparent text-muted-foreground hover:bg-muted hover:text-foreground'}"
            onclick={() => (selectedYearId = y.id)}
          >
            <span>{l(y.name_ar, y.name) || y.name}</span>
            {#if y.status === "active"}
              <span class="h-1.5 w-1.5 rounded-full bg-emerald-500"></span>
            {/if}
          </button>
        {/each}
      </div>

      <!-- View Switcher & Actions -->
      <div class="ms-auto flex items-center gap-2">
        <div class="flex items-center rounded-md border border-border/60 bg-muted/50 p-0.5">
          <button
            type="button"
            class="h-6 rounded-sm px-2.5 text-[11px] font-medium transition-colors cursor-pointer {viewMode === 'timeline'
              ? 'bg-background text-foreground shadow-2xs'
              : 'text-muted-foreground hover:text-foreground'}"
            onclick={() => (viewMode = "timeline")}
          >
            {m.academic_calendar_timeline_view()}
          </button>
          <button
            type="button"
            class="h-6 rounded-sm px-2.5 text-[11px] font-medium transition-colors cursor-pointer {viewMode === 'cards'
              ? 'bg-background text-foreground shadow-2xs'
              : 'text-muted-foreground hover:text-foreground'}"
            onclick={() => (viewMode = "cards")}
          >
            {m.academic_calendar_cards_view()}
          </button>
        </div>

        <Button
          variant="ghost"
          size="icon-sm"
          onclick={() => refresh()}
          class="text-muted-foreground"
          disabled={isRefreshing}
          aria-label={m.common_retry()}
        >
          {#if isRefreshing}
            <LoadingIndicator size={14} />
          {:else}
            <Refresh size={14} />
          {/if}
        </Button>

        <Button
          variant="lime"
          class="h-8 shrink-0 px-3 text-xs font-semibold"
          onclick={openCreatePeriod}
        >
          <Plus size={14} class="me-1.5" />
          {m.academic_calendar_add_period_btn()}
        </Button>
      </div>
    </div>
  </header>

  <!-- Main Content -->
  <div class="flex w-full flex-col gap-4">
      {#if isLoading}
        <div class="flex flex-col gap-3">
          <Skeleton class="h-24 w-full rounded-md" />
          <Skeleton class="h-56 w-full rounded-md" />
        </div>
      {:else if isError}
        <div class="flex flex-col items-center justify-center gap-2 rounded-md border border-destructive/25 bg-destructive/5 px-6 py-10 text-center">
          <p class="text-xs font-semibold text-destructive">
            {m.academic_years_load_error()}
          </p>
          {#if errorMessage}
            <p class="max-w-md text-xs text-muted-foreground">{errorMessage}</p>
          {/if}
          <Button variant="outline" size="sm" class="mt-1 h-8 text-xs" onclick={() => refresh()}>
            {m.common_retry()}
          </Button>
        </div>
      {:else if !currentYear}
        <div class="flex flex-col items-center justify-center gap-3 rounded-md border border-dashed border-border/70 bg-card/40 px-6 py-14 text-center">
          <div class="flex h-10 w-10 items-center justify-center rounded-md bg-muted text-muted-foreground">
            <Calendar size={20} />
          </div>
          <div class="flex flex-col gap-1">
            <h3 class="text-xs font-semibold text-foreground">
              {m.academic_calendar_no_year_title()}
            </h3>
            <p class="max-w-sm text-xs text-muted-foreground">
              {m.academic_calendar_no_year_desc()}
            </p>
          </div>
          <Button variant="lime" size="sm" class="h-8 gap-1.5 px-3 text-xs font-semibold" onclick={openCreateYear}>
            <Plus size={13} />
            {m.academic_calendar_create_year_btn()}
          </Button>
        </div>
      {:else}
        <!-- Compact Year Progress Overview -->
        <section class="flex flex-col gap-3 rounded-md border border-border/60 bg-card p-4">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div class="flex flex-wrap items-center gap-2.5 min-w-0">
              <h2 class="text-sm font-semibold text-foreground">
                {l(currentYear.name_ar, currentYear.name) || currentYear.name}
              </h2>
              {#if currentYear.status === "active"}
                <Badge
                  variant="info"
                  class="h-5 gap-1.5 border-emerald-500/25 bg-emerald-500/10 px-2 text-[10px] font-semibold text-emerald-600 dark:text-emerald-400"
                >
                  <span class="h-1.5 w-1.5 rounded-full bg-emerald-500"></span>
                  {m.academic_calendar_active_year_badge()}
                </Badge>
              {/if}
              <span class="font-sans tabular-nums text-xs text-muted-foreground">
                {formatDate(currentYear.start_date)} — {formatDate(currentYear.end_date)}
              </span>
            </div>

            <Button
              variant="ghost"
              size="icon-sm"
              class="h-7 w-7 text-muted-foreground hover:text-foreground"
              onclick={() => openEditYear(currentYear)}
              title={m.common_action_edit_simple()}
            >
              <Pencil size={13} />
            </Button>
          </div>

          {#if yearProgress}
            <div class="flex flex-col gap-1.5 border-t border-border/40 pt-3">
              <div class="flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground">
                <span>
                  {m.academic_calendar_progress_label()}
                  <strong class="ms-1 font-mono text-foreground">{yearProgress.percentage}%</strong>
                </span>
                <div class="flex flex-wrap items-center gap-x-3 gap-y-1 font-sans tabular-nums text-[11px]">
                  <span>{m.academic_calendar_elapsed()} {m.academic_calendar_days({ count: yearProgress.elapsedDays })}</span>
                  <span>{m.academic_calendar_remaining()} {m.academic_calendar_days({ count: yearProgress.remainingDays })}</span>
                  <span>{m.academic_calendar_total()} {m.academic_calendar_days({ count: yearProgress.totalDays })}</span>
                </div>
              </div>
              <div class="h-1.5 w-full overflow-hidden rounded-full bg-muted">
                <div
                  class="h-full rounded-full bg-primary transition-all duration-300"
                  style="width: {yearProgress.percentage}%"
                ></div>
              </div>
            </div>
          {/if}
        </section>

        {#if rootPeriods.length === 0}
          <div class="flex flex-col items-center justify-center gap-3 rounded-md border border-dashed border-border/70 bg-card/40 px-6 py-12 text-center">
            <ClockRotateRight size={20} class="text-muted-foreground" />
            <p class="text-xs text-muted-foreground">
              {m.academic_calendar_no_terms_defined()}
            </p>
            <Button variant="lime" size="sm" class="h-8 gap-1.5 px-3 text-xs font-semibold" onclick={openCreatePeriod}>
              <Plus size={13} />
              {m.academic_calendar_add_first_term()}
            </Button>
          </div>
        {:else if viewMode === "timeline"}
          <!-- Clean Responsive Timeline View -->
          <section class="flex flex-col gap-3 rounded-md border border-border/60 bg-card p-4">
            <div class="flex items-center justify-between gap-2">
              <span class="text-xs font-semibold text-foreground">
                {m.academic_calendar_timeline_chart_title()}
              </span>
              <span class="text-xs text-muted-foreground">
                {m.academic_calendar_root_terms_count({ count: rootPeriods.length })}
              </span>
            </div>

            <!-- Timeline Ruler -->
            <div class="flex items-center justify-between rounded-md border border-border/50 bg-muted/30 px-3 py-1.5 font-sans tabular-nums text-[11px] text-muted-foreground">
              <span>{formatDate(currentYear.start_date)}</span>
              <span class="hidden font-sans font-medium text-foreground sm:inline">
                {m.academic_calendar_full_year_timeline()}
              </span>
              <span>{formatDate(currentYear.end_date)}</span>
            </div>

            <!-- Term Tracks -->
            <div class="flex flex-col gap-2.5">
              {#each rootPeriods as root (root.id)}
                {@const children = childrenByParent.get(root.id) ?? []}
                {@const rootRange = getTimelineRange(root.start_date, root.end_date)}
                {@const active = isPeriodActive(root)}
                {@const locked = isPeriodLocked(root)}

                <div class="flex flex-col gap-2 rounded-md border border-border/50 bg-background/60 p-3">
                  <div class="flex flex-wrap items-center justify-between gap-2">
                    <div class="flex items-center gap-2 min-w-0">
                      <span class="truncate text-xs font-semibold text-foreground">
                        {l(root.name_ar, root.name) || root.name}
                      </span>
                      {#if active}
                        <Badge
                          variant="info"
                          class="h-4 border-emerald-500/20 bg-emerald-500/10 px-1.5 text-[10px] text-emerald-600 dark:text-emerald-400"
                        >
                          {m.academic_calendar_active_badge()}
                        </Badge>
                      {:else if locked}
                        <Badge variant="secondary" class="h-4 px-1.5 text-[10px]">
                          {m.academic_calendar_locked_badge()}
                        </Badge>
                      {/if}
                    </div>

                    <div class="flex items-center gap-1.5 font-sans tabular-nums text-[11px] text-muted-foreground">
                      <span>{formatDate(root.start_date)} — {formatDate(root.end_date)}</span>
                      <Button
                        variant="ghost"
                        size="icon-sm"
                        class="h-6 w-6 text-muted-foreground hover:text-foreground"
                        onclick={() => openEditPeriod(root)}
                        title={m.common_action_edit_simple()}
                      >
                        <Pencil size={11} />
                      </Button>
                    </div>
                  </div>

                  <!-- Main Bar -->
                  <div class="relative h-6 w-full overflow-hidden rounded bg-muted/50">
                    {#if yearProgress?.inProgress}
                      <div
                        class="pointer-events-none absolute top-0 bottom-0 z-10 w-0.5 bg-destructive/70"
                        style="inset-inline-start: {yearProgress.percentage}%;"
                      ></div>
                    {/if}
                    <div
                      class="absolute top-0 bottom-0 flex items-center truncate rounded px-2 text-[11px] font-medium {active
                        ? 'border border-emerald-500/35 bg-emerald-500/20 text-emerald-700 dark:text-emerald-300'
                        : 'border border-primary/25 bg-primary/15 text-primary'}"
                      style="inset-inline-start: {rootRange.start}%; width: {rootRange.width}%;"
                    >
                      <span class="truncate">{l(root.name_ar, root.name) || root.name}</span>
                    </div>
                  </div>

                  <!-- Sub-periods Track -->
                  {#if children.length > 0}
                    <div class="relative h-5 w-full overflow-hidden rounded bg-muted/25">
                      {#each children as child (child.id)}
                        {@const childRange = getTimelineRange(child.start_date, child.end_date)}
                        <button
                          type="button"
                          class="absolute top-0 bottom-0 flex items-center truncate rounded border border-border/60 bg-card px-1.5 text-[10px] font-medium text-foreground transition-colors hover:z-10 hover:border-primary/50 cursor-pointer"
                          style="inset-inline-start: {childRange.start}%; width: {childRange.width}%;"
                          title={`${l(child.name_ar, child.name) || child.name} (${formatDate(child.start_date)} — ${formatDate(child.end_date)})`}
                          onclick={() => openEditPeriod(child)}
                        >
                          <span class="truncate">{l(child.name_ar, child.name) || child.name}</span>
                        </button>
                      {/each}
                    </div>
                  {/if}
                </div>
              {/each}
            </div>
          </section>
        {:else}
          <!-- Clean Responsive Structure Grid -->
          <section class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
            {#each rootPeriods as root (root.id)}
              {@const children = childrenByParent.get(root.id) ?? []}
              {@const active = isPeriodActive(root)}
              {@const locked = isPeriodLocked(root)}

              <div class="flex flex-col justify-between gap-3 rounded-md border border-border/60 bg-card p-4">
                <div class="flex flex-col gap-2">
                  <div class="flex items-start justify-between gap-2">
                    <div class="min-w-0">
                      <h3 class="truncate text-xs font-semibold text-foreground">
                        {l(root.name_ar, root.name) || root.name}
                      </h3>
                      <p class="mt-0.5 font-sans tabular-nums text-[11px] text-muted-foreground">
                        {formatDate(root.start_date)} — {formatDate(root.end_date)}
                      </p>
                    </div>
                    <div class="flex shrink-0 items-center gap-1">
                      {#if active}
                        <Badge
                          variant="info"
                          class="h-5 border-emerald-500/20 bg-emerald-500/10 px-1.5 text-[10px] text-emerald-600 dark:text-emerald-400"
                        >
                          {m.academic_calendar_active_badge()}
                        </Badge>
                      {:else if locked}
                        <Badge variant="secondary" class="h-5 px-1.5 text-[10px]">
                          {m.academic_calendar_locked_badge()}
                        </Badge>
                      {/if}
                      <Button
                        variant="ghost"
                        size="icon-sm"
                        class="h-6 w-6 text-muted-foreground hover:text-foreground"
                        onclick={() => openEditPeriod(root)}
                        title={m.common_action_edit_simple()}
                      >
                        <Pencil size={12} />
                      </Button>
                    </div>
                  </div>

                  <div class="flex flex-col gap-1.5 border-t border-border/40 pt-2.5">
                    <span class="text-[11px] font-medium text-muted-foreground">
                      {m.academic_calendar_subperiods_title()} ({children.length})
                    </span>
                    {#if children.length === 0}
                      <span class="text-[11px] text-muted-foreground/70">
                        {m.academic_calendar_no_subperiods()}
                      </span>
                    {:else}
                      <div class="flex flex-col gap-1">
                        {#each children as child (child.id)}
                          <button
                            type="button"
                            class="flex items-center justify-between gap-2 rounded bg-muted/35 px-2 py-1 text-start text-[11px] transition-colors hover:bg-muted cursor-pointer"
                            onclick={() => openEditPeriod(child)}
                          >
                            <span class="truncate font-medium text-foreground">
                              {l(child.name_ar, child.name) || child.name}
                            </span>
                            <span class="shrink-0 font-sans tabular-nums text-[10px] text-muted-foreground">
                              {formatDate(child.start_date)}
                            </span>
                          </button>
                        {/each}
                      </div>
                    {/if}
                  </div>
                </div>
              </div>
            {/each}
          </section>
        {/if}
      {/if}
  </div>
</div>

<YearCreateSheet
  bind:open={isYearSheetOpen}
  {orgId}
  year={editingYear}
  existingYears={years}
  onSuccess={() => refresh()}
/>

<PeriodCreateSheet
  bind:open={isPeriodSheetOpen}
  {orgId}
  period={editingPeriod}
  onSuccess={() => refresh()}
/>
