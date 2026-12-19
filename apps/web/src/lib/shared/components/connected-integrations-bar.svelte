<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { l } from "#lib/core/i18n";
import { createIntegrationsQuery } from "#lib/features/ai/queries";
import { getAppById, type AppCategory } from "@orbis/app-store";
import { Badge } from "@orbis/ui/badge";
import { Skeleton } from "@orbis/ui/skeleton";

let {
  orgId,
  category = "all",
  providerIds,
  selectedProvider,
  onSelect,
}: {
  orgId: string;
  category?: AppCategory | "all";
  providerIds?: string[];
  selectedProvider?: string;
  onSelect?: (providerId: string) => void;
} = $props();

const integrationsQuery = createIntegrationsQuery(() => orgId);

const enabledApps = $derived.by(() => {
  const rows = (integrationsQuery.data ?? []).filter((item) => item.is_enabled);
  const result: Array<{
    provider: string;
    name: string;
    name_ar: string;
    logoHtml: string;
  }> = [];

  for (const row of rows) {
    if (providerIds && !providerIds.includes(row.provider_name)) continue;
    const app = getAppById(row.provider_name);
    if (!app) continue;
    if (category !== "all" && app.category !== category) continue;
    result.push({
      provider: row.provider_name,
      name: app.name,
      name_ar: app.name_ar ?? app.name,
      logoHtml: app.logo(),
    });
  }
  return result;
});
</script>

<div class="flex flex-wrap items-center gap-2">
  <span class="text-xs font-medium text-muted-foreground">
    {m.connected_integrations_label()}:
  </span>

  {#if integrationsQuery.isLoading}
    <Skeleton class="h-7 w-28" />
    <Skeleton class="h-7 w-28" />
  {:else if enabledApps.length === 0}
    <span class="text-xs text-muted-foreground">
      {m.connected_integrations_none()}
    </span>
  {:else}
    {#each enabledApps as app (app.provider)}
      {@const isSelected = selectedProvider === app.provider}
      {#if onSelect}
        <button
          type="button"
          onclick={() => onSelect(app.provider)}
          class="inline-flex items-center gap-1.5 rounded-md border px-2.5 py-1 text-xs font-medium transition-colors {isSelected
            ? 'border-primary bg-primary/10 text-primary'
            : 'border-border bg-card text-foreground hover:bg-muted'}"
        >
          <span class="h-4 w-4 shrink-0 overflow-hidden rounded-xs [&>svg]:h-full [&>svg]:w-full">
            {@html app.logoHtml}
          </span>
          <span>{l(app.name_ar, app.name)}</span>
        </button>
      {:else}
        <Badge variant="outline" class="inline-flex items-center gap-1.5 px-2.5 py-1">
          <span class="h-3.5 w-3.5 shrink-0 overflow-hidden rounded-xs [&>svg]:h-full [&>svg]:w-full">
            {@html app.logoHtml}
          </span>
          <span>{l(app.name_ar, app.name)}</span>
        </Badge>
      {/if}
    {/each}
  {/if}
</div>
