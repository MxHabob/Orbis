<script lang="ts">
import { z } from "zod";
import * as m from "#lib/paraglide/messages";
import type { SubjectDto } from "#lib/api";
import type { LmsQuestionBankDto } from "#lib/api/domains/learning";
import SubjectSelect from "#lib/features/academics/components/subject-select.svelte";
import { createLearningMutations } from "#lib/features/learning/queries";
import { FormController } from "#lib/shared/forms/form-controller.svelte";
import { suggestLocalTranslation } from "#lib/shared/translation/local-engine";
import { FormField, toast } from "@orbis/ui";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { Button } from "@orbis/ui/button";
import { SheetHeader, SheetTitle } from "@orbis/ui/sheet";

const bankSchema = z
  .object({
    title: z.string().trim().optional(),
    title_ar: z.string().trim().optional(),
    subject_id: z.string().optional(),
  })
  .refine((d) => Boolean(d.title?.trim() || d.title_ar?.trim()), {
    path: ["title_ar"],
    message: m.learning_bank_title_placeholder(),
  });

let {
  subjects = [],
  onSuccess,
  onCancel,
}: {
  subjects?: SubjectDto[];
  onSuccess: (bank: LmsQuestionBankDto) => void;
  onCancel: () => void;
} = $props();

const { createQuestionBank } = createLearningMutations();

const form = new FormController<
  { title: string; title_ar: string; subject_id: string },
  z.infer<typeof bankSchema>
>({
  initialValues: { title: "", title_ar: "", subject_id: "" },
  schema: bankSchema,
});

function fieldError(field: string): string | undefined {
  return form.errors[field]?.[0];
}

async function handleSubmit(e: SubmitEvent) {
  e.preventDefault();
  let created: LmsQuestionBankDto | null = null;
  const ok = await form.submit(async (draft) => {
    try {
      const en = draft.title?.trim() ?? "";
      const ar = draft.title_ar?.trim() ?? "";
      created = await createQuestionBank.mutateAsync({
        title: en || ar,
        title_ar: ar || en || undefined,
        subject_id: draft.subject_id || undefined,
      });
    } catch (err) {
      toast.error(
        err instanceof Error ? err.message : m.learning_error_generic(),
      );
      throw err;
    }
  });
  if (ok && created) {
    toast.success(m.learning_saved_success());
    form.reset();
    onSuccess(created);
  } else if (form.formError) {
    toast.error(form.formError);
  }
}
</script>

<form onsubmit={handleSubmit} class="flex flex-col h-full overflow-hidden gap-0">
  <SheetHeader class="text-start select-none px-6 py-4 border-b border-border/40 shrink-0">
    <SheetTitle class="text-xl font-bold text-foreground">
      {m.learning_create_bank()}
    </SheetTitle>
  </SheetHeader>

  <div class="flex-1 overflow-y-auto p-6 flex flex-col gap-5 scrollbar-hide">
    <BilingualNameFields
      arId="bank_title_ar"
      enId="bank_title_en"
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

    <FormField id="bank_subject" label={m.learning_subject_label()}>
      {#snippet children()}
        <SubjectSelect
          id="bank_subject"
          items={subjects.length > 0 ? subjects : undefined}
          value={form.values.subject_id || null}
          onchange={(v) => form.setField("subject_id", v ?? "")}
        />
      {/snippet}
    </FormField>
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
      disabled={form.isSubmitting || createQuestionBank.isPending}
    >
      {form.isSubmitting || createQuestionBank.isPending
        ? m.common_state_saving()
        : m.common_action_save()}
    </Button>
  </div>
</form>
