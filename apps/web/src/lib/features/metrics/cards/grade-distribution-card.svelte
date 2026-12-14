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
import { formatNumber } from "$lib/core/i18n";
import { createAcademicIntelligenceQuery } from "$lib/features/academics/queries";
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

const intelligenceQuery = createAcademicIntelligenceQuery(
  () => orgId,
  () => (selectedTerm !== "all" ? selectedTerm : undefined),
  () => selectedClass,
);

const data = $derived(intelligenceQuery.data);
const isLoading = $derived(intelligenceQuery.isLoading);

const bars = $derived.by<BarDatum[]>(() => {
  const dist = data?.grade_distribution;
  if (!dist) return [];
  return [
    { label: "A+", value: dist.a_plus, color: "var(--chart-2)" },
    { label: "A", value: dist.a, color: "var(--chart-2)" },
    { label: "B+", value: dist.b_plus, color: "var(--chart-1)" },
    { label: "B", value: dist.b, color: "var(--chart-1)" },
    { label: "C+", value: dist.c_plus, color: "var(--chart-3)" },
    { label: "C", value: dist.c, color: "var(--chart-3)" },
    { label: "D+", value: dist.d_plus, color: "var(--chart-4)" },
    { label: "D", value: dist.d, color: "var(--chart-4)" },
    { label: "F", value: dist.f, color: "var(--chart-5)" },
  ];
});
</script>

<Card class="h-full min-h-[265px] border-border/60 bg-card shadow-xs font-sans flex flex-col justify-between">
  {#if isLoading}
    <CardContent class="p-5 flex flex-col gap-4">
      <div class="flex justify-between">
        <Skeleton class="h-5 w-32" />
        <Skeleton class="h-8 w-24" />
      </div>
      <Skeleton class="h-36 w-full rounded-md" />
    </CardContent>
  {:else}
    <CardHeader class="flex flex-row items-stretch justify-between border-b border-border/40 p-0">
      <div class="flex flex-col justify-center gap-1 px-5 py-4 text-start">
        <div class="flex items-center gap-2">
          <CardTitle class="text-sm font-semibold">{m.common_control_grade_distribution()}</CardTitle>
          {#if isEditing}
            <DragIndicator />
          {/if}
        </div>
        <CardDescription class="text-xs font-mono">
          {formatNumber(data?.graded_records_count ?? 0)} {m.academics_overview_intelligence_records_count()}
        </CardDescription>
      </div>

      <div class="flex divide-x divide-border/40 rtl:divide-x-reverse">
        <div class="flex flex-col justify-center px-4 py-3 text-start">
          <span class="text-[11px] text-muted-foreground">{m.academics_results_stat_pass_rate()}</span>
          <span class="font-mono text-lg font-bold tabular-nums text-foreground">
            {data?.pass_rate != null ? `${data.pass_rate}%` : "—"}
          </span>
        </div>
        <div class="flex flex-col justify-center px-4 py-3 text-start">
          <span class="text-[11px] text-muted-foreground">{m.academics_results_stat_average()}</span>
          <span class="font-mono text-lg font-bold tabular-nums text-foreground">
            {data?.average_score != null ? `${data.average_score}%` : "—"}
          </span>
        </div>
      </div>
    </CardHeader>

    <CardContent class="p-5 flex-1 flex items-end">
      <ChartContainer config={{ grades: { label: m.common_breadcrumb_grades(), color: "var(--chart-1)" } }}>
        <BarChart
          data={bars}
          primaryLabel={m.common_word_students()}
          height={165}
        />
      </ChartContainer>
    </CardContent>
  {/if}
</Card>
