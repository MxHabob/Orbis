<!--
@component FinanceOverview
Main dashboard for the organization's financial summary.
Displays an interactive full-width SVG trend line chart at the top,
followed by grids displaying late-paying students, collection progress,
recent transactions, and treasury balances. Inline action buttons are placed
directly inside the cards' headers.
-->
<script lang="ts">
import { createQuery } from "@tanstack/svelte-query";
import * as m from "$lib/paraglide/messages";

import { api, extractErrorMessage, queryKeys } from "$lib/api";
import { l } from "$lib/core/i18n/locale";
import { formatCurrency } from "$lib/core/i18n";

import {
  createPaymentsQuery,
  createCashAccountsQuery,
  createFeeTemplatesQuery,
} from "$lib/features/finance";
import { createOrgUnitsQuery } from "$lib/features/settings/queries";
import CashFlowTrendCard from "$lib/features/metrics/cards/cash-flow-trend-card.svelte";
import LateStudentsCard from "$lib/features/finance/components/late-students-card.svelte";
import CollectionRateCard from "$lib/features/finance/components/collection-rate-card.svelte";
import RecentPaymentsCard from "$lib/features/finance/components/recent-payments-card.svelte";
import AccountBalancesCard from "$lib/features/finance/components/account-balances-card.svelte";
import BranchReceivablesCard from "$lib/features/finance/components/branch-receivables-card.svelte";
import { FinanceSkeleton } from "$lib/shared/components/skeletons";
import ErrorState from "$lib/shared/components/error-state.svelte";
import DateRangeFilter from "$lib/shared/components/date-range-filter.svelte";
import {
  getDateRangeForPreset,
  type DateRangeFilterValue,
} from "$lib/shared/components/date-range";
import { Card, CardContent } from "@orbis/ui/card";
import { Button } from "@orbis/ui/button";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { orgContext } from "$lib/stores/org-context.svelte";
import { accountAcceptsCurrency } from "./treasury-policy";

let { orgId }: { orgId: string } = $props();
let dateRange = $state<DateRangeFilterValue>(
  getDateRangeForPreset("year_to_date"),
);
let selectedBranchId = $state("all");
let selectedCurrency = $state("");

// TanStack Queries
const orgUnitsQuery = createOrgUnitsQuery(() => orgId);
const orgUnitFilter = $derived(
  selectedBranchId === "all" ? undefined : selectedBranchId,
);
const dateFilter = $derived({
  from_date: dateRange.fromDate,
  to_date: dateRange.toDate,
  org_unit_id: orgUnitFilter,
});
const paymentsQuery = createPaymentsQuery(
  () => orgId,
  () => ({
    ...dateFilter,
    sort_by: "paid_at",
    sort_dir: "desc",
  }),
);
const templatesQuery = createFeeTemplatesQuery(() => orgId);
const financeOverviewQuery = createQuery(() => ({
  queryKey: [...queryKeys.finance.all, "overview", orgId, dateFilter],
  queryFn: () => api.getFinanceOverview(dateFilter),
  enabled: !!orgId,
  staleTime: 2 * 60 * 1000,
}));
const feeSummary = $derived(
  financeOverviewQuery.data?.summaries_by_currency ?? [],
);
const feeTemplates = $derived(templatesQuery.data ?? []);
const payments = $derived(paymentsQuery.data ?? []);
const availableCurrencies = $derived(
  [
    ...new Set(
      [
        orgContext.baseCurrency,
        ...feeTemplates.map((template) => template.currency),
        ...feeSummary.map((summary) => summary.currency),
        ...payments.map((payment) => payment.currency_code),
      ].filter(Boolean),
    ),
  ].sort(),
);
const defaultCurrency = $derived(
  feeSummary.some((s) => s.currency === orgContext.baseCurrency) ||
    payments.some(
      (payment) => payment.currency_code === orgContext.baseCurrency,
    )
    ? orgContext.baseCurrency
    : feeSummary[0]?.currency ||
        payments.find((payment) => payment.currency_code)?.currency_code ||
        orgContext.baseCurrency ||
        availableCurrencies[0] ||
        "",
);
const activeCurrency = $derived(
  availableCurrencies.includes(selectedCurrency)
    ? selectedCurrency
    : defaultCurrency,
);
const hasActiveFilters = $derived(
  dateRange.preset !== "year_to_date" ||
    selectedBranchId !== "all" ||
    (selectedCurrency !== "" && selectedCurrency !== defaultCurrency),
);
const selectedSummary = $derived(
  feeSummary.find((item) => item.currency === activeCurrency),
);
const treasuriesQuery = createCashAccountsQuery(() => orgId);

