<!--
@component SidebarNav
Vertical sidebar navigation with support for groups, custom actions, active indicators,
and collapsibility.
-->
<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { page } from "$app/state";
import { Button } from "@orbis/ui/button";
import { deLocalizeUrl, localizeHref } from "#lib/paraglide/runtime";
import { Sidebar } from "@orbis/icons";
import type { Snippet } from "svelte";

type NavItem = {
  key?: string;
  path?: string;
  label: string;
  icon?: any;
  badge?: number | string | null;
  onclick?: (e: MouseEvent) => void;
  isActive?: boolean;
};

type NavGroup = {
  title?: string;
  items: NavItem[];
};

let {
  items = [],
  groups,
  basePath = "",
  title,
  headerAction,
}: {
  items?: NavItem[];
  groups?: NavGroup[];
  basePath?: string;
  title?: string;
  headerAction?: Snippet;
} = $props();

function isActive(pathSegment: string): boolean {
  if (!basePath) return false;
  const unlocalizedPathname = decodeURIComponent(
    deLocalizeUrl(page.url.href).pathname,
  );
  if (pathSegment === "") {
    return unlocalizedPathname === basePath;
  }
  return (
    unlocalizedPathname === `${basePath}/${pathSegment}` ||
    unlocalizedPathname.startsWith(`${basePath}/${pathSegment}/`)
  );
}

function collapseSidebar(e: MouseEvent) {
  const target = e.currentTarget as HTMLElement;
  target.dispatchEvent(
    new CustomEvent("collapsesidebar", { bubbles: true, composed: true }),
  );
}

const resolvedGroups = $derived(groups || [{ items }]);
</script>

<div
  class="h-full flex flex-col overflow-y-auto scrollbar-hide select-none"
>
  <!-- Header -->
  <div class="h-14 px-3 flex items-center justify-between border-b border-border/60 shrink-0">
    <div class="flex items-center gap-2 min-w-0">
      <h2 class="text-sm font-semibold  text-foreground truncate">
        {title || "Navigation"}
      </h2>
      {#if headerAction}
        {@render headerAction()}
      {/if}
    </div>
    <Button
      class="h-8 w-8 flex items-center justify-center  cursor-pointer duration-150"
      onclick={collapseSidebar}
      title={m.common_action_collapse()}
    >
      <Sidebar size={18} class="transition-transform duration-200 rtl:rotate-180" />
    </Button>
  </div>

  <!-- Groups and Items -->
  <div class="flex flex-col gap-4 w-full p-3 text-xs">
    {#each resolvedGroups as group, groupIdx (group.title ?? groupIdx)}
      <div class="flex flex-col gap-1 w-full">
        {#if group.title}
          <span class="text-xs font-semibold text-muted-foreground uppercase tracking-wider rtl:tracking-normal px-3.5 py-1 text-start">
            {group.title}
          </span>
        {/if}

        {#each group.items as item, itemIdx (item.key ?? item.path ?? `${item.label}-${itemIdx}`)}
          <Button
            href={item.path !== undefined ? localizeHref(item.path ? `${basePath}/${item.path}` : basePath) : undefined}
            onclick={item.onclick}
            variant="ghost"
            size="lg"
            class="w-full justify-start! px-3.5 rounded-lg text-start transition-colors duration-150 cursor-pointer border
              {item.isActive ?? isActive(item.path ?? '')
              ? 'bg-primary/5 text-primary border-primary/20 font-medium'
              : 'text-foreground hover:bg-accent/50 border-transparent'}"
          >
            <span class="truncate">{item.label}</span>

            {#if item.badge != null}
              <div class="grow"></div>
              <span
                class="shrink-0 text-xs px-1.5 py-0.5 rounded-md tabular-nums bg-muted/80 text-muted-foreground border border-border/40 font-bold"
              >
                {item.badge}
              </span>
            {/if}
          </Button>
        {/each}
      </div>

      {#if groupIdx < resolvedGroups.length - 1}
        <div class="h-px bg-border/60 mx-3.5 my-1"></div>
      {/if}
    {/each}
  </div>
</div>
