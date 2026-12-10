<!-- @component Financial overview of posted treasury movements and student fees. -->
<script lang="ts">
import { quadOut } from "svelte/easing";
import { fly } from "svelte/transition";
import { Card, CardContent } from "@orbis/ui/card";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { extractErrorMessage } from "$lib/api";
import { formatCurrency, l } from "$lib/core/i18n";
import { createOrgUnitsQuery } from "$lib/features/settings/queries";
import { createCostCentersQuery, createFinanceOverviewQuery } from "./queries";
import * as m from "$lib/paraglide/messages";
import { getLocale, localizeHref } from "$lib/paraglide/runtime";
import ErrorState from "$lib/shared/components/error-state.svelte";
import DateRangeFilter from "$lib/shared/components/date-range-filter.svelte";
import { getDateRangeForPreset } from "$lib/shared/components/date-range";
import { FinanceSkeleton } from "$lib/shared/components/skeletons";
import { orgContext } from "$lib/stores/org-context.svelte";

let { orgId }: { orgId: string } = $props();
let dateRange = $state(getDateRangeForPreset("all_time"));
let branchId = $state("");
let centerId = $state("");
let selectedCurrency = $state("");

const TICK_DURATION = 4800;
let tickerIndex = $state(0);
let tickerProgress = $state(0);
let isTickerHovered = $state(false);
let tickerStart = $state(Date.now());
let rafId = 0;

const units = createOrgUnitsQuery(() => orgId);
const centers = createCostCentersQuery(() => orgId);
const branches = $derived(
  (units.data ?? []).filter((unit) => unit.unit_type === "branch"),
);
const filter = $derived({
  from_date: dateRange.fromDate || undefined,
  to_date: dateRange.toDate || undefined,
  org_unit_id: branchId || undefined,
  cost_center_id: centerId || undefined,
});
const overview = createFinanceOverviewQuery(
  () => orgId,
  () => filter,
);

const data = $derived(overview.data);
const dataCurrencies = $derived(
  [
    ...new Set(
      [
        ...(data?.treasury ?? []).map((item) => item.currency),
        ...(data?.summaries_by_currency ?? []).map((item) => item.currency),
      ].filter(Boolean),
    ),
  ].sort(),
);
const currencies = $derived([
  ...new Set([orgContext.baseCurrency, ...dataCurrencies].filter(Boolean)),
]);
const currency = $derived(
  selectedCurrency ||
    (dataCurrencies.includes(orgContext.baseCurrency)
      ? orgContext.baseCurrency
      : dataCurrencies[0] || orgContext.baseCurrency),
);
const treasury = $derived(
  data?.treasury.find((item) => item.currency === currency),
);
const fees = $derived(
  data?.summaries_by_currency.find((item) => item.currency === currency),
);
const debtors = $derived(
  (data?.overdue_debtors ?? []).filter((item) => item.currency === currency),
);
const branchDebts = $derived(
  (data?.branch_receivables ?? []).filter((item) => item.currency === currency),
);
const basePath = $derived(`/${orgId}/finance`);
const quickLinks = $derived([
  { path: "fees", label: m.finance_layout_nav_fees() },
  { path: "journal-entries", label: m.common_je_title() },
  { path: "payments", label: m.finance_layout_nav_payments() },
  { path: "disbursements", label: m.finance_layout_nav_disbursements() },
  { path: "balances", label: m.finance_layout_nav_balances() },
  { path: "reports", label: m.finance_layout_nav_reports() },
]);
const insights = $derived([
  {
    id: "net",
    text: treasury
      ? m.finance_overview_insight_net({ amount: amount(treasury.totals.net) })
      : m.common_je_title(),
    href: localizeHref(`${basePath}/journal-entries`),
  },
  centerId
    ? {
        id: "center",
        text: m.finance_overview_insight_cost_center(),
        href: localizeHref(`${basePath}/cost-centers`),
      }
    : {
        id: "fees",
        text: debtors.length
          ? m.finance_overview_insight_overdue()
          : m.finance_layout_nav_fees(),
        href: localizeHref(`${basePath}/fees`),
        attention: debtors.length > 0,
      },
  {
    id: "balances",
    text: m.finance_overview_cash_accounts_list(),
    href: localizeHref(`${basePath}/balances`),
  },
]);
const scopeError = $derived(units.error || centers.error);

