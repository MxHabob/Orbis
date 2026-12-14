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
import { ChartContainer, AreaChart, type AreaDatum } from "@orbis/ui/chart";
import { formatDate, formatNumber } from "$lib/core/i18n";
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

const series = $derived<AreaDatum[]>(
  (data?.attendance_trend ?? []).map((pt) => ({
    label: formatDate(pt.date, "date", { month: "short", day: "numeric" }),
    value: pt.rate,
    displayValue: `${pt.rate}% (${formatNumber(pt.present)}/${formatNumber(pt.total)})`,
  })),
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
          <CardTitle class="text-sm font-semibold">{m.common_card_attendance_rate()}</CardTitle>
          {#if isEditing}<DragIndicator />{/if}
        </div>
        <CardDescription class="text-xs font-mono">
          {formatNumber(data?.attendance_records_count ?? 0)} {m.academics_overview_intelligence_records_count()}
        </CardDescription>
      </div>
      <div class="font-mono text-2xl font-bold tabular-nums text-foreground">
        {data?.attendance_rate != null ? `${data.attendance_rate}%` : "—"}
      </div>
    </CardHeader>

    <CardContent class="p-5 flex-1 flex items-end">
      <ChartContainer config={{ attendance: { label: m.common_card_attendance_rate(), color: "var(--chart-3)" } }}>
        <AreaChart
          data={series}
          seriesLabel={m.common_card_attendance_rate()}
          color="var(--chart-3)"
          height={165}
        />
      </ChartContainer>
    </CardContent>
  {/if}
</Card>
