<!--
@component PeriodsManager
Clean, responsive Academic Periods directory powered by TanStack Query.
-->
<script lang="ts">
import { extractErrorMessage } from "$lib/api";
import {
  isGradeEntryOpen,
  isPeriodActive,
  isPeriodLocked,
} from "$lib/api/period-override";
import { formatDate, l } from "$lib/core/i18n";
import {
  createacademicCalendarsQuery,
  createPeriodLifecycleMutations,
  createPeriodsQuery,
} from "$lib/features/academics/queries";
import PeriodCreateSheet from "$lib/features/academics/components/period-create-sheet.svelte";
import * as m from "$lib/paraglide/messages";
import { confirmStore } from "$lib/stores";
import type { AcademicPeriodDto } from "@orbis/sdk";
import {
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
  Trash,
} from "@orbis/icons";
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
import SearchableMultiFilter, {
  type SearchableMultiFilterGroup,
} from "$lib/shared/components/searchable-multi-filter.svelte";

let { orgId }: { orgId: string } = $props();

// ── Queries & Mutations ──────────────────────────────────────
const periodsQuery = createPeriodsQuery(() => orgId);
const yearsQuery = createacademicCalendarsQuery(() => orgId);
const periodActions = createPeriodLifecycleMutations();

const periods = $derived(periodsQuery.data ?? []);
const academicCalendars = $derived(yearsQuery.data ?? []);
const isLoading = $derived(periodsQuery.isLoading || yearsQuery.isLoading);
const isError = $derived(periodsQuery.isError || yearsQuery.isError);
const errorMessage = $derived(
  periodsQuery.error
    ? extractErrorMessage(periodsQuery.error)
    : yearsQuery.error
      ? extractErrorMessage(yearsQuery.error)
      : "",
);
const isRefreshing = $derived(periodsQuery.isFetching || yearsQuery.isFetching);
const isMutating = $derived(
  periodActions.activatePeriod.isPending ||
    periodActions.lockPeriod.isPending ||
    periodActions.toggleGradeEntry.isPending ||
    periodActions.deletePeriod.isPending,
);

// ── Local UI State ───────────────────────────────────────────
let searchQuery = $state("");
let selectedFilters = $state<string[]>([]);
let collapsedNodes = $state<Record<string, boolean>>({});
let isSheetOpen = $state(false);
let editingPeriod = $state<AcademicPeriodDto | null>(null);

// ── Localization Helpers ─────────────────────────────────────
function formatPeriodKind(kind?: string | null): string {
  switch ((kind || "").toLowerCase()) {
    case "teaching":
      return m.periods_kind_teaching();
    case "examination":
    case "exam":
      return m.periods_kind_examination();
    case "holiday":
    case "break":
      return m.periods_kind_holiday();
    case "registration":
    case "enrollment":
      return m.periods_kind_registration();
    default:
      return kind || "";
  }
}

function formatPeriodType(periodType?: string | null): string {
  switch ((periodType || "").toLowerCase()) {
    case "semester":
      return m.periods_type_semester();
    case "term":
      return m.periods_type_term();
    case "trimester":
      return m.periods_type_trimester();
    case "quarter":
      return m.periods_type_quarter();
    case "month":
    case "monthly":
      return m.periods_type_month();
    case "summer":
      return m.periods_type_summer();
    case "year":
    case "annual":
      return m.periods_type_year();
    case "exam":
    case "examination":
      return m.periods_type_exam();
    default:
      return periodType || "";
  }
}

const yearsMap = $derived(new Map(academicCalendars.map((y) => [y.id, y])));

function getYearName(yearId?: string | null): string {
  if (!yearId) return "—";
  const y = yearsMap.get(yearId);
  return y ? l(y.name_ar, y.name) || y.name : "—";
}

// ── Metrics & Filters ────────────────────────────────────────
const activeCount = $derived(periods.filter((p) => isPeriodActive(p)).length);
const gradeOpenCount = $derived(
  periods.filter(
    (p) =>
      isGradeEntryOpen(p) &&
      (p.period_kind === "teaching" || p.period_kind === "examination"),
  ).length,
);

