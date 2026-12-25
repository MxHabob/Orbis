<script lang="ts">
import { untrack } from "svelte";
import { z } from "zod";
import * as m from "#lib/paraglide/messages";
import type { LmsModuleDto } from "#lib/api/domains/learning";
import {
  createLearningMutations,
  localizedTitle,
} from "#lib/features/learning/queries";
import { FormController } from "#lib/shared/forms/form-controller.svelte";
import { suggestLocalTranslation } from "#lib/shared/translation/local-engine";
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

const lessonSchema = z
  .object({
    module_id: z.string().min(1),
    title: z.string().trim().optional(),
    title_ar: z.string().trim().optional(),
    lesson_type: z.enum(["article", "video", "scorm", "h5p", "quiz"]),
  })
  .refine((d) => Boolean(d.title?.trim() || d.title_ar?.trim()), {
    path: ["title_ar"],
    message: m.learning_new_lesson_placeholder(),
  });

type LessonType = "article" | "video" | "scorm" | "h5p" | "quiz";

let {
  courseId,
  modules = [],
  initialModuleId = "",
  onSuccess,
  onCancel,
}: {
  courseId: string;
  modules?: LmsModuleDto[];
  initialModuleId?: string;
  onSuccess: () => void;
  onCancel: () => void;
} = $props();

const { createLesson } = createLearningMutations();

const form = new FormController<
  {
    module_id: string;
    title: string;
    title_ar: string;
    lesson_type: LessonType;
  },
  z.infer<typeof lessonSchema>
>({
  initialValues: untrack(() => ({
    module_id: initialModuleId || modules[0]?.id || "",
    title: "",
    title_ar: "",
    lesson_type: "article",
  })),
  schema: lessonSchema,
});

const moduleById = $derived(new Map(modules.map((mod) => [mod.id, mod])));

function lessonTypeLabel(type: LessonType): string {
  switch (type) {
    case "article":
      return m.learning_lesson_type_article();
    case "video":
      return m.learning_lesson_type_video();
    case "scorm":
      return m.learning_lesson_type_scorm();
    case "h5p":
      return m.learning_lesson_type_h5p();
    case "quiz":
      return m.learning_lesson_type_quiz();
  }
}

function fieldError(field: string): string | undefined {
  return form.errors[field]?.[0];
}

async function handleSubmit(e: SubmitEvent) {
  e.preventDefault();
  const ok = await form.submit(async (draft) => {
    try {
      const en = draft.title?.trim() ?? "";
      const ar = draft.title_ar?.trim() ?? "";
      await createLesson.mutateAsync({
        courseId,
        moduleId: draft.module_id,
        title: en || ar,
        title_ar: ar || en || undefined,
        lesson_type: draft.lesson_type,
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
    form.setField("title", "");
    form.setField("title_ar", "");
    onSuccess();
  } else if (form.formError) {
    toast.error(form.formError);
  }
}
</script>

<form onsubmit={handleSubmit} class="flex flex-col h-full overflow-hidden gap-0">
  <SheetHeader class="text-start select-none px-6 py-4 border-b border-border/40 shrink-0">
    <SheetTitle class="text-xl font-bold text-foreground">
      {m.learning_add_lesson()}
    </SheetTitle>
  </SheetHeader>

  <div class="flex-1 overflow-y-auto p-6 flex flex-col gap-5 scrollbar-hide">
    {#if modules.length > 1}
      <FormField id="lesson_module" label={m.learning_curriculum_builder()} required>
        {#snippet children()}
          <Select
            type="single"
            value={form.values.module_id}
            onValueChange={(v) => form.setField("module_id", v)}
          >
            <SelectTrigger class="w-full">
              <span>
                {form.values.module_id
                  ? localizedTitle(
                      moduleById.get(form.values.module_id)?.title,
                      moduleById.get(form.values.module_id)?.title_ar,
                    )
                  : "—"}
              </span>
            </SelectTrigger>
            <SelectContent>
              {#each modules as mod (mod.id)}
                <SelectItem value={mod.id}>
                  {localizedTitle(mod.title, mod.title_ar)}
                </SelectItem>
              {/each}
            </SelectContent>
          </Select>
        {/snippet}
      </FormField>
    {/if}

    <BilingualNameFields
      arId="lesson_title_ar"
      enId="lesson_title_en"
      arLabel={m.learning_lesson_title_ar()}
      enLabel={m.learning_lesson_title_en()}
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

    <FormField id="lesson_type" label={m.learning_lesson_type_label()}>
      {#snippet children()}
        <Select
          type="single"
          value={form.values.lesson_type}
          onValueChange={(v) => form.setField("lesson_type", v as LessonType)}
        >
          <SelectTrigger class="w-full">
            <span>{lessonTypeLabel(form.values.lesson_type)}</span>
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="article">{m.learning_lesson_type_article()}</SelectItem>
            <SelectItem value="video">{m.learning_lesson_type_video()}</SelectItem>
            <SelectItem value="scorm">{m.learning_lesson_type_scorm()}</SelectItem>
            <SelectItem value="h5p">{m.learning_lesson_type_h5p()}</SelectItem>
            <SelectItem value="quiz">{m.learning_lesson_type_quiz()}</SelectItem>
          </SelectContent>
        </Select>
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
      disabled={form.isSubmitting || createLesson.isPending}
    >
      {form.isSubmitting || createLesson.isPending
        ? m.common_state_saving()
        : m.common_action_save()}
    </Button>
  </div>
</form>
