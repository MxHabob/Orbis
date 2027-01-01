<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { Button } from "@orbis/ui/button";
import { Card, CardContent } from "@orbis/ui/card";
import { Check } from "@orbis/icons";
import type { MinistrySyncState } from "../ministry-sync-state.svelte";

let { syncState }: { syncState: MinistrySyncState } = $props();
</script>

<Card>
  <CardContent class="flex flex-col items-center justify-center gap-4 p-8 text-center">
    <div class="flex size-12 items-center justify-center rounded-full bg-success/15 text-success">
      <Check size={24} />
    </div>
    <h2 class="text-base font-semibold text-foreground">
      {m.ministry_sync_step_complete()}
    </h2>
    <Button
      type="button"
      variant="outline"
      size="sm"
      onclick={() => syncState.resetToSetup()}
    >
      {m.ministry_sync_new_sync()}
    </Button>
  </CardContent>
</Card>
