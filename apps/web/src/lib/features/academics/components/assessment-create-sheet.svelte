<!--
@component AssessmentCreateSheet
A slide-over Sheet component for creating a new class assessment (exam, quiz, homework).
Uses the shared @orbis/ui/sheet component.
-->
<script lang="ts">
import { Sheet, SheetContent, SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import { AdjustmentsHorizontal } from "@orbis/icons";
import AssessmentForm from "./assessment-form.svelte";
import * as m from "$lib/paraglide/messages";

let {
  open = $bindable(false),
  sectionId,
  subjectId,
  periodId,
  month,
  onSuccess,
}: {
  open: boolean;
  sectionId: string;
  subjectId: string;
  periodId: string;
  month?: number;
  onSuccess: () => void;
} = $props();
</script>

<Sheet bind:open>
	<SheetContent
		contentClass="data-[side=end]:sm:!max-w-xl"
		class="flex flex-col h-full overflow-hidden p-0 gap-0"
	>
		<AssessmentForm 
			{sectionId} 
			{subjectId} 
			{periodId} 
			defaultMonth={month}
			onSuccess={() => {
				open = false;
				onSuccess();
			}} 
			onCancel={() => open = false} 
		/>
	</SheetContent>
</Sheet>
