<!--
  @component StudentFees
  Assigned fees, balance due, and payment records for a student.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import {
  api,
  extractErrorMessage,
  type PaymentDto,
  type StudentFeeDto,
} from "$lib/api";
import { toast } from "@orbis/ui";
import { createQuery } from "@tanstack/svelte-query";
import { effectiveContext } from "$lib/stores/effective-context.svelte";
import { CheckCircle, Document, InfoCircle } from "@orbis/icons";
import { Button } from "@orbis/ui/button";
import PersonAccountStatement from "$lib/features/finance/person-account-statement.svelte";
import StudentMetricCard from "$lib/features/students/components/student-metric-card.svelte";
import StudentSectionState from "$lib/features/students/components/student-section-state.svelte";
import {
  createStudentFeesQuery,
  createStudentPaymentsQuery,
  createStudentQuery,
} from "$lib/features/students/queries";
import { createFeeTemplatesQuery } from "$lib/features/finance/queries";
import { confirmStore } from "$lib/stores";
import { getLocale } from "$lib/paraglide/runtime";
import { formatCurrency } from "$lib/core/i18n";
import { OrbisGrid, type OrbisColumnDef } from "@orbis/svelte-grid";

let { orgId, studentId }: { orgId: string; studentId: string } = $props();

const studentQuery = createStudentQuery(() => studentId);
const enrollment = $derived(studentQuery.data?.enrollment);
const billingJob = createQuery(() => ({
  queryKey: ["enrollment-billing", orgId, enrollment?.id],
  queryFn: () => api.enrollmentBillingStatus(enrollment!.id),
  enabled: !!enrollment?.id && effectiveContext.hasPermission("finance:read"),
  refetchInterval: (query) =>
    ["pending", "processing"].includes(query.state.data?.status ?? "")
      ? 3000
      : false,
}));
const billingStatus = $derived(billingJob.data?.status);

let assessingFees = $state(false);

async function assessFees(current = false) {
  const activeEnrollment = enrollment;
  if (assessingFees || activeEnrollment?.status !== "active") return;
  if (
    current &&
    !(await confirmStore.prompt({
      title: m.finance_student_apply_current_fees(),
      description: m.finance_student_apply_current_fees_confirm(),
      confirmText: m.finance_student_apply_current_fees(),
      cancelText: m.finance_ui_cancel(),
    }))
  )
    return;
  assessingFees = true;
  try {
    const result = await api.assessEnrollmentFees(activeEnrollment.id, current);
    toast.success(
      result.queued
        ? m.finance_billing_pending()
        : m.finance_student_fees_assessed({ count: result.assessed_count }),
    );
    await billingJob.refetch();
  } catch (error) {
    toast.error(extractErrorMessage(error));
  } finally {
    await Promise.all([feesQuery.refetch(), summaryQuery.refetch()]);
    assessingFees = false;
  }
}

const feesQuery = createStudentFeesQuery(() => studentId);
const paymentsQuery = createStudentPaymentsQuery(() => studentId);

$effect(() => {
  if (billingStatus === "completed") {
    void feesQuery.refetch();
    void summaryQuery.refetch();
  }
});

const feeTemplates = createFeeTemplatesQuery(() => orgId);
const templateNames = $derived(
  new Map(
    (feeTemplates.data ?? []).map((item) => [
      item.id,
      (getLocale() === "ar" ? item.name_ar : item.name) || item.name,
    ]),
  ),
);
const fees = $derived<StudentFeeDto[]>(feesQuery.data ?? []);
const payments = $derived<PaymentDto[]>(paymentsQuery.data ?? []);
const isLoading = $derived(feesQuery.isLoading || paymentsQuery.isLoading);
const isError = $derived(feesQuery.isError || paymentsQuery.isError);
const errorMessage = $derived(
  feesQuery.error
    ? extractErrorMessage(feesQuery.error)
    : paymentsQuery.error
      ? extractErrorMessage(paymentsQuery.error)
      : "",
);

