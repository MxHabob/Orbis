<!--
  @component SectionSubjectForm
  Form for assigning a subject to a teacher for a specific class and academic period.
  Used in both create and edit modes via a Sheet panel.
  Supports optional primary/assistant/substitute teachers, unassigning, and deleting unused links.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { untrack } from "svelte";
import { Button } from "@orbis/ui/button";
import { Checkbox } from "@orbis/ui/checkbox";
import { Input } from "@orbis/ui/input";
import { SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectItem,
} from "@orbis/ui/select";
import { api, extractErrorMessage } from "$lib/api";
import type {
  SectionSubjectDto,
  AssessmentSchemeDto,
  AssignSectionSubjectRequest,
  UpdateSectionSubjectRequest,
} from "$lib/api";
import { toast } from "@orbis/ui";
import { Trash } from "@orbis/icons";
import { confirmStore } from "$lib/stores/confirm.svelte";

import SectionSelect from "$lib/features/academics/components/section-select.svelte";
import SubjectSelect from "$lib/features/academics/components/subject-select.svelte";
import PeriodSelect from "$lib/features/academics/components/period-select.svelte";
import TeacherSelect from "$lib/features/academics/components/teacher-select.svelte";
import { createAssessmentSchemesQuery } from "$lib/features/academics/queries-assessment";
import { classSubjectFormInputSchema } from "@orbis/schemas";
import { FormController } from "$lib/shared/forms/form-controller.svelte";
import { FormField } from "@orbis/ui";

let {
  orgId,
  sectionId: initialSectionId = "",
  fixedPeriodId = "",
  editData,
  onSuccess,
  onCancel,
}: {
  orgId: string;
  sectionId?: string;
  fixedPeriodId?: string;
  editData?: SectionSubjectDto | null;
  onSuccess?: () => void;
  onCancel?: () => void;
} = $props();

const isEditMode = $derived(!!editData);
const isSectionLocked = $derived(Boolean(initialSectionId) || isEditMode);

// Form state
let sectionId = $state(
  untrack(
    () =>
      initialSectionId || (editData ? String(editData.section_id ?? "") : ""),
  ),
);
let subjectId = $state(
  untrack(() => (editData ? String(editData.subject_id ?? "") : "")),
);
let teacherId = $state(
  untrack(() => (editData ? String(editData.instructor_id ?? "") : "")),
);
let assistantTeacherId = $state(
  untrack(() =>
    editData ? String(editData.assistant_instructor_id ?? "") : "",
  ),
);
let substituteTeacherId = $state(
  untrack(() =>
    editData ? String(editData.substitute_instructor_id ?? "") : "",
  ),
);
let weeklyHours = $state(
  untrack(() => (editData ? Number(editData.weekly_hours ?? 4) : 4)),
);
let periodId = $state(
  untrack(
    () => fixedPeriodId || (editData ? String(editData.period_id ?? "") : ""),
  ),
);
let schemeId = $state(untrack(() => String(editData?.scheme_id ?? "")));
let isActive = $state(untrack(() => editData?.is_active ?? true));
let isDeleting = $state(false);

// Assessment Schemes Query
const schemesQuery = createAssessmentSchemesQuery(() => orgId);
const schemes = $derived((schemesQuery.data as AssessmentSchemeDto[]) ?? []);

const form = new FormController({
  initialValues: {
    class_id: "",
    subject_id: "",
    teacher_id: "",
    period_id: "",
    weekly_hours: 4,
  },
  schema: classSubjectFormInputSchema,
});
const isSaving = $derived(form.isSubmitting || isDeleting);

async function handleDelete() {
  if (!editData?.id || isSaving) return;
  const confirmed = await confirmStore.prompt({
    title: m.academics_studio_delete_assignment(),
    description: m.academics_studio_delete_confirm(),
    confirmText: m.common_action_delete(),
    variant: "destructive",
  });
  if (!confirmed) return;

  isDeleting = true;
  try {
    await api.deleteSectionSubject(editData.id);
    toast.success(m.academics_studio_bulk_deleted({ count: 1 }));
    onSuccess?.();
  } catch (error) {
    toast.error(extractErrorMessage(error));
  } finally {
    isDeleting = false;
  }
}

