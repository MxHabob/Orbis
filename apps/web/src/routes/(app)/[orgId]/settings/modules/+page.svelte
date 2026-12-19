<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { ModuleEntitlementsManager } from "#lib/features/settings";
</script>

<svelte:head>
  <title>{m.settings_nav_modules()} | Orbis</title>
</svelte:head>

<div class="h-full w-full flex flex-col overflow-hidden bg-background">
  <main class="min-h-0 flex-1 overflow-y-auto p-4 pb-20 sm:p-6 sm:pb-24 scrollbar-hide">
    <div class="mx-auto w-full max-w-7xl space-y-6">
      <header class="space-y-1.5 border-b border-border pb-4">
        <h1 class="text-xl font-semibold tracking-tight text-foreground">
          {m.settings_modules_page_title()}
        </h1>
        <p class="max-w-3xl text-sm text-muted-foreground">
          {m.settings_modules_page_subtitle()}
        </p>
      </header>

      <ModuleEntitlementsManager />
    </div>
  </main>
</div>
