<!--
  @component PaymentsManager
  Minimal, elegant, and high-performance Receipt Vouchers (سندات القبض) workspace.
  Adheres strictly to Orbis Clean Architecture and the FinanceOverview design system:
  - Clean card-based payment voucher entry
  - Direct receipt allocation to accounting accounts
  - Sleek top toolbar with search, method filter, and export
  - High-performance OrbisGrid table
  - Real backend payment recording and printable receipts
-->
<script lang="ts">
import { openPrintDialog } from "$lib/stores/print.svelte";
import JournalLineDetails from "./components/journal-line-details.svelte";
import VoucherMetadata from "./components/voucher-metadata.svelte";
import { authStore, effectiveContext } from "$lib/stores";
import { createCashierAssignmentQuery } from "./queries";
import {
  accountAcceptsCurrency,
  eligibleTreasuries,
  resolveTreasury,
} from "./treasury-policy";
import { LoadingIndicator } from "@orbis/ui";
import * as m from "$lib/paraglide/messages";
import { localizeHref } from "$lib/paraglide/runtime";
import { onDestroy, onMount } from "svelte";
import QRCode from "qrcode";
import { createInfiniteQuery, createQuery } from "@tanstack/svelte-query";
import {
  api,
  extractErrorMessage,
  queryClient,
  queryKeys,
  type AccountDto,
  type EnrollmentDto,
  type PaymentDto,
} from "$lib/api";
import { Button } from "@orbis/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@orbis/ui/dialog";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { toast } from "@orbis/ui";
import {
  Plus,
  Refresh,
  Download,
  XMark,
  Printer,
  CheckCircle,
  CreditCard,
} from "@orbis/icons";
import {
  OrbisGrid,
  type GridActionEvent,
  type DataQuery,
  type OrbisColumnDef,
  type SelectionSnapshot,
  type SortSpec,
  selectionColumn,
} from "@orbis/svelte-grid";
import AccountSearchInput from "$lib/features/finance/components/account-search-input.svelte";
import { tick } from "svelte";
import { financeRecordColumn, paymentMethodLabel } from "./record-presentation";
import FinanceRecordDialog from "./components/finance-record-dialog.svelte";
import FinanceInlineFormCard from "$lib/features/finance/components/finance-inline-form-card.svelte";
import DateRangeFilter from "$lib/shared/components/date-range-filter.svelte";
import { createDefaultDateRange } from "$lib/shared/components/date-range";
import CurrencySelector from "$lib/shared/components/currency-selector.svelte";
import { formatDateKey } from "$lib/core/i18n/format";
import { formatCurrency, formatDate, isAr } from "$lib/core/i18n";
import { orgContext } from "$lib/stores/org-context.svelte";
import type { CurrencyDto } from "$lib/api/types";

import {
  gatewayAttemptMessage,
  gatewayAttemptStorageKey,
  paymentRequestFingerprint,
  persistentGatewayAttempt,
} from "./payment-attempt-key";
import PaymentMethodField from "./components/payment-method-field.svelte";
import {
  createAvailablePaymentMethodsQuery,
  manualPaymentMethods,
} from "./queries";
import {
  accountQueryOptions,
  isCashOrBankAccount,
  refreshPaymentData,
} from "./queries";

let { orgId }: { orgId: string } = $props();

type ReceiptLine = {
  id: number;
  sequence: number;
  accountId: string;
  amount: number | null;
  notes: string;
};

let nextReceiptLineId = 1;
function createReceiptLine(): ReceiptLine {
  const id = nextReceiptLineId++;
  return {
    id,
    sequence: id,
    accountId: "",
    amount: null,
    notes: "",
  };
}

// Dynamic payment methods from Integration Layer
const paymentMethodsQuery = createAvailablePaymentMethodsQuery(() => orgId);
const availablePaymentMethods = $derived(
  paymentMethodsQuery.data ?? manualPaymentMethods(),
);

// ── State ──────────────────────────────────────────────────────────────
let accounts = $state<AccountDto[]>([]);
let treasuries = $state<AccountDto[]>([]);
let currencies = $state<CurrencyDto[]>([]);
let students = $state<EnrollmentDto[]>([]);
let isLoading = $state(true);
let isSubmitting = $state(false);
let formError = $state("");
let showAddForm = $state(false);

// Form Fields
let receiptNumber = $state("");
let replacementFeeId = $state<string | undefined>();
let paymentDate = $state(formatDateKey(new Date()));
let selectedTreasuryId = $state("");
let selectedCurrency = $state(orgContext.baseCurrency || "");
let paymentMethod = $state("cash");
let sourceToken = $state("");
let methodReference = $state("");
let gatewayFlowMode = $state<"pos_reference" | "payment_link">("pos_reference");
let checkoutLinkUrl = $state("");
let notifyFeePayerAccountId = $state("");
let checkoutNotified = $state<boolean | null>(null);
let checkoutQrDataUrl = $state("");
let pendingPaymentId = $state("");
let isCreatingCheckoutLink = $state(false);
let isCheckingStatus = $state(false);
let statusPollTimer: ReturnType<typeof setInterval> | null = null;
let receiptLines = $state<ReceiptLine[]>([createReceiptLine()]);
const paymentAttemptKeys = new Map<string, string>();
const availableCurrencies = $derived([
  ...currencies,
  ...Array.from(
    new Set(
      treasuries
        .map((account) => account.currency)
        .filter((currency): currency is string => Boolean(currency))
        .filter(
          (currency) =>
            !currencies.some(
              (option) => option.code.toUpperCase() === currency.toUpperCase(),
            ),
        ),
    ),
  ).map(
    (currency) =>
      ({
        code: currency,
        name: currency,
        name_ar: null,
        symbol: currency,
        symbol_position: "after",
        decimal_places: 2,
        exchange_rate: "1",
      }) as CurrencyDto,
  ),
]);
const settingsQuery = createCashierAssignmentQuery(() => orgId);
const cashAssignment = $derived(
  settingsQuery.data && !settingsQuery.isError
    ? (settingsQuery.data[authStore.userId ?? ""] ?? null)
    : undefined,
);
const methodTreasuries = $derived(
  eligibleTreasuries(treasuries, paymentMethod, cashAssignment),
);
const treasuryAccountsForCurrency = $derived(
  methodTreasuries.filter((account) =>
    accountAcceptsCurrency(account, selectedCurrency),
  ),
);
const activeTreasuryId = $derived(
  resolveTreasury(treasuryAccountsForCurrency, selectedTreasuryId),
);

