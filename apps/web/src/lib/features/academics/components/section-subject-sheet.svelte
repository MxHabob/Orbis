<!--
  @component SectionSubjectSheet
  Side panel for creating or editing a class-subject-teacher assignment.
-->
<script lang="ts">
import * as Sheet from "@orbis/ui/sheet";
import SectionSubjectForm from "$lib/features/academics/components/section-subject-form.svelte";
import type { SectionSubjectDto } from "$lib/api";

let {
  open = $bindable(false),
  orgId,
  sectionId = "",
  periodId = "",
  editData,
  onSuccess,
}: {
  open?: boolean;
  orgId: string;
  sectionId?: string;
  periodId?: string;
  editData?: SectionSubjectDto | null;
  onSuccess?: () => void;
} = $props();

function handleSuccess() {
  open = false;
  onSuccess?.();
}
</script>

<Sheet.Root bind:open>
  <Sheet.Content
    side="end"
    contentClass="data-[side=end]:sm:!max-w-xl"
    class="flex h-full w-full flex-col gap-0 overflow-hidden p-0"
  >
    {#key `${editData?.id ?? "new"}-${sectionId}-${periodId}`}
      <SectionSubjectForm
        {orgId}
        {sectionId}
        fixedPeriodId={periodId}
        {editData}
        onSuccess={handleSuccess}
        onCancel={() => (open = false)}
      />
    {/key}
  </Sheet.Content>
</Sheet.Root>