const filterGroups = $derived<SearchableMultiFilterGroup[]>([
  {
    id: "years",
    label: m.settings_nav_academic_calendars(),
    options: academicCalendars.map((y) => ({
      value: `year:${y.id}`,
      label: l(y.name_ar, y.name) || y.name,
    })),
  },
  {
    id: "status",
    label: m.common_word_status(),
    options: [
      { value: "status:active", label: m.academic_calendars_filter_active() },
      { value: "status:locked", label: m.academic_calendar_locked_badge() },
    ],
  },
]);

const selectedYears = $derived(
  selectedFilters
    .filter((f) => f.startsWith("year:"))
    .map((f) => f.replace("year:", "")),
);
const selectedStatuses = $derived(
  selectedFilters
    .filter((f) => f.startsWith("status:"))
    .map((f) => f.replace("status:", "")),
);

const hasActiveFilters = $derived(
  searchQuery.trim().length > 0 || selectedFilters.length > 0,
);

const filteredPeriods = $derived.by(() => {
  const q = searchQuery.trim().toLowerCase();
  return periods
    .filter((p) => {
      const matchesSearch =
        !q ||
        (p.name && p.name.toLowerCase().includes(q)) ||
        (p.name_ar && p.name_ar.toLowerCase().includes(q)) ||
        (p.code && p.code.toLowerCase().includes(q));

      const matchesYear =
        selectedYears.length === 0 ||
        (p.year_id && selectedYears.includes(p.year_id));

      const matchesStatus =
        selectedStatuses.length === 0 ||
        (selectedStatuses.includes("active") && isPeriodActive(p)) ||
        (selectedStatuses.includes("locked") && isPeriodLocked(p));

      return matchesSearch && matchesYear && matchesStatus;
    })
    .sort((a, b) => (a.start_date || "").localeCompare(b.start_date || ""));
});

// ── Natural Tree Order (roots + sub-periods) ─────────────────
type PeriodRow = {
  period: AcademicPeriodDto;
  depth: number;
  hasChildren: boolean;
};

const displayRows = $derived.by<PeriodRow[]>(() => {
  const childrenMap = new Map<string, AcademicPeriodDto[]>();
  const filteredIds = new Set(filteredPeriods.map((p) => p.id));

  for (const p of filteredPeriods) {
    if (p.parent_id && p.parent_id !== p.id && filteredIds.has(p.parent_id)) {
      const list = childrenMap.get(p.parent_id) ?? [];
      list.push(p);
      childrenMap.set(p.parent_id, list);
    }
  }

  const roots = filteredPeriods.filter(
    (p) => !p.parent_id || !filteredIds.has(p.parent_id),
  );

  const rows: PeriodRow[] = [];
  const visited = new Set<string>();

  function walk(node: AcademicPeriodDto, depth: number) {
    if (visited.has(node.id) || depth > 6) return;
    visited.add(node.id);
    const children = childrenMap.get(node.id) ?? [];
    rows.push({ period: node, depth, hasChildren: children.length > 0 });
    if (!collapsedNodes[node.id]) {
      for (const child of children) {
        walk(child, depth + 1);
      }
    }
  }

  for (const root of roots) {
    walk(root, 0);
  }
  return rows;
});

// ── Handlers ─────────────────────────────────────────────────
function clearFilters() {
  searchQuery = "";
  selectedFilters = [];
}

function toggleCollapse(periodId: string) {
  collapsedNodes[periodId] = !collapsedNodes[periodId];
}

function openCreateSheet() {
  editingPeriod = null;
  isSheetOpen = true;
}

function openEditSheet(period: AcademicPeriodDto) {
  editingPeriod = period;
  isSheetOpen = true;
}

async function handleActivate(periodId: string) {
  const confirmed = await confirmStore.prompt({
    title: m.ui_copy_activate_period_03ace2fa(),
    description: m.settings_ui_period_open_confirm(),
    confirmText: m.ui_copy_activate_c2b12d71(),
    variant: "default",
  });
  if (!confirmed) return;

  try {
    await periodActions.activatePeriod.mutateAsync(periodId);
    toast.success(m.ui_copy_period_activated_successfully_de714514());
  } catch (e: unknown) {
    toast.error(extractErrorMessage(e));
  }
}

async function handleLock(periodId: string) {
  const confirmed = await confirmStore.prompt({
    title: m.ui_copy_lock_close_period_57387762(),
    description: m.settings_ui_period_close_confirm(),
    confirmText: m.ui_copy_lock_period_54879736(),
    variant: "destructive",
  });
  if (!confirmed) return;

  try {
    await periodActions.lockPeriod.mutateAsync(periodId);
    toast.success(m.ui_copy_period_locked_successfully_c75e6ca2());
  } catch (e: unknown) {
    toast.error(extractErrorMessage(e));
  }
}

