<script lang="ts">
import type { Pathname } from "$app/types";
import { resolve } from "$app/paths";
import { page } from "$app/state";
import {
  locales,
  localizeHref,
  getLocale,
  getTextDirection,
} from "$lib/paraglide/runtime";
import { appearanceStore } from "$lib/stores/appearance.svelte";
import { themeStore } from "$lib/stores/theme.svelte";
import { isDesktopApp } from "$lib/api/runtime";
import { onMount } from "svelte";
import { QueryClientProvider } from "@tanstack/svelte-query";
import { queryClient } from "$lib/api/query-client";
import "./layout.css";
import favicon from "$lib/assets/favicon.svg";
import { Toaster } from "@orbis/ui";
import { localeState } from "$lib/core/i18n/locale-state.svelte";
import { languagePackStore } from "$lib/core/i18n/packs.svelte";

let { children } = $props();

// Keep document metadata in sync before the next DOM update after locale changes.
$effect.pre(() => {
  localeState.revision;
  const activeCode = languagePackStore.activeCode;
  const currentLocale =
    activeCode === "ar" || activeCode === "en" ? activeCode : getLocale();
  const dir =
    activeCode === languagePackStore.activeManifest.code
      ? languagePackStore.activeManifest.dir
      : getTextDirection(currentLocale);
  if (typeof document !== "undefined") {
    document.documentElement.dir = dir;
    document.documentElement.lang = activeCode || currentLocale;
  }
});

onMount(() => themeStore.watchSystem());

// Add desktop class to html element for Tauri shell styling and suppress browser context menu
onMount(() => {
  void languagePackStore.init();
  if (!isDesktopApp) return;

  document.documentElement.classList.add("desktop");

  const handleContextMenu = (event: MouseEvent) => {
    const target = event.target as HTMLElement | null;
    if (target?.closest("input, textarea, select, [contenteditable='true']")) {
      return;
    }
    event.preventDefault();
  };

  document.addEventListener("contextmenu", handleContextMenu, true);
  return () => {
    document.removeEventListener("contextmenu", handleContextMenu, true);
  };
});
</script>

<svelte:head>
	<link rel="icon" href={favicon} />
	<title>Orbis</title>
</svelte:head>

<QueryClientProvider client={queryClient}>
	{@render children()}
</QueryClientProvider>

<Toaster position={appearanceStore.toastPosition} />

<!-- Hidden locale links for paraglide -->
<div style="display:none">
	{#each locales as locale (locale)}
		<a href={resolve(localizeHref(page.url.pathname, { locale }) as Pathname)}>{locale}</a>
	{/each}
</div>
