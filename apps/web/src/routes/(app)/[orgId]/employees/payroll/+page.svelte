<script lang="ts">
import { page } from "$app/state";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { toast } from "@orbis/ui";
import { api, extractErrorMessage, type PayrollItemInputDto } from "$lib/api";
import { formatCurrency } from "$lib/core/i18n";
import { formatDateKey } from "$lib/core/i18n/date-key";
import { untrack } from "svelte";
import {
  createCashAccountsQuery,
  createDisbursePayrollMutation,
  createJournalEntriesQuery,
  createPostPayrollAccrualMutation,
} from "$lib/features/finance/queries";
import * as m from "$lib/paraglide/messages";
import { effectiveContext } from "$lib/stores/effective-context.svelte";
import { orgContext } from "$lib/stores/org-context.svelte";

const orgId = $derived(page.params.orgId || "");
const today = untrack(() => formatDateKey(new Date(), orgContext.timezone));
let accountingDate = $state(today);
let payrollPeriod = $state(today.slice(0, 7));
let preview = $state<{ period: string; items: PayrollItemInputDto[] }>();
let loadingPreview = $state(false);
let bankId = $state("");

const canWrite = $derived(effectiveContext.hasPermission("finance:write"));
const journals = createJournalEntriesQuery(() => orgId);
const accounts = createCashAccountsQuery(() => orgId);
const postPayroll = createPostPayrollAccrualMutation();
const payPayroll = createDisbursePayrollMutation();
const ledgerReady = $derived(journals.isSuccess && !journals.isFetching);
const accrual = $derived(
  journals.data?.find(
    (entry) =>
      entry.source_type === "payroll_accrual" &&
      entry.reference_number === `PAYROLL-${payrollPeriod}` &&
      !entry.is_reversed &&
      ["posted", "reconciled"].includes(entry.status),
  ),
);
const disbursement = $derived(
  journals.data?.find(
    (entry) =>
      entry.source_type === "disbursement_voucher" &&
      entry.reference_number === `PAYROLL-DISB-${payrollPeriod}` &&
      !entry.is_reversed &&
      ["posted", "reconciled"].includes(entry.status),
  ),
);
const banks = $derived(
  accounts.data?.filter(
    (account) => !accrual || account.currency === accrual.currency_code,
  ) ?? [],
);
const currentPreview = $derived(
  preview?.period === payrollPeriod ? preview.items : undefined,
);
const total = $derived(
  currentPreview?.reduce((sum, item) => sum + Number(item.net_salary), 0) ?? 0,
);

async function loadPreview() {
  const period = payrollPeriod;
  loadingPreview = true;
  preview = undefined;
  try {
    preview = { period, items: await api.previewPayroll(period) };
  } catch (error) {
    toast.error(extractErrorMessage(error));
  } finally {
    loadingPreview = false;
  }
}

async function post() {
  if (!currentPreview?.length || !canWrite || accrual || !ledgerReady) return;
  try {
    await postPayroll.mutateAsync({
      payroll_period: payrollPeriod,
      accounting_date: accountingDate,
      items: currentPreview,
    });
    preview = undefined;
    toast.success(m.finance_payroll_posted());
    await journals.refetch();
  } catch (error) {
    toast.error(extractErrorMessage(error));
  }
}

async function pay() {
  if (
    !canWrite ||
    !ledgerReady ||
    !accrual ||
    disbursement ||
    !banks.some((bank) => bank.id === bankId)
  )
    return;
  try {
    await payPayroll.mutateAsync({
      payroll_period: payrollPeriod,
      bank_account_id: bankId,
    });
    toast.success(m.finance_payroll_paid());
    await journals.refetch();
  } catch (error) {
    toast.error(extractErrorMessage(error));
  }
}
</script>

<svelte:head>
  <title>{m.finance_payroll_title()} | Orbis</title>
</svelte:head>

