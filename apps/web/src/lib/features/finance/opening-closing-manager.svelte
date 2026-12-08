<script lang="ts">
import { onMount } from "svelte";
import {
  api,
  extractErrorMessage,
  type AcademicCalendarDto,
  type AccountDto,
  type AccountBalanceDto,
  type CostCenterDto,
  type CurrencyDto,
  type OrgUnitDto,
} from "$lib/api";
import { formatCurrency, isAr, l } from "$lib/core/i18n";
import * as m from "$lib/paraglide/messages";
import { orgContext } from "$lib/stores/org-context.svelte";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
import { toast, LoadingIndicator, HoldButton } from "@orbis/ui";
import { Refresh } from "@orbis/icons";
import { OrbisGrid, type OrbisColumnDef } from "@orbis/svelte-grid";
import AccountSearchInput from "./components/account-search-input.svelte";
import SearchableSelect from "$lib/shared/components/searchable-select.svelte";
import CurrencySelector from "$lib/shared/components/currency-selector.svelte";

let { orgId }: { orgId: string } = $props();

let balances = $state<AccountBalanceDto[]>([]);
let accounts = $state<AccountDto[]>([]);
let currencies = $state<CurrencyDto[]>([]);
let costCenters = $state<CostCenterDto[]>([]);
let orgUnits = $state<OrgUnitDto[]>([]);
let calendars = $state<AcademicCalendarDto[]>([]);
let isLoading = $state(true);

// Filters
let filterCalendarId = $state<string | null>(null);
let filterOrgUnitId = $state<string | null>(null);
let filterCostCenterId = $state<string | null>(null);
let filterCurrency = $state<string>("");

// Opening Balance Form
let opAccountId = $state<string | null>(null);
let opCalendarId = $state<string | null>(null);
let opOrgUnitId = $state<string | null>(null);
let opCostCenterId = $state<string | null>(null);
let opCurrency = $state(orgContext.baseCurrency || "YER");
let opDebit = $state<number>(0);
let opCredit = $state<number>(0);
let isSavingOpening = $state(false);

// Calendar Closing
let closeCalendarId = $state<string | null>(null);
let retainedEarningsId = $state<string | null>(null);
let isClosing = $state(false);

const branches = $derived(
  orgUnits.filter((u) => u.is_active && u.unit_type === "branch"),
);
const equityAccounts = $derived(
  accounts.filter(
    (a) => a.is_active && a.account_type.toLowerCase() === "equity",
  ),
);
const accountsById = $derived(new Map(accounts.map((a) => [a.id, a])));

onMount(() => {
  void loadAll();
});

async function loadAll() {
  isLoading = true;
  try {
    const [balList, accList, curList, ccList, ouList, calList] =
      await Promise.all([
        api.listAccountBalances({
          calendar_id: filterCalendarId || undefined,
          org_unit_id: filterOrgUnitId || undefined,
          cost_center_id: filterCostCenterId || undefined,
          currency_code: filterCurrency || undefined,
        }),
        api.listAccounts(),
        api.listCurrencies(),
        api.listCostCenters().catch(() => []),
        api.listOrgUnits().catch(() => []),
        api.listacademicCalendars().catch(() => []),
      ]);
    balances = balList;
    accounts = accList;
    currencies = curList;
    costCenters = ccList;
    orgUnits = ouList;
    calendars = calList;
    if (!opCurrency)
      opCurrency = orgContext.baseCurrency || currencies[0]?.code || "YER";
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isLoading = false;
  }
}

async function handleSaveOpening(e: SubmitEvent) {
  e.preventDefault();
  if (!opAccountId) {
    toast.error(m.finance_ui_oc_select_account_first());
    return;
  }
  isSavingOpening = true;
  try {
    await api.setOpeningBalance({
      account_id: opAccountId,
      calendar_id: opCalendarId || null,
      org_unit_id: opOrgUnitId || null,
      cost_center_id: opCostCenterId || null,
      currency_code: opCurrency,
      opening_debit: opDebit || 0,
      opening_credit: opCredit || 0,
    });
    toast.success(m.finance_ui_oc_opening_saved());
    opDebit = 0;
    opCredit = 0;
    await loadAll();
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isSavingOpening = false;
  }
}

async function handleCloseCalendar() {
  if (!closeCalendarId || !retainedEarningsId) {
    toast.error(m.finance_ui_oc_close_required());
    return;
  }
  isClosing = true;
  try {
    await api.closeCalendarAccounting(closeCalendarId, retainedEarningsId);
    toast.success(m.finance_ui_oc_closed_success());
    await loadAll();
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isClosing = false;
  }
}

