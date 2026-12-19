<!--
@component AppSidebar
Vertical icon-only sidebar navigation with active page indicator.
Follows GitButler's AppSidebar pattern: icons-only, top nav + bottom actions,
and an animated active indicator bar.
-->
<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { page } from "$app/state";
import { Button } from "@orbis/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from "@orbis/ui";
import {
  AcademicCap,
  AiCenter,
  ApprovalInbox,
  BookOpen,
  Camera,
  EmployeeAffairs,
  FinanceSystem,
  Grid,
  Settings,
  StudentAffairs,
  TemplateLibrary,
} from "@orbis/icons";
import { entitlementsStore } from "#lib/stores";
import OrgSidebarSwitcher from "./org-sidebar-switcher.svelte";
import UserSidebarMenu from "./user-sidebar-menu.svelte";
import UpgradeButton from "./upgrade-button.svelte";
import GitIntegrationPopover from "./mulverse-integration-popover.svelte";
import AutomationStatusPopover from "./orbis-autopilot-popover.svelte";
import MoreActionsDropdown from "./more-actions-dropdown.svelte";
import OnboardingPopover from "#lib/features/onboarding-wizard/onboarding-popover.svelte";

import { deLocalizeUrl, localizeHref } from "#lib/paraglide/runtime";
import { createOverrideRequestsQuery } from "#lib/features/workflow/queries";
import { createOrganizationQuery } from "#lib/features/settings/queries";
import { effectiveContext } from "#lib/stores";
import { MODULE_PERMISSIONS } from "#lib/core/iam/route-permissions";
import { l } from "#lib/core/i18n/locale";
import { prefetchRouteData } from "#lib/api";

let {
  orgId,
  orgName: initialOrgName,
}: {
  orgId: string;
  orgName?: string | null;
} = $props();

const orgQuery = createOrganizationQuery(() => orgId);
const orgNameDisplay = $derived(
  l(orgQuery.data?.name_ar, orgQuery.data?.name || initialOrgName || ""),
);
const orgNameArabic = $derived(orgQuery.data?.name_ar ?? null);
const orgPrimaryColor = $derived(
  orgQuery.data?.primary_color ?? "var(--primary)",
);

const pendingApprovalsQuery = createOverrideRequestsQuery(
  () => orgId,
  () => ({ status: "pending" }),
);
const pendingApprovalsCount = $derived(
  pendingApprovalsQuery.data?.pages?.[0]?.total_count ?? 0,
);

const navItems = $derived(
  [
    {
      href: `/${orgId}`,
      icon: Grid,
      label: m.common_nav_overview(),
      match: "exact" as const,
      anyOf: undefined,
    },
    {
      href: `/${orgId}/students`,
      icon: StudentAffairs,
      label: m.common_word_students(),
      match: "prefix" as const,
      anyOf: MODULE_PERMISSIONS.students,
    },
    {
      href: `/${orgId}/employees`,
      icon: EmployeeAffairs,
      label: m.employees_nav_title(),
      match: "prefix" as const,
      anyOf: MODULE_PERMISSIONS.employees,
    },
    {
      href: `/${orgId}/academics`,
      icon: BookOpen,
      label: m.common_nav_academics(),
      match: "prefix" as const,
      anyOf: MODULE_PERMISSIONS.academics,
    },
    ...(entitlementsStore.isEnabled("learning")
      ? [
          {
            href: `/${orgId}/learning`,
            icon: AcademicCap,
            label: m.learning_title(),
            match: "prefix" as const,
            anyOf: MODULE_PERMISSIONS.learning,
          },
        ]
      : []),
    ...(entitlementsStore.isEnabled("live")
      ? [
          {
            href: `/${orgId}/live`,
            icon: Camera,
            label: m.live_title(),
            match: "prefix" as const,
            anyOf: MODULE_PERMISSIONS.live,
          },
        ]
      : []),
    {
      href: `/${orgId}/finance`,
      icon: FinanceSystem,
      label: m.common_nav_finance(),
      match: "prefix" as const,
      anyOf: MODULE_PERMISSIONS.finance,
    },
    {
      href: `/${orgId}/templates`,
      icon: TemplateLibrary,
      label: m.settings_nav_templates(),
      match: "prefix" as const,
      anyOf: MODULE_PERMISSIONS.templates,
    },
    {
      href: `/${orgId}/approvals`,
      icon: ApprovalInbox,
      label: m.settings_nav_approvals(),
      match: "prefix" as const,
      anyOf: ["workflow:read", "workflow:approve"],
    },
    {
      href: `/${orgId}/ai-center`,
      icon: AiCenter,
      label: m.common_autopilot_popover_ai_center(),
      match: "prefix" as const,
      anyOf: undefined,
    },
    {
      href: `/${orgId}/settings`,
      icon: Settings,
      label: m.common_word_settings(),
      match: "prefix" as const,
      anyOf: MODULE_PERMISSIONS.settings,
    },
  ].filter(
    (item) =>
      !effectiveContext.permissionsLoaded ||
      !item.anyOf ||
      effectiveContext.hasAnyPermission(...item.anyOf),
  ),
);

function isActive(href: string, match: "exact" | "prefix"): boolean {
  const unlocalizedPathname = decodeURIComponent(
    deLocalizeUrl(page.url.href).pathname,
  );
  if (match === "exact") return unlocalizedPathname === href;
  return unlocalizedPathname.startsWith(href);
}
</script>

<TooltipProvider delayDuration={150}>
  <nav
    aria-label={orgNameDisplay || m.common_nav_overview()}
    class="app-sidebar flex h-full min-h-0 w-12 shrink-0 flex-col items-center gap-2 overflow-y-auto overflow-x-hidden py-2 select-none"
  >
    <div class="flex shrink-0 flex-col items-center gap-2">
      <OrgSidebarSwitcher
        {orgId}
        orgName={orgNameDisplay ?? undefined}
        orgNameAr={orgNameArabic}
        primaryColor={orgPrimaryColor}
      />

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
                onmouseenter={() => {
                  // Prefetch data for the destination page on hover
                  const segment = item.href.split("/").pop() || "dashboard";
                  prefetchRouteData(segment, orgId);
                }}
              >
                <item.icon size={20} />
                {#if item.href.endsWith("/approvals") && pendingApprovalsCount > 0}
                  <span
                    class="absolute -top-0.5 -end-0.5 min-w-4 h-4 px-1 rounded-full bg-destructive text-destructive-foreground text-[9px] font-bold leading-4 text-center tabular-nums"
                  >
                    {pendingApprovalsCount > 99 ? "99+" : pendingApprovalsCount}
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

    <div class="mt-auto flex w-full shrink-0 flex-col items-center gap-1 pt-2 relative">
      <div class="sidebar-aux flex w-8 flex-col items-center gap-1">
        <OnboardingPopover {orgId} />
        <GitIntegrationPopover {orgId} />
        <UpgradeButton />
        <AutomationStatusPopover {orgId} />
        <MoreActionsDropdown orgName={orgNameDisplay ?? undefined} />
      </div>
      <UserSidebarMenu {orgId} />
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
