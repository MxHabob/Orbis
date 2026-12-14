<!-- @component Organization module entitlements manager (Core vs optional modules). -->
<script lang="ts">
import { onMount } from "svelte";
import * as m from "$lib/paraglide/messages";
import { Badge } from "@orbis/ui/badge";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
import { Switch } from "@orbis/ui/switch";
import { toast } from "@orbis/ui";
import { entitlementsStore } from "$lib/stores";
import type { OrbisModuleId } from "@orbis/sdk";

let togglingModule = $state<string | null>(null);

const compiledModules = $derived(
  entitlementsStore.entitlements?.compiled_modules ?? [],
);

onMount(() => {
  if (!entitlementsStore.hasLoaded) {
    void entitlementsStore.load();
  }
});

async function handleToggle(moduleId: string, nextEnabled: boolean) {
  togglingModule = moduleId;
  try {
    await entitlementsStore.setModuleEnabled(
      moduleId as OrbisModuleId,
      nextEnabled,
    );
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  } finally {
    togglingModule = null;
  }
}
</script>

<Card>
  <CardHeader>
    <CardTitle>{m.learning_entitlements_title()}</CardTitle>
  </CardHeader>
  <CardContent class="space-y-3">
    {#if entitlementsStore.isLoading && !entitlementsStore.hasLoaded}
      <p class="text-sm text-muted-foreground">{m.learning_loading_modules()}</p>
    {:else if compiledModules.length === 0}
      <p class="text-sm text-muted-foreground">{m.learning_no_modules()}</p>
    {:else}
      {#each compiledModules as mod (mod.id)}
        {@const enabled = entitlementsStore.isEnabled(mod.id as OrbisModuleId)}
        <div
          class="flex items-center justify-between gap-4 rounded-md border border-border px-4 py-3"
        >
          <div class="space-y-0.5">
            <div class="flex items-center gap-2">
              <span class="text-sm font-medium">{mod.display_name}</span>
              <Badge variant={mod.mandatory ? "secondary" : "outline"}>
                {mod.mandatory ? m.learning_badge_core() : m.learning_badge_optional()}
              </Badge>
            </div>
            <p class="text-xs text-muted-foreground">{mod.route_prefix}</p>
          </div>
          <Switch
            checked={enabled}
            disabled={mod.mandatory || togglingModule === mod.id}
            onCheckedChange={(checked) => handleToggle(mod.id, checked)}
          />
        </div>
      {/each}
    {/if}
  </CardContent>
</Card>
