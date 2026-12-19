<script lang="ts">
import { page } from "$app/state";
import * as m from "#lib/paraglide/messages";
import { deLocalizeUrl } from "#lib/paraglide/runtime";
import { tabsStore, type OpenTab } from "#lib/stores";
import { Check, EllipsisHorizontal, Plus, XMark } from "@orbis/icons";
import { Button } from "@orbis/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuPortal,
  DropdownMenuTrigger,
} from "@orbis/ui/dropdown-menu";
import { onMount, tick, untrack } from "svelte";
import { cubicOut } from "svelte/easing";
import { crossfade } from "svelte/transition";
import { getRouteTitle } from "./route-titles";

const [send, receive] = crossfade({
  duration: 220,
  easing: cubicOut,
});

let {
  orgId,
}: {
  orgId: string;
} = $props();

let tabStripEl = $state<HTMLDivElement | null>(null);
let draggingTabId = $state<string | null>(null);
let hasOverflow = $state(false);
let suppressClick = false;

const currentPath = $derived(deLocalizeUrl(page.url.href).pathname);
const currentTabTitle = $derived(
  orgId
    ? getRouteTitle({
        pathname: currentPath,
        orgId,
        studentId: page.params.studentId,
      })
    : "Orbis",
);

function updateOverflow() {
  if (!tabStripEl) {
    hasOverflow = false;
    return;
  }
  hasOverflow = tabStripEl.scrollWidth > tabStripEl.clientWidth + 2;
}

function canCloseTab(tab: OpenTab): boolean {
  return tabsStore.tabs.length > 1 || tab.path !== `/${orgId}`;
}

$effect(() => {
  if (!orgId) return;
  const path = currentPath;
  const title = currentTabTitle;
  untrack(() => tabsStore.syncRoute(orgId, path, title));
});

$effect(() => {
  const count = tabsStore.tabs.length;
  const activeId = tabsStore.activeTabId;
  void count;

  tick().then(() => {
    if (activeId && tabStripEl) {
      const activeEl = tabStripEl.querySelector<HTMLElement>(
        `[data-tab-id="${CSS.escape(activeId)}"]`,
      );
      activeEl?.scrollIntoView({
        block: "nearest",
        inline: "nearest",
        behavior: "smooth",
      });
    }
    updateOverflow();
  });
});

function handleKeydown(e: KeyboardEvent) {
  if (!orgId) return;
  const mod = e.ctrlKey || e.metaKey;
  if (!mod) return;

  const key = e.key.toLowerCase();
  if (key === "t" && e.shiftKey) {
    e.preventDefault();
    tabsStore.reopenLastClosed(orgId);
  } else if (key === "t" && !e.shiftKey) {
    e.preventDefault();
    tabsStore.openNewTab(orgId, `/${orgId}`, m.common_nav_overview());
  } else if (key === "w" && !e.shiftKey) {
    e.preventDefault();
    if (tabsStore.activeTabId) {
      tabsStore.closeTab(orgId, tabsStore.activeTabId);
    }
  }
}

function handleLinkClickIntent(e: MouseEvent) {
  const anchor = (e.target as HTMLElement | null)?.closest(
    "a[href]",
  ) as HTMLAnchorElement | null;
  if (!anchor) return;
  if (e.ctrlKey || e.metaKey || e.button === 1) {
    tabsStore.markNextNavigationAsNewTab();
  }
}

function handleWheel(e: WheelEvent) {
  if (!tabStripEl || !hasOverflow) return;
  if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) {
    e.preventDefault();
    tabStripEl.scrollLeft += e.deltaY;
  }
}

function startTabDrag(e: PointerEvent, tabId: string) {
  if (e.button !== 0 || tabsStore.tabs.length < 2) return;
  if ((e.target as HTMLElement | null)?.closest("[data-tab-close]")) return;

  const startX = e.clientX;
  let active = false;

  const onMove = (moveEvent: PointerEvent) => {
    if (!active) {
      if (Math.abs(moveEvent.clientX - startX) < 6) return;
      active = true;
      draggingTabId = tabId;
    }

    if (!tabStripEl) return;
    const nodes = tabStripEl.querySelectorAll<HTMLElement>("[data-tab-id]");
    let targetId: string | null = null;

    for (const node of nodes) {
      const rect = node.getBoundingClientRect();
      if (moveEvent.clientX >= rect.left && moveEvent.clientX <= rect.right) {
        targetId = node.dataset.tabId ?? null;
        break;
      }
    }

    if (targetId && targetId !== tabId) {
      tabsStore.moveTab(orgId, tabId, targetId);
    }
  };

  const onEnd = () => {
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", onEnd);
    window.removeEventListener("pointercancel", onEnd);

    if (active) {
      suppressClick = true;
      requestAnimationFrame(() => {
        suppressClick = false;
      });
    }
    draggingTabId = null;
  };

  window.addEventListener("pointermove", onMove);
  window.addEventListener("pointerup", onEnd);
  window.addEventListener("pointercancel", onEnd);
}