async function handleSubmit() {
  form.values = {
    class_id: sectionId,
    subject_id: subjectId,
    teacher_id: teacherId,
    period_id: periodId,
    weekly_hours: Number(weeklyHours),
  };
  const submitted = await form.submit(async (values) => {
    if (isEditMode && editData?.id) {
      const request: UpdateSectionSubjectRequest = {
        instructor_id: values.teacher_id || null,
        assistant_instructor_id: assistantTeacherId || null,
        substitute_instructor_id: substituteTeacherId || null,
        scheme_id: schemeId || null,
        weekly_hours: values.weekly_hours,
        is_active: isActive,
      };
      await api.updateSectionSubject(editData.id, request);
      toast.success(m.common_cs_update_success());
    } else {
      const request: AssignSectionSubjectRequest = {
        section_id: values.class_id,
        subject_id: values.subject_id,
        period_id: values.period_id,
        instructor_id: values.teacher_id || null,
        assistant_instructor_id: assistantTeacherId || null,
        substitute_instructor_id: substituteTeacherId || null,
        scheme_id: schemeId || undefined,
        weekly_hours: values.weekly_hours,
      };
      await api.assignSectionSubject(request);
      toast.success(m.common_cs_create_success());
    }

    onSuccess?.();
  });
  if (!submitted && form.formError) toast.error(form.formError);
  else if (!submitted) toast.error(m.common_form_error_required_fields());
}
</script>

