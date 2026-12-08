<script lang="ts">
import { onMount } from "svelte";
import * as m from "$lib/paraglide/messages";
import {
  api,
  extractErrorMessage,
  type FinanceSettingsDto,
  type OrganizationSettingsDto,
} from "$lib/api";
import { toast } from "@orbis/ui";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { Switch } from "@orbis/ui/switch";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import SettingsBottomBar from "$lib/shared/components/settings-bottom-bar.svelte";
import SettingsFormSkeleton from "$lib/shared/skeletons/settings-form-skeleton.svelte";

type LateFeeType = "none" | "percentage" | "fixed";

interface FinanceFormState {
  taxRate: string;
  invoiceDueDays: string;
  allowPartialPayments: boolean;
  lateFeeType: LateFeeType;
  lateFeeValue: string;
}

let isLoading = $state(true);
let isSaving = $state(false);
let latestSettings = $state<OrganizationSettingsDto | null>(null);
let form = $state<FinanceFormState | null>(null);
let baseline = $state<string>("");

const isDirty = $derived(form !== null && JSON.stringify(form) !== baseline);

function normalizeLateFeeType(value?: string | null): LateFeeType {
  if (value === "percentage" || value === "fixed") return value;
  return "none";
}

function toFormState(finance?: FinanceSettingsDto | null): FinanceFormState {
  return {
    taxRate: String(finance?.tax_rate ?? 0),
    invoiceDueDays: String(finance?.invoice_due_days ?? 14),
    allowPartialPayments: finance?.allow_partial_payments ?? true,
    lateFeeType: normalizeLateFeeType(finance?.late_fee_type),
    lateFeeValue: String(finance?.late_fee_value ?? 0),
  };
}

function hydrate(settings: OrganizationSettingsDto) {
  latestSettings = settings;
  const next = toFormState(settings.finance);
  form = next;
  baseline = JSON.stringify(next);
}

function lateFeeTypeLabel(type: LateFeeType): string {
  switch (type) {
    case "percentage":
      return m.settings_finance_late_fee_type_percentage();
    case "fixed":
      return m.settings_finance_late_fee_type_fixed();
    default:
      return m.settings_finance_late_fee_type_none();
  }
}

async function loadSettings() {
  isLoading = true;
  try {
    hydrate(await api.getSettings());
  } catch (error: unknown) {
    toast.error(extractErrorMessage(error));
  } finally {
    isLoading = false;
  }
}

onMount(loadSettings);

function resetForm() {
  if (!latestSettings) return;
  const next = toFormState(latestSettings.finance);
  form = next;
  baseline = JSON.stringify(next);
}

async function saveSettings() {
  if (!form || !latestSettings || isSaving) return;

  const taxRate = Number(form.taxRate);
  if (!Number.isFinite(taxRate) || taxRate < 0 || taxRate > 100) {
    toast.error(m.settings_finance_invalid_tax_rate());
    return;
  }

  const dueDays = Number(form.invoiceDueDays);
  if (!Number.isInteger(dueDays) || dueDays < 0 || dueDays > 365) {
    toast.error(m.settings_finance_invalid_due_days());
    return;
  }

  const lateFeeValue =
    form.lateFeeType === "none" ? 0 : Number(form.lateFeeValue);
  if (!Number.isFinite(lateFeeValue) || lateFeeValue < 0) {
    toast.error(m.settings_finance_invalid_late_fee());
    return;
  }

  isSaving = true;
  try {
    const updated = await api.updateSettings({
      ...latestSettings,
      finance: {
        ...latestSettings.finance,
        currency: latestSettings.finance?.currency ?? "SAR",
        tax_rate: taxRate,
        invoice_due_days: dueDays,
        allow_partial_payments: form.allowPartialPayments,
        late_fee_type: form.lateFeeType,
        late_fee_value: lateFeeValue,
      },
    });
    hydrate(updated);
    toast.success(m.settings_finance_saved());
  } catch (error: unknown) {
    toast.error(extractErrorMessage(error));
  } finally {
    isSaving = false;
  }
}
</script>

