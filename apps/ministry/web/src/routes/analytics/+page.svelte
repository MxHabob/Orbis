<script lang="ts">
import { onMount } from "svelte";
import { Button } from "@orbis/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
import {
  BarChart,
  ChartContainer,
  RadarChart,
  type BarDatum,
  type RadarDatum,
} from "@orbis/ui/chart";
import {
  MetricProgress,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  Skeleton,
  toast,
} from "@orbis/ui";
import { OrbisGrid, type OrbisColumnDef } from "@orbis/svelte-grid";
import { Refresh } from "@orbis/icons";
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import { ministryApi } from "#lib/api/ministry";
import type { AnalyticsOverview } from "#lib/types";

let overview = $state<AnalyticsOverview | null>(null);
let loading = $state(true);

let schoolFilter = $state("");
let officeFilter = $state("");
let periodFilter = $state("");
let levelFilter = $state("");
let subjectFilter = $state("");

const hasFilters = $derived(
  Boolean(
    schoolFilter ||
      officeFilter ||
      periodFilter ||
      levelFilter ||
      subjectFilter,
  ),
);

function formatNum(n: number): string {
  return n.toLocaleString(getLocale() === "ar" ? "ar-EG" : "en-US");
}

function formatPct(n: number): string {
  return `${n.toFixed(1)}%`;
}

async function loadAnalytics() {
  loading = true;
  try {
    overview = await ministryApi.getAnalyticsOverview({
      school_code: schoolFilter || undefined,
      office_code: officeFilter || undefined,
      period_name: periodFilter || undefined,
      grade_level: levelFilter || undefined,
      subject_name: subjectFilter || undefined,
    });
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err));
  } finally {
    loading = false;
  }
}

function resetFilters() {
  schoolFilter = "";
  officeFilter = "";
  periodFilter = "";
  levelFilter = "";
  subjectFilter = "";
  void loadAnalytics();
}

onMount(() => {
  void loadAnalytics();
});

const radarData = $derived<RadarDatum[]>([
  {
    label: m.ministry_analytics_intelligence_index(),
    value: overview?.intelligence_index ?? 0,
    displayValue: overview ? overview.intelligence_index.toFixed(1) : "0.0",
  },
  {
    label: m.ministry_analytics_avg_score(),
    value: overview?.avg_percentage ?? 0,
    displayValue: overview ? formatPct(overview.avg_percentage) : "0.0%",
  },
  {
    label: m.ministry_analytics_pass_rate(),
    value: overview?.pass_rate ?? 0,
    displayValue: overview ? formatPct(overview.pass_rate) : "0.0%",
  },
  {
    label: m.ministry_analytics_excellence_rate(),
    value: overview?.excellence_rate ?? 0,
    displayValue: overview ? formatPct(overview.excellence_rate) : "0.0%",
  },
  {
    label: m.ministry_analytics_at_risk_rate(),
    value: overview?.at_risk_rate ?? 0,
    displayValue: overview ? formatPct(overview.at_risk_rate) : "0.0%",
  },
]);

const subjectBarData = $derived<BarDatum[]>(
  (overview?.subject_breakdown ?? []).slice(0, 6).map((s) => ({
    label: s.subject_name,
    value: Math.round(s.avg_percentage * 10) / 10,
    displayValue: formatPct(s.avg_percentage),
    secondaryValue: Math.round(s.pass_rate * 10) / 10,
    secondaryDisplay: formatPct(s.pass_rate),
  })),
);

