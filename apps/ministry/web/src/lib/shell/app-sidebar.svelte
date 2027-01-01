<!--
@component AppSidebar
Vertical icon-only sidebar navigation mirroring apps/web AppSidebar.
-->
<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import { deLocalizeUrl, localizeHref } from "#lib/paraglide/runtime";
import { officeState } from "#lib/features/ministry/office-state.svelte";
import { downloadsStore } from "#lib/stores/downloads.svelte";
import { authStore } from "#lib/stores/auth.svelte";
import { l } from "#lib/core/i18n";
import { Button } from "@orbis/ui/button";
import {
  Avatar,
  AvatarFallback,
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from "@orbis/ui";
import {
  ApprovalInbox,
  ArrowDownTray,
  BuildingOffice,
  ChartBar,
  ClipboardCheck,
  Grid,
  Search,
  Settings,
  ShieldCheck,
  SignOut,
  Users,
} from "@orbis/icons";

const navItems = $derived([
  {
    href: "/",
    icon: Grid,
    label: m.ministry_nav_dashboard(),
    match: "exact" as const,
    badge: 0,
  },
  {
    href: "/batches",
    icon: ApprovalInbox,
    label: m.ministry_nav_batches(),
    match: "prefix" as const,
    badge: officeState.pendingCount,
  },
  {
    href: "/schools",
    icon: BuildingOffice,
    label: m.ministry_nav_schools(),
    match: "prefix" as const,
    badge: 0,
  },
  {
    href: "/search",
    icon: Search,
    label: m.ministry_nav_search(),
    match: "prefix" as const,
    badge: 0,
  },
  {
    href: "/downloads",
    icon: ArrowDownTray,
    label: m.ministry_nav_downloads(),
    match: "prefix" as const,
    badge: downloadsStore.activeCount,
  },
]);

function isActive(href: string, match: "exact" | "prefix"): boolean {
  const current = deLocalizeUrl(page.url.href).pathname;
  if (match === "exact") {
    return current === href || current === "/";
  }
  return current.startsWith(href);
}

const officeTitle = $derived(
  officeState.office
    ? l(officeState.office.name_ar, officeState.office.name_en)
    : m.ministry_office_badge(),
);
</script>

<TooltipProvider delayDuration={150}>
  <nav
    class="app-sidebar flex h-full w-13 shrink-0 flex-col items-center overflow-y-auto border-e border-border/60 bg-muted/70 dark:bg-card py-2.5 px-1.5 select-none"
    aria-label={m.ministry_app_name()}
  >
    <div class="flex shrink-0 flex-col items-center gap-2">
      <DropdownMenu>
        <Tooltip>
          <TooltipTrigger>
            {#snippet child({ props: tooltipProps })}
              <DropdownMenuTrigger {...tooltipProps}>
                {#snippet child({ props: triggerProps })}
                  <button
                    {...triggerProps}
                    type="button"
                    class="relative flex size-9 items-center justify-center rounded-[10px] border border-primary/30 bg-primary/10 text-primary transition-colors hover:bg-primary/15 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                    aria-label={officeTitle}
                  >
                    <Avatar class="size-7 rounded-md">
                      <AvatarFallback class="rounded-md bg-transparent text-primary">
                        <BuildingOffice size={18} />
                      </AvatarFallback>
                    </Avatar>
                  </button>
                {/snippet}
              </DropdownMenuTrigger>
            {/snippet}
          </TooltipTrigger>
          <TooltipContent side="inline-end" sideOffset={12}>
            {officeTitle}
          </TooltipContent>
        </Tooltip>
        <DropdownMenuContent side="right" align="start" sideOffset={12} class="w-56">
          <DropdownMenuLabel class="font-medium text-xs text-muted-foreground truncate">
            {officeTitle}
          </DropdownMenuLabel>
          <DropdownMenuSeparator />
          <DropdownMenuItem onSelect={() => void goto(localizeHref("/analytics"))}>
            <ChartBar size={15} class="me-2 text-primary" />
            <span>{m.ministry_nav_analytics()}</span>
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={() => void goto(localizeHref("/offices"))}>
            <BuildingOffice size={15} class="me-2 text-muted-foreground" />
            <span>{m.ministry_nav_offices()}</span>
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={() => void goto(localizeHref("/settings"))}>
            <ShieldCheck size={15} class="me-2 text-muted-foreground" />
            <span>{m.ministry_license_section()}</span>
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={() => void goto(localizeHref("/settings"))}>
            <Settings size={15} class="me-2 text-muted-foreground" />
            <span>{m.ministry_nav_settings()}</span>
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>

      <!-- Divider -->
      <div class="h-px w-8 self-center shrink-0 bg-border"></div>

      {#each navItems as item (item.href)}
        <div class="flex shrink-0">
          <Tooltip>
            <TooltipTrigger>
              <Button
                href={localizeHref(item.href)}
                variant={isActive(item.href, item.match) ? "default" : "ghost"}
                size="icon"
                class="relative rounded-[10px]"
                aria-label={item.label}
                aria-current={isActive(item.href, item.match) ? "page" : undefined}
              >
                <item.icon size={20} />
                {#if item.badge > 0}
                  <span
                    class="absolute -top-0.5 -end-0.5 min-w-4 h-4 px-1 rounded-full bg-destructive text-destructive-foreground text-[9px] font-bold leading-4 text-center tabular-nums"
                  >
                    {item.badge > 99 ? "99+" : item.badge}
                  </span>
                {/if}
              </Button>
            </TooltipTrigger>
            <TooltipContent side="inline-end" sideOffset={12}>
              {item.label}
            </TooltipContent>
          </Tooltip>
        </div>
      {/each}
    </div>

    <div class="mt-auto flex w-full shrink-0 flex-col items-center gap-1.5 pt-2">
      <Tooltip>
        <TooltipTrigger>
          <Button
            href={localizeHref("/settings")}
            variant={isActive("/settings", "prefix") ? "default" : "ghost"}
            size="icon"
            class="rounded-[10px]"
            aria-label={m.ministry_nav_settings()}
            aria-current={isActive("/settings", "prefix") ? "page" : undefined}
          >
            <Settings size={20} />
          </Button>
        </TooltipTrigger>
        <TooltipContent side="inline-end" sideOffset={12}>
          {m.ministry_nav_settings()}
        </TooltipContent>
      </Tooltip>

      <Tooltip>
        <TooltipTrigger>
          <Button
            variant="ghost"
            size="icon"
            class="rounded-[10px] text-muted-foreground hover:text-destructive"
            onclick={() => authStore.logout()}
            aria-label={m.ministry_auth_logout()}
          >
            <SignOut size={19} />
          </Button>
        </TooltipTrigger>
        <TooltipContent side="inline-end" sideOffset={12}>
          {m.ministry_auth_logout()}
        </TooltipContent>
      </Tooltip>
    </div>
  </nav>
</TooltipProvider>

<style>
  .app-sidebar {
    scrollbar-width: none;
    scroll-padding-block: 0.5rem;
  }

  .app-sidebar::-webkit-scrollbar {
    display: none;
  }
</style>
