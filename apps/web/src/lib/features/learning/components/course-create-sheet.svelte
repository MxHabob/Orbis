<script lang="ts">
import type { SectionSubjectDto, SubjectDto } from "#lib/api";
import { Sheet, SheetContent } from "@orbis/ui/sheet";
import CourseForm from "./course-form.svelte";

let {
  open = $bindable(false),
  subjects = [],
  sectionSubjects = [],
  initialSubjectId = "",
  initialSectionSubjectId = "",
  onSuccess,
}: {
  open: boolean;
  subjects?: SubjectDto[];
  sectionSubjects?: SectionSubjectDto[];
  initialSubjectId?: string;
  initialSectionSubjectId?: string;
  onSuccess: () => void;
} = $props();
</script>

<Sheet bind:open>
  <SheetContent
    contentClass="data-[side=end]:sm:!max-w-xl"
    class="flex flex-col h-full overflow-hidden p-0 gap-0"
  >
    <CourseForm
      {subjects}
      {sectionSubjects}
      {initialSubjectId}
      {initialSectionSubjectId}
      onSuccess={() => {
        open = false;
        onSuccess();
      }}
      onCancel={() => (open = false)}
    />
  </SheetContent>
</Sheet>
