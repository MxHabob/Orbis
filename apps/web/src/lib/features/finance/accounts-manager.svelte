<script lang="ts">
import { effectiveContext } from "$lib/stores";
import CashierCashAccounts from "./components/cashier-cash-accounts.svelte";
import { LoadingIndicator } from "@orbis/ui";
import * as m from "$lib/paraglide/messages";
import { tick } from "svelte";
import { useQueryClient } from "@tanstack/svelte-query";
import { api, extractErrorMessage, queryKeys, type AccountDto } from "$lib/api";
import { orgContext } from "$lib/stores/org-context.svelte";
import { Skeleton } from "@orbis/ui/skeleton";
import { Button } from "@orbis/ui/button";
import { Sheet, SheetContent, SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import { treasuryKind } from "./treasury-policy";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { Badge } from "@orbis/ui/badge";
import { Card, CardHeader, CardTitle, CardContent } from "@orbis/ui/card";
import { toast } from "@orbis/ui";
import { confirmStore } from "$lib/stores";
import {
  Plus,
  BuildingLibrary,
  Refresh,
  Download,
  Search,
  XMark,
  CheckCircle,
  ArrowRightTag,
  Trash,
} from "@orbis/icons";
import { getLocale, localizeHref } from "$lib/paraglide/runtime";
import { formatCurrency, formatDate, isAr, l } from "$lib/core/i18n";
import {
  OrbisGrid,
  type GridActionEvent,
  type OrbisColumnDef,
} from "@orbis/svelte-grid";
import { financeRecordColumn } from "./record-presentation";
import AccountTree from "./components/account-tree.svelte";
import AccountSearchInput from "./components/account-search-input.svelte";
import {
  buildAccountTree,
  canParentAccount,
  nextAccountCode,
} from "./account-hierarchy";
import CurrencySelector from "$lib/shared/components/currency-selector.svelte";
import { FilterTrigger, type UniversalFilter } from "@orbis/ui/filter-builder";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { accountFilterFields } from "$lib/core/filter-configs";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { suggestLocalTranslation } from "$lib/shared/translation/local-engine";
import {
  createAccountsQuery,
  createCurrenciesQuery,
} from "$lib/features/finance/queries";

let { orgId }: { orgId: string } = $props();

// ── State ──────────────────────────────────────────────────────────────
const queryClient = useQueryClient();
const accountsQuery = createAccountsQuery(() => orgId);
const currenciesQuery = createCurrenciesQuery(() => orgId);
const allAccounts = $derived(accountsQuery.data ?? []);
const currencies = $derived(currenciesQuery.data ?? []);
const baseCurrency = $derived(orgContext.baseCurrency || "");
const isLoading = $derived(
  accountsQuery.isLoading || currenciesQuery.isLoading,
);
const isRefreshing = $derived(
  accountsQuery.isFetching || currenciesQuery.isFetching,
);
let isSubmitting = $state(false);
let formError = $state("");
let nameField = $state<HTMLInputElement | null>(null);
const canWrite = $derived(effectiveContext.hasPermission("finance:write"));
let viewMode = $state<"tree" | "grid">("tree");
let searchQuery = $state("");

// ── Master / Selected Account Form State ──────────────────────────────
let selectedAccountId = $state<string | null>(null);
const selectedAccount = $derived(
  allAccounts.find((account) => account.id === selectedAccountId) ??
    allAccounts[0] ??
    null,
);
let isAddingNew = $state(false);
const createParent = $derived(
  viewMode === "tree" && selectedAccount && canParentAccount(selectedAccount)
    ? selectedAccount
    : null,
);
let assignmentCashbox = $state<AccountDto | null>(null);
let assignmentOpen = $state(false);

function openCashboxAssignment(account: AccountDto) {
  assignmentCashbox = account;
  assignmentOpen = true;
}

// Form Fields
let formParentId = $state<string | null>(null);
let formCode = $state("");
let formNameAr = $state("");
let formNameEn = $state("");
let formAccountType = $state("asset"); // asset | liability | equity | revenue | expense
let formSubType = $state("general");
const accountCategories = [
  { id: "asset", label: m.finance_ui_account_type_asset_numbered },
  { id: "liability", label: m.finance_ui_account_type_liability_numbered },
  { id: "equity", label: m.finance_ui_account_type_equity_numbered },
  { id: "revenue", label: m.finance_ui_account_type_revenue_numbered },
  { id: "expense", label: m.finance_ui_account_type_expense_numbered },
];
const accountSubtypes = [
  { id: "general", label: m.finance_ui_account_type_general },
  { id: "cash", category: "asset", label: m.finance_ui_cash_treasury },
  { id: "bank", category: "asset", label: m.finance_ui_account_type_bank },
  {
    id: "gateway_clearing",
    category: "asset",
    label: m.finance_ui_account_type_gateway_clearing,
  },
  {
    id: "customer",
    category: "asset",
    label: m.finance_ui_account_type_customer_student,
  },
  {
    id: "supplier",
    category: "liability",
    label: m.finance_ui_account_type_supplier,
  },
  { id: "employee", label: m.finance_ui_account_type_employee },
  { id: "owner", category: "equity", label: m.finance_ui_account_type_owner },
  {
    id: "gateway_fee",
    category: "expense",
    label: m.finance_ui_account_type_gateway_fee,
  },
];
const availableSubtypes = $derived(
  accountSubtypes.filter(
    (item) => !item.category || item.category === formAccountType,
  ),
);

function setAccountType(value: string) {
  formAccountType = value;
  if (!availableSubtypes.some((item) => item.id === formSubType))
    formSubType = "general";
}
let formCurrency = $state(orgContext.baseCurrency || "");

let activeFilter = $state<UniversalFilter>({
  logic: "AND",
  conditions: [],
  groups: [],
  rules: [],
} as any);

const rtl = $derived(getLocale() === "ar");
const parentAccountIds = $derived(
  new Set(
    allAccounts.flatMap((account) =>
      account.parent_id ? [account.parent_id] : [],
    ),
  ),
);

async function loadData() {
  const [accountsResult, currenciesResult] = await Promise.all([
    accountsQuery.refetch(),
    currenciesQuery.refetch(),
  ]);
  if (accountsResult.isError || currenciesResult.isError) {
    console.error(
      "Error refreshing accounts:",
      accountsResult.error ?? currenciesResult.error,
    );
    toast.error(m.finance_ui_accounts_load_failed());
  }
}

$effect(() => {
  if (baseCurrency && !formCurrency) formCurrency = baseCurrency;
});

$effect(() => {
  if (
    allAccounts.length > 0 &&
    !isAddingNew &&
    (!selectedAccountId ||
      !allAccounts.some((account) => account.id === selectedAccountId))
  ) {
    handleSelectAccount(allAccounts[0]);
  }
});

const accountTree = $derived(buildAccountTree(allAccounts));
const eligibleParents = $derived(allAccounts.filter(canParentAccount));
const parentOptions = $derived(
  isAddingNew
    ? eligibleParents
    : eligibleParents.filter(
        (account) =>
          account.id !== selectedAccountId &&
          account.account_type.toLowerCase() === formAccountType,
      ),
);
const duplicateCode = $derived(
  allAccounts.some(
    (account) =>
      account.code === formCode.trim() &&
      (isAddingNew || account.id !== selectedAccountId),
  ),
);

// ── Selection & Form Preparation ───────────────────────────────────────
function handleSelectAccount(account: AccountDto) {
  formError = "";
  selectedAccountId = account.id;
  isAddingNew = false;

  formParentId = account.parent_id ?? null;
  formCode = account.code || "";
  formNameAr = account.name_ar || (isAr() ? account.name : "") || "";
  formNameEn = account.name;
  formAccountType = account.account_type.toLowerCase();
  formSubType = account.sub_type ?? "general";
  formCurrency = account.currency || baseCurrency;
}

function setCreateParent(id: string | null) {
  const parent = eligibleParents.find((account) => account.id === id);
  formParentId = parent?.id ?? null;
  formCode = nextAccountCode(allAccounts, parent ?? null);
  setAccountType(parent?.account_type.toLowerCase() ?? "asset");
  formCurrency = parent?.currency || baseCurrency;
  formError = "";
}

function changeFormParent(id: string | null) {
  if (isAddingNew) setCreateParent(id);
  else {
    formParentId = id;
    formError = "";
  }
}

function startAddAccount(parent: AccountDto | null) {
  if (!canWrite || isSubmitting || (parent && !canParentAccount(parent)))
    return;
  viewMode = "tree";
  isAddingNew = true;
  formNameAr = "";
  formNameEn = "";
  formSubType = "general";
  setCreateParent(parent?.id ?? null);
  void tick().then(() => {
    nameField?.focus({ preventScroll: true });
    nameField?.scrollIntoView({ block: "nearest" });
  });
}

const parentAccountNode = $derived(
  allAccounts.find((a) => a.id === formParentId),
);
const selectedAccountHasChildren = $derived(
  !!selectedAccount && parentAccountIds.has(selectedAccount.id),
);
const isFinancePurposeAccount = $derived(
  !!selectedAccount &&
    (selectedAccount.is_finance_default ||
      selectedAccount.is_system_account ||
      selectedAccount.is_control_account),
);
const isAccountStructureLocked = $derived(
  !isAddingNew && (isFinancePurposeAccount || selectedAccountHasChildren),
);

// Determine Closing Statement based on Account Type
const closingStatementLabel = $derived.by(() => {
  const type = formAccountType.toLowerCase();
  if (type === "asset" || type === "liability" || type === "equity") {
    return m.finance_ui_balance_sheet();
  }
  return m.finance_ui_income_statement();
});

// ── Account Save / Create Action ───────────────────────────────────────
async function invalidateAccounts() {
  await queryClient.invalidateQueries({
    queryKey: queryKeys.finance.accounts(orgId),
  });
}

async function handleSaveAccount() {
  if (!canWrite || isSubmitting || (!isAddingNew && !selectedAccount)) return;
  formError = "";
  if (!formNameAr.trim() && !formNameEn.trim()) {
    formError = m.finance_ui_account_name_required();
    return;
  }
  if (!formCode.trim()) {
    formError = m.finance_ui_account_code_required();
    return;
  }

  if (
    (isAddingNew || formCode.trim() !== selectedAccount?.code) &&
    duplicateCode
  ) {
    formError = m.finance_ui_account_code_duplicate();
    return;
  }
  if (!formCurrency.trim()) {
    formError = m.finance_ui_account_currency_required();
    return;
  }
  if (
    formParentId &&
    (isAddingNew || selectedAccount?.parent_id !== formParentId) &&
    !parentOptions.some((account) => account.id === formParentId)
  ) {
    formError = m.finance_ui_account_parent_unavailable();
    return;
  }

  isSubmitting = true;
  try {
    const payload = {
      code: formCode.trim(),
      name: formNameEn.trim() || formNameAr.trim(),
      name_ar: formNameAr.trim() || formNameEn.trim(),
      account_type: formAccountType,
      sub_type:
        formSubType !== "general"
          ? formSubType
          : !isAddingNew && selectedAccount?.sub_type === "general"
            ? "general"
            : undefined,
      currency: formCurrency,
      parent_id: formParentId || undefined,
    };

    let result: AccountDto;
    if (!isAddingNew && selectedAccount?.id) {
      result = await api.updateAccount(selectedAccount.id, {
        ...payload,
        is_active: selectedAccount.is_active,
      });
      toast.success(m.finance_ui_account_update_success());
    } else {
      result = await api.createAccount(payload);
      toast.success(m.finance_ui_account_save_success());
    }
    queryClient.setQueryData<AccountDto[]>(
      queryKeys.finance.accounts(orgId),
      (accounts = []) =>
        accounts.some((account) => account.id === result.id)
          ? accounts.map((account) =>
              account.id === result.id
                ? { ...result, balances: account.balances }
                : account,
            )
          : [...accounts, result],
    );
    handleSelectAccount(result);
    await invalidateAccounts();
  } catch (err) {
    formError = extractErrorMessage(err) || m.finance_ui_account_save_failed();
  } finally {
    isSubmitting = false;
  }
}

async function handleDeleteAccount() {
  const account = selectedAccount;
  if (!canWrite || !account?.id || isSubmitting) return;

  const confirmed = await confirmStore.prompt({
    title: m.finance_ui_delete_account(),
    description: m.finance_ui_delete_account_confirm({
      account: selectedAccount.name || selectedAccount.code,
    }),
    confirmText: m.finance_ui_delete_account(),
    cancelText: m.finance_ui_cancel(),
    variant: "destructive",
  });

  if (!confirmed) return;

  isSubmitting = true;
  try {
    await api.deleteAccount(account.id);
    toast.success(m.finance_ui_account_delete_success());
    await invalidateAccounts();
    selectedAccountId = null;
  } catch (err: any) {
    console.error("Failed to delete account:", err);
    toast.error(err?.message || m.finance_ui_account_delete_failed());
  } finally {
    isSubmitting = false;
  }
}

// ── Grid Data for Table View ───────────────────────────────────────────
const leafAccounts = $derived(
  allAccounts.filter((account) => !parentAccountIds.has(account.id)),
);

const treasurySource = $derived(
  leafAccounts.map((account, i) => {
    const entries = Object.entries(
      (account.balances as Record<string, number | string> | null) ?? {},
    ).filter(([, v]) => Number(v) !== 0);
    const balFormatted =
      entries.length > 0
        ? entries
            .slice(0, 2)
            .map(([c, v]) => formatCurrency(Number(v), c))
            .join(" · ")
        : formatCurrency(0, account.currency || baseCurrency);
    return {
      ...account,
      __idx: i + 1,
      name_display: l(account.name_ar, account.name) || "—",
      balance_formatted: balFormatted,
      currency_code:
        account.allow_multi_currency !== false || !account.currency
          ? isAr()
            ? "متعدد العملات"
            : "Multi-currency"
          : account.currency,
      status: account.is_active ? "active" : "inactive",
      status_display: account.is_active
        ? m.finance_ui_active()
        : m.finance_ui_inactive(),
    };
  }),
);

const detailsColumn = $derived(financeRecordColumn());

function handleAccountRow(event: GridActionEvent) {
  if (
    isSubmitting ||
    (event.actionId !== "dblclick" && event.actionId !== "view")
  )
    return;
  const account = allAccounts.find((item) => item.id === event.row.id);
  if (!account) return;
  handleSelectAccount(account);
  viewMode = "tree";
}

const treasuryCols: OrbisColumnDef[] = [
  {
    id: "__idx",
    prop: "__idx",
    header: "#",
    name: "#",
    width: 48,
    size: 48,
    readonly: true,
    pin: "left",
    align: "center",
  },
  {
    id: "code",
    prop: "code",
    header: m.finance_ui_account_number(),
    name: m.finance_ui_account_number(),
    width: 110,
    size: 110,
    readonly: true,
    cellClass: "font-mono font-bold",
  },
  {
    id: "name_display",
    pin: "colPinStart",
    prop: "name_display",
    header: m.finance_ui_account_name(),
    name: m.finance_ui_account_name(),
    width: 220,
    size: 220,
    readonly: true,
    cellClass: "font-medium",
  },
  {
    id: "balance_formatted",
    prop: "balance_formatted",
    header: m.finance_ui_current_balance(),
    name: m.finance_ui_current_balance(),
    width: 140,
    size: 140,
    readonly: true,
    align: "end",
    cellClass: "font-mono font-bold text-primary",
  },
  {
    id: "currency_code",
    prop: "currency_code",
    header: m.finance_ui_currency(),
    name: m.finance_ui_currency(),
    width: 80,
    size: 80,
    readonly: true,
    align: "center",
  },
  {
    id: "status_display",
    prop: "status_display",
    header: m.finance_ui_status(),
    name: m.finance_ui_status(),
    width: 90,
    size: 90,
    type: "badge",
    align: "center",
    readonly: true,
  },
];

async function exportAccountsCsv() {
  const rows = treasurySource.map((a) => [
    a.code,
    a.name_display,
    a.balance_formatted,
    a.currency_code,
    a.status_display,
  ]);
  const csv = [
    [
      m.finance_ui_account_code(),
      m.finance_ui_account_name(),
      m.finance_ui_balance(),
      m.finance_ui_currency(),
      m.finance_ui_status(),
    ],
    ...rows,
  ]
    .map((row) =>
      row.map((v) => `"${String(v ?? "").replaceAll('"', '""')}"`).join(","),
    )
    .join("\n");
  const { saveExportedFile } = await import("$lib/shared/utils/download");
  await saveExportedFile({
    data: "\ufeff" + csv,
    filename: `chart-of-accounts-${orgId}.csv`,
    mimeType: "text/csv;charset=utf-8",
    filterName: "CSV",
    extensions: ["csv"],
  });
}
</script>

<div dir={rtl ? "rtl" : "ltr"} class="@container/accounts flex h-full min-h-0 w-full flex-col overflow-hidden bg-background p-3 text-start sm:p-4">
  <div class="flex min-h-0 w-full flex-1 flex-col gap-4">
    
    <!-- Top Action Toolbar & View Mode Switcher -->
    <header class="flex shrink-0 flex-wrap items-center justify-between gap-2">
      <div class="flex flex-wrap items-center gap-2">
        <div class="flex items-center gap-1 bg-muted/40 p-0.5 rounded-lg border border-border/40">
          <Button
            variant={viewMode === "tree" ? "default" : "ghost"}
            size="sm"
            class="h-7 text-xs font-semibold px-2.5 gap-1.5"
            onclick={() => viewMode = "tree"}
          >
            <span>{m.finance_ui_accounts_tree()}</span>
          </Button>

          <Button
            variant={viewMode === "grid" ? "default" : "ghost"}
            size="sm"
            class="h-7 text-xs font-semibold px-2.5 gap-1.5"
            onclick={() => viewMode = "grid"}
          >
            <span>{m.finance_ui_accounts_table()}</span>
          </Button>
        </div>

        {#if canWrite}
          <Button size="sm" disabled={isSubmitting} onclick={() => startAddAccount(createParent)}>
            <Plus size={14} />
            {createParent ? m.finance_ui_add_account() : m.finance_ui_add_root_account()}
          </Button>
          {#if createParent}
            <Button variant="ghost" size="sm" disabled={isSubmitting} onclick={() => startAddAccount(null)}>
              {m.finance_ui_add_root_account()}
            </Button>
          {/if}
        {/if}
      </div>

      <div class="flex items-center gap-2">
        <Button variant="ghost" size="icon-sm" onclick={loadData} aria-label={m.common_control_refresh()} class="text-muted-foreground">
          {#if isRefreshing}<LoadingIndicator size={14} />{:else}<Refresh size={14} />{/if}
        </Button>

        <Button variant="ghost" size="icon-sm" onclick={exportAccountsCsv} aria-label={m.finance_ui_accounts_export_csv()} class="text-muted-foreground">
          <Download size={14} />
        </Button>
      </div>
    </header>

    {#if effectiveContext.hasPermission("organization:write") && allAccounts.length}
      <details class="max-h-[42dvh] shrink-0 overflow-auto rounded-lg border bg-card">
        <summary class="cursor-pointer px-3 py-2 text-sm font-medium">{m.finance_ui_cashier_assignment_title()}</summary>
        <CashierCashAccounts {orgId} accounts={allAccounts} />
      </details>
    {/if}

    <!-- Content Workspace -->
    {#if isLoading}
      <div class="grid min-h-0 flex-1 grid-cols-1 gap-4 lg:grid-cols-12" aria-hidden="true">
        <div class="flex min-h-0 flex-col gap-3 rounded-xl border border-border/40 bg-card p-3 lg:col-span-5">
          <div class="flex items-center justify-between border-b border-border/40 pb-3">
            <Skeleton class="h-8 w-40 rounded-md" />
            <Skeleton class="h-8 w-20 rounded-md" />
          </div>
          <div class="flex flex-col gap-4 p-1">
            {#each { length: 10 } as _, index (index)}
              <div class="flex items-center gap-2">
                <Skeleton class="h-3.5 w-3.5 rounded-sm" />
                <Skeleton class="h-3.5 w-12 rounded" />
                <Skeleton class="h-3.5 flex-1 rounded" />
              </div>
            {/each}
          </div>
        </div>

        <div class="flex min-h-0 flex-col rounded-xl border border-border/50 bg-card lg:col-span-7">
          <div class="flex h-12 items-center justify-between border-b border-border/40 px-4">
            <Skeleton class="h-4 w-36" />
            <Skeleton class="h-5 w-16 rounded" />
          </div>
          <div class="grid flex-1 content-start grid-cols-1 gap-5 p-4 sm:grid-cols-2">
            <div class="flex flex-col gap-2 sm:col-span-2">
              <Skeleton class="h-3.5 w-24" />
              <Skeleton class="h-10 w-full rounded-md" />
            </div>
            {#each { length: 6 } as _, index (index)}
              <div class="flex flex-col gap-2">
                <Skeleton class="h-3.5 w-24" />
                <Skeleton class="h-9 w-full rounded-md" />
              </div>
            {/each}
          </div>
          <div class="flex justify-end gap-2 border-t border-border/40 bg-muted/20 p-3">
            <Skeleton class="h-8 w-20 rounded-md" />
            <Skeleton class="h-8 w-24 rounded-md" />
          </div>
        </div>
      </div>
    {:else if accountsQuery.isError && !accountsQuery.data}
      <div class="flex min-h-0 flex-1 items-center justify-center rounded-xl border border-border/50 bg-card">
        <div class="flex flex-col items-center gap-3 text-center">
          <p class="text-sm text-muted-foreground">{m.finance_ui_accounts_load_failed()}</p>
          <Button variant="outline" size="sm" onclick={loadData}>
            {m.common_retry()}
          </Button>
        </div>
      </div>
    {:else}
      {#if accountsQuery.isError || currenciesQuery.isError}
        <div class="flex shrink-0 items-center justify-between gap-3 rounded-lg border border-destructive/20 bg-destructive/5 px-3 py-2 text-xs text-destructive" role="alert">
          <span>{m.finance_ui_accounts_load_failed()}</span>
          <Button variant="ghost" size="sm" class="h-7" onclick={loadData}>
            {m.common_retry()}
          </Button>
        </div>
      {/if}
      <div class="flex min-h-0 flex-1 overflow-hidden">
      {#if viewMode === "tree"}
        <div class="grid min-h-0 flex-1 content-start gap-3 overflow-y-auto @min-[46rem]/accounts:grid-cols-[minmax(17rem,0.9fr)_minmax(0,1.1fr)] @min-[46rem]/accounts:content-stretch @min-[46rem]/accounts:overflow-hidden">
          <section class="flex min-h-0 min-w-0 flex-col rounded-lg border bg-card @max-[46rem]/accounts:max-h-[44dvh]">
            <AccountTree
              accounts={accountTree}
              selectedAccountId={selectedAccount?.id ?? null}
              disabled={isSubmitting}
              onSelectAccount={handleSelectAccount}
            />
          </section>

          {#if selectedAccount || isAddingNew}
          <form class="flex min-h-0 min-w-0 flex-col" aria-busy={isSubmitting} onsubmit={(event) => { event.preventDefault(); void handleSaveAccount(); }}>
            <Card class="flex h-full min-h-0 flex-col gap-0 overflow-hidden rounded-lg bg-card py-0">
              <CardHeader class="py-3 px-4 border-b border-border/40 shrink-0">
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <CardTitle class="text-sm font-semibold">
                    {isAddingNew ? (formParentId ? m.finance_ui_add_subaccount() : m.finance_ui_add_account_heading()) : m.finance_ui_account_details_heading({ account: l(selectedAccount?.name_ar, selectedAccount?.name) || formCode })}
                  </CardTitle>

                  {#if selectedAccount && !isAddingNew}
                    <Badge variant="outline" class="font-mono text-xs font-bold">
                      {selectedAccount.code}
                    </Badge>
                  {/if}
                </div>
              </CardHeader>

              <CardContent class="min-h-0 flex-1 overflow-y-auto p-4">
              <fieldset class="flex min-w-0 flex-col gap-3" disabled={isSubmitting || !canWrite}>
                {#if isFinancePurposeAccount && !isAddingNew}
                  <p class="text-xs text-muted-foreground">{m.finance_ui_fixed_finance_account_notice()}</p>
                {/if}

                <div class="space-y-1">
                  {#if canWrite && !isAccountStructureLocked}
                    <Label for="chart-parent">{m.finance_ui_parent_account()}</Label>
                    <AccountSearchInput id="chart-parent" accounts={parentOptions} value={formParentId}
                      includeGroupAccounts inlineResults
                      placeholder={parentAccountNode ? m.finance_ui_parent_account() : formParentId ? m.finance_ui_account_parent_unavailable() : m.finance_ui_root_account()}
                      onchange={changeFormParent}
                      class="w-full" />
                    {#if formParentId}
                      <Button variant="ghost" type="button" size="sm" onclick={() => changeFormParent(null)}>
                        {m.finance_ui_set_root_account()}
                      </Button>
                    {/if}
                  {:else}
                    <span class="block text-xs text-muted-foreground">{m.finance_ui_parent_account()}</span>
                    {#if parentAccountNode}
                      <p class="text-sm"><bdi>{parentAccountNode.code}</bdi> · {l(parentAccountNode.name_ar, parentAccountNode.name)}</p>
                    {:else}
                      <p class="text-sm">{formParentId ? m.finance_ui_account_parent_unavailable() : m.finance_ui_root_account()}</p>
                    {/if}
                  {/if}
                </div>

                <BilingualNameFields
                  arId="chart-name-ar"
                  enId="chart-name-en"
                  arLabel={m.finance_ui_account_name_arabic()}
                  enLabel={m.finance_ui_account_name_english()}
                  bind:arValue={formNameAr}
                  bind:enValue={formNameEn}
                  arPlaceholder={m.finance_ui_account_name_ar_placeholder()}
                  enPlaceholder={m.finance_ui_account_name_en_placeholder()}
                  kind="label"
                  requestSuggestion={suggestLocalTranslation}
                  disabled={isSubmitting}
                  loadingMessage={m.bilingual_entry_loading()}
                  failureMessage={m.bilingual_entry_failure()}
                >
                  {#snippet arControl(ctrl)}
                    <Input
                      type="text"
                      id={ctrl.id}
                      dir="rtl"
                      bind:ref={nameField}
                      bind:value={formNameAr}
                      oninput={(e) => ctrl.onInput(e.currentTarget.value)}
                      onblur={ctrl.onBlur}
                      placeholder={ctrl.placeholder}
                      disabled={ctrl.disabled}
                      class="h-8 text-xs bg-background border-border/60"
                      autocomplete="off"
                    />
                  {/snippet}
                </BilingualNameFields>

                <!-- Row 3: رقم الحساب + نوع المستوى (رئيسي / فرعي) -->
                <div class="grid min-w-0 grid-cols-1 gap-4 sm:grid-cols-2">
                  <div>
                    <Label for="chart-code" class="mb-1 block text-xs">{m.finance_ui_account_code()}</Label>
                    <Input
                      type="text"
                      id="chart-code"
                      dir="ltr"
                      bind:value={formCode}
                      placeholder="1101"
                      class="h-8 text-xs font-mono font-bold bg-background border-border/60"
                      disabled={isAccountStructureLocked}
                    />
                  </div>

                  <div>
                    <Label class="text-xs font-semibold text-foreground mb-1 block">{m.finance_ui_account_level()}</Label>
                    <p class="flex h-8 items-center rounded-md border border-border/60 px-3 text-xs text-muted-foreground">
                      {formParentId ? m.finance_ui_account_level_sub() : m.finance_ui_account_level_primary()}
                    </p>
                  </div>
                </div>

                <div class="grid min-w-0 grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-3">
                  <div>
                    <Label for="chart-category" class="mb-1 block text-xs">{m.finance_ui_account_category()}</Label>
                    <Select
                      type="single"
                      value={formAccountType}
                      disabled={isAccountStructureLocked || Boolean(formParentId)}
                      onValueChange={(value) => {
                        if (value) setAccountType(value);
                      }}
                    >
                      <SelectTrigger id="chart-category" class="h-8 w-full bg-background text-xs">
                        {accountCategories.find((category) => category.id === formAccountType)?.label() ?? formAccountType}
                      </SelectTrigger>
                      <SelectContent>
                        {#each accountCategories as category (category.id)}
                          <SelectItem value={category.id}>{category.label()}</SelectItem>
                        {/each}
                      </SelectContent>
                    </Select>
                  </div>

                  <div>
                    <Label for="chart-subtype" class="mb-1 block text-xs">{m.finance_ui_account_subtype()}</Label>
                    <Select
                      type="single"
                      value={formSubType}
                      disabled={isAccountStructureLocked}
                      onValueChange={(value) => {
                        if (value) formSubType = value;
                      }}
                    >
                      <SelectTrigger id="chart-subtype" class="h-8 w-full bg-background text-xs">
                        {accountSubtypes.find((item) => item.id === formSubType)?.label() ?? formSubType}
                      </SelectTrigger>
                      <SelectContent>
                        {#each availableSubtypes as item (item.id)}
                          <SelectItem value={item.id}>{item.label()}</SelectItem>
                        {/each}
                      </SelectContent>
                    </Select>
                  </div>

                  <div>
                    <CurrencySelector
                      compact
                      title={m.finance_ui_account_currency()}
                      description=""
                      bind:currentCurrency={formCurrency}
                      currencyOptions={currencies}
                      disabled={isAccountStructureLocked || isLoading || currencies.length === 0}
                    />
                  </div>
                </div>

                <!-- Row 5: الحساب الختامي (Closing Statement) -->
                <div class="p-2.5 rounded-lg border border-border/50 bg-muted/10 flex items-center justify-between text-xs">
                  <span class="font-semibold text-muted-foreground">{m.finance_ui_closing_statement()}</span>
                  <span class="font-bold text-foreground">{closingStatementLabel}</span>
                </div>

                <!-- Current Balance Display (if existing account) -->
                {#if selectedAccount && !isAddingNew}
                  {@const curBal = Number((selectedAccount.balances as Record<string, number | string> | null)?.[formCurrency] || 0)}
                  <div class="p-3 rounded-lg border border-primary/20 bg-primary/5 flex items-center justify-between">
                    <span class="text-xs font-bold text-foreground">{m.finance_ui_current_account_balance()}</span>
                    <span class="text-sm font-mono font-extrabold text-primary">
                      {formatCurrency(curBal, formCurrency)}
                    </span>
                  </div>
                {/if}
              </fieldset>
              </CardContent>

              {#if formError}<p class="px-4 py-2 text-sm text-destructive" role="alert">{formError}</p>{/if}
              <!-- Bottom Action Toolbar -->
              <div class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-t px-4 py-2">
                <div class="flex items-center gap-2">
                  {#if selectedAccount && !isAddingNew && !selectedAccountHasChildren && treasuryKind(selectedAccount) === "cash" && effectiveContext.hasPermission("organization:write")}
                    <Button type="button" variant="outline" size="sm" disabled={isSubmitting} onclick={() => openCashboxAssignment(selectedAccount)}>
                      {m.finance_ui_assign_cashbox_user()}
                    </Button>
                  {/if}
                  {#if selectedAccount?.is_active && !selectedAccountHasChildren && !isAddingNew && orgId}
                    <Button href={localizeHref(`/${orgId}/finance/statement?account=${encodeURIComponent(selectedAccount.id)}`)} variant="ghost" size="sm">
                      {m.finance_ui_account_statement()}
                    </Button>
                  {/if}
                </div>

                {#if canWrite}
                <div class="flex flex-wrap items-center gap-2">
                  {#if !isAddingNew && selectedAccount?.id}
                    <Button
                      variant="destructive"
                      size="sm"
                      class="h-8 text-xs font-semibold gap-1.5"
                      disabled={isSubmitting || isFinancePurposeAccount || selectedAccountHasChildren}
                      type="button"
                      onclick={handleDeleteAccount}
                    >
                      <Trash size={13} />
                      <span>{m.finance_ui_delete_account()}</span>
                    </Button>
                  {/if}

                  <Button
                    variant="ghost"
                    size="sm"
                    class="h-8 text-xs"
                    type="button"
                    disabled={isSubmitting}
                    onclick={() => {
                      if (selectedAccount) handleSelectAccount(selectedAccount);
                      else isAddingNew = false;
                    }}
                  >
                    {m.finance_ui_cancel()}
                  </Button>

                  <Button
                    variant="default"
                    size="sm"
                    class="h-8 text-xs font-bold px-4"
                    disabled={isSubmitting}
                    type="submit"
                  >
                    {isSubmitting ? m.finance_ui_saving() : (isAddingNew ? m.finance_ui_add_account() : m.finance_ui_save_changes())}
                  </Button>
                </div>
                {/if}
              </div>
            </Card>
          </form>
          {/if}
        </div>

      {:else}
        <!-- ══════════════════════════════════════════════════════════════ -->
        <!-- Full Ledger Grid View                                        -->
        <!-- ══════════════════════════════════════════════════════════════ -->
        <div class="flex flex-col h-full w-full gap-3">
          <div class="flex items-center justify-between gap-2 shrink-0">
            <div class="relative flex-1 max-w-xs">
              <Search
                size={14}
                class="absolute inset-s-2.5 top-1/2 -translate-y-1/2 text-muted-foreground pointer-events-none"
              />
              <Input
                type="text"
                placeholder={m.finance_ui_account_search_placeholder()}
                bind:value={searchQuery}
                class="h-8 ps-8 text-xs bg-card border-border/60"
              />
            </div>
            <div class="flex items-center gap-1.5">
              <FilterTrigger
                bind:filter={activeFilter}
                fields={accountFilterFields}
              />
              <Button variant="ghost" size="icon-sm" onclick={loadData} aria-label={m.common_control_refresh()} class="text-muted-foreground">
                {#if isRefreshing}<LoadingIndicator size={14} />{:else}<Refresh size={14} />{/if}
              </Button>
            </div>
          </div>

          <div class="flex-1 min-h-0">
            <OrbisGrid
              columns={[...treasuryCols, detailsColumn]}
              onaction={handleAccountRow}
              source={treasurySource}
              loading={isLoading}
              clientQuery
              toolbar={false}
              search={searchQuery}
              filter={activeFilter}
              {rtl}
              readonly
              emptyTitle={m.finance_no_ledgers()}
            />
          </div>
        </div>
      {/if}
      </div>
    {/if}
  </div>
</div>

<Sheet bind:open={assignmentOpen}>
  <SheetContent showCloseButton={false} class="p-0">
    {#if assignmentOpen && assignmentCashbox}
      <SheetHeader class="border-b px-4 py-3">
        <SheetTitle>{m.finance_ui_assign_cashbox_user()}</SheetTitle>
      </SheetHeader>
      <CashierCashAccounts {orgId} accounts={allAccounts} fixedCashbox={assignmentCashbox} ondone={() => { assignmentOpen = false; }} />
    {/if}
  </SheetContent>
</Sheet>
