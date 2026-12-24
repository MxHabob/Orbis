<script lang="ts">
import * as m from "#lib/paraglide/messages";
import ConnectionSetup from "#lib/features/auth/connection-setup.svelte";
import { getDesktopWindowLabel, isDesktopApp } from "#lib/api/runtime";
import TitleBar from "#lib/shell/title-bar.svelte";
import { localeState } from "#lib/core/i18n";

const showTitleBar =
  isDesktopApp && getDesktopWindowLabel() !== "orbis-connection";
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
