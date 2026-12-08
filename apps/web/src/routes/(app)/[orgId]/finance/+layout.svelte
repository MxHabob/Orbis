<!--
@component FinanceLayout
Wraps all Finance routes inside a resizable double-sidebar layout
using <MainViewport>. Uses the shared SidebarNav component.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { onMount } from "svelte";
import {
  createCashAccountsQuery,
  createStudentFeesQuery,
} from "$lib/features/finance";
import {
  Banknotes,
  BookOpen,
  BuildingLibrary,
  ChartBar,
  CreditCard,
  DocumentChartBar,
} from "@orbis/icons";
import MainViewport from "$lib/shell/main-viewport.svelte";
import SidebarNav from "$lib/shell/sidebar-nav.svelte";
import PermissionGate from "$lib/shell/permission-gate.svelte";
import ArchivedBanner from "$lib/features/academics/archived-banner.svelte";
import { effectiveContext } from "$lib/stores";
import { MODULE_PERMISSIONS } from "$lib/core/iam/route-permissions";
import { localizeHref } from "$lib/paraglide/runtime";
import { isAr } from "$lib/core/i18n";

import type { Snippet } from "svelte";

let { data, children }: { data: { orgId: string }; children: Snippet } =
  $props();

let sidebarStatsReady = $state(false);
const canViewFinance = $derived(
  effectiveContext.permissionsLoaded &&
    effectiveContext.hasAnyPermission(...MODULE_PERMISSIONS.finance),
);
const feesQuery = createStudentFeesQuery(
  () => data.orgId,
  undefined,
  () => sidebarStatsReady && canViewFinance,
);
const treasuriesQuery = createCashAccountsQuery(
  () => data.orgId,
  () => sidebarStatsReady && canViewFinance,
);
const unpaidFeesCount = $derived(
  (feesQuery.data ?? []).filter(
    (fee: any) => fee.status === "unpaid" || fee.status === "partially_paid",
  ).length,
);
const treasuriesCount = $derived(treasuriesQuery.data?.length ?? 0);

onMount(() => {
  const timer = setTimeout(() => {
    sidebarStatsReady = true;
  }, 150);

  return () => clearTimeout(timer);
});

const basePath = $derived(`/${data.orgId}/finance`);

const navGroups = $derived([
  {
    items: [
      {
        path: "",
        label: m.common_nav_overview(),
        icon: Banknotes,
      },
      {
        path: "fees",
        label: m.finance_layout_nav_fees(),
        icon: DocumentChartBar,
      },
      {
        path: "payments",
        label: m.finance_layout_nav_payments(),
        icon: CreditCard,
      },
      {
        path: "disbursements",
        label: m.finance_layout_nav_disbursements(),
        icon: Banknotes,
      },
    ],
  },
  {
    title: m.finance_nav_group_accounting(),
    items: [
      {
        path: "accounts",
        label: m.finance_layout_nav_cash_accounts(),
        icon: BuildingLibrary,
      },
      {
        path: "cost-centers",
        label: isAr() ? "مراكز التكلفة" : "Cost Centers",
        icon: BuildingLibrary,
      },
      {
        path: "journal-entries",
        label: m.common_je_title(),
        icon: BookOpen,
      },
      {
        path: "balances",
        label: isAr() ? "الأرصدة والإقفال" : "Balances & Closing",
        icon: DocumentChartBar,
      },
      {
        path: "statement",
        label: m.finance_layout_nav_ledger(),
        icon: DocumentChartBar,
      },
    ],
  },
  {
    title: m.finance_nav_group_reports(),
    items: [
      {
        path: "reports",
        label: m.finance_layout_nav_reports(),
        icon: ChartBar,
      },
    ],
  },
]);
</script>

<div class="h-full w-full bg-background overflow-hidden">
  <PermissionGate anyOf={MODULE_PERMISSIONS.finance}>
    <MainViewport name="finance-workspace" leftWidth={{ default: 240, min: 200 }}>
      {#snippet left()}
        <SidebarNav
          groups={navGroups}
          {basePath}
          title={m.finance_layout_panel_title()}
        />
      {/snippet}

      {#snippet middle()}
        <div class="h-full w-full flex flex-col overflow-hidden">
          <ArchivedBanner />
          <div class="flex-1 overflow-hidden">
            {@render children()}
          </div>
        </div>
      {/snippet}
    </MainViewport>
  </PermissionGate>
</div>
