<!--
  @component JournalEntries
  Minimal, elegant, and high-performance Journal Entries workspace.
  Adheres strictly to Orbis Clean Architecture and the FinanceOverview design system:
  - Clean card-based entry form with direct account selection
  - Sleek top toolbar with search, date filter, and export
  - High-performance OrbisGrid table for vouchers
  - Real backend double-entry posting and reversals
-->
<script lang="ts">
import { openPrintDialog } from "#lib/stores/print.svelte";
import JournalLineDetails from "./components/journal-line-details.svelte";
import VoucherMetadata from "./components/voucher-metadata.svelte";
import { LoadingIndicator } from "@orbis/ui";
import * as m from "#lib/paraglide/messages";
import { onMount } from "svelte";
import { api, extractErrorMessage, queryClient, queryKeys } from "#lib/api";
import { formatDateKey } from "#lib/core/i18n/format";
import {
  formatCurrency,
  formatDate,
  formatDecimal,
  l,
  isAr,
} from "#lib/core/i18n";
import type {
  JournalEntryDto,
  AccountDto,
  CurrencyDto,
  CostCenterDto,
  OrgUnitDto,
  CreateJournalEntryRequest,
} from "#lib/api/types";
import { accountAcceptsCurrency } from "./treasury-policy";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { toast } from "@orbis/ui";
import { Plus, Refresh, Search, Download, XMark, Printer } from "@orbis/icons";
import {
  OrbisGrid,
  type GridActionEvent,
  type OrbisColumnDef,
  type SelectionSnapshot,
  selectionColumn,
} from "@orbis/svelte-grid";
import AccountSearchInput from "#lib/features/finance/components/account-search-input.svelte";
import { tick } from "svelte";
import { financeRecordColumn } from "./record-presentation";
import FinanceRecordDialog from "./components/finance-record-dialog.svelte";
import FinanceReversalDialog from "./components/finance-reversal-dialog.svelte";
import { localizeHref } from "#lib/paraglide/runtime";
import { effectiveContext } from "#lib/stores";
import FinanceInlineFormCard from "#lib/features/finance/components/finance-inline-form-card.svelte";
import { page } from "$app/state";
import DateRangeFilter from "#lib/shared/components/date-range-filter.svelte";
import {
  createDefaultDateRange,
  getDateRangeForPreset,
} from "#lib/shared/components/date-range";
import CurrencySelector from "#lib/shared/components/currency-selector.svelte";
import SearchableSelect from "#lib/shared/components/searchable-select.svelte";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { orgContext } from "#lib/stores/org-context.svelte";
import { accountQueryOptions } from "./queries";

let { orgId }: { orgId: string } = $props();

// ── State ──────────────────────────────────────────────────────────────
let journalEntries = $state<JournalEntryDto[]>([]);
let accounts = $state<AccountDto[]>([]);
let currencies = $state<CurrencyDto[]>([]);
let costCenters = $state<CostCenterDto[]>([]);
let orgUnits = $state<OrgUnitDto[]>([]);
let isLoading = $state(true);
let isSubmitting = $state(false);
let formError = $state("");
let showAddForm = $state(false);

type EntryMode = "compound" | "dual_currency" | "inter_branch";
let entryMode = $state<EntryMode>("compound");

interface DraftLine {
  id: string;
  accountId: string;
  currencyCode: string;
  exchangeRate: string;
  debitAmount: string;
  creditAmount: string;
  costCenterId: string | null;
  orgUnitId: string;
  description: string;
}

function defaultRate(code: string): string {
  const found = currencies.find(
    (c) => c.code.toUpperCase() === code.toUpperCase(),
  );
  return found?.exchange_rate ? String(found.exchange_rate) : "1";
}

function makeDraftLine(currency = ""): DraftLine {
  const cur =
    currency || orgContext.baseCurrency || currencies[0]?.code || "YER";
  return {
    id: crypto.randomUUID(),
    accountId: "",
    currencyCode: cur,
    exchangeRate: defaultRate(cur),
    debitAmount: "",
    creditAmount: "",
    costCenterId: "",
    orgUnitId: "",
    description: "",
  };
}

// Form Fields (Shared + Compound + Dual + Inter-Branch)
let referenceNumber = $state("");
let accountingDate = $state(formatDateKey(new Date()));
let selectedCurrency = $state(orgContext.baseCurrency || "");
let notes = $state("");
let headerOrgUnitId = $state<string | null>(null);

// Compound lines
let draftLines = $state<DraftLine[]>([makeDraftLine(), makeDraftLine()]);

// Dual-currency fields
let dualDebitAccountId = $state("");
let dualDebitCurrency = $state(orgContext.baseCurrency || "YER");
let dualDebitAmount = $state<number | null>(null);
let dualDebitCostCenterId = $state<string | null>(null);
let dualCreditAccountId = $state("");
let dualCreditCurrency = $state(orgContext.baseCurrency || "YER");
let dualCreditAmount = $state<number | null>(null);
let dualCreditCostCenterId = $state<string | null>(null);

// Inter-branch fields
let fromBranchId = $state<string | null>(null);
let toBranchId = $state<string | null>(null);
let fromBranchAccountId = $state("");
let toBranchAccountId = $state("");
let fromBranchCostCenterId = $state<string | null>(null);
let toBranchCostCenterId = $state<string | null>(null);
let interBranchAmount = $state<number | null>(null);
let provisioningBranchId = $state<string | null>(null);

