<!--
@component ApprovalPoliciesSheet
A slide-over Sheet container for ApprovalPoliciesForm.
-->
<script lang="ts">
import { Sheet, SheetContent } from "@orbis/ui/sheet";
import ApprovalPoliciesForm from "./approval-policies-form.svelte";

let {
  open = $bindable(false),
  orgId,
}: {
  open?: boolean;
  orgId: string;
} = $props();
</script>

<Sheet bind:open>
  <SheetContent
    contentClass="data-[side=end]:sm:!max-w-xl"
    class="flex flex-col h-full overflow-hidden p-0 gap-0"
  >
    {#if open}
      <ApprovalPoliciesForm
        {orgId}
        onSuccess={() => (open = false)}
        onCancel={() => (open = false)}
      />
    {/if}
  </SheetContent>
</Sheet>
