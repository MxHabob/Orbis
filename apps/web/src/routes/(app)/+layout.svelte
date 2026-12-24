<script lang="ts">
import TitleBar from "#lib/shell/title-bar.svelte";
import {
  ensureDesktopApiClientConfigured,
  isApiClientConfigured,
  isDesktopApp,
} from "#lib/api";
import { getDesktopWindowLabel } from "#lib/api/runtime";
import { localizeHref } from "#lib/paraglide/runtime";
import { uiStore } from "#lib/stores";
import { printState } from "#lib/stores/print.svelte";
import { localeState } from "#lib/core/i18n";
import { onMount } from "svelte";

let { children } = $props();
let clientReady = $state(!isDesktopApp || isApiClientConfigured());

onMount(() => {
  if (!isDesktopApp) return;

  if (!clientReady) {
    void ensureDesktopApiClientConfigured().finally(() => {
      clientReady = true;
    });
  }

  if (getDesktopWindowLabel() !== "main") return;

  let unlisten: (() => void) | undefined;
  let active = true;

  void import("@tauri-apps/api/event")
    .then(({ listen }) =>
      listen("connection-updated", () => {
        window.location.replace(localizeHref("/"));
      }),
    )
    .then((fn) => {
      if (active) {
        unlisten = fn;
      } else {
        fn();
      }
    })
    .catch((err) => {
      console.warn("Failed to subscribe to connection-updated:", err);
    });

  return () => {
    active = false;
    unlisten?.();
  };
});
</script>

<div class="flex flex-col h-dvh w-dvw min-h-0 min-w-0 overflow-hidden bg-background">
	{#if isDesktopApp}
		{#key localeState.revision}
			<TitleBar />
		{/key}
	{/if}
	<div class="flex-1 flex flex-col min-h-0 overflow-hidden relative">
		{#if clientReady}
			{@render children()}
		{/if}
	</div>
</div>

<!-- Lazy-load SearchModal only when opened (saves ~15KB from initial bundle) -->
{#if uiStore.showSearch}
	{#await import("#lib/shell/search-modal.svelte") then { default: SearchModal }}
		<SearchModal />
	{/await}
{/if}

{#if printState.isOpen}
	{#await import("#lib/shared/components/print-dialog.svelte") then { default: PrintDialog }}
		{#key printState.requestId}
		<PrintDialog
			bind:open={printState.isOpen}
			entityType={printState.entityType}
			entityIds={printState.entityIds}
			entityLabels={printState.entityLabels}
			{...printState.options}
		/>
		{/key}
	{/await}
{/if}
