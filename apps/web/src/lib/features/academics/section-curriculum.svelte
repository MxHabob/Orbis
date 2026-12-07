<!--
  @component ClassCurriculum
  Feature component for Class Materials and Curriculum view.
  Clean subject cards grid with search, summary stats, and direct navigation to gradebook.
-->
<script lang="ts">
import { LoadingIndicator } from "@orbis/ui";
import { createQuery } from "@tanstack/svelte-query";
import {
  api,
  extractErrorMessage,
  type SectionSubjectDto,
  type SubjectDto,
} from "$lib/api";
import { Button } from "@orbis/ui/button";
import { Badge } from "@orbis/ui/badge";
import { Input } from "@orbis/ui/input";
import { Skeleton } from "@orbis/ui/skeleton";
import { Card, CardContent } from "@orbis/ui/card";
import { getLocale, localizeHref } from "$lib/paraglide/runtime";
import * as m from "$lib/paraglide/messages";
import { academicContext } from "$lib/stores";
import { goto } from "$app/navigation";
import {
  ArrowLeft,
  ArrowRight,
  BookOpen,
  ClockRotateRight,
  Pencil,
  Plus,
  Refresh,
  Search,
  User,
} from "@orbis/icons";
import { getTeacherDisplayName } from "$lib/features/academics/components/teacher-select.svelte";
import { createAllEmployeesQuery } from "$lib/features/employees/queries";
import SectionSubjectSheet from "$lib/features/academics/components/section-subject-sheet.svelte";

interface EnrichedSectionSubject extends SectionSubjectDto {
  catalog?: SubjectDto;
  teacher_name?: string;
}

let { orgId, sectionId }: { orgId: string; sectionId: string } = $props();

const isArabic = $derived(getLocale() === "ar");
const periodId = $derived(academicContext.effectivePeriodId);
let showSubjectSheet = $state(false);
let editingSubject = $state<SectionSubjectDto | null>(null);
let searchQuery = $state("");

