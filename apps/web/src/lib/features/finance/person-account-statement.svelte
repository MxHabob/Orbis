<script lang="ts">
import { formatCurrency, formatDate, isAr } from "$lib/core/i18n";
import * as m from "$lib/paraglide/messages";
import { effectiveContext } from "$lib/stores/effective-context.svelte";
import { createAccountStatementQuery } from "./queries";
import CurrencySelector from "$lib/shared/components/currency-selector.svelte";
import { orgContext } from "$lib/stores/org-context.svelte";
import { untrack } from "svelte";

let {
  entityType,
  entityId,
}: { entityType: "student" | "employee"; entityId: string } = $props();
let open = $state(false);
let currency = $state(untrack(() => orgContext.baseCurrency));
const canRead = $derived(effectiveContext.hasPermission("finance:read"));
const query = createAccountStatementQuery(
  () => ({
    entity_type: entityType,
    entity_id: entityId,
    currency_code: currency || undefined,
  }),
  () => open && canRead && !!entityId,
);
</script>

{#if canRead}
  <details class="rounded-md border p-3 text-sm" bind:open>
    <summary class="cursor-pointer font-medium">{m.finance_ui_account_statement()}</summary>
    {#if open}
      <div class="mt-2 max-w-64">
        <CurrencySelector compact bind:currentCurrency={currency} />
      </div>
      {#if query.isPending}
        <p class="mt-2" role="status">{m.common_loading()}</p>
      {:else if query.isError}
        <p class="mt-2 text-destructive" role="alert">{m.finance_ui_account_statement_load_failed()}</p>
      {:else if query.data}
        {@const statement = query.data}
        <p class="my-2">
          {m.finance_ui_current_account_balance()}
          <strong class="tabular-nums">{formatCurrency(Number(statement.closing_balance), statement.currency)}</strong>
        </p>
        {#if statement.transactions.length}
          <div class="max-h-64 overflow-auto">
            <table class="w-full text-start text-xs">
              <thead>
                <tr class="border-b">
                  <th class="p-2 text-start">{m.common_overview_date()}</th>
                  <th class="p-2 text-start">{m.finance_fees_col_description()}</th>
                  <th class="p-2 text-end">{m.finance_ui_debit()}</th>
                  <th class="p-2 text-end">{m.finance_ui_credit()}</th>
                </tr>
              </thead>
              <tbody>
                {#each statement.transactions as transaction (transaction.id)}
                  <tr class="border-b">
                    <td class="p-2 whitespace-nowrap">{formatDate(transaction.date)}</td>
                    <td class="p-2">{(isAr() && transaction.description_ar) || transaction.description || transaction.reference_number}</td>
                    <td class="p-2 text-end whitespace-nowrap">{formatCurrency(Number(transaction.debit), statement.currency)}</td>
                    <td class="p-2 text-end whitespace-nowrap">{formatCurrency(Number(transaction.credit), statement.currency)}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      {/if}
    {/if}
  </details>
{/if}
