<script lang="ts">
import VoucherMetadata from "./components/voucher-metadata.svelte";
import { formatDateKey } from "$lib/core/i18n/format";
import { authStore } from "$lib/stores";
import { createCashierAssignmentQuery } from "./queries";
import { eligibleTreasuries, resolveTreasury } from "./treasury-policy";
import { LoadingIndicator, toast } from "@orbis/ui";
import { onDestroy, onMount, tick } from "svelte";
import * as m from "$lib/paraglide/messages";
import { getLocale, localizeHref } from "$lib/paraglide/runtime";
import { formatCurrency, formatDate, l } from "$lib/core/i18n";
import {
  createCashAccountsQuery,
  createStudentFeesQuery,
  createPaymentsQuery,
  createFeeTemplatesQuery,
  createProcessPaymentMutation,
  createAvailablePaymentMethodsQuery,
  manualPaymentMethods,
} from "$lib/features/finance";
import {
  api,
  extractErrorMessage,
  type StudentDto,
  type StudentFeeDto,
  type PaymentDto,
} from "$lib/api";
import { paymentMethodLabel, receiptPrintContext } from "./record-presentation";
import {
  gatewayAttemptMessage,
  gatewayAttemptStorageKey,
  paymentRequestFingerprint,
  persistentGatewayAttempt,
} from "./payment-attempt-key";
import PaymentMethodField from "./components/payment-method-field.svelte";
import AccountSearchInput from "$lib/features/finance/components/account-search-input.svelte";
import PrintDialog from "$lib/shared/components/print-dialog.svelte";
import { Search, XMark } from "@orbis/icons";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Checkbox } from "@orbis/ui/checkbox";
import { Skeleton } from "@orbis/ui/skeleton";
import { Label } from "@orbis/ui/label";
import {
  OrbisGrid,
  selectionColumn,
  type GridActionEvent,
  type OrbisColumnDef,
  type SelectionSnapshot,
} from "@orbis/svelte-grid";
let { orgId }: { orgId: string } = $props();

// ── State ─────────────────────────────────────────────────────────────

let searchInputEl = $state<HTMLInputElement | null>(null);
let searchQuery = $state("");
let isSearchFocused = $state(false);
let highlightedIndex = $state(-1);
let isSearchingStudents = $state(false);
let studentSearchFailed = $state(false);
let searchedStudents = $state<StudentDto[]>([]);
let selectedStudent = $state<StudentDto | null>(null);

// Payment Form State
let formAccountId = $state("");
let formMethod = $state("cash");
let formFeeId = $state("");
let chooseInitialFee = $state(false);
let amountInputEl = $state<HTMLInputElement | null>(null);
let formAmount = $state<number | null>(null);
let referenceNumber = $state("");
let voucherNumber = $state("");
let voucherDate = $state(formatDateKey(new Date()));
let sourceToken = $state("");
let notes = $state("");
let shouldPrintReceipt = $state(true);
let showDetails = $state(false);
const searchOptionsId = $props.id();
let lastReceiptPayment = $state<PaymentDto | null>(null);
let lastReceiptNotes = $state("");
let printReceiptOpen = $state(false);
let printReceiptPayment = $state<PaymentDto | null>(null);
let printReceiptContext = $state<Record<string, unknown>[]>([]);

// ── Queries & Mutations ───────────────────────────────────────────────

const settingsQuery = createCashierAssignmentQuery(() => orgId);
const cashAssignment = $derived(
  settingsQuery.data && !settingsQuery.isError
    ? (settingsQuery.data[authStore.userId ?? ""] ?? null)
    : undefined,
);
const cashAccountsQuery = createCashAccountsQuery(() => orgId);

const paymentMethodsQuery = createAvailablePaymentMethodsQuery(() => orgId);
const availablePaymentMethods = $derived(
  paymentMethodsQuery.data ?? manualPaymentMethods(),
);
const feeTemplatesQuery = createFeeTemplatesQuery(() => orgId);
const feeTemplates = $derived(feeTemplatesQuery.data ?? []);
const selectedPaymentMethodObj = $derived(
  availablePaymentMethods.find((method) => method.id === formMethod),
);

const studentFeesQuery = createStudentFeesQuery(
  () => orgId,
  () => (selectedStudent ? { student_id: selectedStudent.id } : undefined),
  () => Boolean(selectedStudent?.id),
);
const activeStudentFees = $derived(
  (studentFeesQuery.data ?? [])
    .filter(
      (fee) =>
        fee.student_id === selectedStudent?.id &&
        fee.status !== "paid" &&
        fee.status !== "cancelled" &&
        (getFeeBalance(fee) ?? 0) > 0,
    )
    .sort((first, second) => first.due_date.localeCompare(second.due_date)),
);