const treasuries = $derived(treasuriesQuery.data ?? []);
const orgUnits = $derived(orgUnitsQuery.data ?? []);
const branchUnits = $derived(
  orgUnits.filter((unit) => unit.unit_type === "branch"),
);
const selectedBranchName = $derived(
  selectedBranchId === "all"
    ? m.finance_overview_current_branch()
    : branchUnits.find((unit) => String(unit.id) === selectedBranchId)
        ?.name_ar ||
        branchUnits.find((unit) => String(unit.id) === selectedBranchId)
          ?.name ||
        m.common_header_org_branch(),
);

const isLoading = $derived(
  orgUnitsQuery.isLoading ||
    financeOverviewQuery.isLoading ||
    paymentsQuery.isLoading ||
    treasuriesQuery.isLoading ||
    templatesQuery.isLoading,
);

const error = $derived(
  orgUnitsQuery.error ||
    financeOverviewQuery.error ||
    paymentsQuery.error ||
    treasuriesQuery.error ||
    templatesQuery.error,
);

function refetchAll() {
  orgUnitsQuery.refetch();
  financeOverviewQuery.refetch();
  paymentsQuery.refetch();
  treasuriesQuery.refetch();
  templatesQuery.refetch();
}

function toAmount(value: string | number | null | undefined): number {
  const amount = Number(value ?? 0);
  return Number.isFinite(amount) ? amount : 0;
}

function formatSelectedAmount(value: number): string {
  return activeCurrency ? formatCurrency(value, activeCurrency) : "—";
}

// ── Financial KPI Computations (Authoritative from Backend) ──────────────
const totalFees = $derived(toAmount(selectedSummary?.due));
const totalPaid = $derived(toAmount(selectedSummary?.paid));
const totalBalance = $derived(toAmount(selectedSummary?.balance));
const totalReceipts = $derived(toAmount(selectedSummary?.receipts_total));
const collectionRate = $derived(selectedSummary?.collection_rate ?? 0);

const currencyPayments = $derived(
  payments.filter((payment) => payment.currency_code === activeCurrency),
);

const branchReceivables = $derived(
  (financeOverviewQuery.data?.branch_receivables ?? [])
    .filter((branch) => !activeCurrency || branch.currency === activeCurrency)
    .map((branch) => ({
      id: String(branch.id),
      name: l(branch.name_ar, branch.name) || "—",
      balance: toAmount(branch.balance),
    })),
);

const lateStudents = $derived(
  (financeOverviewQuery.data?.overdue_debtors ?? [])
    .filter((student) => !activeCurrency || student.currency === activeCurrency)
    .slice(0, 3)
    .map((student) => ({
      studentId: student.student_id,
      studentNumber: student.student_number ?? null,
      studentName:
        l(student.student_name_ar, student.student_name) ||
        student.student_number ||
        "—",
      className: l(student.class_name_ar, student.class_name) || "—",
      remaining: toAmount(student.remaining),
      daysLate: student.days_late,
      dueDate: student.due_date,
    })),
);
const recentPayments = $derived(
  currencyPayments.slice(0, 5).map((payment) => ({
    ...payment,
    studentName: payment.payer_name?.trim() || "—",
    receiptNumber: payment.receipt_number || payment.id.slice(0, 8),
  })),
);
const visibleTreasuries = $derived(
  activeCurrency
    ? treasuries.filter((account) =>
        accountAcceptsCurrency(account, activeCurrency),
      )
    : treasuries,
);
</script>