let initialTreasuryResolved = $state(false);
$effect(() => {
  if (
    initialTreasuryResolved ||
    cashAssignment === undefined ||
    !treasuries.length
  )
    return;
  initialTreasuryResolved = true;
  const initialId = activeTreasuryId || methodTreasuries[0]?.id;
  if (initialId) handleTreasuryChange(initialId);
});
const receivableAccounts = $derived(
  accounts.filter(
    (account) =>
      account.is_active &&
      !isCashOrBankAccount(account) &&
      accountAcceptsCurrency(account, selectedCurrency),
  ),
);
const calculatedTotal = $derived(
  receiptLines.reduce((total, line) => total + (Number(line.amount) || 0), 0),
);

const selectedPaymentMethodObj = $derived(
  availablePaymentMethods.find((method) => method.id === paymentMethod),
);

// Filters
let searchQuery = $state("");
let methodFilter = $state("all");
let dateRange = $state(createDefaultDateRange());
let gridSort = $state<SortSpec[]>([]);
const paymentPageSort = $derived.by(() => {
  const sort = gridSort[0];
  const fieldByColumn: Record<string, string> = {
    receipt_display: "receipt_number",
    date_display: "paid_at",
    amount_formatted: "amount",
    currency_display: "currency_code",
    method_display: "method",
  };
  const sortBy = sort ? fieldByColumn[sort.id] : undefined;
  return sortBy ? { sort_by: sortBy, sort_dir: sort!.dir } : {};
});
function handlePaymentGridQuery(query: DataQuery) {
  gridSort = query.sorts ?? [];
  searchQuery = query.search ?? "";
}

const paymentPageFilter = $derived({
  method: methodFilter === "all" ? undefined : methodFilter,
  from_date: dateRange.fromDate || undefined,
  to_date: dateRange.toDate || undefined,
});
const paymentsQuery = createInfiniteQuery(() => {
  const filters = {
    ...paymentPageFilter,
    search: searchQuery.trim() || undefined,
    ...paymentPageSort,
  };
  return {
    queryKey: [...queryKeys.finance.payments(orgId, filters), "paginated"],
    queryFn: ({ pageParam }) =>
      api.listPaymentsPaginated({ ...filters, page: pageParam, page_size: 50 }),
    initialPageParam: 1,
    getNextPageParam: (lastPage) =>
      lastPage.page < lastPage.total_pages ? lastPage.page + 1 : undefined,
    enabled: Boolean(orgId),
    staleTime: 2 * 60 * 1000,
  };
});
const payments = $derived(
  paymentsQuery.data?.pages.flatMap((page) => page.items) ?? [],
);
const gridLoading = $derived(
  isLoading || (paymentsQuery.isLoading && !paymentsQuery.data),
);
async function loadMorePayments() {
  const result = await paymentsQuery.fetchNextPage();
  if (result.isError) throw result.error;
}

// Print
let paymentSelection = $state<SelectionSnapshot>({
  mode: "explicit",
  ids: new Set(),
  range: null,
  active: null,
});

onMount(async () => {
  await loadData(false);
});

async function loadData(refreshPayments = true) {
  isLoading = true;
  try {
    const [accountsList, enrollmentsList, currenciesList] = await Promise.all([
      queryClient.fetchQuery(accountQueryOptions(orgId)),
      api.listEnrollments
        ? api.listEnrollments().catch(() => [])
        : Promise.resolve([]),
      queryClient.fetchQuery({
        queryKey: queryKeys.finance.currencies(),
        queryFn: () => api.listCurrencies(),
        staleTime: 10 * 60 * 1000,
      }),
    ]);

    accounts = accountsList || [];
    treasuries = (accountsList || []).filter(isCashOrBankAccount);
    currencies = currenciesList || [];

    students = enrollmentsList || [];

    if (refreshPayments) {
      await queryClient.invalidateQueries({
        queryKey: queryKeys.finance.paymentsForOrg(orgId),
      });
    }
  } catch (e) {
    console.error("Failed to load payments data:", e);
    toast.error(m.finance_ui_payments_load_failed());
  } finally {
    isLoading = false;
  }
}

function handleCurrencyChange(currency: string | undefined) {
  if (!currency || currency === selectedCurrency) return;
  selectedCurrency = currency.toUpperCase();
  const matchingTreasury =
    methodTreasuries.find(
      (account) =>
        String(account.id) === selectedTreasuryId &&
        accountAcceptsCurrency(account, currency),
    ) ??
    methodTreasuries.find((account) =>
      accountAcceptsCurrency(account, currency),
    );
  if (matchingTreasury) handleTreasuryChange(String(matchingTreasury.id));
  else {
    selectedTreasuryId = "";
    for (const line of receiptLines) line.accountId = "";
  }
}

function handleTreasuryChange(accountId: string) {
  selectedTreasuryId = accountId;
  const treasury = treasuries.find(
    (account) => String(account.id) === accountId,
  );
  const restrictedCurrency =
    treasury && treasury.allow_multi_currency === false
      ? treasury.currency
      : null;
  if (restrictedCurrency) selectedCurrency = restrictedCurrency.toUpperCase();
  const targetCurrency = restrictedCurrency || selectedCurrency;
  for (const line of receiptLines) {
    const receivableAccount = accounts.find(
      (account) => String(account.id) === line.accountId,
    );
    if (
      receivableAccount &&
      targetCurrency &&
      !accountAcceptsCurrency(receivableAccount, targetCurrency)
    ) {
      line.accountId = "";
    }
  }
}

function addReceiptLine() {
  const line = createReceiptLine();
  receiptLines = [...receiptLines, line];
  return line.id;
}

function addReceiptLineAndFocus() {
  if (isSubmitting || selectedPaymentMethodObj?.is_digital_gateway) return;
  const lineId = addReceiptLine();
  requestAnimationFrame(() => {
    const accountInput = document.getElementById(
      `receipt-line-account-${lineId}`,
    );
    if (accountInput instanceof HTMLInputElement) accountInput.focus();
  });
}

function handleQuickAddReceiptLine(event: KeyboardEvent) {
  if (event.key !== "Enter" || !event.shiftKey || isSubmitting) return;
  event.preventDefault();
  event.stopPropagation();
  addReceiptLineAndFocus();
}

