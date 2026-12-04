<script lang="ts">
import { onMount } from "svelte";
import { replaceState } from "$app/navigation";
import { page } from "$app/state";
import * as m from "$lib/paraglide/messages";
import { formatCurrency, formatDate, isAr, l } from "$lib/core/i18n";
import { Button } from "@orbis/ui/button";
import { Label } from "@orbis/ui/label";
import { LoadingIndicator } from "@orbis/ui";
import {
  OrbisGrid,
  downloadText,
  type OrbisColumnDef,
} from "@orbis/svelte-grid";
import AccountSearchInput from "./components/account-search-input.svelte";
import DateRangeFilter from "$lib/shared/components/date-range-filter.svelte";
import {
  getDateRangeForPreset,
  type DateRangeFilterValue,
} from "$lib/shared/components/date-range";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { openPrintDialog } from "$lib/stores/print.svelte";
import { createAccountsQuery, createAccountStatementQuery } from "./queries";
import type {
  StatementCurrencyBreakdownDto,
  StatementFilterParams,
} from "$lib/api";

let { orgId, accountId }: { orgId: string; accountId?: string } = $props();

const accountsQuery = createAccountsQuery(() => orgId);
const accounts = $derived(accountsQuery.data ?? []);
const parentIds = $derived(
  new Set(accounts.map((account) => account.parent_id)),
);
const postingAccounts = $derived(
  accounts.filter((account) => account.is_active && !parentIds.has(account.id)),
);

type SavedView = {
  account: string | null;
  currency: string;
  range: DateRangeFilterValue;
  search: string;
};

const allCurrencies = "all";
const storageKey = $derived(`orbis:account-statement:${orgId}`);
let ready = $state(false);
let accountPreference = $state<string | null>(null);
let currencyPreference = $state(allCurrencies);
let dateRange = $state(getDateRangeForPreset("this_month"));
let movementSearch = $state("");

onMount(() => {
  try {
    const saved = JSON.parse(
      sessionStorage.getItem(storageKey) ?? "null",
    ) as Partial<SavedView> | null;
    accountPreference =
      accountId ?? (typeof saved?.account === "string" ? saved.account : null);
    if (
      saved?.range &&
      ["today", "this_month", "year_to_date", "custom"].includes(
        saved.range.preset,
      ) &&
      [saved.range.fromDate, saved.range.toDate].every(
        (date) =>
          typeof date === "string" &&
          (!date || /^\d{4}-\d{2}-\d{2}$/.test(date)),
      )
    ) {
      dateRange = saved.range;
    }
    if (
      accountPreference === saved?.account &&
      typeof saved?.currency === "string"
    )
      currencyPreference = saved.currency;
    if (
      accountPreference === saved?.account &&
      typeof saved?.search === "string"
    )
      movementSearch = saved.search;
  } catch {
    accountPreference = accountId ?? null;
  }
  ready = true;
});

function saveView() {
  const saved: SavedView = {
    account: accountPreference,
    currency: currencyPreference,
    range: dateRange,
    search: movementSearch,
  };
  try {
    sessionStorage.setItem(storageKey, JSON.stringify(saved));
  } catch {
    // The current view continues to work when browser storage is unavailable.
  }
}

$effect(() => {
  if (ready) saveView();
});

function selectAccount(id: string | null) {
  accountPreference = id;
  currencyPreference = allCurrencies;
  movementSearch = "";
  if (
    page.url.searchParams.has("account") &&
    page.url.searchParams.get("account") !== id
  ) {
    const url = new URL(page.url);
    url.searchParams.delete("account");
    saveView();
    replaceState(url, page.state);
  }
}

const account = $derived(
  postingAccounts.find((entry) => entry.id === accountPreference),
);