async function handleToggleGradeEntry(period: AcademicPeriodDto) {
  try {
    await periodActions.toggleGradeEntry.mutateAsync(period);
    toast.success(m.common_action_save());
  } catch (e: unknown) {
    toast.error(extractErrorMessage(e));
  }
}

async function handleDelete(periodId: string) {
  const confirmed = await confirmStore.prompt({
    title: m.periods_manager_delete_confirm_title(),
    description: m.periods_manager_delete_confirm_desc(),
    confirmText: m.common_action_delete(),
    variant: "destructive",
  });
  if (!confirmed) return;

  try {
    await periodActions.deletePeriod.mutateAsync(periodId);
    toast.success(m.periods_manager_delete_success());
  } catch (e: unknown) {
    toast.error(extractErrorMessage(e));
  }
}
</script>

{#snippet periodStatusBadges(node: AcademicPeriodDto)}
  {@const active = isPeriodActive(node)}
  {@const locked = isPeriodLocked(node)}
  {@const gradeOpen = isGradeEntryOpen(node)}
  {@const supportsGradeEntry =
    node.period_kind === "teaching" || node.period_kind === "examination"}

  <div class="flex flex-wrap items-center gap-1.5">
    {#if active}
      <Badge
        variant="info"
        class="h-5 gap-1 border-emerald-500/25 bg-emerald-500/10 px-2 text-[10px] font-semibold text-emerald-600 dark:text-emerald-400"
      >
        <span class="h-1.5 w-1.5 rounded-full bg-emerald-500"></span>
        {m.common_phase_active()}
      </Badge>
    {:else}
      <Badge variant="secondary" class="h-5 px-2 text-[10px] font-medium">
        {locked ? m.common_phase_locked() : m.common_status_disabled()}
      </Badge>
    {/if}

    {#if supportsGradeEntry}
      {#if active && !locked}
        <button
          type="button"
          class="inline-flex h-5 items-center gap-1 rounded-full border px-2 text-[10px] font-medium transition-colors cursor-pointer {gradeOpen
            ? 'border-emerald-500/30 bg-emerald-500/10 text-emerald-700 hover:bg-emerald-500/15 dark:text-emerald-400'
            : 'border-border/70 bg-muted/40 text-muted-foreground hover:bg-muted'}"
          disabled={isMutating}
          onclick={() => handleToggleGradeEntry(node)}
        >
          <span>
            {gradeOpen
              ? m.onboarding_step3_grade_entry_open()
              : m.onboarding_step3_grade_entry_closed()}
          </span>
        </button>
      {:else}
        <Badge variant="outline" class="h-5 px-2 text-[10px] text-muted-foreground">
          {gradeOpen
            ? m.onboarding_step3_grade_entry_open()
            : m.onboarding_step3_grade_entry_closed()}
        </Badge>
      {/if}
    {/if}
  </div>
{/snippet}

{#snippet periodRowActions(node: AcademicPeriodDto)}
  {@const active = isPeriodActive(node)}
  {@const locked = isPeriodLocked(node)}

  <div class="inline-flex items-center gap-1">
    {#if !active || locked}
      <Button
        variant="ghost"
        size="sm"
        class="h-7 gap-1 px-2 text-[11px] font-medium text-emerald-600 hover:bg-emerald-500/10 dark:text-emerald-400"
        disabled={isMutating}
        onclick={() => handleActivate(node.id)}
      >
        <CheckCircle size={12} />
        <span>{m.ui_copy_activate_c2b12d71()}</span>
      </Button>
    {:else}
      <Button
        variant="ghost"
        size="sm"
        class="h-7 gap-1 px-2 text-[11px] font-medium text-amber-600 hover:bg-amber-500/10 dark:text-amber-400"
        disabled={isMutating}
        onclick={() => handleLock(node.id)}
      >
        <Lock size={12} />
        <span>{m.common_td_ctx_lock()}</span>
      </Button>
    {/if}

    <Button
      variant="ghost"
      size="icon-sm"
      class="h-7 w-7 text-muted-foreground hover:text-foreground"
      onclick={() => openEditSheet(node)}
      title={m.common_action_edit_simple()}
    >
      <Pencil size={12} />
    </Button>

    <Button
      variant="ghost"
      size="icon-sm"
      class="h-7 w-7 text-muted-foreground hover:text-destructive"
      disabled={isMutating}
      onclick={() => handleDelete(node.id)}
      title={m.common_action_delete()}
    >
      <Trash size={12} />
    </Button>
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
          placeholder={m.periods_search_placeholder()}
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
          onclick={() => periodActions.refresh()}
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
          {m.settings_periods_add()}
        </Button>
      </div>
    </div>
  </header>

  <!-- Content Area -->
  <div class="flex w-full flex-col gap-4">
      <!-- Minimal Inline Meta Bar -->
      {#if !isLoading && !isError && periods.length > 0}
        <div class="flex flex-wrap items-center gap-x-5 gap-y-1.5 text-xs text-muted-foreground">
          <span>
            {m.periods_stat_total()}:
            <strong class="font-mono text-foreground">{periods.length}</strong>
          </span>
          <span class="inline-flex items-center gap-1.5">
            <span class="h-1.5 w-1.5 rounded-full bg-emerald-500"></span>
            {m.periods_stat_active()}:
            <strong class="font-mono text-foreground">{activeCount}</strong>
          </span>
          <span>
            {m.periods_stat_grade_open()}:
            <strong class="font-mono text-foreground">{gradeOpenCount}</strong>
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
            {m.periods_load_error()}
          </p>
          {#if errorMessage}
            <p class="max-w-md text-xs text-muted-foreground">{errorMessage}</p>
          {/if}
          <Button variant="outline" size="sm" class="mt-1 h-8 text-xs" onclick={() => periodActions.refresh()}>
            {m.common_retry()}
          </Button>
        </div>
      {:else if displayRows.length === 0}
        <div class="flex flex-col items-center justify-center gap-3 rounded-md border border-dashed border-border/70 bg-card/40 px-6 py-14 text-center">
          <div class="flex h-10 w-10 items-center justify-center rounded-md bg-muted text-muted-foreground">
            <ClockRotateRight size={20} />
          </div>
          <p class="text-xs font-semibold text-foreground">
            {hasActiveFilters
              ? m.academic_calendars_empty_search()
              : m.periods_manager_empty_all()}
          </p>
          {#if hasActiveFilters}
            <Button variant="outline" size="sm" class="h-8 text-xs" onclick={clearFilters}>
              {m.academic_years_clear_filters()}
            </Button>
          {:else}
            <Button size="sm" variant="lime" class="h-8 gap-1.5 px-3 text-xs font-semibold" onclick={openCreateSheet}>
              <Plus size={13} />
              {m.settings_periods_add()}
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
                  {m.periods_col_period()}
                </TableHead>
                <TableHead class="text-start text-[11px] font-semibold text-muted-foreground">
                  {m.periods_col_year()}
                </TableHead>
                <TableHead class="text-start text-[11px] font-semibold text-muted-foreground">
                  {m.periods_col_range()}
                </TableHead>
                <TableHead class="text-start text-[11px] font-semibold text-muted-foreground">
                  {m.common_word_status()}
                </TableHead>
                <TableHead class="w-40 text-end text-[11px] font-semibold text-muted-foreground">
                  {m.settings_units_column_actions()}
                </TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {#each displayRows as row (row.period.id)}
                {@const node = row.period}
                {@const isCollapsed = !!collapsedNodes[node.id]}
                {@const typeLabel = formatPeriodType(node.period_type)}
                {@const kindLabel = formatPeriodKind(node.period_kind)}

                <TableRow
                  class="transition-colors hover:bg-muted/25 {row.depth > 0 ? 'bg-muted/[0.08]' : ''}"
                >
                  <TableCell class="py-2.5">
                    <div
                      class="flex items-center gap-2 min-w-0"
                      style="padding-inline-start: {row.depth * 1.25}rem;"
                    >
                      {#if row.hasChildren}
                        <button
                          type="button"
                          class="flex h-5 w-5 shrink-0 items-center justify-center rounded border border-border/60 bg-background text-muted-foreground hover:bg-muted hover:text-foreground cursor-pointer"
                          onclick={() => toggleCollapse(node.id)}
                          aria-expanded={!isCollapsed}
                        >
                          {#if isCollapsed}
                            <ChevronRight size={12} class="rtl:rotate-180" />
                          {:else}
                            <ChevronDown size={12} />
                          {/if}
                        </button>
                      {:else if row.depth > 0}
                        <span class="h-1.5 w-1.5 shrink-0 rounded-full bg-border mx-1.5"></span>
                      {/if}

                      <div class="flex min-w-0 flex-col">
                        <div class="flex items-center gap-1.5 min-w-0">
                          <span class="truncate text-xs {row.depth === 0 ? 'font-semibold text-foreground' : 'font-medium text-foreground/90'}">
                            {l(node.name_ar, node.name) || node.name}
                          </span>
                          {#if node.code}
                            <span class="shrink-0 rounded border border-border/50 bg-muted/40 px-1 font-mono text-[10px] text-muted-foreground">
                              {node.code}
                            </span>
                          {/if}
                        </div>
                        {#if typeLabel || kindLabel}
                          <span class="text-[11px] text-muted-foreground">
                            {[typeLabel, kindLabel].filter(Boolean).join(" · ")}
                          </span>
                        {/if}
                      </div>
                    </div>
                  </TableCell>

                  <TableCell class="py-2.5">
                    <span class="inline-flex items-center gap-1.5 text-xs text-muted-foreground">
                      <Calendar size={12} class="shrink-0 opacity-70" />
                      <span class="truncate max-w-36">{getYearName(node.year_id)}</span>
                    </span>
                  </TableCell>

                  <TableCell class="py-2.5">
                    <span class="font-sans tabular-nums text-xs text-muted-foreground">
                      {formatDate(node.start_date)} — {formatDate(node.end_date)}
                    </span>
                  </TableCell>

                  <TableCell class="py-2.5">
                    {@render periodStatusBadges(node)}
                  </TableCell>

                  <TableCell class="py-2.5 text-end">
                    {@render periodRowActions(node)}
                  </TableCell>
                </TableRow>
              {/each}
            </TableBody>
          </Grid>
        </div>

        <!-- Mobile / Compact Stacked List (< md) -->
        <div class="divide-y divide-border/50 overflow-hidden rounded-md border border-border/60 bg-card md:hidden">
          {#each displayRows as row (row.period.id)}
            {@const node = row.period}
            {@const isCollapsed = !!collapsedNodes[node.id]}
            {@const typeLabel = formatPeriodType(node.period_type)}
            {@const kindLabel = formatPeriodKind(node.period_kind)}

            <div
              class="flex flex-col gap-2 p-3.5 {row.depth > 0 ? 'bg-muted/[0.08]' : ''}"
              style="padding-inline-start: {0.875 + row.depth * 1}rem;"
            >
              <div class="flex items-start justify-between gap-2">
                <div class="flex min-w-0 items-center gap-2">
                  {#if row.hasChildren}
                    <button
                      type="button"
                      class="flex h-5 w-5 shrink-0 items-center justify-center rounded border border-border/60 bg-background text-muted-foreground cursor-pointer"
                      onclick={() => toggleCollapse(node.id)}
                      aria-expanded={!isCollapsed}
                    >
                      {#if isCollapsed}
                        <ChevronRight size={12} class="rtl:rotate-180" />
                      {:else}
                        <ChevronDown size={12} />
                      {/if}
                    </button>
                  {/if}
                  <div class="min-w-0">
                    <p class="truncate text-xs font-semibold text-foreground">
                      {l(node.name_ar, node.name) || node.name}
                    </p>
                    <p class="text-[11px] text-muted-foreground">
                      {[getYearName(node.year_id), typeLabel, kindLabel].filter(Boolean).join(" · ")}
                    </p>
                  </div>
                </div>
              </div>

              <div class="flex flex-wrap items-center justify-between gap-2">
                <span class="font-sans tabular-nums text-[11px] text-muted-foreground">
                  {formatDate(node.start_date)} — {formatDate(node.end_date)}
                </span>
                {@render periodStatusBadges(node)}
              </div>

              <div class="flex items-center justify-end border-t border-border/40 pt-2">
                {@render periodRowActions(node)}
              </div>
            </div>
          {/each}
        </div>
      {/if}
  </div>
</div>

<PeriodCreateSheet
  bind:open={isSheetOpen}
  {orgId}
  period={editingPeriod}
  onSuccess={() => periodActions.refresh()}
/>