<div class="h-full w-full flex flex-col overflow-hidden bg-background">
  <main class="min-h-0 flex-1 overflow-y-auto p-6 scrollbar-hide pb-28">
    <div class="w-full max-w-7xl mx-auto flex flex-col gap-6">
      {#if isLoading}
        <SettingsFormSkeleton />
      {:else if form}
        <div class="grid grid-cols-1 xl:grid-cols-2 gap-6 w-full items-stretch">
          <!-- Tax & Invoicing Rules -->
          <Card class="overflow-hidden border-border/70 shadow-xs">
            <CardHeader class="border-b border-border/50 px-5 py-3.5">
              <CardTitle class="text-xs font-semibold">
                {m.settings_finance_tax_invoicing_title()}
              </CardTitle>
            </CardHeader>
            <CardContent class="grid grid-cols-1 gap-5 p-6 sm:grid-cols-2">
              <div class="flex flex-col gap-1.5 text-start">
                <Label for="finance-tax-rate" class="text-xs font-medium text-foreground">
                  {m.settings_finance_default_tax_rate()}
                </Label>
                <Input
                  id="finance-tax-rate"
                  type="number"
                  min="0"
                  max="100"
                  step="0.01"
                  class="h-9 text-xs"
                  bind:value={form.taxRate}
                  disabled={isSaving}
                />
              </div>

              <div class="flex flex-col gap-1.5 text-start">
                <Label for="finance-due-days" class="text-xs font-medium text-foreground">
                  {m.settings_finance_invoice_due_days()}
                </Label>
                <Input
                  id="finance-due-days"
                  type="number"
                  min="0"
                  max="365"
                  step="1"
                  class="h-9 text-xs"
                  bind:value={form.invoiceDueDays}
                  disabled={isSaving}
                />
              </div>

              <div class="flex items-center justify-between gap-3 sm:col-span-2 rounded-md border border-border/50 bg-muted/20 px-3 py-2.5">
                <Label for="finance-partial-payments" class="text-xs font-medium text-foreground">
                  {m.settings_finance_allow_partial_payments()}
                </Label>
                <Switch
                  id="finance-partial-payments"
                  checked={form.allowPartialPayments}
                  onCheckedChange={(checked) => {
                    if (form) form.allowPartialPayments = checked;
                  }}
                  disabled={isSaving}
                />
              </div>
            </CardContent>
          </Card>

          <!-- Late Fee Rules -->
          <Card class="overflow-hidden border-border/70 shadow-xs">
            <CardHeader class="border-b border-border/50 px-5 py-3.5">
              <CardTitle class="text-xs font-semibold">
                {m.settings_finance_late_fee_title()}
              </CardTitle>
            </CardHeader>
            <CardContent class="grid grid-cols-1 gap-5 p-6 sm:grid-cols-2">
              <div class="flex flex-col gap-1.5 text-start">
                <Label class="text-xs font-medium text-foreground">
                  {m.settings_finance_late_fee_type()}
                </Label>
                <Select
                  type="single"
                  value={form.lateFeeType}
                  onValueChange={(val) => {
                    if (form && val) form.lateFeeType = val as LateFeeType;
                  }}
                  disabled={isSaving}
                >
                  <SelectTrigger class="h-9 w-full text-xs">
                    {lateFeeTypeLabel(form.lateFeeType)}
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="none">{m.settings_finance_late_fee_type_none()}</SelectItem>
                    <SelectItem value="percentage">{m.settings_finance_late_fee_type_percentage()}</SelectItem>
                    <SelectItem value="fixed">{m.settings_finance_late_fee_type_fixed()}</SelectItem>
                  </SelectContent>
                </Select>
              </div>

              {#if form.lateFeeType !== "none"}
                <div class="flex flex-col gap-1.5 text-start">
                  <Label for="finance-late-fee-value" class="text-xs font-medium text-foreground">
                    {m.settings_finance_late_fee_value()}
                  </Label>
                  <Input
                    id="finance-late-fee-value"
                    type="number"
                    min="0"
                    step="0.01"
                    class="h-9 text-xs"
                    bind:value={form.lateFeeValue}
                    disabled={isSaving}
                  />
                </div>
              {/if}
            </CardContent>
          </Card>
        </div>
      {/if}
    </div>
  </main>

  <SettingsBottomBar
    visible={isDirty}
    {isDirty}
    {isSaving}
    onsave={saveSettings}
    onreset={resetForm}
  />
</div>