function removeReceiptLine(lineId: number) {
  if (receiptLines.length === 1) {
    receiptLines = [createReceiptLine()];
    return;
  }
  receiptLines = receiptLines.filter((line) => line.id !== lineId);
}

function stopStatusPoll() {
  if (statusPollTimer) {
    clearInterval(statusPollTimer);
    statusPollTimer = null;
  }
}

onDestroy(() => {
  stopStatusPoll();
});

function clearForm() {
  stopStatusPoll();
  receiptNumber = "";
  replacementFeeId = undefined;
  paymentDate = formatDateKey(new Date());
  sourceToken = "";
  methodReference = "";
  checkoutLinkUrl = "";
  notifyFeePayerAccountId = "";
  checkoutNotified = null;
  checkoutQrDataUrl = "";
  pendingPaymentId = "";
  paymentAttemptKeys.clear();
  receiptLines = [createReceiptLine()];
  formError = "";
}

async function checkPendingPaymentStatus(silent = false) {
  if (!pendingPaymentId || isCheckingStatus) return;
  isCheckingStatus = true;
  try {
    const res = await api.gatewayPaymentStatus(pendingPaymentId);
    const st = (res?.status ?? "").toLowerCase();
    if (st === "completed" || st === "posted") {
      stopStatusPoll();
      toast.success(m.finance_ui_payment_confirmed_posted());
      void refreshPaymentData(queryClient, orgId);
      clearForm();
      showAddForm = false;
    } else if (!silent) {
      toast.info(m.finance_ui_payment_still_pending());
    }
  } catch {
    // Keep silent on background poll
  } finally {
    isCheckingStatus = false;
  }
}

async function handleCreateCheckoutLink() {
  if (!activeTreasuryId) {
    formError = m.finance_ui_treasury_required();
    return;
  }
  const [first, ...additional] = receiptLines
    .filter((line) => line.accountId && (Number(line.amount) || 0) > 0)
    .map((line) => ({
      account_id: line.accountId,
      amount: String(line.amount),
      notes: line.notes.trim() || undefined,
    }));
  if (!first) {
    formError = m.finance_ui_amount_must_be_positive();
    return;
  }
  const payer = additional.length
    ? undefined
    : accountsById.get(first.account_id);
  formError = "";
  isCreatingCheckoutLink = true;
  stopStatusPoll();
  try {
    const res = await api.createPaymentCheckoutLink({
      notify_fee_payer: Boolean(
        checkoutStudentAccountId &&
          notifyFeePayerAccountId === first.account_id,
      ),
      account_id: activeTreasuryId,
      receivable_account_id: first.account_id,
      amount: first.amount,
      additional_allocations: additional,
      method: paymentMethod,
      payer_name: payer?.name_ar || payer?.name || undefined,
      notes: first.notes,
      currency_code: selectedCurrency || undefined,
      description: first.notes || undefined,
    });
    checkoutLinkUrl = res.checkout_url;
    checkoutNotified = res.guardian_notification_created ?? null;
    pendingPaymentId = res.payment_id;
    checkoutQrDataUrl = await QRCode.toDataURL(res.checkout_url, {
      width: 160,
      margin: 1,
    });
    statusPollTimer = setInterval(() => {
      void checkPendingPaymentStatus(true);
    }, 5000);
    toast.success(m.finance_ui_checkout_link_created());
  } catch (error) {
    formError =
      extractErrorMessage(error) || m.finance_ui_checkout_link_failed();
  } finally {
    isCreatingCheckoutLink = false;
  }
}

async function getPaymentAttemptKey(
  request: Parameters<typeof api.processPayment>[0],
) {
  const fingerprint = await paymentRequestFingerprint(request);
  const existing = paymentAttemptKeys.get(fingerprint);
  if (existing) return existing;
  const key = crypto.randomUUID();
  paymentAttemptKeys.set(fingerprint, key);
  return key;
}

const receivableAccountIds = $derived(
  new Set(receivableAccounts.map((account) => String(account.id))),
);
const accountsById = $derived(
  new Map(accounts.map((account) => [String(account.id), account])),
);
const checkoutStudentAccountId = $derived(
  receiptLines.length === 1 &&
    accountsById.get(receiptLines[0]?.accountId)?.entity_type === "student"
    ? receiptLines[0].accountId
    : "",
);
const enrollmentsById = $derived(
  new Map(students.map((item) => [item.id, item])),
);
const enrollmentByStudentId = $derived.by(() => {
  const index = new Map<string, EnrollmentDto>();
  for (const item of students) {
    if (!index.has(item.student_id)) index.set(item.student_id, item);
  }
  return index;
});

