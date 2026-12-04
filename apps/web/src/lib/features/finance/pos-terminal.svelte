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
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Checkbox } from "@orbis/ui/checkbox";
import { Skeleton } from "@orbis/ui/skeleton";
import { Label } from "@orbis/ui/label";
import { Grid as Table, Body, Cell, Head, Header, Row } from "@orbis/ui/table";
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

const recentPaymentsQuery = createPaymentsQuery(
  () => orgId,
  () => (selectedStudent ? { student_id: selectedStudent.id } : undefined),
  () => Boolean(selectedStudent?.id),
  5,
);
const activeStudentPayments = $derived(recentPaymentsQuery.data ?? []);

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
  if (key === "Escape" && searchQuery) {
    event.preventDefault();
    event.stopPropagation();
    handleSearchInput("");
  }
  if (!searchedStudents.length) return;
  if (key === "ArrowDown" || key === "ArrowUp") {
    event.preventDefault();
    const step = key === "ArrowDown" ? 1 : -1;
    highlightedIndex =
      (highlightedIndex + step + searchedStudents.length) %
      searchedStudents.length;
    document
      .getElementById(`${searchOptionsId}-${highlightedIndex}`)
      ?.scrollIntoView({ block: "nearest" });
  } else if (key === "Enter" && highlightedIndex >= 0) {
    event.preventDefault();
    selectStudent(searchedStudents[highlightedIndex]);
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
          class="h-10"
        />
        {#if isSearchFocused && searchedStudents.length}
          <div id={searchOptionsId} role="listbox" aria-label={m.finance_ui_pos_student()} class="absolute inset-x-0 top-full z-10 max-h-60 overflow-auto rounded-md border bg-popover p-1 text-popover-foreground shadow-md">
            {#each searchedStudents as student, index (student.id)}
              <Button
                id={`${searchOptionsId}-${index}`}
                role="option"
                aria-selected={highlightedIndex === index}
                tabindex={-1}
                type="button"
                variant={highlightedIndex === index ? "secondary" : "ghost"}
                class="h-auto min-h-9 w-full justify-between gap-3 whitespace-normal text-start"
                onmousedown={(event) => event.preventDefault()}
                onclick={() => selectStudent(student)}
              >
                <span>{studentName(student)}</span>
                <bdi class="shrink-0 text-xs tabular-nums text-muted-foreground">{student.student_number}</bdi>
              </Button>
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

        <details class="rounded-md border" open>
          <summary class="cursor-pointer px-3 py-2.5 text-sm font-semibold">{m.finance_ui_student_previous_receipts()}</summary>
          {#if recentPaymentsQuery.isError}
            <div class="flex items-center gap-2 border-t px-3 py-2 text-sm text-destructive" role="alert">
              {m.finance_overview_error()}
              <Button variant="ghost" size="sm" disabled={recentPaymentsQuery.isFetching} onclick={() => recentPaymentsQuery.refetch()}>{m.common_retry()}</Button>
            </div>
          {:else if recentPaymentsQuery.isLoading}
            <Skeleton class="m-3 h-8" />
          {:else if activeStudentPayments.length}
            <div class="border-t">
              <Table>
                <Header>
                  <Row>
                    <Head>{m.finance_ui_voucher_number()}</Head>
                    <Head>{m.finance_ui_date()}</Head>
                    <Head class="text-end">{m.finance_ui_amount()}</Head>
                    <Head><span class="sr-only">{m.finance_ui_print()}</span></Head>
                  </Row>
                </Header>
                <Body>
                  {#each activeStudentPayments as payment (payment.id)}
                    <Row>
                      <Cell>
                        <bdi>{payment.receipt_number || payment.id.slice(0, 8)}</bdi>
                        <span class="block text-xs text-muted-foreground">{paymentMethodLabel(payment.method)}</span>
                      </Cell>
                      <Cell>{formatDate(payment.paid_at)}</Cell>
                      <Cell class="text-end tabular-nums"><bdi>{formatCurrency(Number(payment.amount), payment.currency_code ?? undefined)}</bdi></Cell>
                      <Cell class="text-end">
                        <Button type="button" variant="ghost" size="sm" disabled={isSubmittingPayment} onclick={() => handlePrintReceipt(payment)}>{m.finance_ui_print()}</Button>
                      </Cell>
                    </Row>
                  {/each}
                </Body>
              </Table>
            </div>
          {:else}
            <p class="border-t px-3 py-2 text-sm text-muted-foreground">{m.finance_ui_pos_no_receipts()}</p>
          {/if}
        </details>
      {/if}
    </section>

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
        {#if formMethod === "check" || formMethod === "bank_transfer"}
          <div class="space-y-1.5">
            <Label for="pos-reference">{formMethod === "check" ? m.finance_ui_check_reference_label() : m.finance_ui_transfer_reference_label()}</Label>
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
  </div>
</div>