const todayDateKey = formatDateKey(new Date());
const recentPaymentsQuery = createPaymentsQuery(
  () => orgId,
  () => ({
    from_date: todayDateKey,
    to_date: todayDateKey,
    ...(selectedStudent ? { student_id: selectedStudent.id } : {}),
  }),
  () => Boolean(orgId),
  50,
);
const activeStudentPayments = $derived(recentPaymentsQuery.data ?? []);
let selectedReceipt = $state<PaymentDto | null>(null);

const receiptRows = $derived(
  activeStudentPayments.map((payment, index) => ({
    ...payment,
    __idx: index + 1,
    receipt_display: payment.receipt_number || payment.id.slice(0, 8),
    payer_display:
      payment.payer_name ||
      (selectedStudent ? studentName(selectedStudent) : "—"),
    date_display: formatDate(payment.paid_at || payment.created_at),
    method_display: paymentMethodLabel(payment.method),
    amount_formatted: formatCurrency(
      Number(payment.amount),
      payment.currency_code ?? undefined,
    ),
    currency_display: payment.currency_code || "—",
  })),
);

const receiptColumns: OrbisColumnDef[] = [
  selectionColumn(),
  {
    id: "__idx",
    prop: "__idx",
    header: "#",
    name: "#",
    width: 48,
    size: 48,
    readonly: true,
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
    id: "payer_display",
    prop: "payer_display",
    header: m.finance_ui_pos_student(),
    name: m.finance_ui_pos_student(),
    width: 200,
    size: 200,
    readonly: true,
    cellClass: "font-medium",
  },
  {
    id: "method_display",
    prop: "method_display",
    header: m.finance_ui_payment_method(),
    name: m.finance_ui_payment_method(),
    width: 110,
    size: 110,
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
    align: "center",
  },
];

function handleReceiptSelection(selection: SelectionSnapshot) {
  const targetId =
    selection.active ??
    (selection.ids.size === 1 ? [...selection.ids][0] : null);
  if (!targetId) {
    selectedReceipt = null;
    return;
  }
  selectedReceipt =
    activeStudentPayments.find((payment) => payment.id === targetId) ?? null;
}

function handleReceiptAction(event: GridActionEvent) {
  if (event.actionId !== "dblclick") return;
  const row = activeStudentPayments.find((item) => item.id === event.row.id);
  if (row) selectedReceipt = row;
}

const processPaymentMutation = createProcessPaymentMutation(() => orgId);
let isPreparingPayment = $state(false);
let paymentError = $state("");
const isSubmittingPayment = $derived(
  isPreparingPayment || processPaymentMutation.isPending,
);

const feeTemplatesById = $derived(
  new Map(feeTemplates.map((template) => [template.id, template])),
);
const linkedFee = $derived(
  activeStudentFees.find((fee) => fee.id === formFeeId),
);
const feeCurrency = $derived(
  linkedFee
    ? feeTemplatesById.get(linkedFee.fee_template_id)?.currency
    : undefined,
);
const linkedBalance = $derived(linkedFee ? getFeeBalance(linkedFee) : null);
const cashAccounts = $derived(
  eligibleTreasuries(
    cashAccountsQuery.data ?? [],
    formMethod,
    cashAssignment,
    feeCurrency,
  ),
);
const activeAccountId = $derived(resolveTreasury(cashAccounts, formAccountId));
const activeAccount = $derived(
  cashAccounts.find((account) => account.id === activeAccountId),
);
const cashboxUnavailable = $derived(
  cashAccountsQuery.isError || (formMethod === "cash" && settingsQuery.isError),
);
const needsFeeCurrency = $derived(Boolean(linkedFee && !feeCurrency));
const loadingAccounts = $derived(
  cashAccountsQuery.isPending ||
    (formMethod === "cash" && settingsQuery.isPending),
);
const canSubmit = $derived(
  Boolean(selectedStudent && activeAccountId && selectedPaymentMethodObj) &&
    !cashboxUnavailable &&
    !loadingAccounts &&
    !isSubmittingPayment &&
    formAmount != null &&
    Number.isFinite(formAmount) &&
    formAmount > 0 &&
    (!formFeeId ||
      (linkedBalance !== null &&
        formAmount <= linkedBalance &&
        !studentFeesQuery.isFetching &&
        !studentFeesQuery.isError &&
        Boolean(feeCurrency))) &&
    (!selectedPaymentMethodObj?.requires_source_token ||
      Boolean(sourceToken.trim())) &&
    !(
      selectedPaymentMethodObj?.is_digital_gateway &&
      paymentMethodsQuery.isError
    ),
);

