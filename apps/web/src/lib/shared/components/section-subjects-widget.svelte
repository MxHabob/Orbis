<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { goto } from "$app/navigation";
import { createQuery } from "@tanstack/svelte-query";
import { api } from "$lib/api";
import { Skeleton } from "@orbis/ui/skeleton";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import {
  Card,
  CardAction,
  CardContent,
  CardHeader,
  CardTitle,
} from "@orbis/ui/card";
import {
  ArrowLeft,
  ArrowRight,
  BookOpen,
  ClockRotateRight,
  Plus,
  User,
} from "@orbis/icons";
import { getLocale, localizeHref } from "$lib/paraglide/runtime";
import { page } from "$app/state";
import { createAllEmployeesQuery } from "$lib/features/employees/queries";
import { getTeacherDisplayName } from "$lib/features/academics/components/teacher-select.svelte";

let { sectionId, periodId }: { sectionId: string; periodId: string } = $props();

const orgId = $derived(String(page.params.orgId || ""));
const isArabic = $derived(getLocale() === "ar");

const subjectsQuery = createQuery(() => ({
  queryKey: ["class-subjects-widget", sectionId, periodId],
  queryFn: async () => {
    const offerings = await api.listSectionSubjects(sectionId, periodId);
    const catalog = await api.listSubjects();
    const byId = new Map(catalog.map((s: any) => [String(s.id), s]));
    return offerings.map((o: any) => ({
      ...o,
      catalog: byId.get(String(o.subject_id)),
    }));
  },
  enabled: !!sectionId && !!periodId,
  staleTime: 5 * 60 * 1000,
}));

const teachersQuery = createAllEmployeesQuery(
  () => orgId,
  () => ({ employee_type: "teacher", status: "active" }),
);

const teachersById = $derived(
  new Map((teachersQuery.data?.items ?? []).map((t: any) => [String(t.id), t])),
);

const subjects = $derived((subjectsQuery.data || []) as any[]);
const isLoading = $derived(subjectsQuery.isLoading);

function subjectName(subject: any): string {
  return isArabic
    ? subject.catalog?.name_ar || subject.catalog?.name || subject.subject_id
    : subject.catalog?.name || subject.catalog?.name_ar || subject.subject_id;
}

function teacherName(subject: any): string {
  if (subject.teacher_name) return subject.teacher_name;
  const resolved = subject.instructor_id
    ? getTeacherDisplayName(teachersById.get(String(subject.instructor_id)))
    : "";
  return resolved || m.academics_studio_unassigned();
}
</script>

<Card class="flex h-full flex-col overflow-hidden rounded-md border-border/80 bg-card shadow-none">
  <CardHeader class="flex flex-row items-center justify-between gap-2 border-b border-border/50 px-4 py-3">
    <div class="flex items-center gap-2 min-w-0">
      <BookOpen size={15} class="text-primary shrink-0" />
      <CardTitle class="text-xs font-bold text-foreground truncate">
        {m.ui_section_subjects_section_subjects()}
      </CardTitle>
      <Badge variant="secondary" class="h-5 px-1.5 py-0 text-[10px] font-bold font-mono">
        {subjects.length}
      </Badge>
    </div>
    <CardAction>
      <Button
        variant="ghost"
        size="xs"
        class="h-6 px-2 text-[11px] font-semibold text-primary hover:bg-primary/10 hover:text-primary gap-1"
        onclick={() =>
          goto(localizeHref(`/${orgId}/academics/sections/${sectionId}/curriculum`))}
      >
        <Plus size={12} />
        {m.ui_section_subjects_link_subject()}
      </Button>
    </CardAction>
  </CardHeader>

  <CardContent class="flex-1 p-0 overflow-hidden flex flex-col">
    {#if isLoading}
      <div class="flex flex-col divide-y divide-border/40 p-3 gap-2">
        {#each Array(4) as _, index (index)}
          <Skeleton class="h-12 w-full rounded-md" />
        {/each}
      </div>
    {:else if subjects.length === 0}
      <div class="flex flex-1 flex-col items-center justify-center p-6 text-center">
        <BookOpen size={22} class="text-muted-foreground/40 mb-2" />
        <p class="text-xs font-semibold text-foreground">
          {m.ui_section_subjects_no_subjects_linked()}
        </p>
        <p class="text-[11px] text-muted-foreground mt-1 max-w-52">
          {m.ui_section_subjects_link_curriculum_subjects_to_enable_gradebook_and_timetables()}
        </p>
        <Button
          variant="outline"
          size="sm"
          class="mt-3 h-7 text-xs font-semibold"
          onclick={() =>
            goto(localizeHref(`/${orgId}/academics/sections/${sectionId}/curriculum`))}
        >
          <Plus size={12} class="me-1" />
          {m.ui_section_subjects_link_new_subject()}
        </Button>
      </div>
    {:else}
      <div class="flex-1 overflow-y-auto max-h-84 divide-y divide-border/50">
        {#each subjects as subject (subject.id)}
          {@const color = subject.catalog?.color}
          <a
            href={localizeHref(`/${orgId}/academics/sections/${sectionId}/curriculum/${subject.id}`)}
            class="group flex items-center justify-between gap-3 px-4 py-2.5 hover:bg-muted/40 transition-colors"
          >
            <div class="flex items-center gap-3 min-w-0">
              <span
                class="w-1 h-7 rounded-full shrink-0 {color ? '' : 'bg-primary'}"
                style={color ? `background-color: ${color};` : undefined}
              ></span>
              <div class="flex flex-col min-w-0">
                <div class="flex items-center gap-1.5 min-w-0">
                  <span class="text-xs font-semibold text-foreground truncate group-hover:text-primary transition-colors">
                    {subjectName(subject)}
                  </span>
                  {#if subject.catalog?.code}
                    <span class="text-[10px] font-mono text-muted-foreground/70 shrink-0">
                      {subject.catalog.code}
                    </span>
                  {/if}
                </div>
                <div class="flex items-center gap-2 text-[11px] text-muted-foreground mt-0.5">
                  <span class="flex items-center gap-1 truncate">
                    <User size={11} class="opacity-65 shrink-0" />
                    <span class="truncate">{teacherName(subject)}</span>
                  </span>
                  {#if subject.weekly_hours}
                    <span class="opacity-35">•</span>
                    <span class="flex items-center gap-1 shrink-0 font-mono text-[10px]">
                      <ClockRotateRight size={10} class="opacity-65" />
                      {subject.weekly_hours} {m.ui_section_subjects_h()}
                    </span>
                  {/if}
                </div>
              </div>
            </div>

            <div class="shrink-0 text-muted-foreground/40 group-hover:text-primary group-hover:translate-x-0.5 rtl:group-hover:-translate-x-0.5 transition-all">
              {#if isArabic}
                <ArrowLeft size={14} />
              {:else}
                <ArrowRight size={14} />
              {/if}
            </div>
          </a>
        {/each}
      </div>
    {/if}
  </CardContent>
</Card>