const invalidRange = $derived(
  Boolean(
    dateRange.fromDate &&
      dateRange.toDate &&
      dateRange.fromDate > dateRange.toDate,
  ),
);
const filter = $derived<StatementFilterParams>({
  account_id: account?.id,
  all_currencies: true,
  start_date: dateRange.fromDate || undefined,
  end_date: dateRange.toDate || undefined,
});
const statementQuery = createAccountStatementQuery(
  () => filter,
  () => Boolean(ready && orgId && account && !invalidRange),
);
const statement = $derived(
  account && !invalidRange ? statementQuery.data : undefined,
);
const breakdown = $derived(statement?.currency_breakdown ?? []);
const currency = $derived(
  breakdown.some((item) => item.currency === currencyPreference)
    ? currencyPreference
    : allCurrencies,
);
const visibleStatements = $derived(
  currency === allCurrencies
    ? breakdown
    : breakdown.filter((item) => item.currency === currency),
);
const printableStatements = $derived(
  visibleStatements.filter(
    (item) =>
      item.transactions.length > 0 ||
      Number(item.opening_balance) !== 0 ||
      Number(item.closing_balance) !== 0,
  ),
);
const didNotReturnBreakdown = $derived(
  Boolean(statement && !statement.currency_breakdown),
);
const loading = $derived(
  !ready ||
    accountsQuery.isPending ||
    Boolean(account && !invalidRange && statementQuery.isPending),
);
const failed = $derived(
  accountsQuery.isError ||
    didNotReturnBreakdown ||
    Boolean(account && !invalidRange && statementQuery.isError),
);
const busy = $derived(
  accountsQuery.isFetching || Boolean(account && statementQuery.isFetching),
);

async function reload() {
  await accountsQuery.refetch();
  if (account && !invalidRange) await statementQuery.refetch();
}

function statementRows(item: StatementCurrencyBreakdownDto) {
  return item.transactions.map((movement, index) => ({
    ...movement,
    id: `${item.currency}-${movement.id}-${index}`,
    currency: item.currency,
    // The accounting date has no time zone.
    accountingDate: `${movement.date}T00:00:00`,
    ref: movement.reference_number,
    description: l(movement.description_ar, movement.description) || "—",
    debit: Number(movement.debit) || null,
    credit: Number(movement.credit) || null,
    balance: Number(movement.running_balance),
    amounts: [movement.debit, movement.credit, movement.running_balance],
  }));
}

const rows = $derived(
  visibleStatements
    .flatMap(statementRows)
    .sort((first, second) => first.date.localeCompare(second.date)),
);

const columns = $derived<OrbisColumnDef[]>([
  {
    prop: "accountingDate",
    name: m.finance_ui_date(),
    type: "date",
    width: 114,
    sortable: true,
    pin: "colPinStart",
  },
  {
    prop: "ref",
    name: m.finance_ui_reference_voucher_number(),
    width: 142,
    sortable: true,
  },
  {
    prop: "description",
    name: m.finance_ui_movement_description(),
    width: 260,
    flex: 1,
    sortable: true,
  },
  {
    prop: "debit",
    name: m.finance_ui_debit(),
    type: "decimal",
    width: 128,
    sortable: true,
    cellClass: "tabular-nums",
  },
  {
    prop: "credit",
    name: m.finance_ui_credit(),
    type: "decimal",
    width: 128,
    sortable: true,
    cellClass: "tabular-nums",
  },
  {
    prop: "currency",
    name: m.finance_ui_currency(),
    width: 86,
    sortable: true,
  },
  {
    prop: "balance",
    name: m.finance_ui_running_balance(),
    type: "decimal",
    width: 145,
    sortable: true,
    cellClass: "font-semibold tabular-nums",
  },
]);

function totals(item: StatementCurrencyBreakdownDto) {
  return [
    {
      label: m.finance_statement_opening_balance(),
      value: item.opening_balance,
    },
    { label: m.finance_ui_debit(), value: item.total_debit },
    { label: m.finance_ui_credit(), value: item.total_credit },
    {
      label: m.finance_statement_closing_balance(),
      value: item.closing_balance,
    },
  ];
}

