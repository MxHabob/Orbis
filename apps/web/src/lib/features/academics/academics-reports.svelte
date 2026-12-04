<!--
  @component AcademicsReports
  Unified reporting center for all Academic, Grading, and Examination reports.
  Consolidates grade sheets, official report cards, certificates, and exam control reports.
-->
<script lang="ts">
import { LoadingIndicator } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Skeleton } from "@orbis/ui/skeleton";
import { Input } from "@orbis/ui/input";
import { Badge } from "@orbis/ui/badge";
import { Card } from "@orbis/ui/card";
import { Refresh, Search } from "@orbis/icons";
import { localizeHref } from "$lib/paraglide/runtime";
import * as m from "$lib/paraglide/messages";
import { l } from "$lib/core/i18n";
import { extractErrorMessage, type ReportDefinitionDto } from "$lib/api";
import { createAcademicReportDefinitionsQuery } from "./queries";

let { orgId }: { orgId: string } = $props();

// ── Search & Filter State ─────────────────────────────────────────────
let searchQuery = $state("");
let selectedCategory = $state<string>("all");

// ── Query both academic and exam reports ──────────────────────────────
const reportsQuery = createAcademicReportDefinitionsQuery(() => orgId);

const allReports = $derived<ReportDefinitionDto[]>(reportsQuery.data ?? []);
const isLoading = $derived(reportsQuery.isLoading);
const error = $derived(reportsQuery.error);

const EXAM_CATEGORIES = new Set([
  "exam",
  "exams",
  "seating",
  "halls",
  "proctors",
  "control",
]);

function matchesCategory(r: ReportDefinitionDto, catId: string): boolean {
  if (catId === "all") return true;
  const cat = r.category?.toLowerCase() ?? "";
  if (catId === "exam") {
    return r.domain === "exam" || EXAM_CATEGORIES.has(cat);
  }
  return cat === catId.toLowerCase();
}

// ── Category Tabs with Counts ─────────────────────────────────────────
const categories = $derived.by(() => {
  const base = [
    { id: "all", label: m.academics_reports_cat_all() },
    { id: "grades", label: m.academics_reports_cat_grades() },
    { id: "certificates", label: m.academics_reports_cat_certificates() },
    { id: "transcripts", label: m.academics_reports_cat_transcripts() },
    { id: "analytics", label: m.academics_reports_cat_analytics() },
    { id: "exam", label: m.academics_reports_cat_exams() },
    { id: "classes", label: m.common_filter_classes() },
    { id: "scheduling", label: m.onboarding_step_scheduling_label() },
  ];

  return base
    .map((cat) => ({
      ...cat,
      count: allReports.filter((r) => matchesCategory(r, cat.id)).length,
    }))
    .filter((cat) => cat.id === "all" || cat.count > 0);
});

// ── Filtered reports ──────────────────────────────────────────────────
const filteredReports = $derived.by(() => {
  const q = searchQuery.toLowerCase().trim();
  return allReports.filter((r) => {
    const nameMatch =
      !q ||
      r.name.toLowerCase().includes(q) ||
      (r.name_ar && r.name_ar.toLowerCase().includes(q)) ||
      (r.description && r.description.toLowerCase().includes(q)) ||
      (r.description_ar && r.description_ar.toLowerCase().includes(q)) ||
      r.code.toLowerCase().includes(q);

    return nameMatch && matchesCategory(r, selectedCategory);
  });
});

function getCategoryLabel(category: string, domain?: string): string {
  const cat = category?.toLowerCase() ?? "";
  if (domain === "exam" || EXAM_CATEGORIES.has(cat)) {
    return m.academics_reports_cat_exams();
  }
  switch (cat) {
    case "grades":
      return m.academics_reports_cat_grades();
    case "certificates":
      return m.academics_reports_cat_certificates();
    case "transcripts":
      return m.academics_reports_cat_transcripts();
    case "analytics":
      return m.academics_reports_cat_analytics();
    case "classes":
      return m.common_filter_classes();
    case "scheduling":
      return m.onboarding_step_scheduling_label();
    case "awards":
      return m.template_ds_academic_class_results();
    default:
      return category;
  }
}

function getFormatsLabel(formats?: string[]): string {
  return (formats?.length ? formats : ["PDF"]).join(" · ");
}
</script>