// Filters
let searchQuery = $state(page.url.searchParams.get("search") ?? "");
let dateRange = $state(
  page.url.searchParams.get("period") === "year_to_date"
    ? getDateRangeForPreset("year_to_date")
    : createDefaultDateRange(),
);

const activeAccounts = $derived(accounts.filter((a) => a.is_active));
const branches = $derived(
  orgUnits.filter((u) => u.is_active && u.unit_type === "branch"),
);
const fromBranch = $derived(branches.find((b) => b.id === fromBranchId));
const toBranch = $derived(branches.find((b) => b.id === toBranchId));

const compoundTotals = $derived.by(() => {
  let baseDebit = 0;
  let baseCredit = 0;
  for (const line of draftLines) {
    const rate = Number(line.exchangeRate) || 1;
    baseDebit += (Number(line.debitAmount) || 0) * rate;
    baseCredit += (Number(line.creditAmount) || 0) * rate;
  }
  const diff = Math.abs(baseDebit - baseCredit);
  return {
    baseDebit,
    baseCredit,
    diff,
    isBalanced: baseDebit > 0 && diff < 0.005,
  };
});

// Print
let journalSelection = $state<SelectionSnapshot>({
  mode: "explicit",
  ids: new Set(),
  range: null,
  active: null,
});

onMount(async () => {
  await loadData();
});

async function loadData(reloadCatalogs = true) {
  if (reloadCatalogs) isLoading = true;
  try {
    const [
      entriesList,
      accountsList,
      currenciesList,
      costCentersList,
      orgUnitsList,
    ] = await Promise.all([
      api.listJournalEntries(),
      reloadCatalogs
        ? queryClient.fetchQuery(accountQueryOptions(orgId))
        : Promise.resolve(accounts),
      reloadCatalogs
        ? queryClient.fetchQuery({
            queryKey: queryKeys.finance.currencies(),
            queryFn: () => api.listCurrencies(),
            staleTime: 10 * 60 * 1000,
          })
        : Promise.resolve(currencies),
      reloadCatalogs
        ? api.listCostCenters().catch(() => [])
        : Promise.resolve(costCenters),
      reloadCatalogs
        ? api.listOrgUnits().catch(() => [])
        : Promise.resolve(orgUnits),
    ]);

    journalEntries = entriesList;
    if (reloadCatalogs) {
      accounts = accountsList;
      currencies = currenciesList;
      costCenters = costCentersList;
      orgUnits = orgUnitsList;
    }

    if (!currencies.some((currency) => currency.code === selectedCurrency)) {
      selectedCurrency = orgContext.baseCurrency || currencies[0]?.code || "";
    }
    if (!dualDebitCurrency) dualDebitCurrency = selectedCurrency;
    if (!dualCreditCurrency) dualCreditCurrency = selectedCurrency;
    for (const l of draftLines) {
      if (!l.currencyCode) {
        l.currencyCode = selectedCurrency;
        l.exchangeRate = defaultRate(selectedCurrency);
      }
    }
  } catch (e) {
    console.error("Failed to load journal entries master data:", e);
    toast.error(m.finance_ui_journal_entries_load_failed());
  } finally {
    if (reloadCatalogs) isLoading = false;
  }
}

function clearForm() {
  referenceNumber = "";
  accountingDate = formatDateKey(new Date());
  notes = "";
  formError = "";
  headerOrgUnitId = "";
  draftLines = [
    makeDraftLine(selectedCurrency),
    makeDraftLine(selectedCurrency),
  ];
  dualDebitAccountId = "";
  dualDebitAmount = null;
  dualDebitCostCenterId = "";
  dualCreditAccountId = "";
  dualCreditAmount = null;
  dualCreditCostCenterId = "";
  fromBranchId = "";
  toBranchId = "";
  fromBranchAccountId = "";
  toBranchAccountId = "";
  fromBranchCostCenterId = "";
  toBranchCostCenterId = "";
  interBranchAmount = null;
}

function addDraftLine() {
  draftLines = [...draftLines, makeDraftLine(selectedCurrency)];
}

function removeDraftLine(id: string) {
  if (draftLines.length <= 2) return;
  draftLines = draftLines.filter((l) => l.id !== id);
}

function handleLineCurrencyChange(line: DraftLine, code: string) {
  line.currencyCode = code;
  line.exchangeRate = defaultRate(code);
  const acc = accountsById.get(line.accountId);
  if (acc && !accountAcceptsCurrency(acc, code)) {
    line.accountId = "";
  }
}

function autoBalanceLastLine() {
  if (draftLines.length < 2) return;
  const last = draftLines[draftLines.length - 1]!;
  let otherDebit = 0;
  let otherCredit = 0;
  for (let i = 0; i < draftLines.length - 1; i++) {
    const l = draftLines[i]!;
    const r = Number(l.exchangeRate) || 1;
    otherDebit += (Number(l.debitAmount) || 0) * r;
    otherCredit += (Number(l.creditAmount) || 0) * r;
  }
  const diffBase = otherDebit - otherCredit;
  const lastRate = Number(last.exchangeRate) || 1;
  if (diffBase > 0) {
    last.debitAmount = "0";
    last.creditAmount = (diffBase / lastRate).toFixed(2);
  } else if (diffBase < 0) {
    last.creditAmount = "0";
    last.debitAmount = (Math.abs(diffBase) / lastRate).toFixed(2);
  }
}

