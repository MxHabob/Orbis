<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { Button } from "@orbis/ui/button";
import SettingsFormSkeleton from "$lib/shared/skeletons/settings-form-skeleton.svelte";
import { createOrgSettingsQuery } from "./queries";
import AuthenticationSettingsCard from "./components/authentication-settings-card.svelte";

let { orgId }: { orgId: string } = $props();

const settingsQuery = createOrgSettingsQuery(() => orgId);
</script>

<div class="h-full w-full flex flex-col overflow-hidden bg-background">
  <main class="min-h-0 flex-1 overflow-y-auto p-4 pb-20 sm:p-6 sm:pb-24 scrollbar-hide">
    <div class="mx-auto w-full max-w-7xl">
      {#if settingsQuery.isLoading}
        <SettingsFormSkeleton />
      {:else if settingsQuery.error}
        <div class="rounded-xl border border-destructive/30 bg-card p-6 text-center">
          <p class="text-sm font-semibold text-destructive">
            {m.settings_ui_auth_load_error()}
          </p>
          <p class="mt-1 text-xs text-muted-foreground">
            {settingsQuery.error.message}
          </p>
          <Button
            type="button"
            variant="outline"
            size="sm"
            class="mt-4 h-8 text-xs"
            onclick={() => settingsQuery.refetch()}
          >
            {m.common_retry()}
          </Button>
        </div>
      {:else if settingsQuery.data}
        {#key settingsQuery.data}
          <AuthenticationSettingsCard {orgId} settings={settingsQuery.data} />
        {/key}
      {/if}
    </div>
  </main>
</div>
