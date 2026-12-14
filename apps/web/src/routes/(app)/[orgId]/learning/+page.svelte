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
import type { LmsCourseDto } from "$lib/api/domains/learning";

const orgId = $derived(page.params.orgId || "");
const canManageCourses = $derived(
  !effectiveContext.permissionsLoaded ||
    effectiveContext.hasPermission("lms:course:write"),
);

let courses = $state<LmsCourseDto[]>([]);
let newTitle = $state("");
let newTitleAr = $state("");
let isLoading = $state(false);
let isCreating = $state(false);

async function loadCourses() {
  isLoading = true;
  try {
    courses = await api.listLearningCourses();
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  } finally {
    isLoading = false;
  }
}

async function createCourse() {
  if (!newTitle.trim() || isCreating) return;
  isCreating = true;
  try {
    await api.createLearningCourse({
      title: newTitle.trim(),
      title_ar: newTitleAr.trim() || undefined,
    });
    newTitle = "";
    newTitleAr = "";
    await loadCourses();
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  } finally {
    isCreating = false;
  }
}

onMount(() => {
  void loadCourses();
});
</script>

<svelte:head>
  <title>{m.learning_courses_title()} | {m.learning_title()}</title>
</svelte:head>

<div class="h-full overflow-y-auto p-6">
  <div class="mx-auto max-w-5xl space-y-6">
    <div class="flex flex-wrap items-center justify-between gap-4">
      <div>
        <h1 class="text-xl font-semibold">{m.learning_courses_title()}</h1>
        <p class="text-sm text-muted-foreground">
          {m.learning_courses_subtitle()}
        </p>
      </div>
      <Badge variant="outline">{courses.length}</Badge>
    </div>

    {#if canManageCourses}
      <Card>
        <CardHeader>
          <CardTitle>{m.learning_create_course()}</CardTitle>
        </CardHeader>
        <CardContent class="flex flex-wrap items-center gap-3">
          <Input
            placeholder={m.learning_course_title_en()}
            bind:value={newTitle}
            class="max-w-xs"
          />
          <Input
            placeholder={m.learning_course_title_ar()}
            bind:value={newTitleAr}
            class="max-w-xs"
          />
          <Button onclick={createCourse} disabled={isCreating || !newTitle.trim()}>
            {isCreating ? m.learning_creating() : m.learning_create_course()}
          </Button>
        </CardContent>
      </Card>
    {/if}

    <div class="grid gap-4 md:grid-cols-2">
      {#if isLoading}
        <p class="text-sm text-muted-foreground">{m.learning_loading_courses()}</p>
      {:else if courses.length === 0}
        <p class="text-sm text-muted-foreground">{m.learning_no_courses()}</p>
      {:else}
        {#each courses as course (course.id)}
          <Card>
            <CardContent class="flex items-center justify-between gap-4 p-4">
              <div class="space-y-1">
                <div class="font-medium text-sm">{course.title}</div>
                {#if course.title_ar}
                  <div class="text-xs text-muted-foreground">{course.title_ar}</div>
                {/if}
                <Badge variant="secondary">{course.status}</Badge>
              </div>
              <Button
                href={`/${orgId}/learning/courses/${course.id}`}
                variant="outline"
                size="sm"
              >
                {m.learning_open_course()}
              </Button>
            </CardContent>
          </Card>
        {/each}
      {/if}
    </div>
  </div>
</div>
