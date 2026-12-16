<script lang="ts">
import { untrack } from "svelte";
import { z } from "zod";
import * as m from "$lib/paraglide/messages";
import type { SectionSubjectDto, SubjectDto } from "$lib/api";
import {
  createLearningMutations,
  localizedTitle,
} from "$lib/features/learning/queries";
import { FormController } from "$lib/shared/forms/form-controller.svelte";
import { suggestLocalTranslation } from "$lib/shared/translation/local-engine";
import { FormField, toast } from "@orbis/ui";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { Button } from "@orbis/ui/button";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { SheetHeader, SheetTitle } from "@orbis/ui/sheet";

const courseSchema = z
  .object({
    title: z.string().trim().optional(),
    title_ar: z.string().trim().optional(),
    subject_id: z.string().optional(),
    section_subject_id: z.string().optional(),
  })
  .refine((d) => Boolean(d.title?.trim() || d.title_ar?.trim()), {
    path: ["title_ar"],
    message: m.learning_course_title_ar(),
  });

type CourseDraft = {
  title: string;
  title_ar: string;
  subject_id: string;
  section_subject_id: string;
};

let {
  subjects = [],
  sectionSubjects = [],
  initialSubjectId = "",
  initialSectionSubjectId = "",
  onSuccess,
  onCancel,
}: {
  subjects?: SubjectDto[];
  sectionSubjects?: SectionSubjectDto[];
  initialSubjectId?: string;
  initialSectionSubjectId?: string;
  onSuccess: () => void;
  onCancel: () => void;
} = $props();

const { createCourse } = createLearningMutations();

const form = new FormController<CourseDraft, z.infer<typeof courseSchema>>({
  initialValues: untrack(() => ({
    title: "",
    title_ar: "",
    subject_id: initialSubjectId,
    section_subject_id: initialSectionSubjectId,
  })),
  schema: courseSchema,
});

const subjectById = $derived(new Map(subjects.map((s) => [s.id, s])));

function fieldError(field: string): string | undefined {
  return form.errors[field]?.[0];
}

async function handleSubmit(e: SubmitEvent) {
  e.preventDefault();
  const submitted = await form.submit(async (draft) => {
    try {
      const en = draft.title?.trim() ?? "";
      const ar = draft.title_ar?.trim() ?? "";
      await createCourse.mutateAsync({
        title: en || ar,
        title_ar: ar || en || undefined,
        subject_id: draft.subject_id || undefined,
        section_subject_id: draft.section_subject_id || undefined,
      });
    } catch (err) {
      toast.error(
        err instanceof Error ? err.message : m.learning_error_generic(),
      );
      throw err;
    }
  });
  if (submitted) {
    toast.success(m.learning_saved_success());
    form.reset();
    onSuccess();
  } else if (form.formError) {
    toast.error(form.formError);
  } else if (Object.keys(form.errors).length > 0) {
    toast.error(m.learning_course_title_ar());
  }
}
</script>

<form onsubmit={handleSubmit} class="flex flex-col h-full overflow-hidden gap-0">
  <SheetHeader class="text-start select-none px-6 py-4 border-b border-border/40 shrink-0">
    <SheetTitle class="text-xl font-bold text-foreground">
      {m.learning_create_course()}
    </SheetTitle>
  </SheetHeader>

  <div class="flex-1 overflow-y-auto p-6 flex flex-col gap-5 scrollbar-hide">
    <BilingualNameFields
      arId="course_title_ar"
      enId="course_title_en"
      arLabel={m.learning_course_title_ar()}
      enLabel={m.learning_course_title_en()}
      bind:arValue={form.values.title_ar}
      bind:enValue={form.values.title}
      arError={fieldError("title_ar")}
      enError={fieldError("title")}
      onArBlur={() => form.markTouched("title_ar")}
      onEnBlur={() => form.markTouched("title")}
      kind="label"
      requestSuggestion={suggestLocalTranslation}
      arRequired
      disabled={form.isSubmitting}
      loadingMessage={m.bilingual_entry_loading()}
      failureMessage={m.bilingual_entry_failure()}
    />

    <FormField id="course_subject" label={m.learning_subject_label()}>
      {#snippet children()}
        <Select
          type="single"
          value={form.values.subject_id}
          onValueChange={(v) => form.setField("subject_id", v)}
        >
          <SelectTrigger class="w-full">
            <span>
              {form.values.subject_id
                ? localizedTitle(
                    subjectById.get(form.values.subject_id)?.name,
                    subjectById.get(form.values.subject_id)?.name_ar,
                  )
                : "—"}
            </span>
          </SelectTrigger>
          <SelectContent>
            {#each subjects as subject (subject.id)}
              <SelectItem value={subject.id}>
                {localizedTitle(subject.name, subject.name_ar)}
              </SelectItem>
            {/each}
          </SelectContent>
        </Select>
      {/snippet}
    </FormField>

    {#if sectionSubjects.length > 0}
      <FormField id="course_section_subject" label={m.learning_section_subject_label()}>
        {#snippet children()}
          <Select
            type="single"
            value={form.values.section_subject_id}
            onValueChange={(v) => form.setField("section_subject_id", v)}
          >
            <SelectTrigger class="w-full">
              <span>
                {form.values.section_subject_id
                  ? form.values.section_subject_id.slice(0, 8)
                  : "—"}
              </span>
            </SelectTrigger>
            <SelectContent>
              {#each sectionSubjects as ss (ss.id)}
                {@const subj = subjectById.get(ss.subject_id)}
                <SelectItem value={ss.id}>
                  {subj
                    ? localizedTitle(subj.name, subj.name_ar)
                    : ss.id.slice(0, 8)}
                </SelectItem>
              {/each}
            </SelectContent>
          </Select>
        {/snippet}
      </FormField>
    {/if}
  </div>

  <div class="px-6 py-3 border-t border-border/40 flex gap-2 justify-end shrink-0 bg-background/50">
    <Button
      type="button"
      variant="ghost"
      onclick={onCancel}
      disabled={form.isSubmitting}
    >
      {m.common_action_cancel()}
    </Button>
    <Button
      type="submit"
      variant="lime"
      class="font-semibold"
      disabled={form.isSubmitting || createCourse.isPending}
    >
      {form.isSubmitting || createCourse.isPending
        ? m.common_state_saving()
        : m.common_action_save()}
    </Button>
  </div>
</form>
