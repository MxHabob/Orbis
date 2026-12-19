<script lang="ts">
import { z } from "zod";
import * as m from "#lib/paraglide/messages";
import type { LmsQuestionDto } from "#lib/api/domains/learning";
import { createLearningMutations } from "#lib/features/learning/queries";
import { FormController } from "#lib/shared/forms/form-controller.svelte";
import { FormField, toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { DialogHeader, DialogTitle } from "@orbis/ui/dialog";
import { Textarea } from "@orbis/ui/textarea";

const qtiSchema = z.object({
  xml: z.string().trim().min(1),
});

let {
  bankId,
  onSuccess,
  onCancel,
}: {
  bankId: string;
  onSuccess: (question: LmsQuestionDto) => void;
  onCancel: () => void;
} = $props();

const { importQtiQuestion } = createLearningMutations();

const form = new FormController<{ xml: string }, z.infer<typeof qtiSchema>>({
  initialValues: {
    xml: `<assessmentItem identifier="Q1" title="Sample Question">
  <itemBody>
    <choiceInteraction responseIdentifier="RESPONSE" maxChoices="1">
      <prompt>What is 2 + 2?</prompt>
    </choiceInteraction>
  </itemBody>
</assessmentItem>`,
  },
  schema: qtiSchema,
});

async function handleSubmit(e: SubmitEvent) {
  e.preventDefault();
  let imported: LmsQuestionDto | null = null;
  const ok = await form.submit(async (draft) => {
    try {
      imported = await importQtiQuestion.mutateAsync({
        bankId,
        xml: draft.xml,
        default_points: "5",
      });
    } catch (err) {
      toast.error(
        err instanceof Error ? err.message : m.learning_error_generic(),
      );
      throw err;
    }
  });
  if (ok && imported) {
    toast.success(m.learning_saved_success());
    onSuccess(imported);
  } else if (form.formError) {
    toast.error(form.formError);
  }
}
</script>

<DialogHeader>
  <DialogTitle>{m.learning_import_qti_title()}</DialogTitle>
</DialogHeader>

<form onsubmit={handleSubmit} class="space-y-4">
  <FormField label="QTI XML" required error={form.errors.xml?.[0]}>
    <Textarea
      rows={8}
      class="font-mono text-xs"
      value={form.values.xml}
      oninput={(e) => form.setField("xml", e.currentTarget.value)}
    />
  </FormField>

  <div class="flex justify-end gap-2">
    <Button type="button" variant="outline" onclick={onCancel}>
      {m.common_btn_cancel()}
    </Button>
    <Button
      type="submit"
      disabled={form.isSubmitting || importQtiQuestion.isPending}
    >
      {m.learning_import_qti_title()}
    </Button>
  </div>
</form>