$effect(() => {
  if (
    !chooseInitialFee ||
    !studentFeesQuery.isSuccess ||
    studentFeesQuery.isFetching
  )
    return;
  chooseInitialFee = false;
  if (activeStudentFees.length === 1) {
    const [fee] = activeStudentFees;
    formFeeId = fee.id;
    formAmount = getFeeBalance(fee);
  }
});

function studentName(student: StudentDto) {
  const arabicName =
    student.name_ar ||
    [student.first_name_ar, student.last_name_ar].filter(Boolean).join(" ");
  return (
    l(arabicName, student.full_name) ||
    student.display_name ||
    [student.first_name, student.last_name].filter(Boolean).join(" ")
  );
}

function currencyForFee(fee: StudentFeeDto) {
  return feeTemplatesById.get(fee.fee_template_id)?.currency;
}

function getFeeTemplateName(feeTemplateId: string): string {
  const template = feeTemplatesById.get(feeTemplateId);
  return template
    ? l(template.name_ar, template.name) || template.name
    : m.finance_ui_tuition_fees();
}

// ── Student Search Logic ──────────────────────────────────────────────

let searchDebounceTimer: ReturnType<typeof setTimeout> | undefined;
let searchRevision = 0;

function cancelStudentSearch() {
  searchRevision += 1;
  clearTimeout(searchDebounceTimer);
}

onDestroy(cancelStudentSearch);

function handleSearchInput(query: string) {
  cancelStudentSearch();
  const revision = searchRevision;
  searchQuery = query;
  studentSearchFailed = false;
  searchedStudents = [];
  highlightedIndex = -1;

  if (!query.trim()) {
    isSearchingStudents = false;
    return;
  }

  isSearchingStudents = true;
  searchDebounceTimer = setTimeout(async () => {
    try {
      const results = await api.listStudents({
        search: query.trim(),
        page_size: 8,
      });
      if (revision !== searchRevision) return;
      searchedStudents = results.items.map((detail) => detail.student);
      highlightedIndex = searchedStudents.length > 0 ? 0 : -1;
    } catch {
      if (revision === searchRevision) studentSearchFailed = true;
    } finally {
      if (revision === searchRevision) isSearchingStudents = false;
    }
  }, 150);
}

function resetPayment() {
  formFeeId = "";
  formAmount = null;
  referenceNumber = "";
  voucherNumber = "";
  voucherDate = formatDateKey(new Date());
  sourceToken = "";
  notes = "";
  paymentError = "";
  showDetails = false;
}

function selectStudent(student: StudentDto) {
  if (isSubmittingPayment) return;
  resetPayment();
  selectedStudent = student;
  chooseInitialFee = true;
  handleSearchInput("");
}

function deselectStudent() {
  if (isSubmittingPayment) return;
  resetPayment();
  selectedStudent = null;
  chooseInitialFee = false;
  handleSearchInput("");
  void tick().then(() => searchInputEl?.focus());
}

function getFeeBalance(fee: StudentFeeDto): number | null {
  const raw = fee.balance_due;
  if (raw == null || String(raw).trim() === "") return null;
  const balance = Number(raw);
  return Number.isFinite(balance) ? balance : null;
}

function selectFeeItem(fee: StudentFeeDto) {
  if (isSubmittingPayment) return;
  chooseInitialFee = false;
  paymentError = "";
  formFeeId = fee.id;
  formAmount = getFeeBalance(fee);
  void tick().then(() => amountInputEl?.focus());
}

// ── Payment Processing ────────────────────────────────────────────────

const paymentAttempts = new Map<string, string>();

async function handlePaymentSubmit(e: SubmitEvent) {
  e.preventDefault();
  if (isSubmittingPayment) return;
  paymentError = "";

  if (
    !canSubmit ||
    !selectedStudent ||
    !selectedPaymentMethodObj ||
    formAmount == null
  )
    return;

  isPreparingPayment = true;
  let gatewayAttemptId: string | undefined;
  try {
    const request = {
      fee_id: formFeeId || undefined,
      student_id: selectedStudent.id,
      account_id: activeAccountId,
      amount: String(formAmount),
      method: formMethod,
      reference: referenceNumber.trim() || undefined,
      receipt_number: voucherNumber.trim() || undefined,
      payment_date: voucherDate || undefined,
      source: selectedPaymentMethodObj.requires_source_token
        ? sourceToken.trim()
        : undefined,
      payer_name:
        `${selectedStudent.first_name || ""} ${selectedStudent.last_name || ""}`.trim() ||
        undefined,
      notes: notes.trim() || undefined,
    };
    const storageKey = request.source
      ? await gatewayAttemptStorageKey(orgId, authStore.userId, request)
      : undefined;
    const fingerprint = await paymentRequestFingerprint(request);
    const idempotencyKey = storageKey
      ? persistentGatewayAttempt(storageKey)
      : (paymentAttempts.get(fingerprint) ?? crypto.randomUUID());
    if (storageKey) gatewayAttemptId = idempotencyKey;
    else paymentAttempts.set(fingerprint, idempotencyKey);
    const payment = await processPaymentMutation.mutateAsync({
      ...request,
      idempotency_key: idempotencyKey,
    });
    if (storageKey) localStorage.removeItem(storageKey);
    else paymentAttempts.delete(fingerprint);

    toast.success(m.common_payment_toast_success());
    lastReceiptPayment = payment;
    lastReceiptNotes = notes.trim();

    resetPayment();

    if (shouldPrintReceipt) {
      handlePrintReceipt(payment, lastReceiptNotes || payment.reference || "");
    }
  } catch (err) {
    paymentError =
      (gatewayAttemptId
        ? await gatewayAttemptMessage(gatewayAttemptId)
        : undefined) ??
      (extractErrorMessage(err) || m.finance_ui_receipt_save_failed());
  } finally {
    isPreparingPayment = false;
  }
}

