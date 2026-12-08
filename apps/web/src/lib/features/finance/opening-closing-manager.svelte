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
import { toast, LoadingIndicator, HoldButton } from "@orbis/ui";
import { LockClosed, Plus, Refresh, XMark } from "@orbis/icons";
import { OrbisGrid, type OrbisColumnDef } from "@orbis/svelte-grid";
import AccountSearchInput from "./components/account-search-input.svelte";
import FinanceInlineFormCard from "./components/finance-inline-form-card.svelte";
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

// Active inline panel: null | "opening" | "closing"
let activePanel = $state<"opening" | "closing" | null>(null);
let formError = $state("");

// Filters ("all" sentinel from SearchableSelect must map to undefined)
let filterCalendarId = $state<string | null>("all");
let filterOrgUnitId = $state<string | null>("all");
let filterCostCenterId = $state<string | null>("all");
let filterCurrency = $state<string | null>("all");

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

function normalizeFilter(val: string | null | undefined): string | undefined {
  if (!val || val === "all") return undefined;
  return val;
}

onMount(() => {
  void loadAll();
});

async function loadAll() {
  isLoading = true;
  try {
    const [balList, accList, curList, ccList, ouList, calList] =
      await Promise.all([
        api.listAccountBalances({
          calendar_id: normalizeFilter(filterCalendarId),
          org_unit_id: normalizeFilter(filterOrgUnitId),
          cost_center_id: normalizeFilter(filterCostCenterId),
          currency_code: normalizeFilter(filterCurrency),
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
    if (!opCurrency) {
      opCurrency = orgContext.baseCurrency || currencies[0]?.code || "YER";
    }
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isLoading = false;
  }
}

function clearOpeningForm() {
  opAccountId = null;
  opDebit = 0;
  opCredit = 0;
  formError = "";
}

async function handleSaveOpening(continueEntry: boolean) {
  if (isSavingOpening) return;
  formError = "";
  if (!opAccountId) {
    formError = m.finance_ui_oc_select_account_first();
    return;
  }
  isSavingOpening = true;
  try {
    await api.setOpeningBalance({
      account_id: opAccountId,
      calendar_id: normalizeFilter(opCalendarId) ?? null,
      org_unit_id: normalizeFilter(opOrgUnitId) ?? null,
      cost_center_id: normalizeFilter(opCostCenterId) ?? null,
      currency_code: opCurrency,
      opening_debit: opDebit || 0,
      opening_credit: opCredit || 0,
    });
    toast.success(m.finance_ui_oc_opening_saved());
    clearOpeningForm();
    if (!continueEntry) activePanel = null;
    await loadAll();
  } catch (err) {
    formError = extractErrorMessage(err);
  } finally {
    isSavingOpening = false;
  }
}

async function handleCloseCalendar() {
  formError = "";
  if (!closeCalendarId || !retainedEarningsId) {
    formError = m.finance_ui_oc_close_required();
    return;
  }
  isClosing = true;
  try {
    await api.closeCalendarAccounting(closeCalendarId, retainedEarningsId);
    toast.success(m.finance_ui_oc_closed_success());
    activePanel = null;
    await loadAll();
  } catch (err) {
    formError = extractErrorMessage(err);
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
    minWidth: 220,
    readonly: true,
  },
  {
    id: "currency_code",
    prop: "currency_code",
    header: m.finance_ui_currency(),
    name: "currency",
    width: 85,
    size: 85,
    readonly: true,
  },
  {
    id: "opening_formatted",
    prop: "opening_formatted",
    header: m.finance_ui_oc_col_opening(),
    name: "opening",
    width: 130,
    size: 130,
    align: "end",
    readonly: true,
  },
  {
    id: "period_dr_formatted",
    prop: "period_dr_formatted",
    header: m.finance_ui_oc_col_period_dr(),
    name: "period_dr",
    width: 130,
    size: 130,
    align: "end",
    readonly: true,
  },
  {
    id: "period_cr_formatted",
    prop: "period_cr_formatted",
    header: m.finance_ui_oc_col_period_cr(),
    name: "period_cr",
    width: 130,
    size: 130,
    align: "end",
    readonly: true,
  },
  {
    id: "net_formatted",
    prop: "net_formatted",
    header: m.finance_ui_oc_col_net(),
    name: "net",
    width: 140,
    size: 140,
    align: "end",
    readonly: true,
  },
  {
    id: "base_net_formatted",
    prop: "base_net_formatted",
    header: m.finance_ui_oc_col_base_net(),
    name: "base_net",
    width: 140,
    size: 140,
    align: "end",
    readonly: true,
  },
]);
</script>

<div class="flex h-full min-h-0 w-full flex-col overflow-hidden p-6 font-sans bg-background/50">
  <div class="flex min-h-0 w-full flex-1 flex-col gap-4">
    <header class="flex shrink-0 flex-wrap items-center justify-between gap-3">
      <div class="flex items-center gap-2">
        <Button
          variant={activePanel === "opening" ? "secondary" : "default"}
          size="sm"
          class="h-8 px-3 text-xs font-bold shrink-0 gap-1.5"
          onclick={() => {
            formError = "";
            activePanel = activePanel === "opening" ? null : "opening";
          }}
        >
          {#if activePanel === "opening"}
            <XMark size={14} />
            <span>{m.finance_ui_cancel()}</span>
          {:else}
            <Plus size={14} />
            <span>{m.finance_ui_oc_set_opening()}</span>
          {/if}
        </Button>

        <Button
          variant={activePanel === "closing" ? "secondary" : "outline"}
          size="sm"
          class="h-8 px-3 text-xs font-bold shrink-0 gap-1.5"
          onclick={() => {
            formError = "";
            activePanel = activePanel === "closing" ? null : "closing";
          }}
        >
          {#if activePanel === "closing"}
            <XMark size={14} />
            <span>{m.finance_ui_cancel()}</span>
          {:else}
            <LockClosed size={14} />
            <span>{m.finance_ui_oc_close_calendar_title()}</span>
          {/if}
        </Button>
      </div>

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
        <div class="w-36">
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
        <div class="w-40">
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
        <div class="w-28">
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
        <Button variant="ghost" size="icon-sm" onclick={loadAll} disabled={isLoading}>
          {#if isLoading}<LoadingIndicator size={14} />{:else}<Refresh size={14} />{/if}
        </Button>
      </div>
    </header>

    {#if activePanel === "opening"}
      <FinanceInlineFormCard
        title={m.finance_ui_oc_set_opening()}
        busy={isSavingOpening}
        errorMessage={formError}
        repeatable
        onsave={handleSaveOpening}
        onclose={() => { activePanel = null; formError = ""; }}
      >
        <div class="grid grid-cols-1 gap-3 sm:grid-cols-12">
          <div class="sm:col-span-5">
            <Label class="text-xs font-semibold mb-1 block">{m.finance_ui_account()}</Label>
            <AccountSearchInput inlineResults bind:value={opAccountId} {accounts} />
          </div>
          <div class="sm:col-span-3">
            <CurrencySelector
              compact
              title={m.finance_ui_currency()}
              description=""
              bind:currentCurrency={opCurrency}
              currencyOptions={currencies}
            />
          </div>
          <div class="sm:col-span-2">
            <Label class="text-xs font-semibold mb-1 block">{m.finance_ui_oc_opening_dr()}</Label>
            <Input type="number" step="any" min="0" bind:value={opDebit} class="h-8 text-xs font-mono" />
          </div>
          <div class="sm:col-span-2">
            <Label class="text-xs font-semibold mb-1 block">{m.finance_ui_oc_opening_cr()}</Label>
            <Input type="number" step="any" min="0" bind:value={opCredit} class="h-8 text-xs font-mono" />
          </div>
        </div>
        <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <div>
            <Label class="text-xs font-semibold mb-1 block">{m.finance_ui_oc_calendar_label()}</Label>
            <SearchableSelect
              size="sm"
              bind:value={opCalendarId}
              items={calendars}
              allowClear
              placeholder={m.finance_ui_oc_any_calendar()}
              getItemValue={(c) => c.id ?? ""}
              getItemLabel={(c) => l(c.name_ar, c.name) ?? ""}
            />
          </div>
          <div>
            <Label class="text-xs font-semibold mb-1 block">{m.finance_ui_cc_branch()}</Label>
            <SearchableSelect
              size="sm"
              bind:value={opOrgUnitId}
              items={branches}
              allowClear
              placeholder={m.finance_ui_oc_any_branch()}
              getItemValue={(b) => b.id ?? ""}
              getItemLabel={(b) => l(b.name_ar, b.name) ?? ""}
            />
          </div>
          <div>
            <Label class="text-xs font-semibold mb-1 block">{m.finance_ui_je_cost_center()}</Label>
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
        </div>

        {#snippet actions(continueButton)}
          <div class="flex justify-end gap-2">
            <Button type="button" variant="ghost" size="sm" class="h-8 text-xs" onclick={clearOpeningForm}>
              {m.finance_ui_clear()}
            </Button>
            <Button type="submit" size="sm" class="h-8 text-xs font-bold px-4" disabled={isSavingOpening}>
              {isSavingOpening ? m.finance_ui_saving() : m.finance_ui_oc_save_opening()}
            </Button>
            {@render continueButton?.()}
          </div>
        {/snippet}
      </FinanceInlineFormCard>
    {:else if activePanel === "closing"}
      <FinanceInlineFormCard
        title={m.finance_ui_oc_close_calendar_title()}
        busy={isClosing}
        errorMessage={formError}
        onsave={async () => { await handleCloseCalendar(); }}
        onclose={() => { activePanel = null; formError = ""; }}
      >
        <p class="text-xs text-muted-foreground">
          {m.finance_ui_oc_close_calendar_desc()}
        </p>
        <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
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
        </div>

        {#snippet actions()}
          <div class="flex justify-end">
            <HoldButton
              variant="destructive"
              disabled={isClosing || !closeCalendarId || !retainedEarningsId}
              oncomplete={handleCloseCalendar}
            >
              {m.finance_ui_oc_hold_to_close()}
            </HoldButton>
          </div>
        {/snippet}
      </FinanceInlineFormCard>
    {/if}

    <div class="flex-1 min-h-0 overflow-hidden">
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
    </div>
  </div>
</div>
