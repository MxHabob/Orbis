<script lang="ts">
import { onMount } from "svelte";
import { page } from "$app/state";
import * as m from "$lib/paraglide/messages";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
import { Input } from "@orbis/ui/input";
import { toast } from "@orbis/ui";
import { api } from "$lib/api";
import { effectiveContext } from "$lib/stores";
import type {
  LmsCourseAnalyticsDto,
  LmsCourseTreeDto,
  LmsDiscussionThreadDto,
} from "$lib/api/domains/learning";

const orgId = $derived(page.params.orgId || "");
const courseId = $derived(page.params.courseId || "");
const canManageCourses = $derived(
  !effectiveContext.permissionsLoaded ||
    effectiveContext.hasPermission("lms:course:write"),
);

let tree = $state<LmsCourseTreeDto | null>(null);
let analytics = $state<LmsCourseAnalyticsDto | null>(null);
let discussions = $state<LmsDiscussionThreadDto[]>([]);
let isLoading = $state(true);

let newModuleTitle = $state("");
let newLessonTitle = $state("");
let targetModuleId = $state("");
let threadTitle = $state("");
let threadBody = $state("");

async function loadCourseData() {
  if (!courseId) return;
  isLoading = true;
  try {
    const [t, a, d] = await Promise.all([
      api.getLearningCourseTree(courseId),
      api.getLearningCourseAnalytics(courseId),
      api.listLearningDiscussions(courseId),
    ]);
    tree = t;
    analytics = a;
    discussions = d;
    if (!targetModuleId && t.modules.length > 0) {
      targetModuleId = t.modules[0].id;
    }
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  } finally {
    isLoading = false;
  }
}

async function addModule() {
  if (!newModuleTitle.trim() || !courseId) return;
  try {
    await api.createLearningModule(courseId, {
      title: newModuleTitle.trim(),
      is_published: true,
    });
    newModuleTitle = "";
    await loadCourseData();
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  }
}

async function addLesson() {
  if (!newLessonTitle.trim() || !targetModuleId) return;
  try {
    await api.createLearningLesson(targetModuleId, {
      title: newLessonTitle.trim(),
      lesson_type: "article",
      is_published: true,
    });
    newLessonTitle = "";
    await loadCourseData();
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  }
}

async function addDiscussion() {
  if (!threadTitle.trim() || !threadBody.trim() || !courseId) return;
  try {
    await api.createLearningDiscussion(courseId, {
      title: threadTitle.trim(),
      body: threadBody.trim(),
    });
    threadTitle = "";
    threadBody = "";
    await loadCourseData();
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  }
}

onMount(() => {
  void loadCourseData();
});
</script>

<svelte:head>
  <title>{tree?.course.title ?? m.learning_courses_title()} | {m.learning_title()}</title>
</svelte:head>

<div class="h-full overflow-y-auto p-6">
  <div class="mx-auto max-w-5xl space-y-6">
    <div class="flex flex-wrap items-center justify-between gap-4">
      <div>
        <div class="text-xs text-muted-foreground">
          <a href={`/${orgId}/learning`} class="hover:underline">{m.learning_nav_courses()}</a>
        </div>
        <h1 class="text-xl font-semibold">{tree?.course.title ?? m.learning_title()}</h1>
      </div>
      {#if analytics}
        <div class="flex items-center gap-2">
          <Badge variant="outline">{m.learning_total_events()}: {analytics.total_events}</Badge>
          <Badge variant="secondary">{m.learning_completed_lessons()}: {analytics.completed_lessons_count}</Badge>
        </div>
      {/if}
    </div>

    {#if isLoading}
      <p class="text-sm text-muted-foreground">{m.learning_loading_courses()}</p>
    {:else if tree}
      <Card>
        <CardHeader>
          <CardTitle>{m.learning_curriculum_builder()}</CardTitle>
        </CardHeader>
        <CardContent class="space-y-4">
          {#if canManageCourses}
            <div class="flex flex-wrap items-center gap-2">
              <Input
                placeholder={m.learning_new_module_placeholder()}
                bind:value={newModuleTitle}
                class="max-w-xs"
              />
              <Button onclick={addModule} size="sm" disabled={!newModuleTitle.trim()}>
                {m.learning_add_module()}
              </Button>
            </div>

            {#if tree.modules.length > 0}
              <div class="flex flex-wrap items-center gap-2 border-t border-border pt-3">
                <select
                  bind:value={targetModuleId}
                  class="h-9 rounded-md border border-border bg-background px-2 text-sm"
                >
                  {#each tree.modules as modItem (modItem.id)}
                    <option value={modItem.id}>{modItem.title}</option>
                  {/each}
                </select>
                <Input
                  placeholder={m.learning_new_lesson_placeholder()}
                  bind:value={newLessonTitle}
                  class="max-w-xs"
                />
                <Button onclick={addLesson} size="sm" variant="outline" disabled={!newLessonTitle.trim()}>
                  {m.learning_add_lesson()}
                </Button>
              </div>
            {/if}
          {/if}

          <div class="space-y-3 pt-2">
            {#each tree.modules as mod (mod.id)}
              <div class="rounded-md border border-border p-4">
                <div class="font-medium text-sm">{mod.title}</div>
                {#if mod.lessons.length === 0}
                  <p class="mt-1 text-xs text-muted-foreground">{m.learning_no_lessons()}</p>
                {:else}
                  <div class="mt-2 space-y-1">
                    {#each mod.lessons as lesson (lesson.id)}
                      <div class="flex items-center justify-between rounded bg-muted/30 px-3 py-1.5 text-xs">
                        <span>{lesson.title}</span>
                        <Badge variant="outline">{lesson.lesson_type}</Badge>
                      </div>
                    {/each}
                  </div>
                {/if}
              </div>
            {/each}
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>{m.learning_discussions_title()}</CardTitle>
        </CardHeader>
        <CardContent class="space-y-4">
          <div class="flex flex-wrap gap-2">
            <Input placeholder={m.learning_topic_title_placeholder()} bind:value={threadTitle} class="max-w-xs" />
            <Input placeholder={m.learning_topic_body_placeholder()} bind:value={threadBody} class="max-w-sm" />
            <Button onclick={addDiscussion} size="sm" disabled={!threadTitle.trim() || !threadBody.trim()}>
              {m.learning_post_topic()}
            </Button>
          </div>
          {#each discussions as thread (thread.id)}
            <div class="flex items-center justify-between rounded-md border border-border px-3 py-2 text-sm">
              <span>{thread.title}</span>
              {#if thread.is_pinned}
                <Badge variant="secondary">{m.learning_pinned()}</Badge>
              {/if}
            </div>
          {/each}
        </CardContent>
      </Card>
    {/if}
  </div>
</div>
