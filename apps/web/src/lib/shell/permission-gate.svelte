<!--
@component PermissionGate
Protects route layouts and sections based on `effectiveContext` permissions.
Prevents unauthorized child components from mounting and firing API queries.
-->
<script lang="ts">
import { goto } from "$app/navigation";
import { page } from "$app/state";
import * as m from "$lib/paraglide/messages";
import { localizeHref } from "$lib/paraglide/runtime";
import { effectiveContext } from "$lib/stores";
import { Button } from "@orbis/ui/button";
import { Lock } from "@orbis/icons";
import type { Snippet } from "svelte";

let {
  anyOf = [],
  allOf = [],
  children,
}: {
  anyOf?: readonly string[];
  allOf?: readonly string[];
  children: Snippet;
} = $props();

const orgId = $derived(
  page.params.orgId || effectiveContext.currentOrgId || "",
);

const allowed = $derived.by(() => {
  if (!effectiveContext.permissionsLoaded) return false;
  if (anyOf.length > 0 && !effectiveContext.hasAnyPermission(...anyOf)) {
    return false;
  }
  if (allOf.length > 0 && !effectiveContext.hasAllPermissions(...allOf)) {
    return false;
  }
  return true;
});
</script>

{#if allowed}
  {@render children()}
{:else if effectiveContext.permissionsLoaded}
  <div class="flex h-full w-full items-center justify-center bg-background p-6">
    <div class="flex max-w-md flex-col items-center gap-3 rounded-lg border border-border bg-card p-6 text-center shadow-sm">
      <div class="flex h-10 w-10 items-center justify-center rounded-full bg-muted text-muted-foreground">
        <Lock size={18} />
      </div>
      <h2 class="text-base font-semibold text-foreground">
        {m.permission_gate_denied_title()}
      </h2>
      <p class="text-xs leading-relaxed text-muted-foreground">
        {m.permission_gate_denied_desc()}
      </p>
      {#if orgId}
        <Button
          variant="outline"
          size="sm"
          class="mt-1 text-xs cursor-pointer"
          onclick={() => goto(localizeHref(`/${orgId}`))}
        >
          {m.permission_gate_back_home()}
        </Button>
      {/if}
    </div>
  </div>
{/if}
