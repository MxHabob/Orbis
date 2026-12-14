<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { Skeleton } from "@orbis/ui";
import { ArrowRight, ChartBar } from "@orbis/icons";
import {
  createAccountsQuery,
  createFinanceOverviewQuery,
} from "$lib/features/finance/queries";
import { summarizeLedger } from "$lib/features/finance/components/reports/ledger-report";
import { formatCurrency, formatNumber } from "$lib/core/i18n";
import { localizeHref } from "$lib/paraglide/runtime";
import { effectiveContext } from "$lib/stores";
import { orgContext } from "$lib/stores/org-context.svelte";
import DragIndicator from "../components/drag-indicator.svelte";

let { orgId, isEditing = false }: { orgId: string; isEditing?: boolean } =
  $props();

const accountsQuery = createAccountsQuery(() => orgId);
const financeOverviewQuery = createFinanceOverviewQuery(
  () => orgId,
  () => ({
    org_unit_id: effectiveContext.activeOrgUnitId || undefined,
  }),
);

const currency = $derived(orgContext.baseCurrency);
const netIncome = $derived(
  summarizeLedger(accountsQuery.data ?? [], currency).netIncome,
);
const treasury = $derived(
  financeOverviewQuery.data?.treasury.find(
    (item) => item.currency === currency,
  ),
);
const feeSummary = $derived(
  financeOverviewQuery.data?.summaries_by_currency.find(
    (item) => item.currency === currency,
  ),
);
const overdueCount = $derived(
  (financeOverviewQuery.data?.overdue_debtors ?? []).filter(
    (item) => item.currency === currency,
  ).length,
);
const collectionPct = $derived(
  feeSummary && Number.isFinite(feeSummary.collection_rate)
    ? Math.min(100, Math.max(0, Math.round(feeSummary.collection_rate)))
    : null,
);
</script>

<div class="card-tactile flex h-full min-h-[265px] flex-col justify-between border border-border/60 bg-card p-5 shadow-sm">
  {#if accountsQuery.isLoading && financeOverviewQuery.isLoading}
    <Skeleton class="h-full min-h-32 w-full" />
  {:else}
    <div>
      <div class="flex items-center justify-between gap-3">
        <h2 class="flex items-center gap-2 text-sm font-medium">
          <ChartBar size={16} aria-hidden="true" />
          {m.finance_metrics_cumulative_profit()}
        </h2>
        {#if isEditing}<DragIndicator />{/if}
      </div>
      {#if accountsQuery.isError && financeOverviewQuery.isError}
        <p class="mt-3 text-sm text-destructive">{m.common_loading_error()}</p>
      {:else if currency}
        <p class="mt-4 font-mono text-2xl font-semibold">{formatCurrency(netIncome, currency)}</p>
        {#if treasury || collectionPct !== null || overdueCount > 0}
          <div class="mt-3 grid grid-cols-2 gap-2 text-xs text-muted-foreground">
            {#if treasury}
              <div class="rounded-md bg-muted/50 px-2.5 py-1.5">
                <div class="text-[11px]">{m.finance_overview_treasury_title()}</div>
                <div class="font-mono font-semibold text-foreground">
                  {formatCurrency(Number(treasury.totals.net), currency)}
                </div>
              </div>
            {/if}
            {#if collectionPct !== null}
              <div class="rounded-md bg-muted/50 px-2.5 py-1.5">
                <div class="text-[11px]">{m.finance_overview_trend_collected()}</div>
                <div class="font-mono font-semibold text-foreground">
                  {collectionPct}%{#if overdueCount > 0} · {formatNumber(overdueCount)} {m.finance_ui_fee_status_overdue()}{/if}
                </div>
              </div>
            {/if}
          </div>
        {/if}
      {/if}
    </div>

    <a
      href={localizeHref(`/${orgId}/finance/reports/income-statement`)}
      class="mt-4 inline-flex items-center gap-1 self-start text-xs font-medium text-muted-foreground hover:text-foreground hover:underline"
    >
      {m.reports_profit_detailed_graph()}
      <ArrowRight size={12} class="rtl:rotate-180" aria-hidden="true" />
    </a>
  {/if}
</div>