function handlePrintReceipt(
  payment: PaymentDto,
  description = payment.reference || "",
) {
  printReceiptPayment = payment;
  const payer =
    payment.payer_name ||
    (selectedStudent && selectedStudent.id === payment.student_id
      ? studentName(selectedStudent)
      : "");
  printReceiptContext = [receiptPrintContext(payment, payer, description)];
  printReceiptOpen = true;
}

// ── Keyboard Shortcuts ────────────────────────────────────────────────

function handleSearchKeyDown(event: KeyboardEvent) {
  const { key } = event;
  if (key === "Escape") {
    if (searchQuery) {
      event.preventDefault();
      event.stopPropagation();
      handleSearchInput("");
      return;
    }
    if (isSearchFocused) {
      event.preventDefault();
      isSearchFocused = false;
      return;
    }
  }
  if (!searchedStudents.length) return;
  if (key === "ArrowDown" || key === "ArrowUp") {
    event.preventDefault();
    if (!isSearchFocused) {
      isSearchFocused = true;
    }
    const step = key === "ArrowDown" ? 1 : -1;
    highlightedIndex =
      highlightedIndex < 0
        ? key === "ArrowDown"
          ? 0
          : searchedStudents.length - 1
        : (highlightedIndex + step + searchedStudents.length) %
          searchedStudents.length;
    void tick().then(() => {
      document
        .getElementById(`${searchOptionsId}-${highlightedIndex}`)
        ?.scrollIntoView({ block: "nearest" });
    });
  } else if (key === "Home") {
    event.preventDefault();
    isSearchFocused = true;
    highlightedIndex = 0;
    void tick().then(() => {
      document
        .getElementById(`${searchOptionsId}-0`)
        ?.scrollIntoView({ block: "nearest" });
    });
  } else if (key === "End") {
    event.preventDefault();
    isSearchFocused = true;
    highlightedIndex = searchedStudents.length - 1;
    void tick().then(() => {
      document
        .getElementById(`${searchOptionsId}-${highlightedIndex}`)
        ?.scrollIntoView({ block: "nearest" });
    });
  } else if (key === "Enter" && highlightedIndex >= 0) {
    event.preventDefault();
    const target = searchedStudents[highlightedIndex];
    if (target) selectStudent(target);
  }
}

onMount(() => searchInputEl?.focus());
const rtl = $derived(getLocale() === "ar");
</script>