async function handleProvisionBranchClearing(branchId: string) {
  provisioningBranchId = branchId;
  try {
    await api.ensureBranchClearingAccount(branchId);
    const [updatedUnits, updatedAccounts] = await Promise.all([
      api.listOrgUnits(),
      api.listAccounts(),
    ]);
    orgUnits = updatedUnits;
    accounts = updatedAccounts;
    toast.success(m.finance_ui_je_clearing_provisioned());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    provisioningBranchId = null;
  }
}

const accountsById = $derived(
  new Map(accounts.map((account) => [account.id, account])),
);

function getAccountName(id?: string | null): string {
  if (!id) return "—";
  const acc = accountsById.get(id);
  if (!acc) return id.slice(0, 8);
  return acc.name_ar || acc.name || acc.code || "—";
}

async function handleSaveNew(continueEntry: boolean) {
  if (isSubmitting) return;
  formError = "";

  const description =
    notes.trim() ||
    (referenceNumber
      ? m.finance_ui_journal_entry_numbered_description({
          number: referenceNumber,
        })
      : m.finance_ui_journal_entry_default_description());

  isSubmitting = true;
  try {
    if (entryMode === "compound") {
      if (draftLines.length < 2) {
        formError = m.finance_ui_journal_amount_invalid();
        return;
      }
      for (const line of draftLines) {
        if (!line.accountId) {
          formError = m.finance_ui_debit_account_required();
          return;
        }
        const d = Number(line.debitAmount) || 0;
        const c = Number(line.creditAmount) || 0;
        if ((d <= 0 && c <= 0) || (d > 0 && c > 0)) {
          formError = m.finance_ui_journal_amount_invalid();
          return;
        }
      }
      if (!compoundTotals.isBalanced) {
        formError = m.finance_ui_je_unbalanced_error({
          diff: formatDecimal(compoundTotals.diff),
        });
        return;
      }
      const firstDebit = draftLines.find(
        (l) => (Number(l.debitAmount) || 0) > 0,
      );
      const firstCredit = draftLines.find(
        (l) => (Number(l.creditAmount) || 0) > 0,
      );
      const payload: CreateJournalEntryRequest = {
        reference_number: referenceNumber.trim() || undefined,
        accounting_date: accountingDate,
        amount: compoundTotals.baseDebit.toFixed(4),
        currency_code: selectedCurrency || orgContext.baseCurrency || "YER",
        debit_account_id: firstDebit?.accountId || draftLines[0]!.accountId,
        credit_account_id: firstCredit?.accountId || draftLines[1]!.accountId,
        org_unit_id: headerOrgUnitId || undefined,
        document_type: draftLines.length > 2 ? "compound" : "manual",
        description,
        description_ar: description,
        lines: draftLines.map((l) => ({
          account_id: l.accountId,
          debit_amount: String(Number(l.debitAmount) || 0),
          credit_amount: String(Number(l.creditAmount) || 0),
          currency_code: l.currencyCode,
          exchange_rate: l.exchangeRate || "1",
          org_unit_id: l.orgUnitId || headerOrgUnitId || undefined,
          cost_center_id: l.costCenterId || undefined,
          description: l.description.trim() || description,
        })),
      };
      await api.createJournalEntry(payload);
    } else if (entryMode === "dual_currency") {
      if (!dualDebitAccountId || !dualCreditAccountId) {
        formError = m.finance_ui_debit_account_required();
        return;
      }
      if (
        !dualDebitAmount ||
        dualDebitAmount <= 0 ||
        !dualCreditAmount ||
        dualCreditAmount <= 0
      ) {
        formError = m.finance_ui_journal_amount_invalid();
        return;
      }
      await api.createDualCurrencyEntry({
        debit_account_id: dualDebitAccountId,
        debit_currency: dualDebitCurrency,
        debit_amount: dualDebitAmount,
        credit_account_id: dualCreditAccountId,
        credit_currency: dualCreditCurrency,
        credit_amount: dualCreditAmount,
        accounting_date: accountingDate,
        description,
        org_unit_id: headerOrgUnitId || undefined,
        debit_cost_center_id: dualDebitCostCenterId || undefined,
        credit_cost_center_id: dualCreditCostCenterId || undefined,
      });
    } else {
      if (!fromBranchId || !toBranchId || fromBranchId === toBranchId) {
        formError = m.finance_ui_je_distinct_branches_required();
        return;
      }
      if (!fromBranchAccountId || !toBranchAccountId) {
        formError = m.finance_ui_debit_account_required();
        return;
      }
      if (!interBranchAmount || interBranchAmount <= 0) {
        formError = m.finance_ui_journal_amount_invalid();
        return;
      }
      await api.createInterBranchEntry({
        from_org_unit_id: fromBranchId,
        to_org_unit_id: toBranchId,
        from_account_id: fromBranchAccountId,
        to_account_id: toBranchAccountId,
        currency_code: selectedCurrency || orgContext.baseCurrency || "YER",
        amount: interBranchAmount,
        accounting_date: accountingDate,
        description,
        from_cost_center_id: fromBranchCostCenterId || undefined,
        to_cost_center_id: toBranchCostCenterId || undefined,
      });
    }

    toast.success(m.finance_ui_journal_entry_posted_success());
    clearForm();
    if (!continueEntry) showAddForm = false;
    await loadData(false);
    await queryClient.invalidateQueries({ queryKey: queryKeys.finance.all });
  } catch (err) {
    console.error("Failed to post journal entry:", err);
    formError =
      extractErrorMessage(err) || m.finance_ui_journal_entry_post_failed();
  } finally {
    isSubmitting = false;
  }
}

