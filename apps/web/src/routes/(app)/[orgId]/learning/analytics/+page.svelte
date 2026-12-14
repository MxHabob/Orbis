<script lang="ts">
import { onMount } from "svelte";
import * as m from "$lib/paraglide/messages";
import { Badge } from "@orbis/ui/badge";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
import { toast } from "@orbis/ui";
import { api } from "$lib/api";
import type {
  LmsCaliperEnvelopeDto,
  LmsCourseAnalyticsDto,
  LmsCourseDto,
} from "$lib/api/domains/learning";

let courses = $state<LmsCourseDto[]>([]);
let selectedAnalytics = $state<LmsCourseAnalyticsDto | null>(null);
let caliperEnvelope = $state<LmsCaliperEnvelopeDto | null>(null);

async function inspectCourse(courseId: string) {
  try {
    const [a, c] = await Promise.all([
      api.getLearningCourseAnalytics(courseId),
      api.exportLearningCaliperEvents(courseId),
    ]);
    selectedAnalytics = a;
    caliperEnvelope = c;
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  }
}

onMount(async () => {
  try {
    courses = await api.listLearningCourses();
    if (courses.length > 0) {
      await inspectCourse(courses[0].id);
    }
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  }
});
</script>

<svelte:head>
  <title>{m.learning_analytics_title()} | {m.learning_title()}</title>
</svelte:head>

<div class="h-full overflow-y-auto p-6">
  <div class="mx-auto max-w-5xl space-y-6">
    <div>
      <h1 class="text-xl font-semibold">{m.learning_analytics_title()}</h1>
      <p class="text-sm text-muted-foreground">
        {m.learning_analytics_subtitle()}
      </p>
    </div>

    <div class="flex flex-wrap gap-2">
      {#each courses as course (course.id)}
        <button
          type="button"
          onclick={() => inspectCourse(course.id)}
          class="rounded-md border border-border px-3 py-1.5 text-sm hover:bg-muted/40"
        >
          {course.title}
        </button>
      {/each}
    </div>

    {#if selectedAnalytics}
      <div class="grid gap-4 md:grid-cols-2">
        <Card>
          <CardHeader><CardTitle>{m.learning_total_events()}</CardTitle></CardHeader>
          <CardContent class="text-2xl font-semibold">
            {selectedAnalytics.total_events}
          </CardContent>
        </Card>
        <Card>
          <CardHeader><CardTitle>{m.learning_completed_lessons()}</CardTitle></CardHeader>
          <CardContent class="text-2xl font-semibold">
            {selectedAnalytics.completed_lessons_count}
          </CardContent>
        </Card>
      </div>
    {/if}

    {#if caliperEnvelope}
      <Card>
        <CardHeader>
          <CardTitle class="flex items-center justify-between">
            <span>{m.learning_caliper_feed()}</span>
            <Badge variant="outline">{caliperEnvelope.data.length}</Badge>
          </CardTitle>
        </CardHeader>
        <CardContent>
          <pre class="max-h-80 overflow-auto rounded-md bg-muted/40 p-3 text-xs">{JSON.stringify(caliperEnvelope, null, 2)}</pre>
        </CardContent>
      </Card>
    {/if}
  </div>
</div>
