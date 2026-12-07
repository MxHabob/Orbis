<script lang="ts">
import { ChartBar, Users } from "@orbis/icons";
import * as m from "$lib/paraglide/messages";
import { Skeleton } from "@orbis/ui";
import { api } from "$lib/api";
import { academicContext } from "$lib/stores";
import { getLocale } from "$lib/paraglide/runtime";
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

let data = $state<{ name: string; count: number; color: string }[]>([]);
let activeClassesCount = $state(0);
let isLoading = $state(true);

async function loadData() {
  isLoading = true;
  try {
    const effectivePeriodId =
      selectedTerm !== "all"
        ? selectedTerm
        : academicContext.effectivePeriodId || undefined;
    const summary = await api.getSectionsSummary(effectivePeriodId);
    const items = summary?.items ?? [];

    const filteredItems = items.filter((item) => {
      if (selectedClass !== "all" && item.section.id !== selectedClass) {
        return false;
      }
      return true;
    });

    if (filteredItems.length > 0) {
      data = filteredItems
        .map((item, idx) => ({
          name:
            (getLocale() === "ar"
              ? item.section.name_ar || item.section.name
              : item.section.name || item.section.name_ar) ||
            String(item.section.id),
          count: Number(
            item.active_students ?? item.section.current_students ?? 0,
          ),
          color: item.section.color || CHART_TOKENS[idx % CHART_TOKENS.length],
        }))
        .sort((a, b) => b.count - a.count)
        .slice(0, 9);

      activeClassesCount = filteredItems.length;
    } else {
      data = [];
      activeClassesCount = 0;
    }
  } catch (e) {
    console.error("Error loading class distribution:", e);
    data = [];
    activeClassesCount = 0;
  } finally {
    isLoading = false;
  }
}

$effect(() => {
  if (orgId || selectedClass || selectedTerm || period) {
    loadData();
  }
});

const maxVal = $derived(Math.max(...data.map((d) => d.count), 1));
</script>

<div class="card-tactile h-full relative group min-h-[265px] p-5 flex flex-col justify-between font-sans border border-border/60 bg-card shadow-sm">
  {#if isLoading}
    <div class="flex flex-col justify-between h-full">
      <div class="flex justify-between items-start mb-4">
        <div class="space-y-2 text-start">
          <Skeleton class="h-4 w-32" />
          <Skeleton class="h-8 w-24" />
        </div>
        <Skeleton class="h-4 w-16" />
      </div>
      <div class="space-y-3 mt-4">
        {#each Array(4) as _}
          <div class="flex items-center gap-3">
            <Skeleton class="h-3 w-20" />
            <Skeleton class="h-2.5 flex-1 rounded-md" />
          </div>
        {/each}
      </div>
    </div>
  {:else}
    <!-- Header -->
    <div class="flex items-start justify-between relative z-10">
      <div class="text-start">
        <div class="flex items-center gap-2">
          <span class="text-xs font-semibold text-muted-foreground tracking-wide">{m.reports_class_dist_title()}</span>
          {#if isEditing}
            <DragIndicator />
          {/if}
        </div>
        <h3 class="text-2xl font-bold tracking-tight text-foreground font-mono mt-0.5 leading-none">{m.reports_class_dist_active_classes({ count: activeClassesCount })}</h3>
      </div>

      <div class="flex items-center gap-4 text-[10px] font-medium text-muted-foreground mt-1">
        <div class="flex items-center gap-1.5">
          <span class="h-2 w-2 rounded-full bg-chart-1 inline-block"></span>
          <span>{m.common_word_students()}</span>
        </div>
      </div>
    </div>

    <!-- Chart List Area: Horizontal Progress Bars using Section Colors & Chart Tokens -->
    <div class="grow flex flex-col gap-2.5 mt-4 justify-center w-full min-h-[140px] relative">
      {#each data as item}
        {@const pct = item.count > 0 ? Math.max(4, Math.round((item.count / maxVal) * 100)) : 0}
        <div class="flex items-center gap-3 w-full text-[10px] hover:bg-foreground/5 p-1 rounded-md transition-colors duration-150">
          <!-- Class Name with Color Dot -->
          <div class="w-[95px] shrink-0 flex items-center gap-1.5 text-start min-w-0">
            <span
              class="h-2 w-2 rounded-full shrink-0"
              style:background-color={item.color}
            ></span>
            <span class="text-muted-foreground truncate select-none font-medium">
              {item.name}
            </span>
          </div>

          <div class="grow h-2.5 bg-muted/50 border border-border/40 rounded-md overflow-hidden relative">
            <div
              class="h-full rounded-md transition-all duration-500"
              style="width: {pct}%; background-color: {item.color};"
            ></div>
          </div>

          <!-- Count display on end -->
          <span class="w-[30px] text-end font-mono text-muted-foreground/80 select-none font-bold">
            {item.count}
          </span>
        </div>
      {/each}
    </div>
  {/if}
</div>
