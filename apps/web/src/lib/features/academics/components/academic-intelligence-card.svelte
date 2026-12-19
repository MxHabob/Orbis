<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { Skeleton } from "@orbis/ui";
import {
  Card,
  CardHeader,
  CardTitle,
  CardContent,
  CardFooter,
} from "@orbis/ui/card";
import { ChartContainer, RadarChart, type RadarDatum } from "@orbis/ui/chart";
import SectionSelect from "#lib/features/academics/components/section-select.svelte";
import { formatNumber } from "#lib/core/i18n";
import type { SectionSummaryItemDto } from "#lib/api";
import { createAcademicIntelligenceQuery } from "#lib/features/academics/queries";
import DragIndicator from "#lib/features/metrics/components/drag-indicator.svelte";

let {
  orgId,
  periodId,
  sectionId = $bindable("all"),
  sections = [],
  isEditing = false,
}: {
  orgId: string;
  periodId?: string;
  sectionId?: string;
  sections?: SectionSummaryItemDto[];
  isEditing?: boolean;
} = $props();

let selectedSectionValue = $state<string | null>(
  sectionId && sectionId !== "all" ? sectionId : null,
);

const effectiveSectionId = $derived(
  selectedSectionValue || (sectionId !== "all" ? sectionId : "all"),
);

const intelligenceQuery = createAcademicIntelligenceQuery(
  () => orgId,
  () => periodId,
  () => effectiveSectionId,
);

const data = $derived(intelligenceQuery.data);
const isLoading = $derived(intelligenceQuery.isLoading);

const selectedSection = $derived(
  effectiveSectionId === "all"
    ? null
    : (sections.find((item) => item.section.id === effectiveSectionId) ?? null),
);

const chartColor = $derived(selectedSection?.section.color || "var(--chart-1)");

const radarData = $derived<RadarDatum[]>([
  {
    label: m.academics_results_stat_pass_rate(),
    value: data?.pass_rate ?? 0,
    displayValue: data?.pass_rate != null ? `${data.pass_rate}%` : "—",
  },
  {
    label: m.academics_results_stat_average(),
    value: data?.average_score ?? 0,
    displayValue: data?.average_score != null ? `${data.average_score}%` : "—",
  },
  {
    label: m.academics_overview_intelligence_excellence(),
    value: data?.excellence_rate ?? 0,
    displayValue:
      data?.excellence_rate != null ? `${data.excellence_rate}%` : "—",
  },
  {
    label: m.common_card_attendance_rate(),
    value: data?.attendance_rate ?? 0,
    displayValue:
      data?.attendance_rate != null ? `${data.attendance_rate}%` : "—",
  },
  {
    label: m.academics_overview_intelligence_behavior_health(),
    value: data?.behavior_health_rate ?? 0,
    displayValue:
      data?.behavior_health_rate != null
        ? `${data.behavior_health_rate}%`
        : "—",
  },
]);
</script>

<Card class="flex flex-col min-h-[240px] font-sans">
  {#if isLoading}
    <CardContent class="p-5 flex-1 flex flex-col justify-between gap-3">
      <div class="flex items-center justify-between">
        <Skeleton class="h-4 w-36" />
        <Skeleton class="h-7 w-28" />
      </div>
      <div class="flex items-center justify-center py-4">
        <Skeleton class="h-36 w-36 rounded-full" />
      </div>
    </CardContent>
  {:else}
    <CardHeader class="h-13 px-5 py-0 border-b border-border/40">
      <div class="flex items-center gap-2 min-w-0">
        <CardTitle class="text-sm font-semibold text-foreground truncate">
          {m.academics_overview_intelligence_title()}
        </CardTitle>
        {#if isEditing}
          <DragIndicator />
        {/if}
      </div>

      {#if sections.length > 0}
        <div class="w-40 shrink-0">
          <SectionSelect
            bind:value={selectedSectionValue}
            {orgId}
            items={sections.map((s) => s.section)}
            showAllOption={true}
            size="sm"
            onchange={(val) => {
              sectionId = val || "all";
            }}
          />
        </div>
      {/if}
    </CardHeader>

    <CardContent class="px-4 py-2 flex-1 flex items-center justify-center">
      <ChartContainer
        config={{
          intelligence: {
            label: m.academics_overview_intelligence_title(),
            color: chartColor,
          },
        }}
      >
        <RadarChart
          data={radarData}
          primaryLabel={m.academics_overview_intelligence_title()}
          primaryColor={chartColor}
          gridType="polygon"
          showDots={true}
          showValuesOnLabels={true}
          class="max-w-[245px]"
        />
      </ChartContainer>
    </CardContent>

    <CardFooter class="flex items-center justify-center gap-4 border-t border-border/40 py-2.5 px-4 text-xs text-muted-foreground">
      <span>
        {m.common_word_students()}:
        <strong class="font-mono text-foreground tabular-nums">{formatNumber(data?.graded_students_count ?? 0)}</strong>
      </span>
      <span class="text-border">·</span>
      <span>
        {m.academics_overview_intelligence_at_risk()}:
        <strong class="font-mono text-destructive tabular-nums">{formatNumber(data?.at_risk_students_count ?? 0)}</strong>
      </span>
    </CardFooter>
  {/if}
</Card>