<div class="h-full w-full overflow-y-auto bg-background/50 scrollbar-hide p-3 @lg/workspace:p-6 flex flex-col gap-6 font-sans @container/finance">
  {#if isLoading}
    <FinanceSkeleton />
  {:else if error}
    <ErrorState 
      title={m.finance_overview_error()} 
      message={extractErrorMessage(error)} 
      onRetry={refetchAll} 
    />
  {:else}
    <div class="flex flex-col gap-6">
      <div class="flex flex-wrap items-center gap-2">
        <Select type="single" bind:value={selectedBranchId}>
          <SelectTrigger
            class="h-9 min-w-44 gap-2 bg-background px-3 text-xs"
            aria-label={m.common_header_org_branch()}
          >
            <span class="text-muted-foreground">{m.common_header_org_branch()}</span>
            <span class="max-w-36 truncate font-medium text-foreground">{selectedBranchName}</span>
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="all">{m.finance_overview_current_branch()}</SelectItem>
            {#each branchUnits as unit (unit.id)}
              <SelectItem value={String(unit.id)}>
                {l(unit.name_ar, unit.name)}
              </SelectItem>
            {/each}
          </SelectContent>
        </Select>
        {#if availableCurrencies.length > 1}
          <Select
            type="single"
            value={activeCurrency}
            onValueChange={(value) => {
              if (value) selectedCurrency = value;
            }}
          >
            <SelectTrigger
              class="h-9 min-w-28 gap-2 bg-background px-3 text-xs"
              aria-label={m.finance_ui_currency()}
            >
              <span class="text-muted-foreground">{m.finance_ui_currency()}</span>
              <span class="font-medium text-foreground">{activeCurrency}</span>
            </SelectTrigger>
            <SelectContent>
              {#each availableCurrencies as currency (currency)}
                <SelectItem value={currency}>{currency}</SelectItem>
              {/each}
            </SelectContent>
          </Select>
        {:else if activeCurrency}
          <span class="inline-flex h-9 items-center gap-2 rounded-md border border-input bg-background px-3 text-xs">
            <span class="text-muted-foreground">{m.finance_ui_currency()}</span>
            <span class="font-medium text-foreground">{activeCurrency}</span>
          </span>
        {/if}
        <DateRangeFilter bind:value={dateRange} />
        {#if hasActiveFilters}
          <Button
            variant="ghost"
            size="sm"
            class="h-9 px-2 text-xs text-muted-foreground hover:text-foreground"
            onclick={() => {
              dateRange = getDateRangeForPreset("year_to_date");
              selectedBranchId = "all";
              selectedCurrency = "";
            }}
          >
            {m.finance_overview_reset_filters()}
          </Button>
        {/if}
      </div>

      <div class="grid grid-cols-1 gap-3 @min-[38rem]/finance:grid-cols-2 @min-[58rem]/finance:grid-cols-4">
        <Card class="shadow-sm">
          <CardContent class="p-4">
            <p class="text-xs font-medium text-muted-foreground">
              {m.finance_overview_trend_invoiced()}
            </p>
            <p class="mt-2 truncate font-mono text-lg font-bold text-foreground">
              {formatSelectedAmount(totalFees)}
            </p>
          </CardContent>
        </Card>
        <Card class="shadow-sm">
          <CardContent class="p-4">
            <p class="text-xs font-medium text-muted-foreground">
              {m.finance_overview_trend_collected()}
            </p>
            <p class="mt-2 truncate font-mono text-lg font-bold text-primary">
              {formatSelectedAmount(totalPaid)}
            </p>
          </CardContent>
        </Card>
        <Card class="shadow-sm">
          <CardContent class="p-4">
            <p class="text-xs font-medium text-muted-foreground">
              {m.finance_overview_outstanding_student_fees()}
            </p>
            <p class="mt-2 truncate font-mono text-lg font-bold text-foreground">
              {formatSelectedAmount(totalBalance)}
            </p>
          </CardContent>
        </Card>
        <Card class="shadow-sm">
          <CardContent class="p-4">
            <p class="text-xs font-medium text-muted-foreground">{m.finance_overview_total_receipts()}</p>
            <p class="mt-2 truncate font-mono text-lg font-bold text-primary">
              {formatSelectedAmount(totalReceipts)}
            </p>
          </CardContent>
        </Card>
      </div>

      <CashFlowTrendCard
        {orgId}
        {dateRange}
        branchId={orgUnitFilter}
        selectedCurrency={activeCurrency}
        payments={currencyPayments}
      />

      <div class="grid grid-cols-1 gap-6 {activeCurrency ? '@min-[64rem]/finance:grid-cols-4' : '@min-[64rem]/finance:grid-cols-3'}">
        <BranchReceivablesCard
          branches={branchReceivables}
          {selectedBranchId}
          currency={activeCurrency}
          onSelect={(branchId) => (selectedBranchId = branchId)}
        />
        <LateStudentsCard {lateStudents} {orgId} currency={activeCurrency || "YER"} />
        {#if activeCurrency}
          <CollectionRateCard
            {collectionRate}
            {totalFees}
            {totalPaid}
            {orgId}
            currency={activeCurrency}
          />
        {/if}
      </div>

      <div class="grid grid-cols-1 gap-6 @min-[48rem]/finance:grid-cols-3">
        <RecentPaymentsCard {recentPayments} {orgId} />
        <AccountBalancesCard treasuries={visibleTreasuries} {orgId} />
      </div>
    </div>
  {/if}
</div>
