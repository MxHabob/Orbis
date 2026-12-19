<script lang="ts">
import type { LiveSessionDto } from "#lib/api/domains/live";
import { Sheet, SheetContent } from "@orbis/ui/sheet";
import LiveSessionForm from "./live-session-form.svelte";

let {
  open = $bindable(false),
  orgId,
  session = null,
  onSuccess,
}: {
  open: boolean;
  orgId: string;
  session?: LiveSessionDto | null;
  onSuccess: () => void;
} = $props();
</script>

<Sheet bind:open>
  <SheetContent
    contentClass="data-[side=end]:sm:!max-w-xl"
    class="flex flex-col h-full overflow-hidden p-0 gap-0"
  >
    {#key session?.id ?? "new"}
      <LiveSessionForm
        {orgId}
        {session}
        onSuccess={() => {
          open = false;
          onSuccess();
        }}
        onCancel={() => (open = false)}
      />
    {/key}
  </SheetContent>
</Sheet>