const schoolColumns = $derived<OrbisColumnDef[]>([
  {
    id: "school_code",
    prop: "school_code",
    header: m.ministry_school_code_label(),
    name: "Code",
    width: 120,
    readonly: true,
    cellClass: "font-mono font-semibold text-foreground",
  },
  {
    id: "school_name_ar",
    prop: "school_name_ar",
    header: m.ministry_col_school(),
    name: "School",
    width: 210,
    readonly: true,
    cellClass: "font-medium text-foreground",
  },
  {
    id: "students_count",
    prop: "students_count",
    header: m.ministry_analytics_total_students(),
    name: "Students",
    width: 110,
    readonly: true,
    cellClass: "font-mono tabular-nums",
  },
  {
    id: "avg_percentage",
    prop: "avg_percentage",
    header: m.ministry_analytics_avg_score(),
    name: "Avg %",
    width: 110,
    readonly: true,
    cellClass: "font-mono font-semibold tabular-nums text-primary",
  },
  {
    id: "pass_rate",
    prop: "pass_rate",
    header: m.ministry_analytics_pass_rate(),
    name: "Pass %",
    width: 110,
    readonly: true,
    cellClass: "font-mono tabular-nums",
  },
]);

const subjectColumns = $derived<OrbisColumnDef[]>([
  {
    id: "subject_name",
    prop: "subject_name",
    header: m.ministry_col_subject(),
    name: "Subject",
    width: 200,
    readonly: true,
    cellClass: "font-medium text-foreground",
  },
  {
    id: "records_count",
    prop: "records_count",
    header: m.ministry_analytics_total_records(),
    name: "Records",
    width: 120,
    readonly: true,
    cellClass: "font-mono tabular-nums",
  },
  {
    id: "avg_percentage",
    prop: "avg_percentage",
    header: m.ministry_analytics_avg_score(),
    name: "Avg %",
    width: 120,
    readonly: true,
    cellClass: "font-mono font-semibold tabular-nums text-primary",
  },
  {
    id: "pass_rate",
    prop: "pass_rate",
    header: m.ministry_analytics_pass_rate(),
    name: "Pass %",
    width: 120,
    readonly: true,
    cellClass: "font-mono tabular-nums",
  },
  {
    id: "excellence_rate",
    prop: "excellence_rate",
    header: m.ministry_analytics_excellence_rate(),
    name: "Excellence %",
    width: 130,
    readonly: true,
    cellClass: "font-mono tabular-nums",
  },
]);

const schoolRows = $derived(
  (overview?.school_rankings ?? []).map((r) => ({
    ...r,
    students_count: formatNum(r.students_count),
    records_count: formatNum(r.records_count),
    avg_percentage: formatPct(r.avg_percentage),
    pass_rate: formatPct(r.pass_rate),
    excellence_rate: formatPct(r.excellence_rate),
  })),
);

const subjectRows = $derived(
  (overview?.subject_breakdown ?? []).map((r) => ({
    ...r,
    records_count: formatNum(r.records_count),
    avg_percentage: formatPct(r.avg_percentage),
    pass_rate: formatPct(r.pass_rate),
    excellence_rate: formatPct(r.excellence_rate),
  })),
);
</script>

<svelte:head>
  <title>{m.ministry_nav_analytics()} | {m.ministry_app_name()}</title>
</svelte:head>