<form class="flex h-full flex-col overflow-hidden gap-0" onsubmit={(e) => { e.preventDefault(); handleSubmit(); }}>
  <SheetHeader class="shrink-0 border-b border-border/40 px-6 py-4 text-start select-none">
    <SheetTitle class="text-xl font-bold text-foreground">
      {isEditMode ? m.common_action_edit() : m.common_cs_sheet_create_title()}
    </SheetTitle>
  </SheetHeader>

  <div class="flex-1 overflow-y-auto p-6 scrollbar-hide">
    <div class="flex flex-col gap-4">
      <!-- Period -->
      <FormField label={m.common_metrics_period()} error={form.errors.period_id?.[0]} required>
        {#snippet children()}
        <PeriodSelect
          {orgId}
          bind:value={periodId}
          disabled={!!fixedPeriodId || isEditMode}
          placeholder={m.academics_studio_select_period()}
          class="h-9 text-sm"
        />
        {/snippet}
      </FormField>

      {#if !initialSectionId || isEditMode}
        <!-- Class -->
        <FormField label={m.common_word_semester()} error={form.errors.class_id?.[0]} required>
          {#snippet children()}
          <SectionSelect
            {orgId}
            bind:value={sectionId}
            disabled={isSectionLocked}
            placeholder={m.common_cs_form_select_class()}
            class="h-9 text-sm"
          />
          {/snippet}
        </FormField>
      {/if}

      <!-- Subject -->
      <FormField label={m.common_word_subject()} error={form.errors.subject_id?.[0]} required>
        {#snippet children()}
        <SubjectSelect
          {orgId}
          bind:value={subjectId}
          disabled={isEditMode}
          placeholder={m.common_cs_form_select_subject()}
          class="h-9 text-sm"
        />
        {/snippet}
      </FormField>

      <!-- Primary Teacher -->
      <FormField label={m.common_cs_col_teacher()} error={form.errors.teacher_id?.[0]}>
        {#snippet children()}
        <TeacherSelect
          {orgId}
          value={teacherId || null}
          allowClear
          quickClear
          clearLabel={m.academics_studio_unassigned()}
          clearTitle={m.academics_studio_unassign_teacher()}
          placeholder={m.academics_studio_unassigned()}
          class="h-9 text-sm"
          onchange={(val) => (teacherId = val ?? "")}
        />
        {/snippet}
      </FormField>

      <!-- Assistant & Substitute Teachers -->
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <FormField label={m.academics_studio_assistant_teacher()}>
          {#snippet children()}
          <TeacherSelect
            {orgId}
            value={assistantTeacherId || null}
            allowClear
            quickClear
            clearLabel={m.academics_studio_unassigned()}
            clearTitle={m.academics_studio_unassign_teacher()}
            placeholder={m.academics_studio_unassigned()}
            class="h-9 text-xs"
            onchange={(val) => (assistantTeacherId = val ?? "")}
          />
          {/snippet}
        </FormField>

        <FormField label={m.academics_studio_substitute_teacher()}>
          {#snippet children()}
          <TeacherSelect
            {orgId}
            value={substituteTeacherId || null}
            allowClear
            quickClear
            clearLabel={m.academics_studio_unassigned()}
            clearTitle={m.academics_studio_unassign_teacher()}
            placeholder={m.academics_studio_unassigned()}
            class="h-9 text-xs"
            onchange={(val) => (substituteTeacherId = val ?? "")}
          />
          {/snippet}
        </FormField>
      </div>

      <!-- Weekly Hours -->
      <FormField label={m.common_cs_col_hours()} error={form.errors.weekly_hours?.[0]} required>
        {#snippet children()}
        <Input
          type="number"
          min="0"
          max="60"
          value={weeklyHours}
          oninput={(e) => {
            const parsed = Number.parseInt((e.target as HTMLInputElement).value, 10);
            weeklyHours = Number.isNaN(parsed) ? 0 : parsed;
          }}
          class="h-9 text-sm"
        />
        {/snippet}
      </FormField>

      <!-- Assessment scheme (optional; falls back to period/org default) -->
      <FormField label={m.common_cs_assessment_scheme()}>
        {#snippet children()}
        <Select
          type="single"
          value={schemeId || "__default__"}
          onValueChange={(v) => (schemeId = v === "__default__" ? "" : (v ?? ""))}
        >
          <SelectTrigger class="h-9 text-sm">
            {schemeId
              ? String(
                  schemes.find((s) => String(s.id) === schemeId)?.name ?? schemeId,
                )
              : m.common_cs_assessment_default()}
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="__default__">{m.common_cs_assessment_default()}</SelectItem>
            {#each schemes as scheme (scheme.id)}
              <SelectItem value={String(scheme.id)}>
                {scheme.name || scheme.id}
              </SelectItem>
            {/each}
          </SelectContent>
        </Select>
        {/snippet}
      </FormField>

      {#if isEditMode}
        <label class="flex cursor-pointer items-center gap-2 rounded-lg border border-border/50 bg-muted/20 px-3 py-2 text-xs font-medium text-foreground">
          <Checkbox
            checked={isActive}
            onCheckedChange={(checked) => (isActive = Boolean(checked))}
          />
          <span>{m.academics_studio_activate()}</span>
        </label>
      {/if}
    </div>
  </div>

  <!-- Actions -->
  <div class="flex shrink-0 items-center justify-between gap-2 border-t border-border/40 bg-background/50 px-6 py-3">
    <div>
      {#if isEditMode && editData?.id}
        <Button
          type="button"
          variant="ghost"
          class="h-9 gap-1.5 text-xs text-destructive hover:bg-destructive/10 hover:text-destructive"
          disabled={isSaving}
          onclick={handleDelete}
        >
          <Trash size={14} />
          <span>{m.academics_studio_delete_assignment()}</span>
        </Button>
      {/if}
    </div>
    <div class="flex items-center gap-2">
      <Button
        type="button"
        variant="ghost"
        class="h-9 text-sm"
        disabled={isSaving}
        onclick={onCancel}
      >
        {m.common_action_cancel()}
      </Button>
      <Button
        type="submit"
        variant="lime"
        class="h-9 text-sm font-semibold"
        disabled={isSaving || !sectionId || !subjectId || !periodId}
      >
        {isSaving ? m.common_state_saving() : m.common_action_save()}
      </Button>
    </div>
  </div>
</form>