const summaryQuery = createQuery(() => ({
  queryKey: ["student-fee-summary", orgId, studentId],
  queryFn: () => api.getStudentFeeSummary({ student_id: studentId }),
  enabled: effectiveContext.hasPermission("finance:read") && !!studentId,
}));

const feesSource = $derived(
  fees.map((f, i) => {
    const paidAmount = Number(f.paid_amount ?? 0);
    const discountAmount = Number(f.discount_amount || 0);
    const originalAmount = Number(f.original_amount || 0);
    const balance = Number(
      f.balance_due ?? Math.max(0, Number(f.net_amount || 0) - paidAmount),
    );

    let displayStatus = f.status || "unpaid";
    if (displayStatus === "partially_paid") {
      displayStatus = "partial";
    }

    return {
      ...f,
      __idx: i + 1,
      fee_name: templateNames.get(f.fee_template_id) || "—",
      due_date: f.due_date || null,
      total: originalAmount,
      paid: paidAmount,
      discount: discountAmount,
      balance,
      status: displayStatus,
    };
  }),
);

const feesCols: OrbisColumnDef[] = [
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
    id: "fee_name",
    pin: "colPinStart",
    prop: "fee_name",
    header: m.finance_fees_col_description(),
    name: m.finance_fees_col_description(),
    width: 180,
    size: 180,
    readonly: true,
  },
  {
    id: "due_date",
    prop: "due_date",
    header: m.common_overview_date(),
    name: m.common_overview_date(),
    type: "date",
    sortable: true,
    width: 120,
    size: 120,
    readonly: true,
    cellClass: "font-mono",
  },
  {
    id: "total",
    prop: "total",
    header: m.common_ft_col_amount(),
    name: m.common_ft_col_amount(),
    type: "currency",
    aggregate: "sum",
    sortable: true,
    width: 120,
    size: 120,
    readonly: true,
    align: "end",
    cellClass: "font-mono font-medium",
  },
  {
    id: "paid",
    prop: "paid",
    header: m.finance_fees_total_collected(),
    name: m.finance_fees_total_collected(),
    type: "currency",
    aggregate: "sum",
    sortable: true,
    width: 120,
    size: 120,
    readonly: true,
    align: "end",
    cellClass: "font-mono text-emerald-600 font-medium",
  },
  {
    id: "balance",
    prop: "balance",
    header: m.finance_fees_total_due(),
    name: m.finance_fees_total_due(),
    type: "currency",
    aggregate: "sum",
    sortable: true,
    width: 120,
    size: 120,
    readonly: true,
    align: "end",
    cellClass: "font-mono font-bold text-rose-600",
  },
  {
    id: "status",
    prop: "status",
    header: m.common_word_status(),
    name: m.common_word_status(),
    width: 100,
    size: 100,
    type: "badge",
    align: "center",
    readonly: true,
  },
];

const paymentsCols: OrbisColumnDef[] = [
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
    id: "receipt",
    prop: "receipt",
    header: m.finance_fees_col_receipt(),
    name: m.finance_fees_col_receipt(),
    width: 120,
    size: 120,
    readonly: true,
    cellClass: "font-mono font-bold",
  },
  {
    id: "method",
    prop: "method",
    header: m.finance_fees_col_method(),
    name: m.finance_fees_col_method(),
    width: 110,
    size: 110,
    readonly: true,
    align: "center",
  },
  {
    id: "date",
    prop: "date",
    header: m.finance_fees_col_pay_date(),
    name: m.finance_fees_col_pay_date(),
    type: "date",
    sortable: true,
    width: 125,
    size: 125,
    readonly: true,
    cellClass: "font-mono",
  },
  {
    id: "amount",
    prop: "amount",
    header: m.finance_payments_col_amount(),
    name: m.finance_payments_col_amount(),
    type: "currency",
    aggregate: "sum",
    sortable: true,
    width: 125,
    size: 125,
    readonly: true,
    align: "end",
    cellClass: "font-mono font-bold text-emerald-600",
  },
];