// ── Grid Data ─────────────────────────────────────────────────────────
const gridSource = $derived(
  journalEntries.map((e, idx) => {
    const debitAcc = getAccountName(e.debit_account_id);
    const creditAcc = getAccountName(e.credit_account_id);
    const amt = Number(e.amount);
    const curr = e.currency_code;

    return {
      ...e,
      __idx: idx + 1,
      ref_display: e.reference_number || e.id.slice(0, 8),
      date_display: e.accounting_date ? formatDate(e.accounting_date) : "—",
      amount_formatted: formatCurrency(amt, curr),
      currency_display: curr,
      debit_account_display: debitAcc,
      credit_account_display: creditAcc,
      notes_display: e.description_ar || e.description || "—",
      status_display: e.is_reversed
        ? m.finance_ui_entry_reversed()
        : e.status === "posted" || e.status === "reconciled"
          ? m.finance_ui_posted_status()
          : e.status === "draft"
            ? m.finance_ui_draft_status()
            : e.status,
    };
  }),
);

const filteredSource = $derived(
  gridSource.filter((row) => {
    if (
      (dateRange.fromDate &&
        (!row.accounting_date ||
          String(row.accounting_date).slice(0, 10) < dateRange.fromDate)) ||
      (dateRange.toDate &&
        (!row.accounting_date ||
          String(row.accounting_date).slice(0, 10) > dateRange.toDate))
    ) {
      return false;
    }
    return true;
  }),
);
const selectedJournalEntries = $derived(
  filteredSource.filter((entry) =>
    journalSelection.mode === "allMatching"
      ? !journalSelection.ids.has(entry.id)
      : journalSelection.ids.has(entry.id),
  ),
);

function openPrint(rows: (typeof gridSource)[number][]) {
  if (!rows.length) return;
  openPrintDialog(
    "finance_journal",
    rows.map((row) => row.id),
    rows.map((row) => row.ref_display),
    { documentType: "VOUCHER", sourceKey: "finance.journal_entries" },
  );
}

async function printDetail() {
  if (!detailRow) return;
  const row = detailRow;
  detailsOpen = false;
  await tick();
  openPrint([row]);
}

function handleJournalSelection(selection: SelectionSnapshot) {
  journalSelection = selection;
}

function canReverse(row: Record<string, unknown>) {
  return (
    effectiveContext.hasPermission("finance:write") &&
    row.status === "posted" &&
    row.is_reversed !== true &&
    ["manual", "dual_currency", "inter_branch"].includes(
      String(row.source_type),
    )
  );
}

const detailsColumn = $derived.by<OrbisColumnDef>(() => {
  const column = financeRecordColumn();
  return {
    ...column,
    pin: "colPinStart",
    meta: {
      items: [
        { id: "view", icon: "Eye", label: m.finance_ui_open_record() },
        {
          id: "reverse",
          label: m.finance_ui_reverse_entry(),
          secondary: true,
          visible: canReverse,
        },
      ],
    },
  };
});
const sourcePage = $derived.by(() => {
  switch (detailRow?.source_type) {
    case "student_payment":
    case "account_receipt":
    case "payment":
    case "receipt_correction":
      return { path: "payments", label: m.finance_layout_nav_payments() };
    case "student_fee_invoice":
    case "student_fee_refund":
      return { path: "fees", label: m.finance_layout_nav_fees() };
    case "disbursement_voucher":
      return {
        path: "disbursements",
        label: m.finance_layout_nav_disbursements(),
      };
    case "closing":
      return { path: "balances", label: m.finance_layout_nav_balances() };
  }
});

let reversalOpen = $state(false);
let detailsOpen = $state(false);
let detailRow = $state<(typeof gridSource)[number] | undefined>();

async function openReversal(row: (typeof gridSource)[number]) {
  if (!canReverse(row)) return;
  detailRow = row;
  detailsOpen = false;
  await tick();
  reversalOpen = true;
}

function handleRecordAction(event: GridActionEvent) {
  const row = gridSource.find((item) => item.id === event.row.id);
  if (!row) return;
  if (event.actionId === "reverse") void openReversal(row);
  if (event.actionId === "dblclick" || event.actionId === "view") {
    detailRow = row;
    detailsOpen = true;
  }
}

