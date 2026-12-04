<!--
@component AcademicCalendarsManager
Clean, responsive Academic Years directory powered by TanStack Query.
-->
<script lang="ts">
import { extractErrorMessage } from "$lib/api";
import { formatDate, l } from "$lib/core/i18n";
import { isPeriodActive, isPeriodLocked } from "$lib/api/period-override";
import * as m from "$lib/paraglide/messages";
import { confirmStore } from "$lib/stores";
import {
  createacademicCalendarsQuery,
  createAcademicYearLifecycleMutations,
  createPeriodsQuery,
} from "$lib/features/academics/queries";
import type { AcademicCalendarDto, AcademicPeriodDto } from "@orbis/sdk";
import { LoadingIndicator, toast } from "@orbis/ui";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Skeleton } from "@orbis/ui/skeleton";
import {
  Grid,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@orbis/ui/table";
import {
  ArchiveBox,
  Calendar,
  CheckCircle,
  ChevronDown,
  ChevronRight,
  ClockRotateRight,
  Lock,
  Pencil,
  Plus,
  Refresh,
  Search,
} from "@orbis/icons";
import SearchableMultiFilter, {
  type SearchableMultiFilterGroup,
} from "$lib/shared/components/searchable-multi-filter.svelte";
import YearCreateSheet from "./year-create-sheet.svelte";

let { orgId }: { orgId: string } = $props();

// ── Queries & Mutations ──────────────────────────────────────
const yearsQuery = createacademicCalendarsQuery(() => orgId);
const periodsQuery = createPeriodsQuery(() => orgId);
const yearActions = createAcademicYearLifecycleMutations(() => orgId);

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
const isMutating = $derived(
  yearActions.activateYear.isPending ||
    yearActions.closeYear.isPending ||
    yearActions.archiveYear.isPending,
);

// ── Local UI State ───────────────────────────────────────────
let searchQuery = $state("");
let selectedFilters = $state<string[]>([]);
let expandedYears = $state<Record<string, boolean>>({});
let isSheetOpen = $state(false);
let editingYear = $state<AcademicCalendarDto | null>(null);

$effect(() => {
  const active = years.find((y) => y.status === "active");
  if (active && Object.keys(expandedYears).length === 0) {
    expandedYears[active.id] = true;
  }
});

// ── Derived Data ─────────────────────────────────────────────
const periodsByYear = $derived.by(() => {
  const map = new Map<string, AcademicPeriodDto[]>();
  for (const period of periods) {
    const list = map.get(period.year_id) ?? [];
    list.push(period);
    map.set(period.year_id, list);
  }
  for (const list of map.values()) {
    list.sort((a, b) => (a.start_date || "").localeCompare(b.start_date || ""));
  }
  return map;
});

function getYearProgress(year: AcademicCalendarDto): number | null {
  if (!year.start_date || !year.end_date) return null;
  const start = new Date(year.start_date).getTime();
  const end = new Date(year.end_date).getTime();
  if (Number.isNaN(start) || Number.isNaN(end) || end <= start) return null;
  if (year.status === "closed" || year.status === "archived") return 100;
  const now = Date.now();
  if (now <= start) return 0;
  if (now >= end) return 100;
  return Math.round(((now - start) / (end - start)) * 100);
}

const statusOrder: Record<string, number> = {
  active: 0,
  planning: 1,
  closed: 2,
  archived: 3,
};

const activeYear = $derived(years.find((y) => y.status === "active") ?? null);

const filterGroups = $derived<SearchableMultiFilterGroup[]>([
  {
    id: "status",
    label: m.common_word_status(),
    options: [
      { value: "status:active", label: m.academic_calendars_filter_active() },
      {
        value: "status:planning",
        label: m.academic_calendars_filter_planning(),
      },
      { value: "status:closed", label: m.academic_calendars_filter_closed() },
      {
        value: "status:archived",
        label: m.academic_calendars_filter_archived(),
      },
    ],
  },
]);

const selectedStatuses = $derived(
  selectedFilters
    .filter((f) => f.startsWith("status:"))
    .map((f) => f.replace("status:", "")),
);

const hasActiveFilters = $derived(
  searchQuery.trim().length > 0 || selectedFilters.length > 0,
);

const filteredYears = $derived.by(() => {
  const q = searchQuery.trim().toLowerCase();
  return years
    .filter((y) => {
      const matchesSearch =
        !q ||
        (y.name && y.name.toLowerCase().includes(q)) ||
        (y.name_ar && y.name_ar.toLowerCase().includes(q));
      const status = y.status || "planning";
      const matchesStatus =
        selectedStatuses.length === 0 || selectedStatuses.includes(status);
      return matchesSearch && matchesStatus;
    })
    .sort((a, b) => {
      const diff =
        (statusOrder[a.status || "planning"] ?? 1) -
        (statusOrder[b.status || "planning"] ?? 1);
      if (diff !== 0) return diff;
      return (b.start_date || "").localeCompare(a.start_date || "");
    });
});

// ── Handlers ─────────────────────────────────────────────────
function clearFilters() {
  searchQuery = "";
  selectedFilters = [];
}

function toggleExpand(yearId: string) {
  expandedYears[yearId] = !expandedYears[yearId];
}

function openCreateSheet() {
  editingYear = null;
  isSheetOpen = true;
}

function openEditSheet(year: AcademicCalendarDto) {
  editingYear = year;
  isSheetOpen = true;
}

async function handleActivate(year: AcademicCalendarDto) {
  if (year.status === "active") return;
  const displayName = l(year.name_ar, year.name) || year.name;
  const confirmed = await confirmStore.prompt({
    title: m.academic_calendars_activate_confirm_title(),
    description: `${m.academic_calendars_activate_confirm_desc()} (${displayName})`,
    confirmText: m.academic_calendars_activate_btn(),
    variant: "default",
  });
  if (!confirmed) return;

  try {
    await yearActions.activateYear.mutateAsync(year.id);
    toast.success(m.academic_calendars_activate_success());
  } catch (e: unknown) {
    toast.error(extractErrorMessage(e));
  }
}

async function handleClose(year: AcademicCalendarDto) {
  const displayName = l(year.name_ar, year.name) || year.name;
  const confirmed = await confirmStore.prompt({
    title: m.academic_calendars_close_confirm_title(),
    description: `${m.academic_calendars_close_confirm_desc()} (${displayName})`,
    confirmText: m.academic_calendars_close_btn(),
    variant: "destructive",
  });
  if (!confirmed) return;

  try {
    await yearActions.closeYear.mutateAsync(year.id);
    toast.success(m.academic_calendars_close_success());
  } catch (e: unknown) {
    toast.error(extractErrorMessage(e));
  }
}

async function handleArchive(year: AcademicCalendarDto) {
  const displayName = l(year.name_ar, year.name) || year.name;
  const confirmed = await confirmStore.prompt({
    title: m.academic_calendars_archive_confirm_title(),
    description: `${m.academic_calendars_archive_confirm_desc()} (${displayName})`,
    confirmText: m.academic_calendars_archive_btn(),
    variant: "destructive",
  });
  if (!confirmed) return;

  try {
    await yearActions.archiveYear.mutateAsync(year.id);
    toast.success(m.academic_calendars_archive_success());
  } catch (e: unknown) {
    toast.error(extractErrorMessage(e));
  }
}
</script>

{#snippet statusBadge(status: string | undefined)}
  {#if status === "active"}
    <Badge
      variant="info"
      class="h-5 gap-1.5 border-emerald-500/25 bg-emerald-500/10 px-2 text-[10px] font-semibold text-emerald-600 dark:text-emerald-400"
    >
      <span class="h-1.5 w-1.5 rounded-full bg-emerald-500"></span>
      {m.academic_calendar_active_badge()}
    </Badge>
  {:else if status === "closed"}
    <Badge
      variant="secondary"
      class="h-5 border-amber-500/25 bg-amber-500/10 px-2 text-[10px] font-medium text-amber-600 dark:text-amber-400"
    >
      {m.academic_calendars_filter_closed()}
    </Badge>
  {:else if status === "archived"}
    <Badge variant="outline" class="h-5 px-2 text-[10px] font-medium text-muted-foreground">
      {m.academic_calendars_filter_archived()}
    </Badge>
  {:else}
    <Badge variant="secondary" class="h-5 px-2 text-[10px] font-medium">
      {m.academic_calendars_filter_planning()}
    </Badge>
  {/if}
{/snippet}

{#snippet yearRowActions(year: AcademicCalendarDto)}
  {@const isActive = year.status === "active"}
  {@const isArchived = year.status === "archived"}
  <div class="inline-flex items-center gap-1">
    {#if !isActive && !isArchived}
      <Button
        variant="ghost"
        size="sm"
        class="h-7 gap-1 px-2 text-[11px] font-medium text-emerald-600 hover:bg-emerald-500/10 dark:text-emerald-400"
        disabled={isMutating}
        onclick={() => handleActivate(year)}
      >
        <CheckCircle size={12} />
        <span>{m.academic_calendars_activate_btn()}</span>
      </Button>
    {/if}

    {#if isActive}
      <Button
        variant="ghost"
        size="sm"
        class="h-7 gap-1 px-2 text-[11px] font-medium text-amber-600 hover:bg-amber-500/10 dark:text-amber-400"
        disabled={isMutating}
        onclick={() => handleClose(year)}
      >
        <Lock size={12} />
        <span>{m.academic_calendars_close_btn()}</span>
      </Button>
    {/if}

    {#if !isArchived && !isActive}
      <Button
        variant="ghost"
        size="icon-sm"
        class="h-7 w-7 text-muted-foreground hover:text-foreground"
        disabled={isMutating}
        onclick={() => handleArchive(year)}
        title={m.academic_calendars_archive_btn()}
      >
        <ArchiveBox size={13} />
      </Button>
    {/if}

    <Button
      variant="ghost"
      size="icon-sm"
      class="h-7 w-7 text-muted-foreground hover:text-foreground"
      onclick={() => openEditSheet(year)}
      title={m.common_action_edit_simple()}
    >
      <Pencil size={13} />
    </Button>
  </div>
{/snippet}

{#snippet expandedPeriodsPanel(yearPeriods: AcademicPeriodDto[])}
  <div class="border-t border-border/40 bg-muted/20 px-4 py-3 sm:px-6">
    <div class="mb-2 flex items-center justify-between gap-2">
      <span class="text-[11px] font-medium text-muted-foreground">
        {m.academic_calendars_child_periods_title()} ({yearPeriods.length})
      </span>
      <a
        href={`/${orgId}/settings/periods`}
        class="inline-flex items-center gap-1 text-[11px] font-medium text-primary hover:underline"
      >
        <span>{m.academic_calendars_manage_periods_link()}</span>
        <ChevronRight size={11} class="rtl:rotate-180" />
      </a>
    </div>

    {#if yearPeriods.length === 0}
      <p class="py-2 text-xs text-muted-foreground">
        {m.academic_calendars_no_periods_configured()}
      </p>
    {:else}
      <div class="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
        {#each yearPeriods as period (period.id)}
          <div class="flex items-center justify-between gap-2 rounded-md border border-border/60 bg-background px-3 py-2">
            <div class="min-w-0">
              <p class="truncate text-xs font-medium text-foreground">
                {l(period.name_ar, period.name) || period.name}
              </p>
              <p class="font-sans tabular-nums text-[10px] text-muted-foreground">
                {formatDate(period.start_date)} — {formatDate(period.end_date)}
              </p>
            </div>
            {#if isPeriodActive(period)}
              <Badge
                variant="info"
                class="h-4 shrink-0 border-emerald-500/20 bg-emerald-500/10 px-1.5 text-[10px] text-emerald-600 dark:text-emerald-400"
              >
                {m.academic_calendar_active_badge()}
              </Badge>
            {:else if isPeriodLocked(period)}
              <Badge variant="secondary" class="h-4 shrink-0 px-1.5 text-[10px]">
                {m.academic_calendar_locked_badge()}
              </Badge>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  </div>
{/snippet}

<div class="flex h-full w-full flex-col gap-4 overflow-y-auto p-6 scrollbar-hide font-sans text-start">
  <!-- Clean Responsive Toolbar -->
  <header class="shrink-0">
    <div class="flex flex-wrap items-center gap-2">
      <div class="relative min-w-0 flex-1 basis-48 max-w-sm">
        <Search
          size={14}
          class="pointer-events-none absolute inset-s-2.5 top-1/2 -translate-y-1/2 text-muted-foreground"
        />
        <Input
          type="text"
          placeholder={m.academic_calendars_search_placeholder()}
          bind:value={searchQuery}
          class="h-8 border-border/60 bg-card ps-8 text-xs"
        />
      </div>

      <div class="ms-auto flex items-center gap-2">
        <SearchableMultiFilter
          groups={filterGroups}
          bind:selectedValues={selectedFilters}
          placeholder={m.academic_calendars_filter_placeholder()}
          searchPlaceholder={m.academic_calendars_filter_search()}
          emptyText={m.academic_calendars_no_matching_filters()}
        />
        <Button
          variant="ghost"
          size="icon-sm"
          onclick={() => yearActions.refresh()}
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
          onclick={openCreateSheet}
        >
          <Plus size={14} class="me-1.5" />
          {m.academic_calendars_add_btn()}
        </Button>
      </div>
    </div>
  </header>

  <!-- Content Area -->
  <div class="flex w-full flex-col gap-4">
      <!-- Minimal Inline Meta Bar -->
      {#if !isLoading && !isError && years.length > 0}
        <div class="flex flex-wrap items-center gap-x-5 gap-y-1.5 text-xs text-muted-foreground">
          <span>
            {m.academic_years_stat_total()}:
            <strong class="font-mono text-foreground">{years.length}</strong>
          </span>
          {#if activeYear}
            <span class="inline-flex items-center gap-1.5">
              <span class="h-1.5 w-1.5 rounded-full bg-emerald-500"></span>
              {m.academic_years_stat_active()}:
              <strong class="text-foreground">
                {l(activeYear.name_ar, activeYear.name) || activeYear.name}
              </strong>
            </span>
          {/if}
          <span>
            {m.academic_years_stat_periods()}:
            <strong class="font-mono text-foreground">{periods.length}</strong>
          </span>
        </div>
      {/if}

      {#if isLoading}
        <div class="flex flex-col gap-2 rounded-md border border-border/60 bg-card p-4">
          <Skeleton class="h-10 w-full rounded-sm" />
          <Skeleton class="h-12 w-full rounded-sm" />
          <Skeleton class="h-12 w-full rounded-sm" />
        </div>
      {:else if isError}
        <div class="flex flex-col items-center justify-center gap-2 rounded-md border border-destructive/25 bg-destructive/5 px-6 py-10 text-center">
          <p class="text-xs font-semibold text-destructive">
            {m.academic_years_load_error()}
          </p>
          {#if errorMessage}
            <p class="max-w-md text-xs text-muted-foreground">{errorMessage}</p>
          {/if}
          <Button variant="outline" size="sm" class="mt-1 h-8 text-xs" onclick={() => yearActions.refresh()}>
            {m.common_retry()}
          </Button>
        </div>
      {:else if filteredYears.length === 0}
        <div class="flex flex-col items-center justify-center gap-3 rounded-md border border-dashed border-border/70 bg-card/40 px-6 py-14 text-center">
          <div class="flex h-10 w-10 items-center justify-center rounded-md bg-muted text-muted-foreground">
            <Calendar size={20} />
          </div>
          <p class="text-xs font-semibold text-foreground">
            {hasActiveFilters
              ? m.academic_calendars_empty_search()
              : m.academic_calendars_empty_title()}
          </p>
          {#if hasActiveFilters}
            <Button variant="outline" size="sm" class="h-8 text-xs" onclick={clearFilters}>
              {m.academic_years_clear_filters()}
            </Button>
          {:else}
            <Button variant="lime" size="sm" class="h-8 gap-1.5 px-3 text-xs font-semibold" onclick={openCreateSheet}>
              <Plus size={13} />
              {m.academic_calendars_add_btn()}
            </Button>
          {/if}
        </div>
      {:else}
        <!-- Desktop Table (md+) -->
        <div class="hidden overflow-hidden rounded-md border border-border/60 bg-card md:block">
          <Grid>
            <TableHeader>
              <TableRow class="bg-muted/30 hover:bg-muted/30">
                <TableHead class="text-start text-[11px] font-semibold text-muted-foreground">
                  {m.academic_years_col_year()}
                </TableHead>
                <TableHead class="text-start text-[11px] font-semibold text-muted-foreground">
                  {m.academic_years_col_range()}
                </TableHead>
                <TableHead class="w-32 text-start text-[11px] font-semibold text-muted-foreground">
                  {m.academic_years_col_periods()}
                </TableHead>
                <TableHead class="w-48 text-end text-[11px] font-semibold text-muted-foreground">
                  {m.settings_units_column_actions()}
                </TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {#each filteredYears as year (year.id)}
                {@const yearPeriods = periodsByYear.get(year.id) ?? []}
                {@const isExpanded = !!expandedYears[year.id]}
                {@const progress = getYearProgress(year)}

                <TableRow class="transition-colors hover:bg-muted/25">
                  <TableCell class="py-3">
                    <div class="flex items-center gap-2.5 min-w-0">
                      <button
                        type="button"
                        class="flex h-6 w-6 shrink-0 items-center justify-center rounded border border-border/60 bg-background text-muted-foreground transition-colors hover:bg-muted hover:text-foreground cursor-pointer"
                        onclick={() => toggleExpand(year.id)}
                        aria-expanded={isExpanded}
                      >
                        {#if isExpanded}
                          <ChevronDown size={13} />
                        {:else}
                          <ChevronRight size={13} class="rtl:rotate-180" />
                        {/if}
                      </button>
                      <button
                        type="button"
                        class="truncate text-start text-xs font-semibold text-foreground hover:text-primary cursor-pointer"
                        onclick={() => toggleExpand(year.id)}
                      >
                        {l(year.name_ar, year.name) || year.name}
                      </button>
                      {@render statusBadge(year.status)}
                    </div>
                  </TableCell>

                  <TableCell class="py-3">
                    <div class="flex flex-col gap-1.5 max-w-xs">
                      <span class="font-sans tabular-nums text-xs text-muted-foreground">
                        {formatDate(year.start_date)} — {formatDate(year.end_date)}
                      </span>
                      {#if progress !== null && year.status === "active"}
                        <div class="flex items-center gap-2">
                          <div class="h-1 flex-1 overflow-hidden rounded-full bg-muted">
                            <div
                              class="h-full rounded-full bg-emerald-500"
                              style="width: {progress}%"
                            ></div>
                          </div>
                          <span class="font-mono text-[10px] text-muted-foreground">
                            {progress}%
                          </span>
                        </div>
                      {/if}
                    </div>
                  </TableCell>

                  <TableCell class="py-3">
                    <button
                      type="button"
                      class="inline-flex items-center gap-1.5 rounded border border-border/60 bg-background px-2 py-0.5 text-[11px] font-medium text-foreground hover:bg-muted cursor-pointer"
                      onclick={() => toggleExpand(year.id)}
                    >
                      <ClockRotateRight size={11} class="text-muted-foreground" />
                      <span>{m.academic_calendars_count_tag({ count: yearPeriods.length })}</span>
                    </button>
                  </TableCell>

                  <TableCell class="py-3 text-end">
                    {@render yearRowActions(year)}
                  </TableCell>
                </TableRow>

                {#if isExpanded}
                  <TableRow class="hover:bg-transparent">
                    <TableCell colspan={4} class="p-0">
                      {@render expandedPeriodsPanel(yearPeriods)}
                    </TableCell>
                  </TableRow>
                {/if}
              {/each}
            </TableBody>
          </Grid>
        </div>

        <!-- Mobile / Compact Stacked List (< md) -->
        <div class="divide-y divide-border/50 overflow-hidden rounded-md border border-border/60 bg-card md:hidden">
          {#each filteredYears as year (year.id)}
            {@const yearPeriods = periodsByYear.get(year.id) ?? []}
            {@const isExpanded = !!expandedYears[year.id]}

            <div>
              <div class="flex flex-col gap-2.5 p-3.5">
                <div class="flex items-start justify-between gap-2">
                  <button
                    type="button"
                    class="flex min-w-0 items-center gap-2 text-start cursor-pointer"
                    onclick={() => toggleExpand(year.id)}
                  >
                    {#if isExpanded}
                      <ChevronDown size={14} class="shrink-0 text-muted-foreground" />
                    {:else}
                      <ChevronRight size={14} class="shrink-0 text-muted-foreground rtl:rotate-180" />
                    {/if}
                    <span class="truncate text-xs font-semibold text-foreground">
                      {l(year.name_ar, year.name) || year.name}
                    </span>
                  </button>
                  {@render statusBadge(year.status)}
                </div>

                <div class="flex flex-wrap items-center justify-between gap-2 ps-6 text-[11px] text-muted-foreground">
                  <span class="font-sans tabular-nums">
                    {formatDate(year.start_date)} — {formatDate(year.end_date)}
                  </span>
                  <span>{m.academic_calendars_count_tag({ count: yearPeriods.length })}</span>
                </div>

                <div class="flex items-center justify-end border-t border-border/40 pt-2">
                  {@render yearRowActions(year)}
                </div>
              </div>

              {#if isExpanded}
                {@render expandedPeriodsPanel(yearPeriods)}
              {/if}
            </div>
          {/each}
        </div>
      {/if}
  </div>
</div>

<YearCreateSheet
  bind:open={isSheetOpen}
  {orgId}
  year={editingYear}
  existingYears={years}
  onSuccess={() => yearActions.refresh()}
/>
