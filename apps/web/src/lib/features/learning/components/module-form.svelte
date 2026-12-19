<script lang="ts">
import { z } from "zod";
import * as m from "#lib/paraglide/messages";
import { createLearningMutations } from "#lib/features/learning/queries";
import { FormController } from "#lib/shared/forms/form-controller.svelte";
import { FormField, toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { DialogHeader, DialogTitle } from "@orbis/ui/dialog";
import { Input } from "@orbis/ui/input";

const moduleSchema = z.object({
  title: z.string().trim().min(1),
  title_ar: z.string().trim().optional(),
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

const { createModule } = createLearningMutations();

const form = new FormController<
  { title: string; title_ar: string },
  z.infer<typeof moduleSchema>
>({
  initialValues: { title: "", title_ar: "" },
  schema: moduleSchema,
});

async function handleSubmit(e: SubmitEvent) {
  e.preventDefault();
  const ok = await form.submit(async (draft) => {
    try {
      await createModule.mutateAsync({
        courseId,
        title: draft.title.trim(),
        title_ar: draft.title_ar?.trim() || undefined,
        is_published: true,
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
  <DialogTitle>{m.learning_add_module()}</DialogTitle>
</DialogHeader>

<form onsubmit={handleSubmit} class="space-y-4">
  <FormField
    label={m.learning_new_module_placeholder()}
    required
    error={form.errors.title?.[0]}
  >
    <Input bind:value={form.values.title} />
  </FormField>

  <div class="flex justify-end gap-2">
    <Button type="button" variant="outline" onclick={onCancel}>
      {m.common_btn_cancel()}
    </Button>
    <Button
      type="submit"
      disabled={form.isSubmitting || createModule.isPending}
    >
      {m.learning_add_module()}
    </Button>
  </div>
</form>
