<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { Card, CardHeader, CardTitle, CardContent } from "@orbis/ui/card";
import { Badge } from "@orbis/ui/badge";
import type { Snippet } from "svelte";

let {
  title,
  description: _description = "",
  badge = undefined,
  isComplete = false,
  children,
}: {
  title: string;
  description?: string;
  badge?: string;
  isComplete?: boolean;
  children: Snippet;
} = $props();
</script>

<Card>
  <CardHeader class="gap-0 border-b border-border/60 px-4 py-3.5 sm:px-6">
    <div class="flex items-center justify-between gap-4">
      <div class="min-w-0">
        <CardTitle class="text-sm font-semibold tracking-tight text-foreground sm:text-base">
          {title}
        </CardTitle>
        {#if isComplete}
          <span class="sr-only">{m.onboarding_step8_status_ready()}</span>
        {/if}
      </div>

      {#if badge}
        <Badge variant="secondary" class="shrink-0 text-xs">
          {badge}
        </Badge>
      {/if}
    </div>
  </CardHeader>
  <CardContent class="space-y-4 p-4 sm:p-6">
    {@render children()}
  </CardContent>
</Card>
