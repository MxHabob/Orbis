<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { getLocale } from "$lib/paraglide/runtime";
import { formatDate, formatNumber } from "$lib/core/i18n";
import { ChartBar } from "@orbis/icons";
import {
  OrbisGrid,
  type DataQuery,
  type OrbisColumnDef,
} from "@orbis/svelte-grid";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
import {
  createLearningCaliperQuery,
  createLearningCourseAnalyticsQuery,
  createLearningCoursesQuery,
  localizedTitle,
} from "$lib/features/learning/queries";

const coursesQuery = createLearningCoursesQuery();
const courses = $derived(coursesQuery.data ?? []);
let manuallySelectedId = $state<string | null>(null);
const selectedCourseId = $derived(manuallySelectedId ?? courses[0]?.id ?? "");

const analyticsQuery = createLearningCourseAnalyticsQuery(
  () => selectedCourseId,
);
const caliperQuery = createLearningCaliperQuery(() => selectedCourseId);
const selectedAnalytics = $derived(analyticsQuery.data ?? null);
const caliperEnvelope = $derived(caliperQuery.data ?? null);

let searchQuery = $state("");

const caliperRows = $derived.by(() => {
  const events = caliperEnvelope?.data ?? [];
  const q = searchQuery.trim().toLowerCase();
  const mapped = events.map((ev, i) => {
    const actor = ev.actor as Record<string, unknown> | string | undefined;
    const actorLabel =
      typeof actor === "string"
        ? actor
        : String(actor?.name ?? actor?.id ?? "—");
    const eventTime = ev.eventTime ? String(ev.eventTime) : "";
    return {
      id: String(ev.id ?? `ev-${i}`),
      __idx: i + 1,
      type: String(ev.type ?? "Event"),
      action: String(ev.action ?? "—"),
      actor: actorLabel,
      event_time_display: eventTime ? formatDate(eventTime, "datetime") : "—",
    };
  });
  if (!q) return mapped;
  return mapped.filter(
    (row) =>
      row.type.toLowerCase().includes(q) ||
      row.action.toLowerCase().includes(q) ||
      row.actor.toLowerCase().includes(q),
  );
});

const columns: OrbisColumnDef[] = [
  {
    id: "__idx",
    prop: "__idx",
    header: "#",
    name: "#",
    width: 48,
    size: 48,
    align: "center",
    readonly: true,
    pin: "left",
  },
  {
    id: "type",
    prop: "type",
    header: "Type",
    name: "Type",
    width: 180,
    size: 180,
    type: "badge",
    readonly: true,
  },
  {
    id: "action",
    prop: "action",
    header: m.ui_copy_actions_c48127a5(),
    name: "Action",
    width: 160,
    size: 160,
    type: "badge",
    align: "center",
    readonly: true,
  },
  {
    id: "actor",
    prop: "actor",
    header: "Actor",
    name: "Actor",
    width: 220,
    size: 220,
    readonly: true,
  },
  {
    id: "event_time_display",
    prop: "event_time_display",
    header: m.ui_copy_created_at_01f6ea5f(),
    name: "Time",
    width: 170,
    size: 170,
    readonly: true,
    cellClass: "font-mono text-xs text-muted-foreground",
  },
];
</script>

<svelte:head>
  <title>{m.learning_analytics_title()} | {m.learning_title()}</title>
</svelte:head>

<div class="flex h-full flex-col overflow-hidden bg-background p-4">
  <div class="flex min-h-0 flex-1 flex-col gap-4">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <h1 class="text-lg font-semibold">{m.learning_analytics_title()}</h1>
    </div>

    {#if courses.length === 0}
      <div class="flex flex-col items-center justify-center gap-3 rounded-md border border-border bg-card p-10 text-center">
        <ChartBar size={28} class="text-muted-foreground" />
        <p class="text-sm text-muted-foreground">{m.learning_no_courses()}</p>
      </div>
    {:else}
      <div class="flex flex-wrap gap-2">
        {#each courses as course (course.id)}
          <button
            type="button"
            onclick={() => (manuallySelectedId = course.id)}
            class={`rounded-md border px-3 py-1.5 text-sm transition-colors ${
              selectedCourseId === course.id
                ? "border-primary bg-primary/10 font-medium text-primary"
                : "border-border hover:bg-muted/40"
            }`}
          >
            {localizedTitle(course.title, course.title_ar)}
          </button>
        {/each}
      </div>

      {#if selectedAnalytics}
        <div class="grid gap-4 md:grid-cols-2">
          <Card>
            <CardHeader>
              <CardTitle>{m.learning_total_events()}</CardTitle>
            </CardHeader>
            <CardContent class="text-2xl font-semibold">
              {formatNumber(selectedAnalytics.total_events)}
            </CardContent>
          </Card>
          <Card>
            <CardHeader>
              <CardTitle>{m.learning_completed_lessons()}</CardTitle>
            </CardHeader>
            <CardContent class="text-2xl font-semibold">
              {formatNumber(selectedAnalytics.completed_lessons_count)}
            </CardContent>
          </Card>
        </div>
      {/if}

      <div class="min-h-0 flex-1">
        <OrbisGrid
          {columns}
          source={caliperRows}
          loading={caliperQuery.isLoading}
          height="100%"
          rtl={getLocale() === "ar"}
          clientQuery
          search={searchQuery}
          onquerychange={(query: DataQuery) => (searchQuery = query.search ?? "")}
          readonly
          emptyTitle={m.learning_caliper_feed()}
        />
      </div>
    {/if}
  </div>
</div>