async function handleSavePayment(continueEntry: boolean) {
  if (isSubmitting) return;
  formError = "";
  if (receiptLines.some((line) => !line.accountId)) {
    formError = m.finance_ui_credit_account_required();
    return;
  }
  if (receiptLines.some((line) => !receivableAccountIds.has(line.accountId))) {
    formError = m.finance_ui_credit_account_required();
    return;
  }
  if (!activeTreasuryId) {
    formError = m.finance_ui_treasury_required();
    return;
  }

  if (
    receiptLines.some(
      (line) =>
        line.amount == null ||
        !Number.isFinite(line.amount) ||
        line.amount <= 0,
    )
  ) {
    formError = m.finance_ui_payment_amount_invalid();
    return;
  }

  if (
    !selectedPaymentMethodObj ||
    (paymentMethodsQuery.isError && selectedPaymentMethodObj.is_digital_gateway)
  ) {
    formError = m.finance_ui_payment_method_unavailable();
    return;
  }
  if (
    selectedPaymentMethodObj.is_digital_gateway &&
    receiptLines.length !== 1
  ) {
    formError = m.finance_ui_payment_gateway_single_line();
    return;
  }
  if (replacementFeeId && receiptLines.length !== 1) return;
  if (selectedPaymentMethodObj.requires_source_token && !sourceToken.trim()) {
    formError = m.finance_ui_payment_gateway_token_required();
    return;
  }

  isSubmitting = true;
  let gatewayAttemptId: string | undefined;
  try {
    const [first, ...additional] = receiptLines.map((line) => ({
      account_id: line.accountId,
      amount: String(line.amount),
      notes: line.notes.trim() || undefined,
    }));
    if (!first) return;
    const payer = additional.length
      ? undefined
      : accountsById.get(first.account_id);
    const request = {
      fee_id: replacementFeeId,
      receivable_account_id: replacementFeeId ? undefined : first.account_id,
      account_id: activeTreasuryId,
      amount: first.amount,
      additional_allocations: additional,
      method: paymentMethod,
      source: selectedPaymentMethodObj.requires_source_token
        ? sourceToken.trim()
        : undefined,
      payer_name: payer?.name_ar || payer?.name || undefined,
      receipt_number: receiptNumber.trim() || undefined,
      payment_date: paymentDate || undefined,
      reference:
        paymentMethod === "bank_transfer" ||
        paymentMethod === "check" ||
        Boolean(selectedPaymentMethodObj?.is_digital_gateway)
          ? methodReference.trim() || undefined
          : undefined,
      notes: first.notes,
    };
    const storageKey = request.source
      ? await gatewayAttemptStorageKey(orgId, authStore.userId, request)
      : undefined;
    if (storageKey) gatewayAttemptId = persistentGatewayAttempt(storageKey);
    await api.processPayment({
      ...request,
      currency_code: selectedCurrency || undefined,
      idempotency_key:
        gatewayAttemptId ?? (await getPaymentAttemptKey(request)),
    });
    if (storageKey) localStorage.removeItem(storageKey);
    toast.success(m.finance_ui_receipt_posted_success());
    void refreshPaymentData(queryClient, orgId);
    clearForm();
    if (!continueEntry) showAddForm = false;
  } catch (error) {
    formError =
      (gatewayAttemptId
        ? await gatewayAttemptMessage(gatewayAttemptId)
        : undefined) ??
      (extractErrorMessage(error) || m.finance_ui_receipt_save_failed());
  } finally {
    isSubmitting = false;
  }
}

// ── Grid Data ─────────────────────────────────────────────────────────
function toPaymentGridRow(p: PaymentDto, idx: number) {
  const enrollment = p.enrollment_id
    ? enrollmentsById.get(p.enrollment_id)
    : p.student_id
      ? enrollmentByStudentId.get(p.student_id)
      : undefined;
  const accountName = p.payer_name || enrollment?.student_number || "—";
  const treasury = accountsById.get(String(p.account_id));
  const treasuryName = treasury
    ? treasury.name_ar || treasury.name || m.finance_ui_treasury()
    : m.finance_ui_main_treasury();
  const amt = Number(p.amount || 0);
  const curr = p.currency_code || orgContext.baseCurrency || "";

  return {
    ...p,
    payment_method: p.method,
    __idx: idx + 1,
    receipt_display: p.receipt_number || p.id.slice(0, 8),
    date_display: formatDate(p.paid_at || p.created_at) || "—",
    counter_account_display: accountName,
    treasury_display: treasuryName,
    amount_formatted: formatCurrency(amt, curr),
    currency_display: curr,
    method_display: paymentMethodLabel(p.method),
    reference_display: p.reference || "—",
    status_display:
      p.status === "corrected"
        ? m.finance_ui_receipt_corrected()
        : p.status === "reconciled"
          ? m.finance_ui_receipt_reconciled()
          : p.status === "unposted"
            ? m.finance_ui_draft_status()
            : m.finance_ui_receipt_posted(),
  };
}

const gridSource = $derived(payments.map(toPaymentGridRow));

const filteredSource = $derived(gridSource);
const selectedPayments = $derived(
  filteredSource.filter(
    (payment) =>
      payment.status !== "corrected" &&
      (paymentSelection.mode === "allMatching"
        ? !paymentSelection.ids.has(payment.id)
        : paymentSelection.ids.has(payment.id)),
  ),
);

function openPrint(rows: (typeof gridSource)[number][]) {
  if (!rows.length) return;
  openPrintDialog(
    "finance",
    rows.map((row) => row.id),
    rows.map((row) => row.receipt_display),
    { documentType: "RECEIPT", sourceKey: "finance.payment_receipt" },
  );
}

async function printDetail() {
  if (!detailRow) return;
  const row = detailRow;
  detailsOpen = false;
  await tick();
  openPrint([row]);
}

function handlePaymentSelection(selection: SelectionSnapshot) {
  paymentSelection = selection;
}

function canEditReceipt(row: Record<string, unknown>) {
  return (
    effectiveContext.hasPermission("finance:payment") &&
    row.status === "posted" &&
    ["cash", "bank_transfer", "check"].includes(String(row.method))
  );
}

function canCorrectReceipt(row: Record<string, unknown>) {
  return canEditReceipt(row) && (!row.student_id || Boolean(row.fee_id));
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
          id: "print",
          icon: "Printer",
          label: m.finance_ui_print(),
          secondary: true,
          visible: (row: Record<string, unknown>) => row.status !== "corrected",
        },
        {
          id: "edit",
          label: m.finance_ui_receipt_edit_reference(),
          secondary: true,
          visible: canEditReceipt,
        },
        {
          id: "correct",
          label: m.finance_ui_receipt_correct(),
          secondary: true,
          visible: canCorrectReceipt,
        },
      ],
    },
  };
});
let detailsOpen = $state(false);
let correctionOpen = $state(false);
let correctionRow = $state<(typeof gridSource)[number] | undefined>();
let correctionReason = $state("");
let editReference = $state<string | null>(null);
let correctionError = $state("");
let isCorrecting = $state(false);
let detailRow = $state<(typeof gridSource)[number] | undefined>();
const receiptJournal = createQuery(() => {
  const journalId = detailRow?.journal_entry_id ?? "";
  return {
    queryKey: [...queryKeys.finance.journalEntries(orgId), journalId],
    queryFn: () => api.getJournalEntry(journalId),
    enabled: detailsOpen && Boolean(journalId),
  };
});
function receiptAccountName(accountId: string) {
  const account = accountsById.get(accountId);
  return account?.name_ar || account?.name || accountId;
}

async function openCorrection(
  row: (typeof gridSource)[number],
  referenceOnly = false,
) {
  if (
    !(referenceOnly ? canEditReceipt(row) : canCorrectReceipt(row)) ||
    isCorrecting
  )
    return;
  editReference = referenceOnly ? (row.reference ?? "") : null;
  detailsOpen = false;
  correctionRow = row;
  correctionReason = "";
  correctionError = "";
  await tick();
  correctionOpen = true;
}