<div class="h-full w-full overflow-y-auto p-6 font-sans text-start select-none">
  <div class="max-w-7xl mx-auto flex flex-col gap-5">
    <!-- Header -->
    <div class="flex items-center justify-between gap-4 border-b border-border/60 pb-4">
      <div class="min-w-0">
        <div class="flex items-center gap-2.5">
          <h1 class="text-lg font-bold tracking-tight text-foreground">
            {m.common_nav_reports()}
          </h1>
          {#if !isLoading && allReports.length > 0}
            <Badge variant="secondary" class="text-[11px] font-medium px-2 py-0.5 rounded-md tabular-nums">
              {allReports.length}
            </Badge>
          {/if}
        </div>
        <p class="text-xs text-muted-foreground mt-1">
          {m.academics_reports_center_subtitle()}
        </p>
      </div>

      <Button
        variant="outline"
        size="sm"
        class="h-8 gap-1.5 text-xs font-medium shrink-0"
        onclick={() => reportsQuery.refetch()}
      >
        {#if isLoading}
          <LoadingIndicator size={13} />
        {:else}
          <Refresh size={13} />
        {/if}
        <span>{m.common_refresh()}</span>
      </Button>
    </div>

    <!-- Toolbar: Category Filters + Search -->
    <div class="flex flex-col lg:flex-row lg:items-center lg:justify-between gap-3">
      <div class="flex flex-wrap items-center gap-1.5">
        {#each categories as cat (cat.id)}
          {@const active = selectedCategory === cat.id}
          <button
            type="button"
            class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md text-xs font-medium transition-colors cursor-pointer border"
            class:bg-primary={active}
            class:text-primary-foreground={active}
            class:border-primary={active}
            class:bg-card={!active}
            class:text-muted-foreground={!active}
            class:border-border={!active}
            class:hover:text-foreground={!active}
            class:hover:bg-accent={!active}
            onclick={() => { selectedCategory = cat.id; }}
          >
            <span>{cat.label}</span>
            <span
              class="text-[10px] tabular-nums opacity-75"
              class:text-primary-foreground={active}
              class:text-muted-foreground={!active}
            >
              {cat.count}
            </span>
          </button>
        {/each}
      </div>

      <div class="relative w-full lg:w-72 shrink-0">
        <Search
          size={14}
          class="absolute start-3 top-1/2 -translate-y-1/2 text-muted-foreground opacity-60 pointer-events-none"
        />
        <Input
          bind:value={searchQuery}
          placeholder={m.academics_reports_search_placeholder()}
          class="h-9 ps-8 pe-3 text-xs w-full rounded-md"
        />
      </div>
    </div>

    <!-- Content -->
    {#if isLoading}
      <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
        {#each Array(6) as _}
          <Skeleton class="h-40 w-full rounded-lg" />
        {/each}
      </div>
    {:else if error}
      <div class="flex flex-col items-center justify-center py-12 gap-3 text-muted-foreground border border-destructive/20 bg-destructive/5 rounded-lg p-6">
        <p class="text-sm text-destructive font-medium">{extractErrorMessage(error)}</p>
        <Button
          variant="outline"
          size="sm"
          class="h-8 gap-1.5 text-xs font-medium"
          onclick={() => reportsQuery.refetch()}
        >
          <Refresh size={13} />
          <span>{m.common_retry()}</span>
        </Button>
      </div>
    {:else if filteredReports.length === 0}
      <div class="flex flex-col items-center justify-center py-16 gap-3 text-muted-foreground border border-border/60 rounded-lg p-8 bg-card/50">
        <p class="text-sm font-medium text-foreground/80">
          {searchQuery || selectedCategory !== "all"
            ? m.academics_reports_no_matches()
            : m.academics_reports_empty()}
        </p>
        {#if searchQuery || selectedCategory !== "all"}
          <Button
            variant="outline"
            size="sm"
            class="text-xs h-8"
            onclick={() => { searchQuery = ""; selectedCategory = "all"; }}
          >
            {m.academics_reports_reset_filters()}
          </Button>
        {/if}
      </div>
    {:else}
      <!-- Reports Grid -->
      <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
        {#each filteredReports as report (report.id || report.code)}
          {@const displayName = l(report.name_ar, report.name) || report.name}
          {@const displayDesc = l(report.description_ar, report.description)}
          <a
            href={localizeHref(`/${orgId}/academics/reports/${report.id || report.code}`)}
            class="no-underline group block h-full"
          >
            <Card class="h-full flex flex-col justify-between gap-4 p-4 rounded-lg border-border/70 bg-card hover:border-primary/50 hover:bg-accent/20 transition-all cursor-pointer">
              <div class="flex flex-col gap-2.5">
                <div class="flex items-center justify-between gap-2">
                  <Badge variant="secondary" class="text-[11px] font-medium px-2 py-0.5 rounded-md">
                    {getCategoryLabel(report.category, report.domain)}
                  </Badge>
                  <span class="font-mono text-[10px] font-medium uppercase tracking-wider text-muted-foreground/80">
                    {getFormatsLabel(report.supported_formats)}
                  </span>
                </div>

                <h3 class="text-sm font-semibold leading-snug text-foreground group-hover:text-primary transition-colors line-clamp-2">
                  {displayName}
                </h3>

                {#if displayDesc}
                  <p class="text-xs text-muted-foreground leading-relaxed line-clamp-2">
                    {displayDesc}
                  </p>
                {/if}
              </div>

              <div class="flex items-center justify-between gap-2 pt-3 border-t border-border/40 text-[11px]">
                <span class="font-mono text-[10px] text-muted-foreground/70 truncate">
                  {report.code}
                </span>
                <span class="font-medium text-muted-foreground group-hover:text-primary transition-colors shrink-0">
                  {m.operations_ui_generate_report()}
                </span>
              </div>
            </Card>
          </a>
        {/each}
      </div>
    {/if}
  </div>
</div>
