<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { Skeleton } from "@orbis/ui";
import {
  Card,
  CardHeader,
  CardTitle,
  CardDescription,
  CardContent,
  CardFooter,
} from "@orbis/ui/card";
import { ChartContainer, DonutChart, type DonutSlice } from "@orbis/ui/chart";
import { formatNumber } from "#lib/core/i18n";
import { createAcademicIntelligenceQuery } from "#lib/features/academics/queries";
import { localizeHref } from "#lib/paraglide/runtime";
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
const totalRecords = $derived(data?.behavior_records_count ?? 0);

const slices = $derived<DonutSlice[]>([
  {
    label: m.academics_behavior_type_positive(),
    value: data?.behavior_positive_count ?? 0,
    color: "var(--chart-2)",
  },
  {
    label: m.academics_behavior_type_negative(),
    value: data?.behavior_negative_count ?? 0,
    color: "var(--chart-5)",
  },
]);
</script>

<Card class="h-full min-h-[265px] border-border/60 bg-card shadow-xs font-sans flex flex-col justify-between">
  {#if intelligenceQuery.isLoading}
    <CardContent class="p-5 flex items-center justify-center">
      <Skeleton class="h-44 w-44 rounded-full" />
    </CardContent>
  {:else}
    <CardHeader class="pb-2">
      <div class="flex items-center justify-between gap-2">
        <CardTitle class="text-sm font-semibold">{m.academics_overview_intelligence_behavior_health()}</CardTitle>
        {#if isEditing}<DragIndicator />{/if}
      </div>
      <CardDescription class="text-xs font-mono">
        {formatNumber(totalRecords)} {m.academics_overview_intelligence_records_count()} ·
        {m.academics_behavior_points()}: {formatNumber(data?.behavior_net_points ?? 0)}
      </CardDescription>
    </CardHeader>

    <CardContent class="py-2 flex-1 flex items-center justify-center">
      <ChartContainer>
        <DonutChart
          data={slices}
          centerValue={data?.behavior_health_rate != null ? `${data.behavior_health_rate}%` : "—"}
          centerLabel={m.academics_overview_intelligence_behavior_health()}
          size={172}
        />
      </ChartContainer>
    </CardContent>

    <CardFooter class="justify-between gap-4 border-t border-border/40 pt-3 pb-4 text-xs">
      <div class="flex items-center gap-4">
        {#each slices as slice}
          <div class="flex items-center gap-1.5">
            <span class="h-2.5 w-2.5 rounded-xs" style="background-color: {slice.color};"></span>
            <span class="text-muted-foreground">{slice.label}</span>
            <span class="font-mono font-semibold text-foreground tabular-nums">{formatNumber(slice.value)}</span>
          </div>
        {/each}
      </div>
      <a href={localizeHref(`/${orgId}/academics/behavior`)} class="text-primary hover:underline">
        {m.common_breadcrumb_behavior()}
      </a>
    </CardFooter>
  {/if}
</Card>