const gridSource = $derived(
  balances.map((b, idx) => {
    const acc = accountsById.get(b.account_id);
    const openNet = Number(b.opening_debit) - Number(b.opening_credit);
    const net = openNet + Number(b.period_debit) - Number(b.period_credit);
    const baseNet =
      Number(b.base_opening_debit) -
      Number(b.base_opening_credit) +
      (Number(b.base_period_debit) - Number(b.base_period_credit));
    return {
      ...b,
      __idx: idx + 1,
      account_display: acc
        ? `${acc.code} · ${l(acc.name_ar, acc.name)}`
        : b.account_id.slice(0, 8),
      opening_formatted: formatCurrency(openNet, b.currency_code),
      period_dr_formatted: formatCurrency(
        Number(b.period_debit),
        b.currency_code,
      ),
      period_cr_formatted: formatCurrency(
        Number(b.period_credit),
        b.currency_code,
      ),
      net_formatted: formatCurrency(net, b.currency_code),
      base_net_formatted: formatCurrency(
        baseNet,
        orgContext.baseCurrency || "YER",
      ),
    };
  }),
);

const columns = $derived<OrbisColumnDef[]>([
  {
    id: "__idx",
    prop: "__idx",
    header: "#",
    name: "#",
    width: 50,
    size: 50,
    readonly: true,
  },
  {
    id: "account_display",
    prop: "account_display",
    header: m.finance_ui_account(),
    name: "account",
    minWidth: 200,
    readonly: true,
  },
  {
    id: "currency_code",
    prop: "currency_code",
    header: m.finance_ui_currency(),
    name: "currency",
    width: 80,
    size: 80,
    readonly: true,
  },
  {
    id: "opening_formatted",
    prop: "opening_formatted",
    header: m.finance_ui_oc_col_opening(),
    name: "opening",
    width: 120,
    size: 120,
    align: "end",
    readonly: true,
  },
  {
    id: "period_dr_formatted",
    prop: "period_dr_formatted",
    header: m.finance_ui_oc_col_period_dr(),
    name: "period_dr",
    width: 120,
    size: 120,
    align: "end",
    readonly: true,
  },
  {
    id: "period_cr_formatted",
    prop: "period_cr_formatted",
    header: m.finance_ui_oc_col_period_cr(),
    name: "period_cr",
    width: 120,
    size: 120,
    align: "end",
    readonly: true,
  },
  {
    id: "net_formatted",
    prop: "net_formatted",
    header: m.finance_ui_oc_col_net(),
    name: "net",
    width: 130,
    size: 130,
    align: "end",
    readonly: true,
  },
  {
    id: "base_net_formatted",
    prop: "base_net_formatted",
    header: m.finance_ui_oc_col_base_net(),
    name: "base_net",
    width: 130,
    size: 130,
    align: "end",
    readonly: true,
  },
]);
</script>

