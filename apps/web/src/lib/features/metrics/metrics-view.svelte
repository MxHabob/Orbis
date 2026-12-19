<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { onMount } from "svelte";
import { preferencesService } from "#lib/core/preferences/preferences.svelte";
import type { ChartId, ChartLayoutItem, ColSpan } from "./utils/types";
import { DEFAULT_CHART_LAYOUT } from "./utils/types";
import MetricsSettings from "./components/metrics-settings.svelte";
import MetricsGrid from "./components/metrics-grid.svelte";
import DraggableChartCard from "./components/draggable-chart-card.svelte";

// Cards
import InstitutionOverviewCard from "./cards/institution-overview-card.svelte";
import AcademicIntelligenceCard from "#lib/features/academics/components/academic-intelligence-card.svelte";
import AttendanceTrendsCard from "./cards/attendance-trends-card.svelte";
import TotalStudentsCard from "./cards/total-students-card.svelte";
import GenderDistributionCard from "./cards/gender-distribution-card.svelte";
import ClassDistributionCard from "./cards/section-distribution-card.svelte";
import FeeCollectionCard from "./cards/fee-collection-card.svelte";
import ProfitCard from "./cards/profit-card.svelte";
import GradeDistributionCard from "./cards/grade-distribution-card.svelte";
import BehaviorSummaryCard from "./cards/behavior-summary-card.svelte";

let { orgId }: { orgId: string } = $props();

let isEditing = $state(false);
let period = $state("this-year");
let selectedTerm = $state("all");
let selectedClass = $state("all");

let layout = $state<ChartLayoutItem[]>(DEFAULT_CHART_LAYOUT);

onMount(() => {
  const fromPrefs = preferencesService.get("metrics.chartLayout");
  if (Array.isArray(fromPrefs) && fromPrefs.length > 0) {
    layout = fromPrefs as ChartLayoutItem[];
    return;
  }
  const saved = localStorage.getItem("orbis_reports_chart_layout");
  if (saved) {
    try {
      const parsed = JSON.parse(saved);
      if (Array.isArray(parsed) && parsed.length > 0) {
        layout = parsed;
        preferencesService.set("metrics.chartLayout", parsed);
      }
    } catch (e) {
      console.error("Error parsing saved layout:", e);
    }
  }
});

function handleResizeChart(id: ChartId, newColSpan: ColSpan) {
  layout = layout.map((item) =>
    item.id === id ? { ...item, colSpan: newColSpan } : item,
  );
  preferencesService.set("metrics.chartLayout", layout);
}
</script>

<div>
	<MetricsSettings
		{orgId}
		bind:isEditing
		bind:period
		bind:selectedTerm
		bind:selectedClass
	/>

	<MetricsGrid bind:layout={layout} {isEditing}>
		{#snippet children(chartId, colSpan)}
			<DraggableChartCard
				id={chartId}
				{isEditing}
				onResize={(newSpan) => handleResizeChart(chartId, newSpan)}
			>
				{#if chartId === "institution-overview"}
					<InstitutionOverviewCard {orgId} {selectedTerm} {isEditing} />
				{:else if chartId === "academic-intelligence"}
					<AcademicIntelligenceCard
						{orgId}
						periodId={selectedTerm !== "all" ? selectedTerm : undefined}
						sectionId={selectedClass}
						{isEditing}
					/>
				{:else if chartId === "attendance-trends"}
					<AttendanceTrendsCard
						{orgId}
						{isEditing}
						{period}
						{selectedClass}
						{selectedTerm}
					/>
				{:else if chartId === "total-students"}
					<TotalStudentsCard
						{orgId}
						{isEditing}
						{period}
						{selectedClass}
						{selectedTerm}
					/>
				{:else if chartId === "gender-distribution"}
					<GenderDistributionCard
						{orgId}
						{isEditing}
						{period}
						{selectedClass}
						{selectedTerm}
					/>
				{:else if chartId === "class-distribution"}
					<ClassDistributionCard
						{orgId}
						{isEditing}
						{period}
						{selectedClass}
						{selectedTerm}
					/>
				{:else if chartId === "fee-collection"}
					<FeeCollectionCard
						{orgId}
						{isEditing}
						{period}
						{selectedClass}
						{selectedTerm}
					/>
				{:else if chartId === "profit"}
					<ProfitCard {orgId} {isEditing} />
				{:else if chartId === "grade-distribution"}
					<GradeDistributionCard
						{orgId}
						{isEditing}
						{period}
						{selectedClass}
						{selectedTerm}
					/>
				{:else if chartId === "behavior-analysis"}
					<BehaviorSummaryCard
						{orgId}
						{isEditing}
						{period}
						{selectedClass}
						{selectedTerm}
					/>
				{/if}
			</DraggableChartCard>
		{/snippet}
	</MetricsGrid>
</div>