function exportPeriod() {
  if (!statement || !account || !rows.length || failed) return;
  const header = [
    m.finance_ui_date(),
    m.finance_ui_reference(),
    m.finance_ui_description(),
    m.finance_ui_debit(),
    m.finance_ui_credit(),
    m.finance_ui_running_balance(),
    m.finance_ui_currency(),
  ];
  const movements = rows.map((row) => [
    row.date,
    row.ref,
    row.description,
    ...row.amounts,
    row.currency,
  ]);
  const csv = [header, ...movements]
    .map((record) =>
      record
        .map((value, column) => {
          // Keep user-entered references and descriptions as text in spreadsheets.
          const safe =
            (column === 1 || column === 2) &&
            typeof value === "string" &&
            /^\s*[=+\-@]/.test(value)
              ? `'${value}`
              : String(value);
          return `"${safe.replaceAll('"', '""')}"`;
        })
        .join(","),
    )
    .join("\r\n");
  downloadText(
    `statement-${account.code}-${currency}.csv`,
    `\ufeff${csv}`,
    "text/csv;charset=utf-8",
  );
}

function printPeriod() {
  if (!account || failed || !printableStatements.length) return;
  const selectedAccount = account;
  const label = `${account.code} · ${l(account.name_ar, account.name)}`;
  const contexts = printableStatements.map((item) => {
    const code = item.currency;
    const monetary = (value: number | string) =>
      formatCurrency(Number(value), code);
    const movements = statementRows(item);
    return {
      account: {
        id: selectedAccount.id,
        code: selectedAccount.code,
        name: selectedAccount.name,
        nameAr: selectedAccount.name_ar || selectedAccount.name,
        currency: code,
        type: selectedAccount.account_type,
      },
      period: {
        startDate: dateRange.fromDate || null,
        endDate: dateRange.toDate || null,
        startDateFormatted: dateRange.fromDate
          ? formatDate(dateRange.fromDate)
          : "—",
        endDateFormatted: dateRange.toDate ? formatDate(dateRange.toDate) : "—",
      },
      summary: {
        currency: code,
        openingBalance: Number(item.opening_balance),
        totalDebit: Number(item.total_debit),
        totalCredit: Number(item.total_credit),
        closingBalance: Number(item.closing_balance),
        openingBalanceFormatted: monetary(item.opening_balance),
        totalDebitFormatted: monetary(item.total_debit),
        totalCreditFormatted: monetary(item.total_credit),
        closingBalanceFormatted: monetary(item.closing_balance),
        movementCount: movements.length,
      },
      rows: movements.map((row, index) => ({
        index: index + 1,
        date: formatDate(row.date),
        ref: row.ref,
        description: row.description,
        debit: row.debit,
        credit: row.credit,
        balance: row.balance,
        debitFormatted: row.debit === null ? "—" : monetary(row.debit),
        creditFormatted: row.credit === null ? "—" : monetary(row.credit),
        balanceFormatted: monetary(row.balance),
      })),
    };
  });
  openPrintDialog(
    "statement",
    contexts.map(() => selectedAccount.id),
    contexts.map((context) => `${label} · ${context.summary.currency}`),
    {
      documentType: "STATEMENT",
      contexts,
    },
  );
}
</script>