<div dir={rtl ? "rtl" : "ltr"} class="@container/pos flex h-full min-h-0 flex-col bg-background">
  <header class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b px-4 py-2.5">
    <h1 class="text-base font-semibold">{m.finance_pos_quick_pos_payment_register()}</h1>
    <Button href={localizeHref(`/${orgId}/finance/payments`)} variant="ghost" size="sm">
      {m.finance_layout_nav_payments()}
    </Button>
  </header>

  <PrintDialog
    bind:open={printReceiptOpen}
    entityType="finance"
    documentType="RECEIPT"
    entityIds={printReceiptPayment ? [printReceiptPayment.id] : []}
    entityLabels={printReceiptPayment ? [printReceiptPayment.receipt_number || printReceiptPayment.id.slice(0, 8)] : []}
    contexts={printReceiptContext}
  />

  <div class="grid min-h-0 flex-1 content-start overflow-y-auto @min-[52rem]/pos:grid-cols-[minmax(0,1fr)_minmax(20rem,0.7fr)] @min-[52rem]/pos:content-stretch @min-[52rem]/pos:overflow-hidden">
    <section aria-label={m.finance_ui_pos_student_search_placeholder()} class="min-w-0 space-y-4 p-4 @min-[52rem]/pos:overflow-y-auto">
      <div class="relative space-y-1.5">
        <Label for="pos-student-search">{m.finance_ui_pos_student()}</Label>
        <div class="relative">
          <Search
            size={15}
            class="pointer-events-none absolute start-3 top-1/2 -translate-y-1/2 text-muted-foreground"
            aria-hidden="true"
          />
          <Input
            id="pos-student-search"
            bind:ref={searchInputEl}
            type="text"
            role="combobox"
            aria-autocomplete="list"
            aria-expanded={isSearchFocused && searchedStudents.length > 0}
            aria-controls={isSearchFocused && searchedStudents.length ? searchOptionsId : undefined}
            aria-activedescendant={isSearchFocused && highlightedIndex >= 0 ? `${searchOptionsId}-${highlightedIndex}` : undefined}
            autocomplete="off"
            value={searchQuery}
            disabled={isSubmittingPayment}
            placeholder={m.finance_ui_pos_student_search_placeholder()}
            oninput={(event) => handleSearchInput(event.currentTarget.value)}
            onfocus={() => { isSearchFocused = true; }}
            onblur={() => { isSearchFocused = false; }}
            onkeydown={handleSearchKeyDown}
            class="h-10 ps-9 pe-9 transition-colors"
          />
          {#if isSearchingStudents}
            <span
              class="pointer-events-none absolute end-3 top-1/2 size-3.5 -translate-y-1/2 animate-spin rounded-full border-2 border-muted-foreground/40 border-t-primary"
              aria-hidden="true"
            ></span>
          {:else if searchQuery}
            <button
              type="button"
              tabindex={-1}
              aria-label={m.common_action_close()}
              class="absolute end-2 top-1/2 flex size-6 -translate-y-1/2 items-center justify-center rounded-sm text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
              onmousedown={(event) => event.preventDefault()}
              onclick={() => {
                handleSearchInput("");
                searchInputEl?.focus();
              }}
            >
              <XMark size={14} />
            </button>
          {/if}
        </div>
        {#if isSearchFocused && searchedStudents.length}
          <div
            id={searchOptionsId}
            role="listbox"
            aria-label={m.finance_ui_pos_student()}
            class="absolute inset-x-0 top-full z-20 mt-1.5 max-h-64 overflow-y-auto rounded-lg border border-border/80 bg-popover p-1 text-popover-foreground shadow-lg"
          >
            {#each searchedStudents as student, index (student.id)}
              {@const isHighlighted = highlightedIndex === index}
              <button
                id={`${searchOptionsId}-${index}`}
                role="option"
                aria-selected={isHighlighted}
                tabindex={-1}
                type="button"
                class="flex w-full items-center justify-between gap-3 rounded-md px-3 py-2 text-start text-sm transition-colors duration-100 {isHighlighted
                  ? 'bg-accent text-accent-foreground'
                  : 'text-foreground hover:bg-accent/60'}"
                onmouseenter={() => { highlightedIndex = index; }}
                onmousedown={(event) => event.preventDefault()}
                onclick={() => selectStudent(student)}
              >
                <span class="min-w-0 flex-1 truncate font-medium">{studentName(student)}</span>
                <bdi class="shrink-0 font-mono text-xs tabular-nums text-muted-foreground">{student.student_number}</bdi>
              </button>
            {/each}
          </div>
        {:else if isSearchingStudents}
          <p role="status" class="text-xs text-muted-foreground">{m.common_loading()}</p>
        {:else if studentSearchFailed}
          <div class="flex items-center gap-2 text-sm text-destructive" role="alert">
            {m.finance_ui_pos_student_search_failed()}
            <Button variant="ghost" size="sm" onclick={() => { searchInputEl?.focus(); handleSearchInput(searchQuery); }}>{m.common_retry()}</Button>
          </div>
        {:else if searchQuery.trim() && !searchedStudents.length}
          <p role="status" class="text-sm text-muted-foreground">{m.shared_ui_select_no_results()}</p>
        {/if}
      </div>

      {#if selectedStudent}
        <div class="flex flex-wrap items-center justify-between gap-2 rounded-md border bg-muted/20 px-3 py-2">
          <div class="flex flex-wrap items-baseline gap-x-3 gap-y-1">
            <span class="font-semibold">{studentName(selectedStudent)}</span>
            <bdi class="text-sm tabular-nums text-muted-foreground">{selectedStudent.student_number}</bdi>
          </div>
          <Button type="button" variant="ghost" size="sm" disabled={isSubmittingPayment} onclick={deselectStudent}>
            {m.finance_ui_pos_change_student()}
          </Button>
        </div>

        <div class="space-y-2">
          <h2 class="text-sm font-semibold">{m.finance_ui_due_fees_claims({ count: activeStudentFees.length })}</h2>
          {#if studentFeesQuery.isError}
            <div class="flex items-center gap-2 text-sm text-destructive" role="alert">
              {m.finance_overview_error()}
              <Button variant="ghost" size="sm" disabled={studentFeesQuery.isFetching} onclick={() => studentFeesQuery.refetch()}>{m.common_retry()}</Button>
            </div>
          {:else if studentFeesQuery.isLoading}
            <Skeleton class="h-12 w-full" />
            <Skeleton class="h-12 w-full" />
          {:else if !activeStudentFees.length}
            <p class="rounded-md border px-3 py-3 text-sm text-muted-foreground">{m.finance_ui_no_fees_due_for_student()}</p>
          {:else}
            <div class="divide-y overflow-hidden rounded-md border">
              {#each activeStudentFees as fee (fee.id)}
                {@const currency = currencyForFee(fee)}
                <Button
                  type="button"
                  variant={formFeeId === fee.id ? "secondary" : "ghost"}
                  aria-pressed={formFeeId === fee.id}
                  disabled={isSubmittingPayment || studentFeesQuery.isFetching}
                  onclick={() => selectFeeItem(fee)}
                  class="h-auto min-h-11 w-full justify-between gap-3 rounded-none px-3 py-2 text-start whitespace-normal"
                >
                  <span class="min-w-0">
                    <span class="block">{getFeeTemplateName(fee.fee_template_id)}</span>
                    <span class="block text-xs font-normal text-muted-foreground">{formatDate(fee.due_date)}</span>
                  </span>
                  <bdi class="shrink-0 font-semibold tabular-nums">
                    {currency ? formatCurrency(getFeeBalance(fee) ?? 0, currency) : getFeeBalance(fee)}
                  </bdi>
                </Button>
              {/each}
            </div>
          {/if}
        </div>
      {/if}

      <div class="space-y-2">
        <div class="flex items-center justify-between gap-2">
          <h2 class="text-sm font-semibold">
            {m.finance_ui_student_previous_receipts()}
          </h2>
          {#if selectedReceipt}
            <Button
              type="button"
              variant="ghost"
              size="sm"
              onclick={() => (selectedReceipt = null)}
            >
              {m.finance_ui_receipt_create_heading()}
            </Button>
          {/if}
        </div>
        {#if recentPaymentsQuery.isError}
          <div class="flex items-center gap-2 rounded-md border px-3 py-2 text-sm text-destructive" role="alert">
            {m.finance_overview_error()}
            <Button variant="ghost" size="sm" disabled={recentPaymentsQuery.isFetching} onclick={() => recentPaymentsQuery.refetch()}>{m.common_retry()}</Button>
          </div>
        {:else}
          <div class="h-80 min-h-[18rem] overflow-hidden rounded-md border">
            <OrbisGrid
              columns={receiptColumns}
              source={receiptRows}
              loading={recentPaymentsQuery.isLoading && !recentPaymentsQuery.data}
              rtl={rtl}
              readonly
              onselection={handleReceiptSelection}
              onaction={handleReceiptAction}
              emptyTitle={m.finance_ui_pos_no_receipts()}
            />
          </div>
        {/if}
      </div>
    </section>

    {#if selectedReceipt}
      <aside
        aria-label={m.finance_ui_record_details()}
        class="flex min-w-0 min-h-0 flex-col border-t bg-card @min-[52rem]/pos:border-s @min-[52rem]/pos:border-t-0"
      >
        <div class="flex flex-wrap items-center justify-between gap-2 border-b px-4 py-2">
          <h2 class="text-sm font-semibold">{m.finance_ui_record_details()}</h2>
          <Button
            type="button"
            variant="ghost"
            size="sm"
            onclick={() => (selectedReceipt = null)}
          >
            {m.finance_ui_receipt_create_heading()}
          </Button>
        </div>

        <div class="min-w-0 flex-1 space-y-4 px-4 py-4 @min-[52rem]/pos:overflow-y-auto">
          <div class="rounded-lg border bg-muted/20 p-3.5">
            <p class="text-xs text-muted-foreground">{m.finance_ui_voucher_number()}</p>
            <p class="mt-0.5 font-mono text-base font-semibold">
              <bdi>{selectedReceipt.receipt_number || selectedReceipt.id.slice(0, 8)}</bdi>
            </p>
            <p class="mt-2 text-xs text-muted-foreground">{m.finance_ui_amount()}</p>
            <p class="mt-0.5 text-2xl font-bold tabular-nums text-primary">
              <bdi>{formatCurrency(Number(selectedReceipt.amount), selectedReceipt.currency_code ?? undefined)}</bdi>
            </p>
          </div>

          <dl class="divide-y rounded-lg border text-sm">
            <div class="flex items-center justify-between gap-3 px-3 py-2.5">
              <dt class="text-muted-foreground">{m.finance_ui_pos_student()}</dt>
              <dd class="min-w-0 truncate font-medium">
                {selectedReceipt.payer_name || (selectedStudent ? studentName(selectedStudent) : "—")}
              </dd>
            </div>
            <div class="flex items-center justify-between gap-3 px-3 py-2.5">
              <dt class="text-muted-foreground">{m.finance_ui_date()}</dt>
              <dd class="tabular-nums">
                {formatDate(selectedReceipt.paid_at || selectedReceipt.created_at)}
              </dd>
            </div>
            <div class="flex items-center justify-between gap-3 px-3 py-2.5">
              <dt class="text-muted-foreground">{m.finance_ui_payment_method()}</dt>
              <dd>{paymentMethodLabel(selectedReceipt.method)}</dd>
            </div>
            {#if selectedReceipt.reference}
              <div class="flex items-start justify-between gap-3 px-3 py-2.5">
                <dt class="shrink-0 text-muted-foreground">{m.finance_ui_description_notes()}</dt>
                <dd class="min-w-0 break-words text-end">{selectedReceipt.reference}</dd>
              </div>
            {/if}
          </dl>
        </div>

        <footer class="flex shrink-0 flex-wrap items-center gap-2 border-t px-4 py-3">
          <Button
            type="button"
            class="flex-1"
            onclick={() => selectedReceipt && handlePrintReceipt(selectedReceipt)}
          >
            {m.finance_ui_print()}
          </Button>
          <Button
            type="button"
            variant="outline"
            onclick={() => (selectedReceipt = null)}
          >
            {m.common_action_close()}
          </Button>
        </footer>
      </aside>
    {:else}
    <form onsubmit={handlePaymentSubmit} aria-busy={isSubmittingPayment} class="flex min-w-0 min-h-0 flex-col border-t bg-card @min-[52rem]/pos:border-s @min-[52rem]/pos:border-t-0">
      <div class="flex flex-wrap items-center justify-between gap-2 border-b px-4 py-2">
        <h2 class="text-sm font-semibold">{m.finance_ui_receipt_create_heading()}</h2>
        <Button type="button" variant="ghost" size="sm" aria-controls="pos-voucher-details" aria-expanded={showDetails} disabled={!selectedStudent || isSubmittingPayment} onclick={() => { showDetails = !showDetails; }}>
          {m.finance_ui_voucher_details()}
        </Button>
      </div>
      <fieldset disabled={!selectedStudent || isSubmittingPayment} class="min-w-0 flex-1 space-y-3 px-4 py-3 @min-[52rem]/pos:overflow-y-auto">
        <div class="space-y-1.5">
          <div class="flex flex-wrap items-center justify-between gap-1">
            <Label for="pos-amount">{m.finance_ui_amount()}{activeAccount ? ` · ${activeAccount.currency}` : ""}</Label>
            {#if linkedBalance !== null}
              <Button type="button" variant="ghost" size="sm" onclick={() => { formAmount = linkedBalance; amountInputEl?.focus(); }}>
                {m.finance_ui_full_balance()}
              </Button>
            {/if}
          </div>
          <Input id="pos-amount" bind:ref={amountInputEl} type="number" dir="ltr" inputmode="decimal" step="any" min="0.01" max={linkedBalance ?? undefined}
            aria-describedby={formAmount != null && linkedBalance !== null && formAmount > linkedBalance ? "pos-amount-limit" : undefined}
            required bind:value={formAmount} oninput={() => { chooseInitialFee = false; paymentError = ""; }} placeholder="0.00" class="h-11 text-start text-lg font-semibold tabular-nums" />
          {#if formAmount != null && linkedBalance !== null && formAmount > linkedBalance}
            <p id="pos-amount-limit" class="text-sm text-destructive" role="status">{m.finance_ui_pos_amount_exceeds_balance()}</p>
          {/if}
          {#if needsFeeCurrency}
            <div class="flex flex-wrap items-center gap-2 text-sm text-muted-foreground" role="status">
              {feeTemplatesQuery.isFetching ? m.common_loading() : m.finance_ui_pos_missing_fee_currency()}
              {#if feeTemplatesQuery.isError}
                <Button type="button" size="sm" variant="ghost" onclick={() => feeTemplatesQuery.refetch()}>{m.common_retry()}</Button>
              {/if}
            </div>
          {/if}
          {#if selectedStudent}
            {#if formFeeId}
              <div class="flex flex-wrap items-center justify-between gap-1 text-sm">
                <span>{linkedFee ? getFeeTemplateName(linkedFee.fee_template_id) : m.finance_ui_pos_fee_unavailable()}</span>
                <Button type="button" size="sm" variant="ghost" onclick={() => { chooseInitialFee = false; formFeeId = ""; formAmount = null; paymentError = ""; }}>
                  {m.finance_ui_pos_without_fee()}
                </Button>
              </div>
            {:else}
              <p class="text-xs text-muted-foreground">{m.finance_ui_pos_without_fee()}</p>
            {/if}
          {/if}
        </div>

        <div class="grid gap-3 sm:grid-cols-2">
          <PaymentMethodField
            methods={availablePaymentMethods}
            value={formMethod}
            disabled={!selectedStudent || isSubmittingPayment}
            loading={paymentMethodsQuery.isFetching}
            loadFailed={paymentMethodsQuery.isError}
            onretry={() => { void paymentMethodsQuery.refetch(); }}
            onchange={(value) => { formMethod = value; formAccountId = ""; sourceToken = ""; referenceNumber = ""; paymentError = ""; }}
          />

          <div class="min-w-0 space-y-1.5">
            <Label for="pos-treasury">{formMethod === "cash" ? m.finance_ui_cash_treasury() : m.finance_ui_account_type_bank()}</Label>
            <AccountSearchInput
              id="pos-treasury"
              value={activeAccountId}
              accounts={cashAccounts}
              placeholder={loadingAccounts ? m.common_loading() : cashAccounts.length ? m.finance_ui_receiving_treasury_label() : m.finance_ui_no_matching_treasury()}
              disabled={!selectedStudent || isSubmittingPayment || loadingAccounts || cashboxUnavailable || cashAccounts.length <= 1}
              onchange={(accountId) => { formAccountId = accountId ?? ""; paymentError = ""; }}
              inlineResults
              class="h-9 w-full"
            />
            {#if selectedStudent && cashboxUnavailable}
              <Button type="button" size="sm" variant="ghost" onclick={() => {
                void cashAccountsQuery.refetch();
                if (formMethod === "cash") void settingsQuery.refetch();
              }}>{m.common_retry()}</Button>
            {/if}
          </div>
        </div>

        {#if selectedPaymentMethodObj?.requires_source_token}
          <div class="space-y-1.5">
            <Label for="pos-token">{m.finance_ui_payment_gateway_token_label()}</Label>
            <Input id="pos-token" type="text" autocomplete="off" required bind:value={sourceToken} />
          </div>
        {/if}
        {#if formMethod === "check" || formMethod === "bank_transfer" || selectedPaymentMethodObj?.is_digital_gateway}
          <div class="space-y-1.5">
            <Label for="pos-reference">
              {formMethod === "check"
                ? m.finance_ui_check_reference_label()
                : selectedPaymentMethodObj?.is_digital_gateway
                  ? m.finance_ui_gateway_reference_label()
                  : m.finance_ui_transfer_reference_label()}
            </Label>
            <Input id="pos-reference" type="text" bind:value={referenceNumber} />
          </div>
        {/if}
        <div id="pos-voucher-details" hidden={!showDetails}>
          <div class="space-y-3 rounded-md border bg-muted/20 p-3">
            <VoucherMetadata bind:number={voucherNumber} bind:date={voucherDate} dateLabel={m.template_schema_receipt_date()} />
            <div class="space-y-1.5">
              <Label for="pos-notes">{m.finance_ui_receipt_notes_optional()}</Label>
              <Input id="pos-notes" type="text" bind:value={notes} />
            </div>
          </div>
        </div>
        <div class="flex items-center gap-2">
          <Checkbox id="pos-print" checked={shouldPrintReceipt} disabled={!selectedStudent || isSubmittingPayment} onCheckedChange={(checked) => { shouldPrintReceipt = checked === true; }} />
          <Label for="pos-print">{m.finance_ui_pos_print_after_payment()}</Label>
        </div>
      </fieldset>

      <div class="flex shrink-0 flex-col gap-2 border-t px-4 py-3">
        {#if paymentError}<p class="text-sm text-destructive" role="alert">{paymentError}</p>{/if}
        <Button type="submit" disabled={!canSubmit} class="w-full">
          {#if isSubmittingPayment}<LoadingIndicator size={14} />{/if}
          {isSubmittingPayment ? m.finance_ui_saving() : m.finance_ui_receipt_save()}
        </Button>
        {#if lastReceiptPayment}
          <Button type="button" variant="ghost" size="sm" disabled={isSubmittingPayment}
            onclick={() => { if (lastReceiptPayment) handlePrintReceipt(lastReceiptPayment, lastReceiptNotes || lastReceiptPayment.reference || ""); }}>
            {m.finance_ui_reprint_last_receipt({ number: lastReceiptPayment.receipt_number || lastReceiptPayment.id.slice(0, 8) })}
          </Button>
        {/if}
      </div>
    </form>
    {/if}
  </div>
</div>