const paymentsSource = $derived(
  payments.map((p, i) => ({
    ...p,
    __idx: i + 1,
    receipt: `#${p.receipt_number || p.id?.slice(0, 8)}`,
    method: p.method || m.finance_pos_cash(),
    date: p.paid_at || p.created_at || null,
    amount: Number(p.amount || 0),
  })),
);

const rtl = $derived(getLocale() === "ar");
</script>

{#if isError}
  <StudentSectionState
    icon={Document}
    title={m.common_search_load_failed()}
    description={errorMessage}
  >
    {#snippet action()}
      <Button
        variant="outline"
        size="sm"
        onclick={() => {
          void feesQuery.refetch();
          void paymentsQuery.refetch();
        }}
      >
        {m.common_retry()}
      </Button>
    {/snippet}
  </StudentSectionState>
{:else}
  <div class="flex flex-col gap-6 text-xs text-start font-sans">
    {#each summaryQuery.data ?? [] as summary (summary.currency)}
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
        <StudentMetricCard
          title={m.finance_fees_total_fees()}
          value={formatCurrency(Number(summary.due), summary.currency)}
          icon={Document}
        />
        <StudentMetricCard
          title={m.finance_fees_total_paid()}
          value={formatCurrency(Number(summary.paid), summary.currency)}
          icon={CheckCircle}
          tone="success"
          progress={Number(summary.due) > 0 ? Math.min(100, Math.round((Number(summary.paid) / Number(summary.due)) * 100)) : undefined}
        />
        <StudentMetricCard
          title={m.finance_fees_balance_due()}
          value={formatCurrency(Number(summary.balance), summary.currency)}
          icon={InfoCircle}
          tone={Number(summary.balance) > 0 ? "danger" : "success"}
        />
      </div>
    {/each}

    <PersonAccountStatement entityType="student" entityId={studentId} />

    <section class="flex flex-col gap-2">
      {#if billingStatus}
        <p role="status">
          {billingStatus === "failed" ? m.finance_billing_review() :
            billingStatus === "completed" ? m.finance_billing_completed() : m.finance_billing_pending()}
        </p>
      {/if}
      {#if billingStatus === "failed" && billingJob.data?.error}
        <p class="text-destructive">{billingJob.data.error}</p>
      {/if}
      {#if enrollment?.status === "active" && effectiveContext.hasPermission("finance:write")}
        <Button variant="outline" size="sm" class="self-start" disabled={assessingFees || billingStatus === "pending" || billingStatus === "processing"} onclick={() => assessFees(false)}>
          {m.finance_student_fees_assess()}
        </Button>
        <Button variant="outline" size="sm" class="self-start" disabled={assessingFees || billingStatus === "pending" || billingStatus === "processing"} onclick={() => assessFees(true)}>
          {m.finance_student_apply_current_fees()}
        </Button>
      {/if}
      <h3 class="text-xs font-semibold text-foreground">
        {m.finance_fees_assigned_title()}
      </h3>
      <div class="h-[320px] w-full overflow-hidden rounded-md border border-border/80 bg-card">
        <OrbisGrid
          columns={feesCols}
          source={feesSource}
          loading={isLoading}
          clientQuery
          emptyTitle={m.finance_fees_no_fees()}
          {rtl}
          readonly
        />
      </div>
    </section>

    <section class="flex flex-col gap-2">
      <h3 class="text-xs font-semibold text-foreground">
        {m.finance_fees_payments_title()}
      </h3>
      <div class="h-[320px] w-full overflow-hidden rounded-md border border-border/80 bg-card">
        <OrbisGrid
          columns={paymentsCols}
          source={paymentsSource}
          loading={isLoading}
          clientQuery
          emptyTitle={m.finance_fees_no_payments()}
          {rtl}
          readonly
        />
      </div>
    </section>
  </div>
{/if}
