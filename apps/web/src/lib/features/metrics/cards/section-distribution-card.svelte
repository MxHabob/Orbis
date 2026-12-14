<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { Skeleton } from "@orbis/ui";
import {
  Card,
  CardHeader,
  CardTitle,
  CardDescription,
  CardContent,
} from "@orbis/ui/card";
import { ChartContainer, BarChart, type BarDatum } from "@orbis/ui/chart";
import {
  createSectionsSummaryQuery,
  createSubjectsQuery,
  createTeachersQuery,
} from "$lib/features/academics/queries";
import { academicContext } from "$lib/stores";
import { getLocale } from "$lib/paraglide/runtime";
import { formatNumber } from "$lib/core/i18n";
import DragIndicator from "../components/drag-indicator.svelte";

let {
  orgId,
  selectedClass = "all",
  selectedTerm = "all",
  period = "this-year",
  isEditing = false,
}: {
  orgId: string;
  selectedClass?: string;
  selectedTerm?: string;
  period?: string;
  isEditing?: boolean;
} = $props();

const CHART_TOKENS = [
  "var(--chart-1)",
  "var(--chart-2)",
  "var(--chart-3)",
  "var(--chart-4)",
  "var(--chart-5)",
];

const effectivePeriodId = $derived(
  selectedTerm !== "all"
    ? selectedTerm
    : academicContext.effectivePeriodId || undefined,
);

const summaryQuery = createSectionsSummaryQuery(
  () => orgId,
  () => effectivePeriodId,
);
const teachersQuery = createTeachersQuery(() => orgId);
const subjectsQuery = createSubjectsQuery(() => orgId);

const isLoading = $derived(summaryQuery.isLoading);

const filteredItems = $derived(
  (summaryQuery.data?.items ?? []).filter((item) =>
    selectedClass === "all" ? true : item.section.id === selectedClass,
  ),
);

const bars = $derived<BarDatum[]>(
  filteredItems
    .map((item, idx) => ({
      label:
        (getLocale() === "ar"
          ? item.section.name_ar || item.section.name
          : item.section.name || item.section.name_ar) ||
        String(item.section.id),
      value: Number(item.active_students ?? item.section.current_students ?? 0),
      color: item.section.color || CHART_TOKENS[idx % CHART_TOKENS.length],
    }))
    .sort((a, b) => b.value - a.value)
    .slice(0, 9),
);

const activeClassesCount = $derived(filteredItems.length);
const teachersCount = $derived(
  teachersQuery.data?.total_count ?? teachersQuery.data?.items.length ?? 0,
);
const subjectsCount = $derived(
  summaryQuery.data?.total_subjects ?? subjectsQuery.data?.length ?? 0,
);
const occupancyRate = $derived(
  summaryQuery.data?.occupancy_rate != null
    ? Math.round(summaryQuery.data.occupancy_rate)
    : null,
);
</script>

<Card class="h-full min-h-[265px] border-border/60 bg-card shadow-xs font-sans flex flex-col justify-between">
  {#if isLoading}
    <CardContent class="p-5 flex flex-col gap-4">
      <Skeleton class="h-6 w-40" />
      <Skeleton class="h-36 w-full rounded-md" />
    </CardContent>
  {:else}
    <CardHeader class="flex flex-row items-start justify-between border-b border-border/40 pb-3">
      <div class="text-start">
        <div class="flex items-center gap-2">
          <CardTitle class="text-sm font-semibold">{m.reports_class_dist_title()}</CardTitle>
          {#if isEditing}<DragIndicator />{/if}
        </div>
        <CardDescription class="text-xs font-mono">
          {m.reports_class_dist_active_classes({ count: activeClassesCount })}
        </CardDescription>
      </div>
      <div class="flex flex-wrap items-center justify-end gap-2 text-[11px] font-mono text-muted-foreground">
        {#if occupancyRate !== null}
          <span>{occupancyRate}%</span>
        {/if}
        {#if teachersCount > 0}
          <span>· {formatNumber(teachersCount)} {m.academics_overview_kpi_total_teachers()}</span>
        {/if}
        {#if subjectsCount > 0}
          <span>· {formatNumber(subjectsCount)} {m.common_search_group_subjects()}</span>
        {/if}
      </div>
    </CardHeader>

    <CardContent class="p-5 flex-1 flex items-end">
      <ChartContainer>
        <BarChart
          data={bars}
          primaryLabel={m.common_word_students()}
          height={165}
        />
      </ChartContainer>
    </CardContent>
  {/if}
</Card>
