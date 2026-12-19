<!--
@component SecondaryMenu
Horizontal tab-style navigation bar for detail pages.
Inspired by dashboard's secondary-menu.tsx — unified across Class Detail,
Student Detail, and User Detail.
-->
<script lang="ts">
import { page } from "$app/state";
import { deLocalizeUrl, localizeHref } from "#lib/paraglide/runtime";
import { isStandaloneWindow } from "./window-mode";

type MenuItem = {
  path: string;
  label: string;
  icon?: any;
};

let {
  items,
  basePath,
}: {
  items: MenuItem[];
  basePath: string;
} = $props();

function isActive(itemPath: string): boolean {
  const unlocalizedPathname = decodeURIComponent(
    deLocalizeUrl(page.url.href).pathname,
  ).replace(/\/$/, "");
  const cleanBasePath = basePath.replace(/\/$/, "");
  const fullPath = itemPath ? `${cleanBasePath}/${itemPath}` : cleanBasePath;
  const isEqual = unlocalizedPathname === fullPath;
  if (itemPath === "") {
    return unlocalizedPathname === cleanBasePath;
  }
  return (
    unlocalizedPathname === fullPath ||
    unlocalizedPathname.startsWith(`${fullPath}/`)
  );
}
</script>

{#if !isStandaloneWindow(page.url)}
  <nav
    class="flex items-center gap-3 sm:gap-5 border-b border-border/20 h-10 w-full shrink-0 select-none overflow-x-auto overflow-y-hidden scrollbar-hide px-2"
  >
    {#each items as item (item.path)}
      <a
        href={localizeHref(item.path ? `${basePath}/${item.path}` : basePath)}
        aria-current={isActive(item.path) ? "page" : undefined}
        class="text-xs font-semibold pb-2 border-b-2 transition-colors duration-150
        flex items-center gap-1.5 h-full px-1 cursor-pointer shrink-0
        {isActive(item.path)
        ? 'border-primary text-foreground font-bold'
        : 'border-transparent text-muted-foreground hover:text-foreground'}"
      >
        {#if item.icon}
          <item.icon size={13} />
        {/if}
        <span>{item.label}</span>
      </a>
    {/each}
  </nav>
{/if}
