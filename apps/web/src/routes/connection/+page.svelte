<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { ConnectionSetup } from "$lib/features/auth";
import { isDesktopApp } from "$lib/api";
import TitleBar from "$lib/shell/title-bar.svelte";
import { localeState } from "$lib/core/i18n";
import { onMount } from "svelte";

let showTitleBar = $state(isDesktopApp);

onMount(async () => {
  if (!isDesktopApp) return;
  try {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    const win = getCurrentWindow();
    if (win.label === "orbis-connection") {
      showTitleBar = false;
    }
  } catch {
    // Fallback to showing title bar on desktop main window
  }
});
</script>

<svelte:head>
  <title>{m.setup_connection_page_title()}</title>
</svelte:head>

<div class="flex flex-col h-dvh w-dvw min-h-0 min-w-0 overflow-hidden bg-background">
  {#if showTitleBar}
    {#key localeState.revision}
      <TitleBar />
    {/key}
  {/if}
  <div class="flex-1 flex flex-col min-h-0 overflow-hidden relative">
    <ConnectionSetup />
  </div>
</div>
