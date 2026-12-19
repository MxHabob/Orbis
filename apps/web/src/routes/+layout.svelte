<script lang="ts">
import { page } from "$app/state";
import {
  locales,
  localizeHref,
  getLocale,
  getTextDirection,
} from "#lib/paraglide/runtime";
import { appearanceStore } from "#lib/stores/appearance.svelte";
import { themeStore } from "#lib/stores/theme.svelte";
import { api } from "#lib/api/client";
import { isDesktopApp } from "#lib/api/runtime";
import { onMount } from "svelte";
import { QueryClientProvider } from "@tanstack/svelte-query";
import { queryClient } from "#lib/api/query-client";
import "./layout.css";
import favicon from "#lib/assets/favicon.svg";
import { Toaster, toastStore } from "@orbis/ui";
import GlobalConfirmDialog from "#lib/shell/global-confirm-dialog.svelte";
import { a11yAnnouncer } from "#lib/core/a11y/announcer.svelte";
import { soundEngine } from "#lib/core/sound/sound-engine.svelte";
import { localeState } from "#lib/core/i18n/locale-state.svelte";
import { languagePackStore } from "#lib/core/i18n/packs.svelte";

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

onMount(() => {
  toastStore.setOnToastListener((item) => {
    soundEngine.playForToast(item.variant);
  });
  const handleOnline = () => {
    void api.licenseOnlinePing().catch(() => {});
  };
  window.addEventListener("online", handleOnline);
  const stopTheme = themeStore.watchSystem();
  return () => {
    window.removeEventListener("online", handleOnline);
    stopTheme();
  };
});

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
<GlobalConfirmDialog />

<!-- WCAG 2.2 Global Status Message Regions (4.1.3) -->
<div class="sr-only" role="status" aria-live="polite" aria-atomic="true">
	{a11yAnnouncer.politeMessage}
</div>
<div class="sr-only" role="alert" aria-live="assertive" aria-atomic="true">
	{a11yAnnouncer.assertiveMessage}
</div>

<!-- Hidden locale links for paraglide -->
<div style="display:none">
	{#each locales as locale (locale)}
		<a href={localizeHref(page.url.pathname || "/", { locale })}>{locale}</a>
	{/each}
</div>
