<script lang="ts">
import { onMount } from "svelte";
import * as m from "$lib/paraglide/messages";
import { Badge } from "@orbis/ui/badge";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
import { api } from "$lib/api";
import type { LmsLtiConfigDto } from "$lib/api/domains/learning";

let ltiConfig = $state<LmsLtiConfigDto | null>(null);

onMount(async () => {
  try {
    ltiConfig = await api.getLearningLtiConfig();
  } catch {
    ltiConfig = null;
  }
});
</script>

<svelte:head>
  <title>{m.learning_standards_title()} | {m.learning_title()}</title>
</svelte:head>

<div class="h-full overflow-y-auto p-6">
  <div class="mx-auto max-w-4xl space-y-6">
    <div>
      <h1 class="text-xl font-semibold">{m.learning_standards_title()}</h1>
      <p class="text-sm text-muted-foreground">
        {m.learning_standards_subtitle()}
      </p>
    </div>

    <Card>
      <CardHeader>
        <CardTitle>{m.learning_lti_title()}</CardTitle>
      </CardHeader>
      <CardContent class="space-y-3 text-sm">
        {#if ltiConfig}
          <div class="flex flex-wrap gap-2">
            <Badge variant="secondary">{ltiConfig.protocol}</Badge>
            {#each ltiConfig.supported_services as svc (svc)}
              <Badge variant="outline">{svc}</Badge>
            {/each}
          </div>
          <p class="text-xs text-muted-foreground">
            <code>{ltiConfig.oidc_auth_path}</code> · <code>{ltiConfig.launch_path}</code>
          </p>
        {:else}
          <p class="text-muted-foreground">{m.learning_loading_lti()}</p>
        {/if}
      </CardContent>
    </Card>
  </div>
</div>