const subjectsQuery = createQuery(() => ({
  queryKey: ["class-subjects-natural", sectionId, periodId],
  queryFn: async (): Promise<EnrichedSectionSubject[]> => {
    const offerings = await api.listSectionSubjects(sectionId, periodId);
    const catalog = await api.listSubjects();
    const byId = new Map(catalog.map((s) => [String(s.id), s]));
    return offerings.map((o) => ({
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

const subjects = $derived(
  (subjectsQuery.data || []) as EnrichedSectionSubject[],
);
const isLoading = $derived(subjectsQuery.isLoading);
const error = $derived(subjectsQuery.error);

function subjectName(subject: EnrichedSectionSubject): string {
  return isArabic
    ? subject.catalog?.name_ar || subject.catalog?.name || subject.subject_id
    : subject.catalog?.name || subject.catalog?.name_ar || subject.subject_id;
}

function teacherName(subject: EnrichedSectionSubject): string {
  return (
    subject.teacher_name ||
    getTeacherDisplayName(
      subject.instructor_id
        ? teachersById.get(String(subject.instructor_id))
        : null,
    ) ||
    m.academics_studio_unassigned()
  );
}

const totalWeeklyHours = $derived(
  subjects.reduce((sum, s) => sum + (Number(s.weekly_hours) || 0), 0),
);

const filteredSubjects = $derived.by(() => {
  const q = searchQuery.trim().toLowerCase();
  if (!q) return subjects;
  return subjects.filter((s) => {
    const name = subjectName(s).toLowerCase();
    const code = (s.catalog?.code || "").toLowerCase();
    const teacher = teacherName(s).toLowerCase();
    return name.includes(q) || code.includes(q) || teacher.includes(q);
  });
});

function openCreateSubjectSheet() {
  editingSubject = null;
  showSubjectSheet = true;
}

function openEditSubjectSheet(
  event: MouseEvent,
  subject: EnrichedSectionSubject,
) {
  event.preventDefault();
  event.stopPropagation();
  editingSubject = subject;
  showSubjectSheet = true;
}
</script>

<div class="flex flex-col gap-4 text-start h-full font-sans">
  <!-- Compact Action & Filter Toolbar (no duplicate section header) -->
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div class="flex flex-wrap items-center gap-2.5 flex-1 min-w-56">
      <div class="relative w-full sm:w-64">
        <Search
          size={14}
          class="absolute top-1/2 -translate-y-1/2 start-2.5 text-muted-foreground pointer-events-none"
        />
        <Input
          bind:value={searchQuery}
          placeholder={m.common_search_group_subjects()}
          class="h-8 ps-8 text-xs bg-card"
        />
      </div>

      {#if !isLoading && subjects.length > 0}
        <div class="hidden sm:flex items-center gap-2 text-[11px] text-muted-foreground bg-muted/40 border border-border/50 rounded-md px-2.5 h-8">
          <span class="font-semibold text-foreground font-mono">{subjects.length}</span>
          <span>{m.common_search_group_subjects()}</span>
          {#if totalWeeklyHours > 0}
            <span class="opacity-40">•</span>
            <span class="font-semibold text-foreground font-mono">{totalWeeklyHours}</span>
            <span>{m.common_hours_per_week()}</span>
          {/if}
        </div>
      {/if}
    </div>

    <div class="flex items-center gap-2">
      <Button
        variant="ghost"
        size="icon-sm"
        class="text-muted-foreground"
        onclick={() => subjectsQuery.refetch()}
        disabled={subjectsQuery.isFetching}
      >
        {#if subjectsQuery.isFetching}
          <LoadingIndicator size={14} />
        {:else}
          <Refresh size={14} />
        {/if}
      </Button>

      <Button
        variant="outline"
        size="sm"
        class="h-8 gap-1.5 text-xs"
        onclick={() =>
          goto(localizeHref(`/${orgId}/academics/assignments?sectionId=${sectionId}`))}
      >
        {m.academics_nav_assignments()}
      </Button>

      <Button
        variant="default"
        size="sm"
        class="h-8 gap-1.5 text-xs font-bold"
        onclick={openCreateSubjectSheet}
      >
        <Plus size={14} />
        {m.common_search_add()}
      </Button>
    </div>
  </div>

  <!-- Main Content -->
  {#if error}
    <Card class="flex-1 flex flex-col items-center justify-center py-16 text-destructive gap-2 p-6 rounded-md border-border/80 shadow-none">
      <h3 class="font-semibold text-xs">{m.common_error_occurred()}</h3>
      <p class="text-[11px] text-muted-foreground">{extractErrorMessage(error)}</p>
      <Button variant="outline" size="sm" class="h-8 mt-2 text-xs" onclick={() => subjectsQuery.refetch()}>
        {m.common_retry()}
      </Button>
    </Card>
  {:else if isLoading}
    <div class="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-3">
      {#each Array(6) as _, index (index)}
        <Skeleton class="h-28 w-full rounded-md" />
      {/each}
    </div>
  {:else if subjects.length === 0}
    <Card class="flex-1 flex flex-col items-center justify-center py-16 text-center p-6 rounded-md border-dashed border-border/80 shadow-none">
      <BookOpen size={28} class="text-muted-foreground/40 mb-3" />
      <p class="text-xs font-semibold text-foreground">{m.ui_section_subjects_no_subjects_linked()}</p>
      <p class="text-[11px] text-muted-foreground mt-1 max-w-sm">
        {m.common_empty_classes_desc()}
      </p>
      <Button
        variant="default"
        size="sm"
        class="mt-4 h-8 gap-1.5 text-xs font-semibold"
        onclick={openCreateSubjectSheet}
      >
        <Plus size={14} />
        {m.ui_section_subjects_link_new_subject()}
      </Button>
    </Card>
  {:else if filteredSubjects.length === 0}
    <Card class="flex-1 flex flex-col items-center justify-center py-12 text-center p-6 rounded-md border-border/80 shadow-none">
      <Search size={24} class="text-muted-foreground/40 mb-2" />
      <p class="text-xs font-semibold text-foreground">{m.common_empty_classes_desc()}</p>
      <Button
        variant="ghost"
        size="sm"
        class="mt-2 h-7 text-xs"
        onclick={() => (searchQuery = "")}
      >
        {m.common_filter_clear()}
      </Button>
    </Card>
  {:else}
    <div class="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-3 content-start overflow-y-auto pb-4">
      {#each filteredSubjects as subject (subject.id)}
        {@const color = subject.catalog?.color}
        <a
          href={localizeHref(`/${orgId}/academics/sections/${sectionId}/curriculum/${subject.id}`)}
          class="group block"
        >
          <Card class="relative overflow-hidden rounded-md border-border/80 bg-card shadow-none transition-colors hover:border-primary/40 hover:bg-muted/20 h-full">
            <div
              class="absolute top-0 bottom-0 start-0 w-1 {color ? '' : 'bg-primary'}"
              style={color ? `background-color: ${color};` : undefined}
            ></div>
            <CardContent class="p-4 ps-5 flex flex-col justify-between gap-3 h-full">
              <div class="flex items-start justify-between gap-2">
                <div class="min-w-0">
                  <div class="flex items-center gap-2">
                    <h3 class="text-sm font-bold text-foreground truncate group-hover:text-primary transition-colors">
                      {subjectName(subject)}
                    </h3>
                    {#if subject.is_active === false}
                      <Badge variant="secondary" class="text-[10px] h-4 px-1.5">
                        {m.operations_ui_inactive()}
                      </Badge>
                    {/if}
                  </div>
                  {#if subject.catalog?.code}
                    <span class="text-[11px] font-mono text-muted-foreground mt-0.5 block">
                      {subject.catalog.code}
                    </span>
                  {/if}
                </div>

                <Button
                  variant="ghost"
                  size="icon-xs"
                  class="text-muted-foreground/60 hover:text-foreground shrink-0"
                  title={m.common_action_edit()}
                  onclick={(e: MouseEvent) => openEditSubjectSheet(e, subject)}
                >
                  <Pencil size={13} />
                </Button>
              </div>

              <div class="flex items-center justify-between gap-2 pt-2 border-t border-border/40 text-xs text-muted-foreground">
                <div class="flex items-center gap-3 min-w-0">
                  <span class="flex items-center gap-1.5 truncate">
                    <User size={12} class="opacity-70 shrink-0" />
                    <span class="truncate">{teacherName(subject)}</span>
                  </span>
                  {#if subject.weekly_hours}
                    <span class="flex items-center gap-1 shrink-0 font-mono text-[11px]">
                      <ClockRotateRight size={12} class="opacity-70" />
                      {subject.weekly_hours} {m.ui_section_subjects_h()}
                    </span>
                  {/if}
                </div>

                <span class="text-muted-foreground/50 group-hover:text-primary transition-colors shrink-0">
                  {#if isArabic}
                    <ArrowLeft size={14} />
                  {:else}
                    <ArrowRight size={14} />
                  {/if}
                </span>
              </div>
            </CardContent>
          </Card>
        </a>
      {/each}
    </div>
  {/if}

  <SectionSubjectSheet
    bind:open={showSubjectSheet}
    {orgId}
    {sectionId}
    periodId={periodId}
    editData={editingSubject}
    onSuccess={() => {
      editingSubject = null;
      void subjectsQuery.refetch();
    }}
  />
</div>
