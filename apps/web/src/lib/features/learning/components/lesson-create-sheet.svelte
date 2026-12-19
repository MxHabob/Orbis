<script lang="ts">
import type { LmsModuleDto } from "#lib/api/domains/learning";
import { Sheet, SheetContent } from "@orbis/ui/sheet";
import LessonForm from "./lesson-form.svelte";

let {
  open = $bindable(false),
  courseId,
  modules = [],
  initialModuleId = "",
  onSuccess,
}: {
  open: boolean;
  courseId: string;
  modules?: LmsModuleDto[];
  initialModuleId?: string;
  onSuccess: () => void;
} = $props();
</script>

<Sheet bind:open>
  <SheetContent
    contentClass="data-[side=end]:sm:!max-w-xl"
    class="flex flex-col h-full overflow-hidden p-0 gap-0"
  >
    {#key initialModuleId || "__lesson__"}
      <LessonForm
        {courseId}
        {modules}
        {initialModuleId}
        onSuccess={() => {
          open = false;
          onSuccess();
        }}
        onCancel={() => (open = false)}
      />
    {/key}
  </SheetContent>
</Sheet>