function tick() {
  if (!isTickerHovered && insights.length > 1) {
    const elapsed = Date.now() - tickerStart;
    tickerProgress = Math.min(elapsed / TICK_DURATION, 1);
    if (elapsed >= TICK_DURATION) {
      tickerIndex = (tickerIndex + 1) % insights.length;
      tickerStart = Date.now();
      tickerProgress = 0;
    }
  }
  rafId = requestAnimationFrame(tick);
}

function goToInsight(i: number) {
  tickerIndex = i;
  tickerStart = Date.now();
  tickerProgress = 0;
}

$effect(() => {
  if (insights.length > 1 && !rafId) {
    tickerStart = Date.now();
    rafId = requestAnimationFrame(tick);
  }
  return () => {
    if (rafId) cancelAnimationFrame(rafId);
    rafId = 0;
  };
});
const periodFormatter = $derived(
  new Intl.DateTimeFormat(getLocale(), {
    ...(treasury?.daily ? { day: "numeric" } : { year: "numeric" }),
    month: "short",
    timeZone: "UTC",
  }),
);

function amount(value: string | number = 0) {
  return currency
    ? formatCurrency(Number(value), currency, { maximumFractionDigits: 4 })
    : "—";
}

function barWidth(value: string | number, max: string | number) {
  return Number(max) > 0 ? `${(Number(value) / Number(max)) * 100}%` : "0%";
}

function reset() {
  branchId = "";
  centerId = "";
  selectedCurrency = "";
  dateRange = getDateRangeForPreset("all_time");
}
</script>

