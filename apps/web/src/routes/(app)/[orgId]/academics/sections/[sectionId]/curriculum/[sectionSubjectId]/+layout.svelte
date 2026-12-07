<!--
  @component SectionSubjectLayout
  SvelteKit Layout for specific Subject Offering under a Class.
  Provides tab navigation between the coursework gradebook and assessment records,
  along with assessment scheme configuration.
-->
<script lang="ts">
import { page } from "$app/state";
import { createQuery } from "@tanstack/svelte-query";
import { api } from "$lib/api";
import type { SectionSubjectDto, SubjectDto, UserDto } from "$lib/api/types";
import { Button } from "@orbis/ui/button";
import SecondaryMenu from "$lib/shell/secondary-menu.svelte";
import * as m from "$lib/paraglide/messages";
import { getLocale } from "$lib/paraglide/runtime";
import { academicContext } from "$lib/stores";
import AssessmentSchemeSheet from "$lib/features/assessment/assessment-scheme-sheet.svelte";
import type { Snippet } from "svelte";
import type { LayoutData } from "./$types";

let { data, children }: { data: LayoutData; children: Snippet } = $props();

const orgId = $derived(data.orgId || String(page.params.orgId || ""));
const sectionId = $derived(
  data.sectionId || String(page.params.sectionId || ""),
);
const sectionSubjectId = $derived(
  data.sectionSubjectId || String(page.params.sectionSubjectId || ""),
);

let showConfigSheet = $state(false);

export interface SectionSubjectWithCatalog extends SectionSubjectDto {
  catalog?: SubjectDto;
  teacher_name?: string | null;
}

// Subject Offering Details
const subjectQuery = createQuery(() => ({
  queryKey: ["subject-info-sub-layout", sectionId, sectionSubjectId],
  queryFn: async (): Promise<SectionSubjectWithCatalog> => {
    const offerings = await api.listSectionSubjects(
      sectionId,
      academicContext.effectivePeriodId || "",
    );
    const offering = offerings.find(
      (o: SectionSubjectDto) => String(o.id) === sectionSubjectId,
    );
    if (!offering) throw new Error("Subject not found");
    const catalog = await api.listSubjects();
    const catSub = catalog.find(
      (s: SubjectDto) => String(s.id) === String(offering.subject_id),
    );
    return { ...offering, catalog: catSub };
  },
  enabled: !!sectionId && !!sectionSubjectId,
}));

const usersQuery = createQuery(() => ({
  queryKey: ["all-users-subject-sub-layout"],
  queryFn: (): Promise<UserDto[]> => api.listUsers(),
  staleTime: 10 * 60 * 1000,
}));

const subjectInfo = $derived(subjectQuery.data);
const users = $derived(usersQuery.data ?? []);

const teacherDisplayName = $derived.by(() => {
  if (!subjectInfo) return "";
  if (subjectInfo.teacher_name) return subjectInfo.teacher_name;
  const tid = subjectInfo.instructor_id;
  if (!tid) return m.common_unassigned();
  const foundUser = users.find((u: UserDto) => String(u.id) === String(tid));
  if (foundUser) {
    return foundUser.full_name_ar || foundUser.full_name;
  }
  return m.common_teacher();
});

const subjectDisplayName = $derived.by(() => {
  if (!subjectInfo) return "";
  const isArabic = getLocale() === "ar";
  return isArabic
    ? subjectInfo.catalog?.name_ar || subjectInfo.catalog?.name || ""
    : subjectInfo.catalog?.name || subjectInfo.catalog?.name_ar || "";
});

const basePath = $derived(
  `/${orgId}/academics/sections/${sectionId}/curriculum/${sectionSubjectId}`,
);

const menuItems = $derived([
  {
    path: "",
    label: m.common_coursework_gradebook(),
  },
  {
    path: "assessments",
    label: m.academics_assessment_records_title(),
  },
]);
</script>

<div class="flex h-full w-full flex-col font-sans text-start gap-3">
  <!-- Sub-Toolbar: SecondaryMenu Tabs & Subject Action Controls -->
  <div class="flex flex-wrap items-center justify-between gap-3 border-b border-border/50 pb-2.5 shrink-0">
    <!-- Secondary Menu Tab Switcher -->
    <SecondaryMenu items={menuItems} {basePath} />

    <!-- Meta & Actions on the Right -->
    <div class="flex items-center gap-2">
      {#if subjectInfo}
        <div class="hidden sm:flex items-center gap-2 px-2.5 py-1 rounded-md bg-muted/40 border border-border/50 text-[11px] text-muted-foreground">
          {#if subjectDisplayName}
            <span class="font-bold text-foreground">{subjectDisplayName}</span>
            <span class="opacity-30">•</span>
          {/if}
          <span class="font-medium text-foreground/90">{teacherDisplayName}</span>
          {#if subjectInfo.weekly_hours}
            <span class="opacity-30">•</span>
            <span class="font-mono">{subjectInfo.weekly_hours} {m.ui_section_subjects_h()}</span>
          {/if}
        </div>


      {/if}

      <Button
        variant="outline"
        size="sm"
        class="h-8 gap-1.5 text-xs font-semibold"
        onclick={() => showConfigSheet = true}
      >
        <span>{m.common_assessment_scheme()}</span>
      </Button>

    </div>
  </div>

  <!-- Main Content Space -->
  <div class="flex-1 w-full overflow-hidden flex flex-col">
    {@render children()}
  </div>
</div>

{#if showConfigSheet}
  <AssessmentSchemeSheet bind:open={showConfigSheet} SectionSubjectId={sectionSubjectId} periodId={academicContext.effectivePeriodId || ""} />
{/if}