<div class="h-full overflow-y-auto p-6 pb-16 space-y-6">
  <!-- Filters Bar -->
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div class="grid flex-1 grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-5">
      <Select
        type="single"
        value={officeFilter}
        onValueChange={(val) => {
          officeFilter = val;
          void loadAnalytics();
        }}
      >
        <SelectTrigger class="h-9 w-full text-xs">
          {officeFilter || m.ministry_analytics_all_offices()}
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="">{m.ministry_analytics_all_offices()}</SelectItem>
          {#each overview?.filter_offices ?? [] as code (code)}
            <SelectItem value={code}>{code}</SelectItem>
          {/each}
        </SelectContent>
      </Select>
      <Select
        type="single"
        value={schoolFilter}
        onValueChange={(val) => {
          schoolFilter = val;
          void loadAnalytics();
        }}
      >
        <SelectTrigger class="h-9 w-full text-xs">
          {schoolFilter || m.ministry_analytics_all_schools()}
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="">{m.ministry_analytics_all_schools()}</SelectItem>
          {#each overview?.filter_schools ?? [] as code (code)}
            <SelectItem value={code}>{code}</SelectItem>
          {/each}
        </SelectContent>
      </Select>

      <Select
        type="single"
        value={periodFilter}
        onValueChange={(val) => {
          periodFilter = val;
          void loadAnalytics();
        }}
      >
        <SelectTrigger class="h-9 w-full text-xs">
          {periodFilter || m.ministry_analytics_all_periods()}
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="">{m.ministry_analytics_all_periods()}</SelectItem>
          {#each overview?.filter_periods ?? [] as period (period)}
            <SelectItem value={period}>{period}</SelectItem>
          {/each}
        </SelectContent>
      </Select>

      <Select
        type="single"
        value={levelFilter}
        onValueChange={(val) => {
          levelFilter = val;
          void loadAnalytics();
        }}
      >
        <SelectTrigger class="h-9 w-full text-xs">
          {levelFilter || m.ministry_analytics_all_levels()}
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="">{m.ministry_analytics_all_levels()}</SelectItem>
          {#each overview?.filter_levels ?? [] as level (level)}
            <SelectItem value={level}>{level}</SelectItem>
          {/each}
        </SelectContent>
      </Select>

      <Select
        type="single"
        value={subjectFilter}
        onValueChange={(val) => {
          subjectFilter = val;
          void loadAnalytics();
        }}
      >
        <SelectTrigger class="h-9 w-full text-xs">
          {subjectFilter || m.ministry_analytics_all_subjects()}
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="">{m.ministry_analytics_all_subjects()}</SelectItem>
          {#each overview?.filter_subjects ?? [] as subj (subj)}
            <SelectItem value={subj}>{subj}</SelectItem>
          {/each}
        </SelectContent>
      </Select>
    </div>

    <div class="flex items-center gap-2 shrink-0">
      {#if hasFilters}
        <Button variant="outline" size="sm" onclick={resetFilters}>
          {m.ministry_analytics_reset_filters()}
        </Button>
      {/if}
      <Button
        variant="outline"
        size="sm"
        onclick={() => void loadAnalytics()}
        disabled={loading}
      >
        <Refresh size={14} class={loading ? "animate-spin me-1.5" : "me-1.5"} />
        {m.ministry_refresh()}
      </Button>
    </div>
  </div>

  <!-- Metrics Bento Grid (matching Orbis MetricsView) -->
  <div class="grid grid-cols-12 gap-6">
    <!-- Academic Intelligence Radar -->
    <Card class="col-span-12 lg:col-span-4 border-border/60 bg-card shadow-xs">
      <CardHeader class="pb-2">
        <div class="flex items-center justify-between gap-2">
          <CardTitle class="text-sm font-semibold">
            {m.ministry_analytics_intelligence_index()}
          </CardTitle>
          <span class="text-xl font-bold font-mono tabular-nums text-primary">
            {overview ? overview.intelligence_index.toFixed(1) : "0.0"}
          </span>
        </div>
      </CardHeader>
      <CardContent class="pt-0">
        {#if loading && !overview}
          <Skeleton class="h-56 w-full rounded-md" />
        {:else}
          <ChartContainer class="h-56 w-full">
            <RadarChart data={radarData} />
          </ChartContainer>
        {/if}
      </CardContent>
    </Card>

    <!-- MetricProgress Breakdown -->
    <Card class="col-span-12 lg:col-span-4 border-border/60 bg-card shadow-xs">
      <CardHeader class="pb-2">
        <CardTitle class="text-sm font-semibold">
          {m.ministry_analytics_avg_score()}
        </CardTitle>
      </CardHeader>
      <CardContent class="flex flex-col justify-center gap-4 pt-2">
        {#if loading && !overview}
          <Skeleton class="h-44 w-full rounded-md" />
        {:else}
          <MetricProgress
            title={m.ministry_analytics_avg_score()}
            value={overview?.avg_percentage ?? 0}
            displayValue={formatPct(overview?.avg_percentage ?? 0)}
            tone="primary"
          />
          <MetricProgress
            title={m.ministry_analytics_pass_rate()}
            value={overview?.pass_rate ?? 0}
            displayValue={formatPct(overview?.pass_rate ?? 0)}
            tone="success"
          />
          <MetricProgress
            title={m.ministry_analytics_excellence_rate()}
            value={overview?.excellence_rate ?? 0}
            displayValue={formatPct(overview?.excellence_rate ?? 0)}
            tone="purple"
          />
          <MetricProgress
            title={m.ministry_analytics_at_risk_rate()}
            value={overview?.at_risk_rate ?? 0}
            displayValue={formatPct(overview?.at_risk_rate ?? 0)}
            tone="destructive"
          />
        {/if}
      </CardContent>
    </Card>

    <!-- Totals & Subject Comparison BarChart -->
    <Card class="col-span-12 lg:col-span-4 border-border/60 bg-card shadow-xs">
      <CardContent class="flex flex-col gap-4 p-5">
        <div class="grid grid-cols-2 gap-3">
          <div class="rounded-md border border-border/60 bg-muted/30 p-3">
            <div class="text-xs text-muted-foreground">
              {m.ministry_analytics_total_students()}
            </div>
            <div class="mt-1 text-xl font-bold font-mono tabular-nums text-foreground">
              {formatNum(overview?.total_students ?? 0)}
            </div>
          </div>
          <div class="rounded-md border border-border/60 bg-muted/30 p-3">
            <div class="text-xs text-muted-foreground">
              {m.ministry_analytics_total_records()}
            </div>
            <div class="mt-1 text-xl font-bold font-mono tabular-nums text-foreground">
              {formatNum(overview?.total_records ?? 0)}
            </div>
          </div>
          <div class="rounded-md border border-border/60 bg-muted/30 p-3">
            <div class="text-xs text-muted-foreground">
              {m.ministry_kpi_schools()}
            </div>
            <div class="mt-1 text-xl font-bold font-mono tabular-nums text-foreground">
              {formatNum(overview?.total_schools ?? 0)}
            </div>
          </div>
          <div class="rounded-md border border-border/60 bg-muted/30 p-3">
            <div class="text-xs text-muted-foreground">
              {m.ministry_kpi_approved()}
            </div>
            <div class="mt-1 text-xl font-bold font-mono tabular-nums text-foreground">
              {formatNum(overview?.approved_batches ?? 0)}
            </div>
          </div>
        </div>

        {#if subjectBarData.length > 0}
          <ChartContainer class="h-36 w-full">
            <BarChart
              data={subjectBarData}
              primaryLabel={m.ministry_analytics_avg_score()}
              secondaryLabel={m.ministry_analytics_pass_rate()}
              height={140}
            />
          </ChartContainer>
        {/if}
      </CardContent>
    </Card>

    <!-- School Rankings Grid -->
    <Card class="col-span-12 xl:col-span-6 border-border/60 bg-card shadow-xs overflow-hidden">
      <CardHeader class="pb-2">
        <CardTitle class="text-sm font-semibold">
          {m.ministry_analytics_school_rankings()}
        </CardTitle>
      </CardHeader>
      <CardContent class="p-0 h-[360px]">
        <OrbisGrid
          source={schoolRows}
          columns={schoolColumns}
          toolbar={false}
          rtl={getLocale() === "ar"}
          readonly
          {loading}
        />
      </CardContent>
    </Card>

    <!-- Subject Breakdown Grid -->
    <Card class="col-span-12 xl:col-span-6 border-border/60 bg-card shadow-xs overflow-hidden">
      <CardHeader class="pb-2">
        <CardTitle class="text-sm font-semibold">
          {m.ministry_analytics_subject_breakdown()}
        </CardTitle>
      </CardHeader>
      <CardContent class="p-0 h-[360px]">
        <OrbisGrid
          source={subjectRows}
          columns={subjectColumns}
          toolbar={false}
          rtl={getLocale() === "ar"}
          readonly
          {loading}
        />
      </CardContent>
    </Card>
  </div>
</div>
