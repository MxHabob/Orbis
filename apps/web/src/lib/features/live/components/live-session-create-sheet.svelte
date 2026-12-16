<script lang="ts">
import { Sheet, SheetContent } from "@orbis/ui/sheet";
import LiveSessionForm from "./live-session-form.svelte";

let {
  open = $bindable(false),
  orgId,
  onSuccess,
}: {
  open: boolean;
  orgId: string;
  onSuccess: () => void;
} = $props();
</script>

<Sheet bind:open>
  <SheetContent
    contentClass="data-[side=end]:sm:!max-w-xl"
    class="flex flex-col h-full overflow-hidden p-0 gap-0"
  >
    <LiveSessionForm
      {orgId}
      onSuccess={() => {
        open = false;
        onSuccess();
      }}
      onCancel={() => (open = false)}
    />
  </SheetContent>
</Sheet>
