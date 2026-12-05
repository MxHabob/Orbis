<!--
@component EmployeesLayout
Wraps all Human Resources / Employees routes inside a resizable double-sidebar layout
using <MainViewport>. Uses the shared SidebarNav component.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import { deLocalizeUrl, localizeHref } from "$lib/paraglide/runtime";
import { Button } from "@orbis/ui/button";
import { XMark } from "@orbis/icons";
import MainViewport from "$lib/shell/main-viewport.svelte";
import SidebarNav from "$lib/shell/sidebar-nav.svelte";
import PermissionGate from "$lib/shell/permission-gate.svelte";
import { MODULE_PERMISSIONS } from "$lib/core/iam/route-permissions";
import type { Snippet } from "svelte";

let { children }: { children: Snippet } = $props();

const orgId = $derived(page.params.orgId || "");
const basePath = $derived(`/${orgId}/employees`);
const isDirectory = $derived(
  decodeURIComponent(deLocalizeUrl(page.url).pathname) === basePath,
);
const statusFilter = $derived(page.url.searchParams.get("status") ?? "all");
const typeFilter = $derived(page.url.searchParams.get("type") ?? "all");
const hasActiveFilters = $derived(
  statusFilter !== "all" || typeFilter !== "all",
);

function navigateWithFilters(nextStatus: string, nextType: string) {
  const params = new URLSearchParams();
  if (nextStatus !== "all") params.set("status", nextStatus);
  if (nextType !== "all") params.set("type", nextType);
  const query = params.toString();
  void goto(localizeHref(`${basePath}${query ? `?${query}` : ""}`), {
    keepFocus: true,
    noScroll: true,
  });
}

function clearFilters() {
  void goto(localizeHref(basePath), { keepFocus: true, noScroll: true });
}

const navGroups = $derived([
  {
    items: [
      {
        path: "",
        label: m.employees_nav_title(),
      },
      {
        path: "payroll",
        label: m.finance_payroll_title(),
      },
    ],
  },
  {
    title: m.employees_filter_status(),
    items: [
      {
        label: m.employees_filter_all(),
        isActive: isDirectory && statusFilter === "all",
        onclick: () => navigateWithFilters("all", typeFilter),
      },
      {
        label: m.employees_status_active(),
        isActive: isDirectory && statusFilter === "active",
        onclick: () => navigateWithFilters("active", typeFilter),
      },
      {
        label: m.employees_status_on_leave(),
        isActive: isDirectory && statusFilter === "on_leave",
        onclick: () => navigateWithFilters("on_leave", typeFilter),
      },
      {
        label: m.employees_status_suspended(),
        isActive: isDirectory && statusFilter === "suspended",
        onclick: () => navigateWithFilters("suspended", typeFilter),
      },
      {
        label: m.employees_status_terminated(),
        isActive: isDirectory && statusFilter === "terminated",
        onclick: () => navigateWithFilters("terminated", typeFilter),
      },
      {
        label: m.employees_status_resigned(),
        isActive: isDirectory && statusFilter === "resigned",
        onclick: () => navigateWithFilters("resigned", typeFilter),
      },
    ],
  },
  {
    title: m.employees_filter_type(),
    items: [
      {
        label: m.ui_copy_all_types_f376a2ae(),
        isActive: isDirectory && typeFilter === "all",
        onclick: () => navigateWithFilters(statusFilter, "all"),
      },
      {
        label: m.employees_type_teacher(),
        isActive: isDirectory && typeFilter === "teacher",
        onclick: () => navigateWithFilters(statusFilter, "teacher"),
      },
      {
        label: m.employees_type_principal(),
        isActive: isDirectory && typeFilter === "principal",
        onclick: () => navigateWithFilters(statusFilter, "principal"),
      },
      {
        label: m.employees_type_admin(),
        isActive: isDirectory && typeFilter === "admin",
        onclick: () => navigateWithFilters(statusFilter, "admin"),
      },
      {
        label: m.employees_type_supervisor(),
        isActive: isDirectory && typeFilter === "supervisor",
        onclick: () => navigateWithFilters(statusFilter, "supervisor"),
      },
      {
        label: m.employees_type_accountant(),
        isActive: isDirectory && typeFilter === "accountant",
        onclick: () => navigateWithFilters(statusFilter, "accountant"),
      },
      {
        label: m.employees_type_staff_member(),
        isActive: isDirectory && typeFilter === "staff",
        onclick: () => navigateWithFilters(statusFilter, "staff"),
      },
      {
        label: m.employees_type_driver(),
        isActive: isDirectory && typeFilter === "driver",
        onclick: () => navigateWithFilters(statusFilter, "driver"),
      },
      {
        label: m.employees_type_worker(),
        isActive: isDirectory && typeFilter === "worker",
        onclick: () => navigateWithFilters(statusFilter, "worker"),
      },
    ],
  },
]);
</script>

<div class="h-full w-full bg-background overflow-hidden">
  <PermissionGate anyOf={MODULE_PERMISSIONS.employees}>
    <MainViewport name="employees-workspace" leftWidth={{ default: 240, min: 200 }}>
      {#snippet left()}
        <SidebarNav
          title={m.employees_hr_title()}
          {basePath}
          groups={navGroups}
        >
          {#snippet headerAction()}
            {#if hasActiveFilters}
              <Button
                variant="ghost"
                size="icon"
                class="size-6 text-muted-foreground hover:text-foreground cursor-pointer"
                onclick={clearFilters}
                title={m.common_filter_clear()}
              >
                <XMark size={14} />
              </Button>
            {/if}
          {/snippet}
        </SidebarNav>
      {/snippet}

      {#snippet middle()}
        <div class="h-full w-full flex flex-col overflow-hidden">
          {@render children()}
        </div>
      {/snippet}
    </MainViewport>
  </PermissionGate>
</div>