<section class="h-full overflow-auto p-4 sm:p-6">
  <div class="mx-auto max-w-5xl space-y-3">
          <h1 class="text-xl font-semibold">{m.finance_payroll_title()}</h1>
          <div class="space-y-3 rounded-lg border bg-card px-3 py-3">
            <form class="flex flex-wrap items-end gap-3" onsubmit={(event) => { event.preventDefault(); if (payrollPeriod && !loadingPreview) void loadPreview(); }}>
              <label class="grid gap-1 text-sm">
                {m.finance_payroll_month()}
                <Input type="month" bind:value={payrollPeriod} />
              </label>
              <label class="grid gap-1 text-sm">
                {m.common_overview_date()}
                <Input type="date" bind:value={accountingDate} />
              </label>
              <Button type="submit" variant="outline" disabled={!payrollPeriod || loadingPreview}>
                {m.finance_payroll_preview()}
              </Button>
            </form>

            {#if journals.isError}
              <p class="text-destructive" role="alert">{extractErrorMessage(journals.error)}</p>
            {:else if disbursement}
              <p role="status">{m.finance_payroll_settled()} · {disbursement.reference_number}</p>
            {:else if accrual}
              <p role="status">{m.finance_payroll_posted()} · {accrual.reference_number}</p>
              {#if canWrite}
                <div class="flex flex-wrap items-end gap-3">
                  <div class="grid gap-1 text-sm">
                    <Label for="payroll-bank-select">{m.finance_layout_nav_cash_accounts()}</Label>
                    <Select
                      type="single"
                      value={bankId}
                      onValueChange={(v) => (bankId = v ?? "")}
                    >
                      <SelectTrigger id="payroll-bank-select" class="h-9 min-w-52 text-sm">
                        {(() => {
                          const found = banks.find((b) => b.id === bankId);
                          return found
                            ? found.name_ar || found.name
                            : m.finance_ui_account_statement_account_placeholder();
                        })()}
                      </SelectTrigger>
                      <SelectContent class="[--orbis-overlay-max-height:14rem]">
                        {#each banks as bank (bank.id)}
                          <SelectItem value={bank.id} class="text-sm">
                            {bank.name_ar || bank.name}
                          </SelectItem>
                        {/each}
                      </SelectContent>
                    </Select>
                  </div>
                  <Button onclick={pay} disabled={!bankId || payPayroll.isPending || !ledgerReady}>
                    {m.finance_payroll_disburse()}
                  </Button>
                </div>
              {/if}
            {/if}
          </div>

          {#if currentPreview?.length}
            <div class="overflow-auto rounded-md border">
              <table class="w-full text-sm">
                <thead>
                  <tr class="border-b bg-muted/40">
                    <th class="p-3 text-start">{m.employees_nav_title()}</th>
                    <th class="p-3 text-end">{m.ui_copy_basic_salary_0385806d()}</th>
                    <th class="p-3 text-end">{m.finance_payroll_net_pay()}</th>
                  </tr>
                </thead>
                <tbody>
                  {#each currentPreview as item (item.employee_id)}
                    <tr class="border-b">
                      <td class="p-3">{item.employee_name}</td>
                      <td class="p-3 text-end tabular-nums">{formatCurrency(Number(item.base_salary), orgContext.baseCurrency)}</td>
                      <td class="p-3 text-end tabular-nums">{formatCurrency(Number(item.net_salary), orgContext.baseCurrency)}</td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
            <div class="flex flex-wrap items-center justify-between gap-3">
              <p>{m.finance_payroll_net_preview()} <strong>{formatCurrency(total, orgContext.baseCurrency)}</strong></p>
              {#if canWrite && !accrual}
                <Button onclick={post} disabled={!accountingDate || postPayroll.isPending || !ledgerReady}>
                  {m.finance_payroll_post()}
                </Button>
              {/if}
            </div>
    {:else if currentPreview}
      <p role="status">{m.finance_payroll_empty()}</p>
    {/if}
  </div>
</section>
