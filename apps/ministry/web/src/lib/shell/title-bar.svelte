<script lang="ts">
import { page } from "$app/state";
import { goto } from "$app/navigation";
import { localizeHref } from "#lib/paraglide/runtime";
import * as m from "#lib/paraglide/messages";
import { isDark, toggleTheme } from "#lib/theme/index.svelte";
import { authStore } from "#lib/stores/auth.svelte";
import { uiStore } from "#lib/stores/ui.svelte";
import {
  ChevronLeft,
  ChevronRight,
  Maximize,
  Minus,
  Moon,
  Refresh,
  Restore,
  Search,
  Sidebar,
  Sun,
  XMark,
} from "@orbis/icons";
import { Button } from "@orbis/ui/button";
import { Kbd } from "@orbis/ui/kbd";
import { onMount } from "svelte";
import TitleBarMenu from "./title-bar-menu.svelte";

let appWindow = $state<any>(null);
let isMaximized = $state(false);
let isMac = $state(false);
let isOnline = $state(true);

onMount(() => {
  isOnline = navigator.onLine;
  const setOnline = () => {
    isOnline = true;
  };
  const setOffline = () => {
    isOnline = false;
  };

  window.addEventListener("online", setOnline);
  window.addEventListener("offline", setOffline);
  isMac = navigator.userAgent.toLowerCase().includes("mac");

  let unlistenResize: (() => void) | undefined;
  let isMounted = true;

  if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
    (async () => {
      try {
        const { getCurrentWindow } = await import("@tauri-apps/api/window");
        const win = getCurrentWindow();
        appWindow = win;
        isMaximized = await win.isMaximized();
        const unlisten = await win.onResized(async () => {
          isMaximized = await win.isMaximized();
        });
        if (!isMounted) {
          unlisten();
        } else {
          unlistenResize = unlisten;
        }
      } catch (err) {
        console.warn("Failed to initialize Tauri window in TitleBar:", err);
      }
    })();
  }

  return () => {
    isMounted = false;
    window.removeEventListener("online", setOnline);
    window.removeEventListener("offline", setOffline);
    unlistenResize?.();
  };
});
</script>

<!-- Single-Row Title & Tab Bar (1:1 parity with apps/web TitleBar) -->
<div
  class="h-10 w-full bg-muted/70 dark:bg-card select-none flex items-center justify-between gap-1 ps-2 text-xs z-50 shrink-0 @container/titlebar"
  class:pe-2={isMac || !appWindow}
  data-tauri-drag-region
>
  <!-- Leading Controls: App Logo Menu + Sidebar Toggle + History Nav -->
  <div
    class="flex items-center gap-0.5 shrink-0"
    class:ps-[76px]={isMac}
    data-tauri-drag-region
  >
    <TitleBarMenu
      onCloseApp={appWindow ? () => appWindow.close() : undefined}
    />

    {#if authStore.isAuthenticated}
      <Button
        variant={uiStore.focusMode ? "secondary" : "ghost"}
        size="icon-sm"
        class="size-7 text-muted-foreground hover:text-foreground shrink-0"
        onclick={() => uiStore.toggleFocusMode()}
        title={m.common_titlebar_focus_mode_tooltip()}
        aria-label={m.common_titlebar_focus_mode_tooltip()}
        aria-pressed={!uiStore.focusMode}
      >
        <Sidebar size={15} />
      </Button>

      <div class="hidden sm:flex items-center gap-0.5 shrink-0 ms-0.5">
        <Button
          variant="ghost"
          size="icon-sm"
          class="size-7 text-muted-foreground hover:text-foreground"
          onclick={() => window.history.back()}
          title={m.titlebar_menu_back()}
          aria-label={m.titlebar_menu_back()}
        >
          <ChevronLeft size={14} class="rtl:rotate-180" />
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          class="size-7 text-muted-foreground hover:text-foreground"
          onclick={() => window.history.forward()}
          title={m.titlebar_menu_forward()}
          aria-label={m.titlebar_menu_forward()}
        >
          <ChevronRight size={14} class="rtl:rotate-180" />
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          class="size-7 text-muted-foreground hover:text-foreground"
          onclick={() => window.location.reload()}
          title={m.titlebar_menu_reload()}
          aria-label={m.titlebar_menu_reload()}
        >
          <Refresh size={14} />
        </Button>
      </div>
    {/if}
  </div>

  <!-- Drag Spacer (matches apps/web TitleBar) -->
  <div class="flex-1 h-full min-w-0" data-tauri-drag-region></div>

  <!-- Trailing: Global Utility Actions + Flush Windows Caption Controls -->
  <div class="flex items-center h-full shrink-0" data-tauri-drag-region>
    <div class="flex items-center gap-1 px-1.5" data-tauri-drag-region>
      {#if !isOnline}
        <span
          class="px-2 py-0.5 rounded-full bg-warning/15 text-warning text-[11px] font-medium"
        >
          {m.ministry_status_offline()}
        </span>
      {/if}

      {#if authStore.isAuthenticated}
        <Button
          variant="outline"
          size="sm"
          onclick={() => goto(localizeHref("/search"))}
          class="h-7 px-2 gap-1.5 bg-background/80 border-border/60 text-muted-foreground hover:text-foreground hover:bg-background shrink-0"
          title={m.common_header_search_title()}
          aria-label={m.shared_ui_search()}
        >
          <Search size={13} />
          <span class="hidden @min-[64rem]/titlebar:inline text-xs">
            {m.common_header_search()}
          </span>
          <Kbd class="hidden @min-[76rem]/titlebar:inline-flex">
            {m.common_header_search_shortcut()}
          </Kbd>
        </Button>
      {/if}

      <Button
        variant="ghost"
        size="icon-sm"
        class="size-7 text-muted-foreground hover:text-foreground"
        onclick={toggleTheme}
        title={m.common_titlebar_theme_toggle()}
        aria-label={m.common_titlebar_theme_toggle()}
      >
        {#if isDark()}
          <Sun size={15} />
        {:else}
          <Moon size={15} />
        {/if}
      </Button>
    </div>

    <!-- Flush Windows/Linux Caption Controls (Min, Max, Close) -->
    {#if !isMac && appWindow}
      <div class="flex items-center h-full border-s border-border/40">
        <Button
          variant="ghost"
          size="icon-sm"
          onclick={() => appWindow.minimize()}
          class="h-full w-11 rounded-none text-muted-foreground hover:bg-accent hover:text-foreground"
          title={m.common_titlebar_minimize()}
          aria-label={m.shared_ui_minimize()}
        >
          <Minus size={13} class="stroke-[1.75]" />
        </Button>

        <Button
          variant="ghost"
          size="icon-sm"
          onclick={() => appWindow.toggleMaximize()}
          class="h-full w-11 rounded-none text-muted-foreground hover:bg-accent hover:text-foreground"
          title={isMaximized
            ? m.common_titlebar_restore()
            : m.common_titlebar_maximize()}
          aria-label={m.shared_ui_maximize_restore()}
        >
          {#if isMaximized}
            <Restore size={12} class="stroke-[1.6]" />
          {:else}
            <Maximize size={12} class="stroke-[1.6]" />
          {/if}
        </Button>

        <Button
          variant="ghost"
          size="icon-sm"
          onclick={() => appWindow.close()}
          class="h-full w-11 rounded-none text-muted-foreground hover:bg-destructive hover:text-destructive-foreground"
          title={m.common_titlebar_close()}
          aria-label={m.shared_ui_close_window()}
        >
          <XMark size={13} class="stroke-[1.75]" />
        </Button>
      </div>
    {/if}
  </div>
</div>