<div dir={isAr() ? "rtl" : "ltr"} class="flex h-full min-h-0 flex-col overflow-auto bg-background p-3 sm:p-4">
  <section class="flex min-h-full min-w-0 flex-1 flex-col overflow-hidden rounded-lg border bg-card" aria-label={m.finance_ui_account_statement()}>
    <header class="shrink-0 space-y-3 border-b px-3 py-3">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <h1 class="text-base font-semibold">{m.finance_ui_account_statement()}</h1>
        <div class="flex flex-wrap items-center gap-1">
          <Button variant="ghost" size="sm" onclick={reload} disabled={busy}>
            {#if busy}<LoadingIndicator size={13} />{/if}
            {m.common_control_refresh()}
          </Button>
          <Button variant="outline" size="sm" onclick={exportPeriod} disabled={!rows.length || failed}>{m.finance_statement_export_period()}</Button>
          <Button variant="outline" size="sm" onclick={printPeriod} disabled={!printableStatements.length || failed}>{m.finance_statement_print_period()}</Button>
        </div>
      </div>

      <div class="flex flex-wrap items-end gap-x-3 gap-y-2">
        <div class="min-w-0 flex-[1_1_16rem] sm:max-w-sm">
          <Label for="statement-account" class="mb-1 block text-xs">{m.finance_ui_account_name()}</Label>
          <AccountSearchInput
            id="statement-account"
            accounts={postingAccounts}
            value={account?.id ?? null}
            clearOnEmpty
            disabled={!ready || accountsQuery.isPending}
            placeholder={m.finance_ui_account_statement_account_placeholder()}
            onchange={selectAccount}
            class="w-full"
          />
        </div>
        <DateRangeFilter bind:value={dateRange} />
        {#if account}
          <div class="min-w-32">
            <Label for="statement-currency" class="mb-1 block text-xs">{m.finance_ui_currency()}</Label>
            <Select type="single" value={currency} onValueChange={(value) => { currencyPreference = value || allCurrencies; }}>
              <SelectTrigger id="statement-currency" class="h-8 w-full">
                {currency === allCurrencies ? m.finance_statement_all_currencies() : currency}
              </SelectTrigger>
              <SelectContent>
                <SelectItem value={allCurrencies}>{m.finance_statement_all_currencies()}</SelectItem>
                {#each breakdown as item (item.currency)}
                  <SelectItem value={item.currency}>{item.currency}</SelectItem>
                {/each}
              </SelectContent>
            </Select>
          </div>
        {/if}
      </div>
    </header>

    {#if invalidRange}
      <p role="alert" class="p-4 text-sm text-destructive">{m.finance_statement_invalid_date_range()}</p>
    {:else if failed}
      <div class="flex flex-wrap items-center gap-2 p-4 text-sm" role="alert">
        {m.finance_ui_account_statement_load_failed()}
        <Button variant="outline" size="sm" disabled={busy} onclick={reload}>{m.common_retry()}</Button>
      </div>
    {:else}
      {#if visibleStatements.length}
        <div class="max-h-56 shrink-0 divide-y overflow-auto border-b">
          {#each visibleStatements as item (item.currency)}
            <div class="grid grid-cols-2 gap-x-3 gap-y-2 px-3 py-2 sm:grid-cols-[auto_repeat(4,minmax(0,1fr))] sm:items-center">
              <bdi class="col-span-2 text-sm font-semibold sm:col-span-1">{item.currency}</bdi>
              <dl class="contents">
                {#each totals(item) as total (total.label)}
                  <div class="min-w-0">
                    <dt class="text-xs text-muted-foreground">{total.label}</dt>
                    <dd class="font-semibold tabular-nums"><bdi>{formatCurrency(Number(total.value), item.currency)}</bdi></dd>
                  </div>
                {/each}
              </dl>
            </div>
          {/each}
        </div>
      {/if}

      <div class="min-h-64 flex-1">
        {#key account?.id}
          <OrbisGrid
            {columns}
            source={rows}
            {loading}
            clientQuery
            headerSort
            rtl={isAr()}
            readonly
            rowSize={32}
            headerRowSize={34}
            bind:search={movementSearch}
            searchPlaceholder={m.finance_statement_search_movements()}
            emptyTitle={account ? m.finance_ui_no_account_movements() : m.finance_ui_account_statement_account_placeholder()}
          />
        {/key}
      </div>
    {/if}
  </section>
</div>