const columns: OrbisColumnDef[] = [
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
    pin: "colPinStart",
    id: "ref_display",
    prop: "ref_display",
    header: m.finance_ui_voucher_number(),
    name: m.finance_ui_voucher_number(),
    width: 110,
    size: 110,
    readonly: true,
    cellClass: "font-mono font-bold",
  },
  {
    id: "date_display",
    prop: "date_display",
    header: m.finance_ui_date(),
    name: m.finance_ui_date(),
    width: 110,
    size: 110,
    readonly: true,
    align: "center",
  },
  {
    id: "debit_account_display",
    prop: "debit_account_display",
    header: m.finance_ui_debit_account(),
    name: m.finance_ui_debit_account(),
    width: 220,
    size: 220,
    readonly: true,
    cellClass: "font-medium",
  },
  {
    id: "credit_account_display",
    prop: "credit_account_display",
    header: m.finance_ui_credit_account(),
    name: m.finance_ui_credit_account(),
    width: 220,
    size: 220,
    readonly: true,
    cellClass: "font-medium",
  },
  {
    id: "amount_formatted",
    prop: "amount_formatted",
    header: m.finance_ui_amount(),
    name: m.finance_ui_amount(),
    width: 140,
    size: 140,
    readonly: true,
    align: "end",
    cellClass: "font-mono font-bold text-primary",
  },
  {
    id: "currency_display",
    prop: "currency_display",
    header: m.finance_ui_currency(),
    name: m.finance_ui_currency(),
    width: 80,
    size: 80,
    readonly: true,
    align: "center",
  },
  {
    id: "notes_display",
    prop: "notes_display",
    header: m.finance_ui_description_notes(),
    name: m.finance_ui_description_notes(),
    width: 240,
    size: 240,
    readonly: true,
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

async function exportCsv() {
  const rows = filteredSource.map((e) => [
    e.ref_display,
    e.date_display,
    e.debit_account_display,
    e.credit_account_display,
    e.amount_formatted,
    e.currency_display,
    e.notes_display,
    e.status_display,
  ]);
  const csv = [
    [
      m.finance_ui_voucher_number(),
      m.finance_ui_date(),
      m.finance_ui_debit_account(),
      m.finance_ui_credit_account(),
      m.finance_ui_amount(),
      m.finance_ui_currency(),
      m.finance_ui_notes(),
      m.finance_ui_status(),
    ],
    ...rows,
  ]
    .map((row) =>
      row.map((v) => `"${String(v ?? "").replaceAll('"', '""')}"`).join(","),
    )
    .join("\n");
  const { saveExportedFile } = await import("#lib/shared/utils/download");
  await saveExportedFile({
    data: "\ufeff" + csv,
    filename: `journal-entries-${orgId}.csv`,
    mimeType: "text/csv;charset=utf-8",
    filterName: "CSV",
    extensions: ["csv"],
  });
}
</script>

<div class="flex h-full min-h-0 w-full flex-col overflow-hidden p-6 font-sans bg-background/50">
  <div class="flex min-h-0 w-full flex-1 flex-col gap-4">
    
    <!-- Top Action Bar -->
    <header class="flex shrink-0 items-center justify-between gap-4">
      <div class="flex items-center gap-2">
        <Button
          variant={showAddForm ? "secondary" : "default"}
          size="sm"
          class="h-8 px-3 text-xs font-bold shrink-0 gap-1.5"
          onclick={() => { showAddForm = !showAddForm; }}
        >
          {#if showAddForm}
            <XMark size={14} />
            <span>{m.finance_ui_cancel()}</span>
          {:else}
            <Plus size={14} />
            <span>{m.finance_ui_new_journal_entry()}</span>
          {/if}
        </Button>
        <Button
          variant="outline"
          size="sm"
          class="h-8 px-3 text-xs font-semibold shrink-0 gap-1.5"
          disabled={selectedJournalEntries.length === 0}
          onclick={() => openPrint(selectedJournalEntries)}
        >
          <Printer size={14} />
          <span>{m.finance_ui_print_journal_entry()}{selectedJournalEntries.length ? ` (${selectedJournalEntries.length})` : ""}</span>
        </Button>
      </div>

      <div class="flex items-center gap-2">
        <div class="relative w-48 sm:w-64">
          <Search size={14} class="absolute inset-s-2.5 top-1/2 -translate-y-1/2 text-muted-foreground pointer-events-none" />
          <Input
            type="text"
            placeholder={m.finance_ui_journal_search_placeholder()}
            bind:value={searchQuery}
            class="h-8 ps-8 text-xs bg-card border-border/60"
          />
        </div>

        <DateRangeFilter bind:value={dateRange} />

        <Button variant="ghost" size="icon-sm" onclick={() => loadData()} disabled={isLoading || isSubmitting} aria-label={m.common_control_refresh()} class="text-muted-foreground">
          {#if isLoading}<LoadingIndicator  size={14} />{:else}<Refresh size={14}   />{/if}
        </Button>

        <Button variant="ghost" size="icon-sm" onclick={exportCsv} class="text-muted-foreground">
          <Download size={14} />
        </Button>
      </div>
    </header>

    {#if showAddForm}
      <div>
        <FinanceInlineFormCard
          title={m.finance_ui_journal_entry_create_heading()}
          busy={isSubmitting}
          errorMessage={formError}
          repeatable
          onsave={handleSaveNew}
          onclose={() => { formError = ""; showAddForm = false; }}
        >
          {#snippet metadata()}
            <VoucherMetadata bind:number={referenceNumber} bind:date={accountingDate} />
          {/snippet}

            <!-- Mode Selector -->
            <div class="flex flex-wrap items-center gap-2 border-b border-border/50 pb-2">
              <Button
                type="button"
                size="sm"
                variant={entryMode === "compound" ? "default" : "outline"}
                class="h-7 text-xs"
                onclick={() => { entryMode = "compound"; formError = ""; }}
              >
                {m.finance_ui_je_mode_compound()}
              </Button>
              <Button
                type="button"
                size="sm"
                variant={entryMode === "dual_currency" ? "default" : "outline"}
                class="h-7 text-xs"
                onclick={() => { entryMode = "dual_currency"; formError = ""; }}
              >
                {m.finance_ui_je_mode_dual()}
              </Button>
              <Button
                type="button"
                size="sm"
                variant={entryMode === "inter_branch" ? "default" : "outline"}
                class="h-7 text-xs"
                onclick={() => { entryMode = "inter_branch"; formError = ""; }}
              >
                {m.finance_ui_je_mode_inter_branch()}
              </Button>
            </div>

            {#if entryMode === "compound"}
              <div class="space-y-2">
                <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
                  <div>
                    <Label class="text-xs font-semibold mb-1 block">{m.finance_ui_je_default_branch()}</Label>
                    <SearchableSelect
                      bind:value={headerOrgUnitId}
                      items={branches}
                      getItemValue={(b) => b.id}
                      getItemLabel={(b) => b.name_ar || b.name}
                      placeholder={m.finance_ui_je_default_branch_placeholder()}
                      allowClear
                      size="sm"
                    />
                  </div>
                  <div>
                    <Label for="journal-description-notes" class="text-xs font-semibold mb-1 block">{m.finance_ui_description_notes()}</Label>
                    <Input id="journal-description-notes" type="text" bind:value={notes} placeholder={m.finance_ui_journal_notes_placeholder()} class="h-8 text-xs bg-background border-border/60" />
                  </div>
                </div>

                <div class="space-y-2 rounded-md border border-border/50 p-2 bg-muted/10">
                  {#each draftLines as line, idx (line.id)}
                    {@const lineAccounts = activeAccounts.filter((a) => accountAcceptsCurrency(a, line.currencyCode))}
                    <div class="grid grid-cols-1 gap-2 border-b border-border/30 pb-2 last:border-b-0 last:pb-0 md:grid-cols-[minmax(12rem,2fr)_5.5rem_4.5rem_6.5rem_6.5rem_minmax(7rem,1fr)_auto] items-end">
                      <div>
                        <Label class="text-[11px] text-muted-foreground mb-0.5 block">#{idx + 1} {m.finance_ui_account()}</Label>
                        <AccountSearchInput inlineResults bind:value={line.accountId} accounts={lineAccounts} placeholder={m.finance_ui_account_search_placeholder()} />
                      </div>
                      <div>
                        <Label class="text-[11px] text-muted-foreground mb-0.5 block">{m.finance_ui_currency()}</Label>
                        <Select
                          type="single"
                          value={line.currencyCode}
                          onValueChange={(v) => { if (v) handleLineCurrencyChange(line, v); }}
                        >
                          <SelectTrigger class="h-8 w-full text-xs">
                            <span>{line.currencyCode || m.finance_ui_currency()}</span>
                          </SelectTrigger>
                          <SelectContent>
                            {#each currencies as c (c.code)}
                              <SelectItem value={c.code}>{c.code}</SelectItem>
                            {/each}
                          </SelectContent>
                        </Select>
                      </div>
                      <div>
                        <Label class="text-[11px] text-muted-foreground mb-0.5 block">{m.finance_ui_je_rate()}</Label>
                        <Input type="number" step="any" min="0.0001" bind:value={line.exchangeRate} class="h-8 text-xs font-mono" />
                      </div>
                      <div>
                        <Label class="text-[11px] text-muted-foreground mb-0.5 block">{m.finance_ui_debit()}</Label>
                        <Input type="number" step="any" min="0" bind:value={line.debitAmount} oninput={() => { if (Number(line.debitAmount) > 0) line.creditAmount = ""; }} placeholder="0.00" class="h-8 text-xs font-mono" />
                      </div>
                      <div>
                        <Label class="text-[11px] text-muted-foreground mb-0.5 block">{m.finance_ui_credit()}</Label>
                        <Input type="number" step="any" min="0" bind:value={line.creditAmount} oninput={() => { if (Number(line.creditAmount) > 0) line.debitAmount = ""; }} placeholder="0.00" class="h-8 text-xs font-mono" />
                      </div>
                      <div>
                        <Label class="text-[11px] text-muted-foreground mb-0.5 block">{m.finance_ui_je_cost_center()}</Label>
                        <SearchableSelect
                          bind:value={line.costCenterId}
                          items={costCenters.filter((c) => c.is_active)}
                          getItemValue={(cc) => cc.id}
                          getItemLabel={(cc) => `${cc.code} · ${cc.name_ar || cc.name}`}
                          placeholder="—"
                          allowClear
                          size="sm"
                        />
                      </div>
                      <div class="flex items-center gap-1">
                        <Button type="button" variant="ghost" size="icon-sm" disabled={draftLines.length <= 2} onclick={() => removeDraftLine(line.id)} aria-label="Remove line">
                          <XMark size={14} />
                        </Button>
                      </div>
                    </div>
                  {/each}
                </div>

                <div class="flex flex-wrap items-center justify-between gap-2 pt-1 text-xs">
                  <div class="flex items-center gap-2">
                    <Button type="button" variant="outline" size="sm" class="h-7 text-xs gap-1" onclick={addDraftLine}>
                      <Plus size={12} />
                      <span>{m.finance_ui_je_add_line()}</span>
                    </Button>
                    <Button type="button" variant="outline" size="sm" class="h-7 text-xs" onclick={autoBalanceLastLine}>
                      {m.finance_ui_je_auto_balance()}
                    </Button>
                  </div>
                  <div class="flex flex-wrap items-center gap-3 font-mono text-[11px]">
                    <span>{m.finance_ui_je_base_dr()} <strong>{formatDecimal(compoundTotals.baseDebit)}</strong></span>
                    <span>{m.finance_ui_je_base_cr()} <strong>{formatDecimal(compoundTotals.baseCredit)}</strong></span>
                    <span class={compoundTotals.isBalanced ? "text-emerald-600 font-bold" : "text-destructive font-bold"}>
                      {compoundTotals.isBalanced
                        ? m.finance_ui_je_balanced()
                        : `${m.finance_ui_je_diff()} ${formatDecimal(compoundTotals.diff)}`}
                    </span>
                  </div>
                </div>
              </div>
            {:else if entryMode === "dual_currency"}
              <div class="grid grid-cols-1 gap-3 md:grid-cols-2">
                <div class="space-y-2 rounded-md border border-border/50 p-3">
                  <div class="text-xs font-bold text-primary">{m.finance_ui_je_debit_side()}</div>
                  <AccountSearchInput inlineResults bind:value={dualDebitAccountId} accounts={activeAccounts.filter((a) => accountAcceptsCurrency(a, dualDebitCurrency))} placeholder={m.finance_ui_debit_account_select_placeholder()} />
                  <div class="grid grid-cols-2 gap-2">
                    <Select type="single" bind:value={dualDebitCurrency}>
                      <SelectTrigger class="h-8 w-full text-xs">
                        <span>{dualDebitCurrency}</span>
                      </SelectTrigger>
                      <SelectContent>
                        {#each currencies as c (c.code)}
                          <SelectItem value={c.code}>{c.code}</SelectItem>
                        {/each}
                      </SelectContent>
                    </Select>
                    <Input type="number" step="any" min="0.01" bind:value={dualDebitAmount} placeholder="0.00" class="h-8 text-xs font-mono font-bold" />
                  </div>
                  <SearchableSelect
                    bind:value={dualDebitCostCenterId}
                    items={costCenters.filter((c) => c.is_active)}
                    getItemValue={(cc) => cc.id}
                    getItemLabel={(cc) => `${cc.code} · ${cc.name_ar || cc.name}`}
                    placeholder={m.finance_ui_je_cost_center_optional()}
                    allowClear
                    size="sm"
                  />
                </div>

                <div class="space-y-2 rounded-md border border-border/50 p-3">
                  <div class="text-xs font-bold text-primary">{m.finance_ui_je_credit_side()}</div>
                  <AccountSearchInput inlineResults bind:value={dualCreditAccountId} accounts={activeAccounts.filter((a) => accountAcceptsCurrency(a, dualCreditCurrency))} placeholder={m.finance_ui_credit_account_select_placeholder()} />
                  <div class="grid grid-cols-2 gap-2">
                    <Select type="single" bind:value={dualCreditCurrency}>
                      <SelectTrigger class="h-8 w-full text-xs">
                        <span>{dualCreditCurrency}</span>
                      </SelectTrigger>
                      <SelectContent>
                        {#each currencies as c (c.code)}
                          <SelectItem value={c.code}>{c.code}</SelectItem>
                        {/each}
                      </SelectContent>
                    </Select>
                    <Input type="number" step="any" min="0.01" bind:value={dualCreditAmount} placeholder="0.00" class="h-8 text-xs font-mono font-bold" />
                  </div>
                  <SearchableSelect
                    bind:value={dualCreditCostCenterId}
                    items={costCenters.filter((c) => c.is_active)}
                    getItemValue={(cc) => cc.id}
                    getItemLabel={(cc) => `${cc.code} · ${cc.name_ar || cc.name}`}
                    placeholder={m.finance_ui_je_cost_center_optional()}
                    allowClear
                    size="sm"
                  />
                </div>
              </div>
              <div>
                <Label for="dual-notes" class="text-xs font-semibold mb-1 block">{m.finance_ui_description_notes()}</Label>
                <Input id="dual-notes" type="text" bind:value={notes} placeholder={m.finance_ui_journal_notes_placeholder()} class="h-8 text-xs" />
              </div>
            {:else}
              <div class="grid grid-cols-1 gap-3 md:grid-cols-2">
                <div class="space-y-2 rounded-md border border-border/50 p-3">
                  <div class="flex items-center justify-between">
                    <span class="text-xs font-bold">{m.finance_ui_je_from_branch()}</span>
                    {#if fromBranch && !fromBranch.clearing_account_id}
                      <Button type="button" size="sm" variant="outline" class="h-6 text-[11px]" disabled={provisioningBranchId === fromBranch.id} onclick={() => handleProvisionBranchClearing(fromBranch.id)}>
                        {m.finance_ui_je_provision_clearing()}
                      </Button>
                    {/if}
                  </div>
                  <SearchableSelect
                    bind:value={fromBranchId}
                    items={branches}
                    getItemValue={(b) => b.id}
                    getItemLabel={(b) => b.name_ar || b.name}
                    placeholder={m.finance_ui_je_select_source_branch()}
                    allowClear
                    size="sm"
                  />
                  <AccountSearchInput inlineResults bind:value={fromBranchAccountId} accounts={activeAccounts.filter((a) => accountAcceptsCurrency(a, selectedCurrency))} placeholder={m.finance_ui_je_source_account()} />
                  <SearchableSelect
                    bind:value={fromBranchCostCenterId}
                    items={costCenters.filter((c) => c.is_active)}
                    getItemValue={(cc) => cc.id}
                    getItemLabel={(cc) => `${cc.code} · ${cc.name_ar || cc.name}`}
                    placeholder={m.finance_ui_je_cost_center_optional()}
                    allowClear
                    size="sm"
                  />
                </div>

                <div class="space-y-2 rounded-md border border-border/50 p-3">
                  <div class="flex items-center justify-between">
                    <span class="text-xs font-bold">{m.finance_ui_je_to_branch()}</span>
                    {#if toBranch && !toBranch.clearing_account_id}
                      <Button type="button" size="sm" variant="outline" class="h-6 text-[11px]" disabled={provisioningBranchId === toBranch.id} onclick={() => handleProvisionBranchClearing(toBranch.id)}>
                        {m.finance_ui_je_provision_clearing()}
                      </Button>
                    {/if}
                  </div>
                  <SearchableSelect
                    bind:value={toBranchId}
                    items={branches}
                    getItemValue={(b) => b.id}
                    getItemLabel={(b) => b.name_ar || b.name}
                    placeholder={m.finance_ui_je_select_dest_branch()}
                    allowClear
                    size="sm"
                  />
                  <AccountSearchInput inlineResults bind:value={toBranchAccountId} accounts={activeAccounts.filter((a) => accountAcceptsCurrency(a, selectedCurrency))} placeholder={m.finance_ui_je_dest_account()} />
                  <SearchableSelect
                    bind:value={toBranchCostCenterId}
                    items={costCenters.filter((c) => c.is_active)}
                    getItemValue={(cc) => cc.id}
                    getItemLabel={(cc) => `${cc.code} · ${cc.name_ar || cc.name}`}
                    placeholder={m.finance_ui_je_cost_center_optional()}
                    allowClear
                    size="sm"
                  />
                </div>
              </div>
              <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
                <div>
                  <CurrencySelector compact title={m.finance_ui_currency()} description="" bind:currentCurrency={selectedCurrency} currencyOptions={currencies} disabled={isLoading || isSubmitting} />
                </div>
                <div>
                  <Label for="ibr-amount" class="text-xs font-semibold mb-1 block">{m.finance_ui_amount()}</Label>
                  <Input id="ibr-amount" type="number" step="any" min="0.01" bind:value={interBranchAmount} placeholder="0.00" class="h-8 text-xs font-mono font-bold" />
                </div>
                <div>
                  <Label for="ibr-notes" class="text-xs font-semibold mb-1 block">{m.finance_ui_description_notes()}</Label>
                  <Input id="ibr-notes" type="text" bind:value={notes} placeholder={m.finance_ui_journal_notes_placeholder()} class="h-8 text-xs" />
                </div>
              </div>
            {/if}

          {#snippet actions(continueButton)}
            <div class="flex flex-wrap items-center justify-end gap-2">
              <Button type="button" variant="ghost" size="sm" class="h-8 text-xs" onclick={clearForm} disabled={isSubmitting}>
                {m.finance_ui_clear_fields()}
              </Button>
              <Button type="submit"
                variant="default"
                size="sm"
                class="h-8 text-xs font-bold px-4"
                disabled={isSubmitting}
              >
                {isSubmitting ? m.finance_ui_saving() : m.finance_ui_journal_entry_save()}
              </Button>
              {@render continueButton?.()}
            </div>
          {/snippet}
        </FinanceInlineFormCard>
      </div>
    {/if}

    <!-- Grid Container -->
    <div class="flex-1 min-h-0 overflow-hidden">
      <OrbisGrid
        columns={[selectionColumn(), ...columns, detailsColumn]}
        onaction={handleRecordAction}
        source={filteredSource}
        loading={isLoading}
        clientQuery
        showSearch={false}
        search={searchQuery}
        onselection={handleJournalSelection}
        rtl={isAr()}
        readonly
        emptyTitle={m.finance_ui_no_journal_entries()}
      />
    </div>
  </div>
</div>


<FinanceRecordDialog
  bind:open={detailsOpen}
  title={m.finance_ui_record_details()}
  fields={detailRow ? [
    { label: m.finance_ui_voucher_number(), value: detailRow.ref_display },
    { label: m.finance_ui_date(), value: detailRow.date_display },
    { label: m.finance_ui_debit_account(), value: detailRow.debit_account_display },
    { label: m.finance_ui_credit_account(), value: detailRow.credit_account_display },
    { label: m.finance_ui_amount(), value: detailRow.amount_formatted },
    { label: m.finance_ui_currency(), value: detailRow.currency_display },
    { label: m.finance_ui_receipt_status(), value: detailRow.status_display },
    { label: m.finance_ui_description_notes(), value: detailRow.notes_display },
    ...(detailRow.reversal_reason ? [{ label: m.finance_ui_receipt_correction_reason(), value: detailRow.reversal_reason }] : []),
  ] : []}
  onprint={printDetail}
>
  {#snippet actions()}
    {#if detailRow && canReverse(detailRow)}
      <Button type="button" variant="outline" onclick={() => detailRow && openReversal(detailRow)}>{m.finance_ui_reverse_entry()}</Button>
    {:else if sourcePage}
      <Button variant="outline" href={localizeHref(`/${orgId}/finance/${sourcePage.path}`)}>{sourcePage.label}</Button>
    {/if}
  {/snippet}
  <JournalLineDetails entry={detailRow} accountName={getAccountName} />
</FinanceRecordDialog>

{#if reversalOpen && detailRow}
  {#key detailRow.id}
    <FinanceReversalDialog bind:open={reversalOpen} entryId={detailRow.id} number={detailRow.ref_display}
      title={m.finance_ui_reverse_entry()} onreversed={() => loadData(false)} />
  {/key}
{/if}