async function submitCorrection(event: SubmitEvent) {
  event.preventDefault();
  const row = correctionRow;
  const reason = correctionReason.trim();
  if (!row || !canEditReceipt(row) || !reason || isCorrecting) return;
  isCorrecting = true;
  correctionError = "";
  try {
    const reference = editReference?.trim();
    await api.updatePayment(
      row.id,
      reference === undefined
        ? { operation: "reverse", reason }
        : { operation: "reference", reference, reason },
    );
    detailRow =
      reference === undefined
        ? {
            ...row,
            status: "corrected",
            status_display: m.finance_ui_receipt_corrected(),
          }
        : { ...row, reference, reference_display: reference || "—" };
    correctionOpen = false;
    await tick();
    detailsOpen = true;
    toast.success(
      reference === undefined
        ? m.finance_ui_receipt_correction_success()
        : m.finance_ui_receipt_reference_updated(),
    );
    void refreshPaymentData(queryClient, orgId);
  } catch (error) {
    correctionError =
      extractErrorMessage(error) || m.finance_ui_receipt_correction_error();
  } finally {
    isCorrecting = false;
  }
}

function openReplacement() {
  if (
    detailRow?.status !== "corrected" ||
    isSubmitting ||
    pendingPaymentId ||
    !receiptJournal.data
  )
    return;
  const original = detailRow;
  const journal = receiptJournal.data;
  clearForm();
  selectedCurrency = original.currency_code;
  selectedTreasuryId = original.account_id;
  paymentMethod = original.method;
  replacementFeeId = original.fee_id ?? undefined;
  if (journal) {
    const lines = journal.lines.filter(
      (line) => Number(line.credit_amount) > 0,
    );
    if (lines.length)
      receiptLines = lines.map((line) => ({
        ...createReceiptLine(),
        accountId: line.account_id,
        amount: Number(line.credit_amount),
        notes: line.description || "",
      }));
  }
  detailsOpen = false;
  showAddForm = true;
}

function handleRecordAction(event: GridActionEvent) {
  const row = gridSource.find((item) => item.id === event.row.id);
  if (!row) return;
  if (event.actionId === "print") openPrint([row]);
  if (event.actionId === "edit") void openCorrection(row, true);
  if (event.actionId === "correct") void openCorrection(row);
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
    id: "receipt_display",
    prop: "receipt_display",
    header: m.finance_ui_voucher_number(),
    name: m.finance_ui_voucher_number(),
    width: 110,
    size: 110,
    readonly: true,
    sortable: true,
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
    sortable: true,
    align: "center",
  },
  {
    id: "counter_account_display",
    prop: "counter_account_display",
    header: m.finance_ui_credit_account(),
    name: m.finance_ui_credit_account(),
    width: 220,
    size: 220,
    readonly: true,
    cellClass: "font-medium",
  },
  {
    id: "treasury_display",
    prop: "treasury_display",
    header: m.finance_ui_receiving_account(),
    name: m.finance_ui_receiving_account(),
    width: 180,
    size: 180,
    readonly: true,
  },
  {
    id: "amount_formatted",
    prop: "amount_formatted",
    header: m.finance_ui_received_amount(),
    name: m.finance_ui_received_amount(),
    width: 140,
    size: 140,
    readonly: true,
    sortable: true,
    align: "end",
    cellClass: "font-mono font-bold text-emerald-600 dark:text-emerald-400",
  },
  {
    id: "currency_display",
    prop: "currency_display",
    header: m.finance_ui_currency(),
    name: m.finance_ui_currency(),
    width: 80,
    size: 80,
    readonly: true,
    sortable: true,
    align: "center",
  },
  {
    id: "method_display",
    prop: "method_display",
    header: m.finance_ui_payment_method(),
    name: m.finance_ui_payment_method(),
    width: 110,
    size: 110,
    readonly: true,
    sortable: true,
    align: "center",
  },
  {
    id: "reference_display",
    prop: "reference_display",
    header: m.finance_ui_reference(),
    name: m.finance_ui_reference(),
    width: 220,
    size: 220,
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
    sortable: false,
  },
];

async function exportCsv() {
  try {
    const allPayments = await api.listPayments({
      ...paymentPageFilter,
      search: searchQuery.trim() || undefined,
    });
    const rows = allPayments
      .map(toPaymentGridRow)
      .map((payment) => [
        payment.receipt_display,
        payment.date_display,
        payment.counter_account_display,
        payment.treasury_display,
        payment.amount_formatted,
        payment.currency_display,
        payment.method_display,
        payment.reference_display,
        payment.status_display,
      ]);
    const csv = [
      [
        m.finance_ui_receipt(),
        m.finance_ui_date(),
        m.finance_ui_credit_account(),
        m.finance_ui_treasury(),
        m.finance_ui_amount(),
        m.finance_ui_currency(),
        m.finance_ui_payment_method(),
        m.finance_ui_reference(),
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
      filename: `payments-${orgId}.csv`,
      mimeType: "text/csv;charset=utf-8",
      filterName: "CSV",
      extensions: ["csv"],
    });
  } catch (error) {
    toast.error(extractErrorMessage(error));
  }
}
</script>