<div class="@container/finance h-full overflow-y-auto bg-background px-4 py-5 @lg/workspace:px-7">
  <div class="mx-auto flex max-w-[96rem] flex-col gap-5">
    <div class="flex flex-wrap items-center gap-2 pb-3">
      <DateRangeFilter bind:value={dateRange} />
      <Select type="single" value={branchId || "all"} onValueChange={(value) => {
        branchId = value && value !== "all" ? value : "";
      }}>
        <SelectTrigger aria-label={m.common_header_org_branch()} class="h-9 min-w-36">
          {#if branchId}
            {@const branch = branches.find((item) => item.id === branchId)}
            {l(branch?.name_ar, branch?.name) || branchId}
          {:else}
            {m.finance_overview_current_branch()}
          {/if}
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="all">{m.finance_overview_current_branch()}</SelectItem>
          {#each branches as branch (branch.id)}
            <SelectItem value={branch.id}>{l(branch.name_ar, branch.name)}</SelectItem>
          {/each}
        </SelectContent>
      </Select>
      <Select type="single" value={centerId || "all"} onValueChange={(value) => {
        centerId = value && value !== "all" ? value : "";
      }}>
        <SelectTrigger aria-label={m.finance_ui_je_cost_center()} class="h-9 min-w-36">
          {#if centerId}
            {@const center = centers.data?.find((item) => item.id === centerId)}
            {l(center?.name_ar, center?.name) || centerId}
          {:else}
            {m.finance_ui_oc_all_cost_centers()}
          {/if}
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="all">{m.finance_ui_oc_all_cost_centers()}</SelectItem>
          {#each centers.data ?? [] as center (center.id)}
            <SelectItem value={center.id}>{center.code} · {l(center.name_ar, center.name)}</SelectItem>
          {/each}
        </SelectContent>
      </Select>
      {#if currency}
        <Select type="single" value={currency} onValueChange={(value) => { if (value) selectedCurrency = value; }}>
          <SelectTrigger aria-label={m.finance_ui_currency()} class="h-9 min-w-24">{currency}</SelectTrigger>
          <SelectContent>
            {#each [...new Set([currency, ...currencies])] as code (code)}
              <SelectItem value={code}>{code}</SelectItem>
            {/each}
          </SelectContent>
        </Select>
      {/if}
      {#if dateRange.preset !== "all_time" || branchId || centerId || selectedCurrency}
        <button type="button" class="px-2 py-1 text-xs text-muted-foreground hover:text-foreground" onclick={reset}>
          {m.finance_overview_reset_filters()}
        </button>
      {/if}
    </div>

    {#if scopeError}
      <div class="flex flex-wrap items-center gap-3 text-sm text-muted-foreground" role="status">
        {m.finance_overview_scope_error()}
        <button type="button" class="text-primary underline" onclick={() => { units.refetch(); centers.refetch(); }}>
          {m.finance_overview_retry()}
        </button>
      </div>
    {/if}

    {#if overview.isPending}
      <FinanceSkeleton />
    {:else if overview.error}
      <ErrorState title={m.finance_overview_error()} message={extractErrorMessage(overview.error)} onRetry={() => overview.refetch()} />
    {:else}
      <section aria-label={m.finance_overview_treasury_title()} class="flex flex-col gap-3">
        {#if insights.length > 0}
          {@const current = insights[tickerIndex % insights.length]}
          <div
            role="region"
            aria-label={m.finance_overview_heading()}
            class="flex flex-wrap items-center justify-between gap-3 py-0.5"
            onmouseenter={() => (isTickerHovered = true)}
            onmouseleave={() => {
              isTickerHovered = false;
              tickerStart = Date.now();
            }}
          >
            <div class="relative h-6 flex-1 min-w-[220px] overflow-hidden flex items-center">
              {#key tickerIndex}
                <a
                  href={current.href}
                  data-sveltekit-preload-data="off"
                  in:fly={{ y: 4, opacity: 0, duration: 150, easing: quadOut }}
                  out:fly={{ y: -4, opacity: 0, duration: 150, easing: quadOut }}
                  class="absolute inset-0 flex items-center gap-2 text-sm font-medium text-foreground/90 hover:text-primary transition-colors"
                >
                  <span
                    class="h-2 w-2 rounded-full shrink-0 {current.attention
                      ? 'bg-amber-500'
                      : 'bg-primary/65'}"
                  ></span>
                  <span class="truncate">{current.text}</span>
                </a>
              {/key}
            </div>

            {#if insights.length > 1}
              <div class="flex items-center gap-1.5 shrink-0">
                {#each insights as insight, i (insight.id)}
                  <button
                    type="button"
                    class="cursor-pointer py-1.5 -my-1.5 focus:outline-none"
                    aria-label={insight.text}
                    onclick={() => goToInsight(i)}
                    onmouseenter={() => goToInsight(i)}
                  >
                    <div class="relative h-[2px] w-4 rounded-full bg-primary/15 overflow-hidden">
                      <div
                        class="absolute inset-0 bg-primary/60 rounded-full origin-left rtl:origin-right"
                        style="transform: scaleX({i === tickerIndex ? tickerProgress : 0});"
                      ></div>
                    </div>
                  </button>
                {/each}
              </div>
            {/if}
          </div>
        {/if}
        <div class="grid grid-cols-1 gap-3 @min-[33rem]/finance:grid-cols-3">
          {#each [
            { label: m.finance_overview_net(), value: treasury?.totals.net },
            { label: m.finance_overview_debits(), value: treasury?.totals.debits },
            { label: m.finance_overview_credits(), value: treasury?.totals.credits },
          ] as item (item.label)}
            <Card>
              <CardContent class="px-4 py-3.5">
                <dl>
                  <dt class="text-sm text-muted-foreground">{item.label}</dt>
                  <dd class="mt-1 break-words text-xl font-semibold tabular-nums"><bdi>{amount(item.value)}</bdi></dd>
                </dl>
              </CardContent>
            </Card>
          {/each}
        </div>
      </section>

      <section aria-label={treasury?.daily ? m.finance_overview_daily_movements() : m.finance_overview_monthly_movements()}>
        <Card>
          <CardContent class="px-5 py-4">
            {#if treasury?.periods.length}
              <div class="mb-4 flex flex-wrap gap-x-5 gap-y-2 text-xs text-muted-foreground" aria-hidden="true">
                <span class="flex items-center gap-2"><span class="size-2 rounded-full bg-primary"></span>{m.finance_overview_debits()}</span>
                <span class="flex items-center gap-2"><span class="size-2 rounded-full bg-muted-foreground"></span>{m.finance_overview_credits()}</span>
              </div>
              <ul class="max-h-72 space-y-3 overflow-auto">
                {#each treasury.periods as { date, movement } (date)}
                  <li class="grid grid-cols-[5rem_minmax(0,1fr)] items-center gap-3">
                    <span class="text-xs font-medium">{periodFormatter.format(new Date(`${date}T00:00:00Z`))}</span>
                    <div class="space-y-1.5">
                      {#each [{ label: m.finance_overview_debits(), value: movement.debits, tone: "bg-primary" }, { label: m.finance_overview_credits(), value: movement.credits, tone: "bg-muted-foreground" }] as series (series.label)}
                        <div class="grid grid-cols-[minmax(0,1fr)_minmax(5.5rem,30%)] items-center gap-3">
                          <div class="h-1.5 rounded-full bg-muted" aria-hidden="true">
                            <div class="h-full rounded-full {series.tone}" style:width={barWidth(series.value, treasury.chart_max)}></div>
                          </div>
                          <span class="break-words text-end text-xs tabular-nums">
                            <span class="sr-only">{series.label}</span> <bdi>{amount(series.value)}</bdi>
                          </span>
                        </div>
                      {/each}
                    </div>
                  </li>
                {/each}
              </ul>
            {:else}
              <p class="py-8 text-center text-sm text-muted-foreground">{m.finance_overview_no_movements()}</p>
            {/if}
          </CardContent>
        </Card>
      </section>

      {#if !centerId}
        <section class="flex flex-col gap-3" aria-label={m.finance_layout_nav_fees()}>
          <Card>
            <CardContent class="p-0">
              <dl class="grid grid-cols-2 @min-[45rem]/finance:grid-cols-4 divide-border/60">
                {#each [{ label: m.finance_overview_trend_invoiced(), value: amount(fees?.due) }, { label: m.finance_overview_trend_collected(), value: amount(fees?.paid) }, { label: m.finance_overview_outstanding_student_fees(), value: amount(fees?.balance) }, { label: m.finance_overview_performance_title(), value: Number(fees?.due) > 0 ? new Intl.NumberFormat(getLocale(), { style: "percent" }).format((fees?.collection_rate ?? 0) / 100) : "—" }] as item (item.label)}
                  <div class="border-e border-border/60 p-4 last:border-e-0">
                    <dt class="text-xs text-muted-foreground">{item.label}</dt>
                    <dd class="mt-1 text-lg font-semibold tabular-nums"><bdi>{item.value}</bdi></dd>
                  </div>
                {/each}
              </dl>
            </CardContent>
          </Card>
          <div class="grid gap-3 @min-[45rem]/finance:grid-cols-2">
            <Card>
              <a class="border-b border-border/60 px-5 py-3 text-sm font-medium hover:text-primary" href={localizeHref(`${basePath}/fees`)}>{m.finance_overview_late_students()}</a>
              <CardContent class="px-5 py-2">
                {#each debtors as debtor (debtor.student_id)}
                  <div class="flex justify-between gap-3 border-b border-border/60 py-3 text-sm last:border-b-0">
                    <div class="min-w-0">
                      <p class="truncate font-medium">{l(debtor.student_name_ar, debtor.student_name) || debtor.student_number || "—"}</p>
                    </div>
                    <div class="flex shrink-0 flex-wrap items-center justify-end gap-x-3 gap-y-1 text-end">
                      <span class="text-xs text-destructive">{m.finance_overview_days_overdue({ days: debtor.days_late })}</span>
                      <bdi class="font-medium tabular-nums">{amount(debtor.remaining)}</bdi>
                    </div>
                  </div>
                {:else}
                  <p class="py-5 text-sm text-muted-foreground">{m.finance_overview_no_late_students()}</p>
                {/each}
              </CardContent>
            </Card>
            <Card>
              <a class="border-b border-border/60 px-5 py-3 text-sm font-medium hover:text-primary" href={localizeHref(`${basePath}/fees`)}>{m.finance_overview_branch_receivables()}</a>
              <CardContent class="max-h-60 overflow-auto px-5 py-2">
                {#each branchDebts as branch (branch.id)}
                  <button type="button" class="flex w-full justify-between gap-3 border-b border-border/60 py-3 text-start text-sm last:border-b-0 hover:text-primary"
                    aria-pressed={branchId === branch.id} onclick={() => { branchId = branchId === branch.id ? "" : branch.id; }}>
                    <span>{l(branch.name_ar, branch.name)}</span><bdi class="font-medium tabular-nums">{amount(branch.balance)}</bdi>
                  </button>
                {:else}
                  <p class="py-5 text-sm text-muted-foreground">{m.finance_overview_no_branch_debts()}</p>
                {/each}
              </CardContent>
            </Card>
          </div>
        </section>
      {/if}
      <nav class="flex flex-wrap justify-center gap-2 pb-2" aria-label={m.finance_layout_panel_title()}>
        {#each quickLinks as item (item.path)}
          <a class="rounded-md border border-border bg-card px-3 py-2 text-xs font-medium hover:bg-muted"
            href={localizeHref(`${basePath}/${item.path}`)}>{item.label}</a>
        {/each}
      </nav>
    {/if}
  </div>
</div>
