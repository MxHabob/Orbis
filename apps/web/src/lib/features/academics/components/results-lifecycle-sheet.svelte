<!--
  @component ResultsLifecycleSheet
  Slide-over Sheet container wrapping ResultsLifecycleForm.
  Uses the shared @orbis/ui/sheet component.
-->
<script lang="ts">
import { Sheet, SheetContent } from "@orbis/ui/sheet";
import ResultsLifecycleForm from "./results-lifecycle-form.svelte";

type SnapshotSummary = {
  state: "draft" | "approved" | "published";
  maxRevision: number;
  count: number;
} | null;

let {
  open = $bindable(false),
  viewMode,
  selectedSectionId,
  selectedPeriodId,
  selectedYearId,
  activeResultType,
  totalStudents,
  snapshotSummary,
  onSuccess,
}: {
  open: boolean;
  viewMode: "period" | "annual";
  selectedSectionId: string;
  selectedPeriodId: string;
  selectedYearId: string;
  activeResultType: string;
  totalStudents: number;
  snapshotSummary: SnapshotSummary;
  onSuccess: (reloadResults: boolean) => Promise<void> | void;
} = $props();
</script>

<Sheet bind:open>
  <SheetContent
    contentClass="data-[side=end]:sm:!max-w-lg"
    class="flex h-full flex-col gap-0 overflow-hidden p-0"
  >
    <ResultsLifecycleForm
      {viewMode}
      {selectedSectionId}
      {selectedPeriodId}
      {selectedYearId}
      {activeResultType}
      {totalStudents}
      {snapshotSummary}
      onSuccess={async (reloadResults) => {
        open = false;
        await onSuccess(reloadResults);
      }}
      onCancel={() => (open = false)}
    />
  </SheetContent>
</Sheet>