function handleTabKeydown(e: KeyboardEvent, tabId: string) {
  if (e.key === "Enter" || e.key === " ") {
    e.preventDefault();
    tabsStore.activateTab(orgId, tabId);
    return;
  }

  if (e.altKey && (e.key === "ArrowLeft" || e.key === "ArrowRight")) {
    e.preventDefault();
    const isRtl =
      tabStripEl !== null && getComputedStyle(tabStripEl).direction === "rtl";
    const step = e.key === "ArrowLeft" ? (isRtl ? 1 : -1) : isRtl ? -1 : 1;
    const idx = tabsStore.tabs.findIndex((t) => t.id === tabId);
    const target = tabsStore.tabs[idx + step];
    if (target) {
      tabsStore.moveTab(orgId, tabId, target.id);
    }
  }
}

onMount(() => {
  window.addEventListener("click", handleLinkClickIntent, true);
  window.addEventListener("auxclick", handleLinkClickIntent, true);

  let resizeObserver: ResizeObserver | null = null;
  if (tabStripEl && typeof ResizeObserver !== "undefined") {
    resizeObserver = new ResizeObserver(() => {
      updateOverflow();
    });
    resizeObserver.observe(tabStripEl);
  }
  updateOverflow();

  return () => {
    window.removeEventListener("click", handleLinkClickIntent, true);
    window.removeEventListener("auxclick", handleLinkClickIntent, true);
    resizeObserver?.disconnect();
  };
});
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="flex items-center h-full min-w-0 flex-1">
  <!-- Tab Strip: px-2 gives 8px room for connected bottom curves -->
  <div
    bind:this={tabStripEl}
    role="tablist"
    onwheel={handleWheel}
    class="flex items-end h-full min-w-0 overflow-x-auto scrollbar-hide px-2 gap-1"
  >
    {#each tabsStore.tabs as tab (tab.id)}
      {@const active = tab.id === tabsStore.activeTabId}
      {@const isDragging = draggingTabId === tab.id}
      {@const closable = canCloseTab(tab)}
      <div
        data-tab-id={tab.id}
        role="tab"
        tabindex="0"
        aria-selected={active}
        title={tab.title}
        onpointerdown={(e) => startTabDrag(e, tab.id)}
        onclick={() => {
          if (suppressClick) return;
          tabsStore.activateTab(orgId, tab.id);
        }}
        onauxclick={(e) => {
          if (e.button === 1 && closable) {
            e.preventDefault();
            tabsStore.closeTab(orgId, tab.id);
          }
        }}
        onkeydown={(e) => handleTabKeydown(e, tab.id)}
        class="group relative flex items-center justify-between gap-2 h-[34px] self-end pb-1.5 shrink-0 max-w-[220px] px-3 select-none transition-colors duration-150 {isDragging
          ? 'z-20 cursor-grabbing rounded-t-lg bg-background text-foreground ring-1 ring-primary/40'
          : active
            ? 'z-10 cursor-pointer text-foreground'
            : 'cursor-pointer text-muted-foreground hover:text-foreground'}"
      >
        <!-- Inactive hover pill (aligned to 28px titlebar button height) -->
        {#if !active && !isDragging}
          <span
            aria-hidden="true"
            class="pointer-events-none absolute inset-x-0 top-0 h-7 rounded-md transition-colors duration-150 group-hover:bg-background/50"
          ></span>
        {/if}

        <!-- Sliding Active Tab Surface + Connected Concave Bottom Corners -->
        {#if active && !isDragging}
          <div
            aria-hidden="true"
            in:receive={{ key: "active-tab-surface" }}
            out:send={{ key: "active-tab-surface" }}
            class="pointer-events-none absolute inset-0 rounded-t-lg bg-background"
          >
            <svg
              viewBox="0 0 8 8"
              class="absolute bottom-0 -start-2 size-2 text-background rtl:-scale-x-100"
            >
              <path d="M8 0v8H0a8 8 0 0 0 8-8Z" fill="currentColor" />
            </svg>
            <svg
              viewBox="0 0 8 8"
              class="absolute bottom-0 -end-2 size-2 text-background rtl:-scale-x-100"
            >
              <path d="M0 0v8h8a8 8 0 0 1-8-8Z" fill="currentColor" />
            </svg>
          </div>
        {/if}

        <div class="relative z-10 flex items-center gap-1.5 min-w-0 flex-1">
          <span
            class="size-1.5 rounded-full shrink-0 transition-colors duration-150 {tab.dirty
              ? 'bg-warning'
              : active
                ? 'bg-primary'
                : 'bg-transparent'}"
          ></span>
          <span class="truncate text-[0.8125rem] font-medium leading-normal">
            {tab.title}
          </span>
        </div>

        {#if closable}
          <button
            type="button"
            data-tab-close
            onclick={(e) => {
              e.stopPropagation();
              tabsStore.closeTab(orgId, tab.id);
            }}
            class="relative z-10 size-4 rounded-full flex items-center justify-center text-muted-foreground/70 hover:bg-foreground/10 hover:text-foreground transition-opacity duration-150 shrink-0 {active
              ? 'opacity-65 hover:opacity-100'
              : 'opacity-0 group-hover:opacity-100 group-focus-within:opacity-100'}"
            aria-label={m.titlebar_menu_close_tab()}
            title={m.titlebar_menu_close_tab()}
          >
            <XMark size={10} />
          </button>
        {/if}
      </div>
    {/each}
  </div>

  <!-- Pinned Actions (aligned on the exact same 20px centerline as titlebar icons) -->
  <div class="flex items-center gap-1 h-full shrink-0">
    <Button
      variant="ghost"
      size="icon-sm"
      onclick={() =>
        tabsStore.openNewTab(orgId, `/${orgId}`, m.common_nav_overview())}
      class="size-7 text-muted-foreground hover:text-foreground shrink-0"
      title={m.titlebar_menu_new_tab()}
      aria-label={m.titlebar_menu_new_tab()}
    >
      <Plus size={14} />
    </Button>

    {#if hasOverflow}
      <DropdownMenu>
        <DropdownMenuTrigger>
          {#snippet child({ props }: { props: any })}
            <Button
              {...props}
              variant="ghost"
              size="icon-sm"
              class="size-7 text-muted-foreground hover:text-foreground shrink-0"
              title={m.ui_copy_more_options_2179e961()}
              aria-label={m.ui_copy_more_options_2179e961()}
            >
              <EllipsisHorizontal size={15} />
            </Button>
          {/snippet}
        </DropdownMenuTrigger>
        <DropdownMenuPortal>
          <DropdownMenuContent
            align="end"
            sideOffset={6}
            class="w-60 [--orbis-overlay-max-height:18rem] overflow-y-auto p-1 z-50 select-none"
          >
            {#each tabsStore.tabs as tab (tab.id)}
              {@const active = tab.id === tabsStore.activeTabId}
              {@const closable = canCloseTab(tab)}
              <DropdownMenuItem
                class="group/item flex items-center justify-between gap-2 px-2 py-1.5 rounded-sm text-xs cursor-pointer {active
                  ? 'bg-accent text-accent-foreground font-medium'
                  : 'text-foreground'}"
                onclick={() => tabsStore.activateTab(orgId, tab.id)}
              >
                <div class="flex items-center gap-2 min-w-0 flex-1">
                  <span
                    class="size-1.5 rounded-full shrink-0 {tab.dirty
                      ? 'bg-warning'
                      : active
                        ? 'bg-primary'
                        : 'bg-muted-foreground/35'}"
                  ></span>
                  <span class="truncate">{tab.title}</span>
                </div>

                <div class="flex items-center gap-1 shrink-0">
                  {#if active}
                    <Check size={13} class="text-primary shrink-0" />
                  {/if}
                  {#if closable}
                    <button
                      type="button"
                      onclick={(e) => {
                        e.stopPropagation();
                        tabsStore.closeTab(orgId, tab.id);
                      }}
                      class="size-5 rounded-full flex items-center justify-center text-muted-foreground/70 hover:bg-foreground/10 hover:text-foreground opacity-0 group-hover/item:opacity-100 transition-opacity"
                      aria-label={m.titlebar_menu_close_tab()}
                      title={m.titlebar_menu_close_tab()}
                    >
                      <XMark size={11} />
                    </button>
                  {/if}
                </div>
              </DropdownMenuItem>
            {/each}
          </DropdownMenuContent>
        </DropdownMenuPortal>
      </DropdownMenu>
    {/if}
  </div>

  <!-- Drag Spacer -->
  <div class="flex-1 h-full min-w-4" data-tauri-drag-region></div>
</div>