<div class="flex h-full min-h-0 w-full flex-col overflow-hidden p-6 font-sans bg-background/50">
  <div class="flex min-h-0 w-full flex-1 flex-col gap-4">
    
    <!-- Top Action Bar -->
    <header class="flex shrink-0 flex-wrap items-center justify-between gap-3">
      <div class="flex flex-wrap items-center gap-2">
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
            <span>{m.finance_ui_new_receipt()}</span>
          {/if}
        </Button>
        <Button
          href={localizeHref(`/${orgId}/finance/payments/pos`)}
          variant="outline"
          size="sm"
          class="h-8 shrink-0 gap-1.5 px-3 text-xs"
        >
          <CreditCard size={14} />
          {m.finance_pos_quick_pos_payment_register()}
        </Button>
        <Button
          variant="outline"
          size="sm"
          class="h-8 px-3 text-xs font-semibold shrink-0 gap-1.5"
          disabled={selectedPayments.length === 0}
          onclick={() => openPrint(selectedPayments)}
        >
          <Printer size={14} />
          <span>{m.finance_ui_print_receipt()}{selectedPayments.length ? ` (${selectedPayments.length})` : ""}</span>
        </Button>
      </div>

      <div class="flex items-center gap-2">
        <Select
          type="single"
          value={methodFilter}
          onValueChange={(value) => (methodFilter = value ?? "all")}
        >
          <SelectTrigger class="h-8 w-auto min-w-36 bg-card text-xs">
            {methodFilter === "all"
              ? m.finance_ui_all_payment_methods()
              : availablePaymentMethods.find((method) => method.id === methodFilter)?.name}
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="all">{m.finance_ui_all_payment_methods()}</SelectItem>
          {#each availablePaymentMethods as m (m.id)}
              <SelectItem value={m.id}>{m.name}</SelectItem>
          {/each}
          </SelectContent>
        </Select>

        <DateRangeFilter bind:value={dateRange} />

        <Button variant="ghost" size="icon-sm" onclick={() => { void loadData(); }} disabled={isLoading || isSubmitting} aria-label={m.common_control_refresh()} class="text-muted-foreground">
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
          title={m.finance_ui_receipt_create_heading()}
          busy={isSubmitting || isCreatingCheckoutLink}
          errorMessage={formError}
          repeatable={!(Boolean(selectedPaymentMethodObj?.supports_checkout_link) && gatewayFlowMode === "payment_link")}
          saveDisabled={!selectedPaymentMethodObj || (selectedPaymentMethodObj.is_digital_gateway && receiptLines.length !== 1)}
          onsave={(continueEntry) =>
            selectedPaymentMethodObj?.supports_checkout_link && gatewayFlowMode === "payment_link"
              ? handleCreateCheckoutLink()
              : handleSavePayment(continueEntry)}
          onclose={() => { formError = ""; showAddForm = false; }}
        >
          {#snippet metadata()}
            <VoucherMetadata bind:number={receiptNumber} bind:date={paymentDate} dateLabel={m.template_schema_receipt_date()} />
          {/snippet}
            <div class="grid min-w-0 grid-cols-1 gap-4 @min-[30rem]/workspace:grid-cols-2 @min-[50rem]/workspace:grid-cols-[minmax(9rem,0.7fr)_minmax(0,1.4fr)_minmax(0,1fr)]">
              <div class="min-w-0">
                <CurrencySelector
                  compact
                  title={m.finance_ui_currency()}
                  description=""
                  currentCurrency={selectedCurrency}
                  currencyOptions={availableCurrencies}
                  onchange={handleCurrencyChange}
                  disabled={isSubmitting || isLoading}
                />
              </div>
              <PaymentMethodField
                methods={replacementFeeId ? availablePaymentMethods.filter((method) => !method.is_digital_gateway) : availablePaymentMethods}
                value={paymentMethod}
                disabled={isSubmitting}
                loading={paymentMethodsQuery.isFetching}
                loadFailed={paymentMethodsQuery.isError}
                onretry={() => { void paymentMethodsQuery.refetch(); }}
                onchange={(value) => { stopStatusPoll(); paymentMethod = value; selectedTreasuryId = ""; sourceToken = ""; methodReference = ""; checkoutLinkUrl = ""; checkoutQrDataUrl = ""; pendingPaymentId = ""; gatewayFlowMode = "pos_reference"; }}
              />
              <div class="min-w-0">
                <Label for="receipt-receiving-account" class="mb-1 block text-xs font-semibold text-foreground">{paymentMethod === "cash" ? m.finance_ui_cash_treasury() : m.finance_ui_account_type_bank()}</Label>
                <AccountSearchInput inlineResults id="receipt-receiving-account"
                  value={activeTreasuryId}
                  placeholder={treasuryAccountsForCurrency.length ? m.finance_ui_treasury_select_placeholder() : m.finance_ui_no_matching_treasury()}
                  accounts={treasuryAccountsForCurrency}
                  onchange={(value) => handleTreasuryChange(value ?? "")}
                  disabled={isSubmitting}
                  class="h-9 w-full text-xs"
                />
              </div>
            </div>
            {#if selectedPaymentMethodObj?.supports_checkout_link}
              <div class="inline-flex w-fit flex-wrap items-center gap-1 rounded-md border border-border bg-muted/50 p-1" role="tablist">
                <button
                  type="button"
                  role="tab"
                  aria-selected={gatewayFlowMode === "pos_reference"}
                  class="rounded px-3 py-1.5 text-xs font-medium transition-colors {gatewayFlowMode === 'pos_reference' ? 'bg-background text-foreground shadow-xs' : 'text-muted-foreground hover:text-foreground'}"
                  onclick={() => { gatewayFlowMode = "pos_reference"; }}
                >
                  {m.finance_ui_gateway_mode_pos()}
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={gatewayFlowMode === "payment_link"}
                  class="rounded px-3 py-1.5 text-xs font-medium transition-colors {gatewayFlowMode === 'payment_link' ? 'bg-background text-foreground shadow-xs' : 'text-muted-foreground hover:text-foreground'}"
                  onclick={() => { gatewayFlowMode = "payment_link"; }}
                >
                  {m.finance_ui_gateway_mode_link()}
                </button>
              </div>
            {/if}
            {#if paymentMethod === "bank_transfer" || paymentMethod === "check" || (selectedPaymentMethodObj?.is_digital_gateway && gatewayFlowMode === "pos_reference")}
              <div class="min-w-0 space-y-2">
                <Label for="receipt-method-reference" class="mb-1 block text-xs font-semibold">
                  {paymentMethod === "check"
                    ? m.finance_ui_check_reference_label()
                    : selectedPaymentMethodObj?.is_digital_gateway
                      ? m.finance_ui_gateway_reference_label()
                      : m.finance_ui_transfer_reference_label()}
                </Label>
                <Input id="receipt-method-reference"
                  bind:value={methodReference}
                  placeholder={paymentMethod === "check"
                    ? m.finance_ui_check_reference_placeholder()
                    : selectedPaymentMethodObj?.is_digital_gateway
                      ? m.finance_ui_gateway_reference_placeholder()
                      : m.finance_ui_transfer_reference_placeholder()}
                  class="h-9 text-xs"
                  disabled={isSubmitting}
                />
              </div>
            {/if}
            {#if selectedPaymentMethodObj?.supports_checkout_link && gatewayFlowMode === "payment_link"}
              <div class="space-y-3 rounded-md border border-border bg-muted/20 p-3">
                <p class="text-xs text-muted-foreground">
                  {m.finance_ui_awaiting_parent_payment()}
                </p>
                {#if checkoutStudentAccountId && !checkoutLinkUrl}
                  <label class="flex min-h-8 items-center gap-2 text-sm">
                    <input
                      type="checkbox"
                      checked={notifyFeePayerAccountId === checkoutStudentAccountId}
                      onchange={(event) => {
                        notifyFeePayerAccountId = event.currentTarget.checked ? checkoutStudentAccountId : "";
                      }}
                      disabled={isCreatingCheckoutLink}
                    />
                    {m.finance_ui_checkout_notify_guardian()}
                  </label>
                {/if}
                {#if checkoutLinkUrl}
                  {#if checkoutNotified !== null}
                    <p role="status" class="text-xs text-muted-foreground">
                      {checkoutNotified ? m.finance_ui_checkout_guardian_notified() : m.finance_ui_checkout_guardian_not_delivered()}
                    </p>
                  {/if}
                  <div class="flex flex-col gap-3 rounded-md border border-border bg-background p-3 sm:flex-row sm:items-center">
                    {#if checkoutQrDataUrl}
                      <img
                        src={checkoutQrDataUrl}
                        alt="Payment QR"
                        class="h-28 w-28 shrink-0 rounded border border-border bg-white p-1"
                      />
                    {/if}
                    <div class="min-w-0 flex-1 space-y-2 text-xs">
                      <div class="truncate rounded bg-muted/40 px-2 py-1.5 font-mono text-foreground">
                        {checkoutLinkUrl}
                      </div>
                      <div class="flex flex-wrap items-center gap-2">
                        <Button
                          type="button"
                          variant="outline"
                          size="sm"
                          class="h-7 px-2.5 text-xs"
                          onclick={() => {
                            void navigator.clipboard?.writeText(checkoutLinkUrl);
                            toast.success(m.finance_ui_link_copied());
                          }}
                        >
                          {m.finance_ui_copy_link()}
                        </Button>
                        <a
                          href={`https://wa.me/?text=${encodeURIComponent(checkoutLinkUrl)}`}
                          target="_blank"
                          rel="noopener noreferrer"
                          class="inline-flex h-7 items-center rounded border border-border px-2.5 font-medium text-foreground hover:bg-muted"
                        >
                          {m.finance_ui_share_whatsapp()}
                        </a>
                        <Button
                          type="button"
                          variant="ghost"
                          size="sm"
                          disabled={isCheckingStatus}
                          class="h-7 px-2.5 text-xs text-primary"
                          onclick={() => { void checkPendingPaymentStatus(false); }}
                        >
                          {m.finance_ui_check_payment_status()}
                        </Button>
                      </div>
                    </div>
                  </div>
                {/if}
              </div>
            {/if}
            {#if selectedPaymentMethodObj?.requires_source_token}
              <div class="min-w-0">
                <Label for="receipt-payment-gateway-token-label" class="mb-1 block text-xs font-semibold text-foreground">{m.finance_ui_payment_gateway_token_label()}</Label>
                <Input id="receipt-payment-gateway-token-label"
                  type="text"
                  autocomplete="off"
                  required
                  bind:value={sourceToken}
                  placeholder={m.finance_ui_payment_gateway_token_placeholder()}
                  class="h-9 text-xs font-mono"
                  disabled={isSubmitting}
                />
              </div>
            {/if}
            <section class="flex flex-col gap-3">
              <div class="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h3 class="text-sm font-semibold text-foreground">{m.finance_ui_accounts_amounts()}</h3>
                </div>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  class="h-8 gap-1.5 text-xs"
                  onclick={addReceiptLineAndFocus}
                  disabled={isSubmitting || selectedPaymentMethodObj?.is_digital_gateway || Boolean(replacementFeeId)}
                >
                  <Plus size={14} />
                  {m.common_action_add()}
                </Button>
              </div>

              {#if selectedPaymentMethodObj?.is_digital_gateway && receiptLines.length > 1}
                <p class="text-sm text-destructive" role="status">{m.finance_ui_payment_gateway_single_line()}</p>
              {/if}
              {#each receiptLines as line (line.id)}
                <div class="min-w-0 rounded-lg border border-border/60 bg-background p-3 sm:p-4">
                  <div class="mb-3 flex items-center justify-between gap-2">
                    <span class="text-xs font-semibold text-foreground">
                      #{line.sequence}
                    </span>
                    <Button
                      type="button"
                      variant="ghost"
                      size="icon-xs"
                      class="text-muted-foreground hover:text-destructive"
                      onclick={() => removeReceiptLine(line.id)}
                      disabled={isSubmitting}
                      aria-label={m.common_action_delete()}
                    >
                      <XMark size={14} />
                    </Button>
                  </div>

                  <div class="grid min-w-0 items-start gap-3 @min-[36rem]/workspace:grid-cols-[minmax(0,1.5fr)_minmax(8rem,0.65fr)] @min-[56rem]/workspace:grid-cols-[minmax(0,1.5fr)_minmax(8rem,0.65fr)_minmax(0,1fr)]">
                    <div class="min-w-0">
                      <Label for={"receipt-line-account-" + line.id} class="mb-1 block text-xs font-semibold">{m.finance_ui_credit_account()}</Label>
                      <AccountSearchInput
                        inlineResults
                        id={"receipt-line-account-" + line.id}
                        value={line.accountId}
                        placeholder={m.finance_ui_credit_account_select_placeholder()}
                        accounts={receivableAccounts}
                        onchange={(value) => (line.accountId = value ?? "")}
                        onkeydown={handleQuickAddReceiptLine}
                        disabled={isSubmitting || Boolean(replacementFeeId)}
                        class="h-9 w-full text-xs"
                      />
                    </div>
                    <div class="min-w-0">
                      <Label for={"receipt-line-amount-" + line.id} class="mb-1 block text-xs font-semibold">{m.finance_ui_amount()}</Label>
                      <Input id={"receipt-line-amount-" + line.id}
                        type="number"
                        min="0.01"
                        step="any"
                        bind:value={line.amount}
                        onkeydown={handleQuickAddReceiptLine}
                        placeholder="0.00"
                        class="h-9 text-xs tabular-nums"
                        disabled={isSubmitting}
                      />
                    </div>
                    <div class="min-w-0 @min-[36rem]/workspace:col-span-2 @min-[56rem]/workspace:col-span-1">
                      <Label for={"receipt-line-notes-" + line.id} class="mb-1 block text-xs font-semibold">{m.finance_ui_receipt_notes_optional()}</Label>
                      <Input id={"receipt-line-notes-" + line.id}
                        bind:value={line.notes}
                        onkeydown={handleQuickAddReceiptLine}
                        placeholder={m.finance_ui_receipt_notes_placeholder()}
                        class="h-9 text-xs"
                        disabled={isSubmitting}
                      />
                    </div>
                  </div>
                </div>
              {/each}
            </section>

          {#snippet actions(continueButton)}
            <div class="flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-between">
              <div class="text-sm font-semibold text-foreground">
                {m.finance_ui_total_received_amount()}:
                <span class="font-mono text-emerald-600 dark:text-emerald-400">
                  {formatCurrency(calculatedTotal, selectedCurrency)}
                </span>
              </div>
              <div class="flex flex-wrap items-center justify-end gap-2">
                <Button type="button" variant="ghost" size="sm" class="h-9 text-xs" onclick={clearForm} disabled={isSubmitting}>
                  {m.finance_ui_clear_fields()}
                </Button>
                <Button type="submit"
                  variant="default"
                  size="sm"
                  class="h-9 text-xs font-bold"
                  disabled={isSubmitting || isCreatingCheckoutLink || !selectedPaymentMethodObj || (selectedPaymentMethodObj.is_digital_gateway && receiptLines.length !== 1)}
                >
                  {#if selectedPaymentMethodObj?.supports_checkout_link && gatewayFlowMode === "payment_link"}
                    {isCreatingCheckoutLink ? m.finance_ui_saving() : m.finance_ui_create_checkout_link()}
                  {:else}
                    {isSubmitting ? m.finance_ui_saving() : m.finance_ui_receipt_save()}
                  {/if}
                </Button>
                {@render continueButton?.()}
              </div>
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
        loading={gridLoading}
        serverQuery
        rtl={isAr()}
        search={searchQuery}
        searchPlaceholder={m.finance_ui_receipt_search_placeholder()}
        onquerychange={handlePaymentGridQuery}
        onselection={handlePaymentSelection}
        readonly
        emptyTitle={paymentsQuery.isError ? m.finance_ui_payments_load_failed() : m.finance_ui_no_receipts()}
        hasMore={paymentsQuery.hasNextPage ?? false}
        onloadmore={loadMorePayments}
      />
    </div>
  </div>
</div>


<FinanceRecordDialog
  bind:open={detailsOpen}
  title={m.finance_ui_record_details()}
  fields={detailRow ? [
    { label: m.finance_ui_voucher_number(), value: detailRow.receipt_display },
    { label: m.finance_ui_date(), value: detailRow.date_display },
    { label: m.finance_ui_credit_account(), value: detailRow.counter_account_display },
    { label: m.finance_ui_receiving_account(), value: detailRow.treasury_display },
    { label: m.finance_ui_payment_method(), value: detailRow.method_display },
    { label: m.finance_ui_amount(), value: detailRow.amount_formatted },
    { label: m.finance_ui_currency(), value: detailRow.currency_display },
    { label: m.finance_ui_description_notes(), value: detailRow.reference },
    { label: m.finance_ui_receipt_status(), value: detailRow.status_display },
    ...(receiptJournal.data?.reversal_reason ? [{ label: m.finance_ui_receipt_correction_reason(), value: receiptJournal.data.reversal_reason }] : []),
  ] : []}
  onprint={detailRow?.status === "corrected" ? undefined : printDetail}
>
  {#snippet actions()}
    {#if detailRow && canEditReceipt(detailRow)}
      <Button type="button" variant="outline" onclick={() => detailRow && openCorrection(detailRow, true)}>{m.finance_ui_receipt_edit_reference()}</Button>
    {/if}
    {#if detailRow && canCorrectReceipt(detailRow)}
      <Button type="button" variant="outline" onclick={() => detailRow && openCorrection(detailRow)}>{m.finance_ui_receipt_correct()}</Button>
    {:else if detailRow?.status === "corrected"}
      <Button type="button" variant="outline" onclick={openReplacement} disabled={!receiptJournal.data || Boolean(pendingPaymentId)}>{m.finance_ui_receipt_replacement()}</Button>
    {/if}
  {/snippet}
  <JournalLineDetails entry={receiptJournal.data} accountName={receiptAccountName} />
</FinanceRecordDialog>


<Dialog bind:open={correctionOpen}>
  <DialogContent>
    <DialogHeader>
      <DialogTitle>{editReference === null ? m.finance_ui_receipt_correct() : m.finance_ui_receipt_edit_reference()} · {correctionRow?.receipt_display}</DialogTitle>
      <DialogDescription>{editReference === null ? m.finance_ui_receipt_correction_description() : m.finance_ui_receipt_edit_reference_description()}</DialogDescription>
    </DialogHeader>
    <form class="space-y-4" onsubmit={submitCorrection}>
      <p class="text-sm">{correctionRow?.treasury_display} · {correctionRow?.amount_formatted}</p>
      {#if editReference !== null}
        <div class="space-y-2">
          <Label for="receipt-edit-reference">{m.finance_ui_reference()}</Label>
          <Input id="receipt-edit-reference" bind:value={editReference} maxlength={200} disabled={isCorrecting} />
        </div>
      {/if}
      <div class="space-y-2">
        <Label for="receipt-correction-reason">{m.finance_ui_receipt_correction_reason()}</Label>
        <Input id="receipt-correction-reason" bind:value={correctionReason} required maxlength={500} disabled={isCorrecting} />
      </div>
      {#if correctionError}<p role="alert" class="text-sm text-destructive">{correctionError}</p>{/if}
      <DialogFooter>
        <Button type="button" variant="outline" disabled={isCorrecting} onclick={() => (correctionOpen = false)}>{m.finance_ui_cancel()}</Button>
        <Button type="submit" variant="destructive" disabled={isCorrecting || !correctionReason.trim()}>{editReference === null ? m.finance_ui_receipt_correct() : m.common_action_save()}</Button>
      </DialogFooter>
    </form>
  </DialogContent>
</Dialog>
