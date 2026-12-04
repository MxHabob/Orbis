<!--
@component OrgUnitSheet
A slide-over Sheet component for creating or editing an organizational unit.
Uses the shared @orbis/ui/sheet component.
-->
<script lang="ts">
import { Sheet, SheetContent } from "@orbis/ui/sheet";
import type { OrgUnitDto } from "$lib/api";
import OrgUnitForm from "./org-unit-form.svelte";

let {
  open = $bindable(false),
  orgId,
  unit = null,
  defaultParentId = "",
  rootBranch = false,
  onSuccess,
}: {
  open: boolean;
  orgId: string;
  unit?: OrgUnitDto | null;
  defaultParentId?: string;
  rootBranch?: boolean;
  onSuccess: (unit: OrgUnitDto) => void;
} = $props();
</script>

<Sheet bind:open>
  <SheetContent
    contentClass="data-[side=end]:sm:!max-w-xl"
    class="flex flex-col h-full overflow-hidden p-0 gap-0"
  >
    {#if open}
    <OrgUnitForm
      {orgId}
      {unit}
      {defaultParentId}
      {rootBranch}
      onSuccess={(saved) => {
        open = false;
        onSuccess(saved);
      }}
      onCancel={() => open = false}
    />
    {/if}
  </SheetContent>
</Sheet>
