<script lang="ts">
import { z } from "zod";
import * as m from "#lib/paraglide/messages";
import { createLearningMutations } from "#lib/features/learning/queries";
import { FormController } from "#lib/shared/forms/form-controller.svelte";
import { FormField, toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { DialogHeader, DialogTitle } from "@orbis/ui/dialog";
import { Input } from "@orbis/ui/input";
import { Textarea } from "@orbis/ui/textarea";

const discussionSchema = z.object({
  title: z.string().trim().min(1),
  body: z.string().trim().min(1),
});

let {
  courseId,
  onSuccess,
  onCancel,
}: {
  courseId: string;
  onSuccess: () => void;
  onCancel: () => void;
} = $props();

const { createDiscussion } = createLearningMutations();

const form = new FormController<
  { title: string; body: string },
  z.infer<typeof discussionSchema>
>({
  initialValues: { title: "", body: "" },
  schema: discussionSchema,
});

async function handleSubmit(e: SubmitEvent) {
  e.preventDefault();
  const ok = await form.submit(async (draft) => {
    try {
      await createDiscussion.mutateAsync({
        courseId,
        title: draft.title.trim(),
        body: draft.body.trim(),
      });
    } catch (err) {
      toast.error(
        err instanceof Error ? err.message : m.learning_error_generic(),
      );
      throw err;
    }
  });
  if (ok) {
    toast.success(m.learning_saved_success());
    form.reset();
    onSuccess();
  } else if (form.formError) {
    toast.error(form.formError);
  } else if (Object.keys(form.errors).length > 0) {
    toast.error(
      Object.values(form.errors).flat()[0] ?? m.learning_error_generic(),
    );
  }
}
</script>

<DialogHeader>
  <DialogTitle>{m.learning_post_topic()}</DialogTitle>
</DialogHeader>

<form onsubmit={handleSubmit} class="space-y-4">
  <FormField
    label={m.learning_topic_title_placeholder()}
    required
    error={form.errors.title?.[0]}
  >
    {#snippet children()}
      <Input bind:value={form.values.title} />
    {/snippet}
  </FormField>

  <FormField
    label={m.learning_topic_body_placeholder()}
    required
    error={form.errors.body?.[0]}
  >
    {#snippet children()}
      <Textarea rows={5} bind:value={form.values.body} />
    {/snippet}
  </FormField>

  <div class="flex justify-end gap-2">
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
      disabled={form.isSubmitting || createDiscussion.isPending}
    >
      {form.isSubmitting || createDiscussion.isPending
        ? m.common_state_saving()
        : m.learning_post_topic()}
    </Button>
  </div>
</form>