<div class="flex h-full min-h-0 w-full flex-col gap-4 overflow-y-auto p-6 font-sans bg-background/50">
  <header class="flex items-center justify-between">
    <div>
      <h1 class="text-base font-bold text-foreground">
        {m.finance_ui_oc_title()}
      </h1>
      <p class="text-xs text-muted-foreground">
        {m.finance_ui_oc_subtitle()}
      </p>
    </div>
    <Button variant="ghost" size="icon-sm" onclick={loadAll} disabled={isLoading}>
      {#if isLoading}<LoadingIndicator size={14} />{:else}<Refresh size={14} />{/if}
    </Button>
  </header>

  <div class="grid grid-cols-1 gap-4 lg:grid-cols-2">
    <Card>
      <CardHeader class="py-3 px-4 border-b border-border/40">
        <CardTitle class="text-xs font-bold">
          {m.finance_ui_oc_set_opening()}
        </CardTitle>
      </CardHeader>
      <CardContent class="p-4">
        <form onsubmit={handleSaveOpening} class="space-y-3">
          <div>
            <Label class="text-xs font-semibold mb-1 block">{m.finance_ui_account()}</Label>
            <AccountSearchInput inlineResults bind:value={opAccountId} {accounts} />
          </div>
          <div class="grid grid-cols-2 gap-2 sm:grid-cols-3">
            <div>
              <CurrencySelector
                compact
                title={m.finance_ui_currency()}
                description=""
                bind:currentCurrency={opCurrency}
                currencyOptions={currencies}
              />
            </div>
            <div>
              <Label class="text-xs font-semibold mb-1 block">{m.finance_ui_oc_opening_dr()}</Label>
              <Input type="number" step="any" min="0" bind:value={opDebit} class="h-8 text-xs font-mono" />
            </div>
            <div>
              <Label class="text-xs font-semibold mb-1 block">{m.finance_ui_oc_opening_cr()}</Label>
              <Input type="number" step="any" min="0" bind:value={opCredit} class="h-8 text-xs font-mono" />
            </div>
          </div>
          <div class="grid grid-cols-1 gap-2 sm:grid-cols-3">
            <SearchableSelect
              size="sm"
              bind:value={opCalendarId}
              items={calendars}
              allowClear
              placeholder={m.finance_ui_oc_any_calendar()}
              getItemValue={(c) => c.id ?? ""}
              getItemLabel={(c) => l(c.name_ar, c.name) ?? ""}
            />
            <SearchableSelect
              size="sm"
              bind:value={opOrgUnitId}
              items={branches}
              allowClear
              placeholder={m.finance_ui_oc_any_branch()}
              getItemValue={(b) => b.id ?? ""}
              getItemLabel={(b) => l(b.name_ar, b.name) ?? ""}
            />
            <SearchableSelect
              size="sm"
              bind:value={opCostCenterId}
              items={costCenters}
              allowClear
              placeholder={m.finance_ui_oc_no_cost_center()}
              getItemValue={(cc) => cc.id}
              getItemLabel={(cc) => `${cc.code} · ${l(cc.name_ar, cc.name) ?? ""}`}
            />
          </div>
          <div class="flex justify-end">
            <Button type="submit" size="sm" class="h-8 text-xs font-bold" disabled={isSavingOpening}>
              {isSavingOpening ? m.finance_ui_saving() : m.finance_ui_oc_save_opening()}
            </Button>
          </div>
        </form>
      </CardContent>
    </Card>

    <Card>
      <CardHeader class="py-3 px-4 border-b border-border/40">
        <CardTitle class="text-xs font-bold">
          {m.finance_ui_oc_close_calendar_title()}
        </CardTitle>
      </CardHeader>
      <CardContent class="p-4 space-y-3">
        <p class="text-xs text-muted-foreground">
          {m.finance_ui_oc_close_calendar_desc()}
        </p>
        <div>
          <Label class="text-xs font-semibold mb-1 block">{m.finance_ui_oc_calendar_label()}</Label>
          <SearchableSelect
            size="sm"
            bind:value={closeCalendarId}
            items={calendars.filter((c) => c.status !== "closed")}
            placeholder={m.finance_ui_oc_select_calendar()}
            getItemValue={(c) => c.id ?? ""}
            getItemLabel={(c) => l(c.name_ar, c.name) ?? ""}
          />
        </div>
        <div>
          <Label class="text-xs font-semibold mb-1 block">{m.finance_ui_oc_retained_earnings()}</Label>
          <AccountSearchInput inlineResults bind:value={retainedEarningsId} accounts={equityAccounts} />
        </div>
        <div class="flex justify-end pt-1">
          <HoldButton
            variant="destructive"
            disabled={isClosing || !closeCalendarId || !retainedEarningsId}
            oncomplete={handleCloseCalendar}
          >
            {m.finance_ui_oc_hold_to_close()}
          </HoldButton>
        </div>
      </CardContent>
    </Card>
  </div>

  <Card class="flex flex-1 min-h-[280px] flex-col overflow-hidden">
    <CardHeader class="py-3 px-4 border-b border-border/40 flex flex-row flex-wrap items-center justify-between gap-2">
      <CardTitle class="text-xs font-bold">
        {m.finance_ui_oc_balances_title({ count: String(balances.length) })}
      </CardTitle>
      <div class="flex flex-wrap items-center gap-2">
        <div class="w-40">
          <SearchableSelect
            size="sm"
            bind:value={filterCalendarId}
            items={calendars}
            showAllOption
            allOptionLabel={m.finance_ui_oc_all_calendars()}
            getItemValue={(c) => c.id ?? ""}
            getItemLabel={(c) => l(c.name_ar, c.name) ?? ""}
            onchange={() => loadAll()}
          />
        </div>
        <div class="w-40">
          <SearchableSelect
            size="sm"
            bind:value={filterOrgUnitId}
            items={branches}
            showAllOption
            allOptionLabel={m.finance_ui_oc_all_branches()}
            getItemValue={(b) => b.id ?? ""}
            getItemLabel={(b) => l(b.name_ar, b.name) ?? ""}
            onchange={() => loadAll()}
          />
        </div>
        <div class="w-44">
          <SearchableSelect
            size="sm"
            bind:value={filterCostCenterId}
            items={costCenters}
            showAllOption
            allOptionLabel={m.finance_ui_oc_all_cost_centers()}
            getItemValue={(cc) => cc.id}
            getItemLabel={(cc) => `${cc.code} · ${l(cc.name_ar, cc.name) ?? ""}`}
            onchange={() => loadAll()}
          />
        </div>
        <div class="w-32">
          <SearchableSelect
            size="sm"
            bind:value={filterCurrency}
            items={currencies}
            showAllOption
            allOptionLabel={m.finance_ui_oc_all_currencies()}
            getItemValue={(c) => c.code}
            getItemLabel={(c) => c.code}
            onchange={() => loadAll()}
          />
        </div>
      </div>
    </CardHeader>
    <CardContent class="flex-1 min-h-0 p-0 overflow-hidden">
      <OrbisGrid
        {columns}
        source={gridSource}
        loading={isLoading}
        clientQuery
        showSearch={false}
        rtl={isAr()}
        readonly
        emptyTitle={m.finance_ui_oc_empty()}
      />
    </CardContent>
  </Card>
</div>
