<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { api, queryKeys } from "$lib/api";
import type {
  FeeTemplateDto,
  DiscountTemplateDto,
  AccountDto,
} from "$lib/api/types";
import { toast } from "@orbis/ui";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { Button } from "@orbis/ui/button";
import { Badge } from "@orbis/ui/badge";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { suggestLocalTranslation } from "$lib/shared/translation/local-engine";
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectItem,
} from "@orbis/ui/select";
import { Banknotes, CheckCircle, Plus, Tag, Trash } from "@orbis/icons";
import OnboardingSection from "../onboarding-section.svelte";
import OnboardingPresetBar from "../components/onboarding-preset-bar.svelte";
import { refreshOnboardingState } from "../refresh-onboarding-state";
import {
  createOnboardingFinanceQueries,
  createOnboardingOrgQuery,
  useOnboardingQueryClient,
} from "../onboarding-queries";

let { orgId }: { orgId: string } = $props();

const queryClient = useOnboardingQueryClient();
const orgQuery = createOnboardingOrgQuery(() => orgId);
const { accountsQuery, feeTemplatesQuery, discountTemplatesQuery } =
  createOnboardingFinanceQueries(() => orgId);

const accounts = $derived<AccountDto[]>(accountsQuery.data ?? []);
const feeTemplates = $derived<FeeTemplateDto[]>(feeTemplatesQuery.data ?? []);
const discountTemplates = $derived<DiscountTemplateDto[]>(
  discountTemplatesQuery.data ?? [],
);
const isLoading = $derived(
  accountsQuery.isPending ||
    feeTemplatesQuery.isPending ||
    discountTemplatesQuery.isPending,
);

let isSubmittingFee = $state(false);
let isSubmittingDiscount = $state(false);

// Fee template form
let feeNameEn = $state("");
let feeNameAr = $state("");
let feeCode = $state("");
let feeAmount = $state<number>(1000);
let feeCurrency = $state("");
let feeFrequency = $state<"once" | "monthly" | "per_term" | "annual">("annual");
let feeCategory = $state<
  "tuition" | "registration" | "books" | "transport" | "uniform" | "other"
>("tuition");
let feeRevenueAccountId = $state("");
let feeCurrencyHydrated = $state(false);

// Discount template form
let discNameEn = $state("");
let discNameAr = $state("");
let discType = $state<"percentage" | "fixed">("percentage");
let discValue = $state<number>(10);
let discCategory = $state("sibling");

$effect(() => {
  const baseCurrency = orgQuery.data?.base_currency_code?.trim();
  if (!feeCurrencyHydrated && baseCurrency) {
    feeCurrency = baseCurrency;
    feeCurrencyHydrated = true;
  }
});

$effect(() => {
  if (!feeRevenueAccountId && accounts.length > 0) {
    const revAcc = accounts.find((a) => a.account_type === "revenue");
    if (revAcc) {
      feeRevenueAccountId = revAcc.id;
    }
  }
});

const PRESET_FEES = [
  {
    nameEn: "Annual Tuition Fee",
    nameAr: "رسوم الدراسة السنوية",
    code: "TUITION-ANN",
    amount: 5000,
    freq: "annual" as const,
    cat: "tuition" as const,
  },
  {
    nameEn: "Registration Fee",
    nameAr: "رسوم التسجيل",
    code: "REG-FEE",
    amount: 500,
    freq: "once" as const,
    cat: "registration" as const,
  },
  {
    nameEn: "Books & Supplies",
    nameAr: "الكتب والأدوات",
    code: "BOOKS-FEE",
    amount: 350,
    freq: "annual" as const,
    cat: "books" as const,
  },
  {
    nameEn: "Bus Transport",
    nameAr: "رسوم النقل المدرسي",
    code: "BUS-SEM",
    amount: 800,
    freq: "per_term" as const,
    cat: "transport" as const,
  },
];

const PRESET_DISCOUNTS = [
  {
    nameEn: "Sibling Discount (15%)",
    nameAr: "خصم الإخوة (15%)",
    type: "percentage" as const,
    value: 15,
    cat: "sibling",
  },
  {
    nameEn: "Staff Child Discount (50%)",
    nameAr: "خصم أبناء الموظفين (50%)",
    type: "percentage" as const,
    value: 50,
    cat: "staff",
  },
  {
    nameEn: "Academic Excellence (25%)",
    nameAr: "خصم التفوق الدراسي (25%)",
    type: "percentage" as const,
    value: 25,
    cat: "merit",
  },
];

async function invalidateFinanceQueries() {
  await Promise.all([
    queryClient.invalidateQueries({
      queryKey: ["onboarding", "accounts", orgId],
    }),
    queryClient.invalidateQueries({
      queryKey: ["onboarding", "fee-templates", orgId],
    }),
    queryClient.invalidateQueries({
      queryKey: ["onboarding", "discount-templates", orgId],
    }),
    queryClient.invalidateQueries({
      queryKey: queryKeys.finance.accounts(orgId),
    }),
    queryClient.invalidateQueries({
      queryKey: queryKeys.finance.feeTemplates(orgId),
    }),
    queryClient.invalidateQueries({
      queryKey: queryKeys.finance.discountTemplates(orgId),
    }),
  ]);
}

async function handleCreateFeeTemplate() {
  if (!feeNameEn.trim() && !feeNameAr.trim()) {
    toast.error(m.onboarding_step5_fee_err_name());
    return;
  }

  isSubmittingFee = true;
  try {
    await api.createFeeTemplate({
      name: feeNameEn.trim() || feeNameAr.trim(),
      name_ar: feeNameAr.trim() || feeNameEn.trim(),
      code:
        feeCode.trim() ||
        (feeNameEn.trim() || feeNameAr.trim())
          .toUpperCase()
          .replace(/[^A-Z0-9]+/g, "_")
          .replace(/^_+|_+$/g, "") ||
        `FEE_${feeTemplates.length + 1}`,
      default_amount: String(Number(feeAmount) || 0),
      currency:
        feeCurrency.trim() ||
        orgQuery.data?.base_currency_code?.trim() ||
        "USD",
      frequency: feeFrequency,
      category: feeCategory,
      revenue_account_id: feeRevenueAccountId || undefined,
    });

    feeNameEn = "";
    feeNameAr = "";
    feeCode = "";
    await invalidateFinanceQueries();
    await refreshOnboardingState(orgId, m.common_action_failed());
    toast.success(m.onboarding_step5_fee_created_success());
  } catch (err: any) {
    toast.error(err?.message || m.common_action_failed());
  } finally {
    isSubmittingFee = false;
  }
}

async function handleDeleteFeeTemplate(id: string) {
  try {
    await api.deleteFeeTemplate(id);
    await invalidateFinanceQueries();
    await refreshOnboardingState(orgId, m.common_action_failed());
    toast.success(m.common_docs_delete_success());
  } catch (err: any) {
    toast.error(err?.message || m.common_action_failed());
  }
}

function applyFeePreset(preset: (typeof PRESET_FEES)[number]) {
  feeNameEn = preset.nameEn;
  feeNameAr = preset.nameAr;
  feeCode = preset.code;
  feeAmount = preset.amount;
  feeFrequency = preset.freq;
  feeCategory = preset.cat;
}

async function handleCreateDiscount() {
  if (!discNameEn.trim() && !discNameAr.trim()) {
    toast.error(m.onboarding_step5_fee_err_name());
    return;
  }

  isSubmittingDiscount = true;
  try {
    await api.createDiscountTemplate({
      name: discNameEn.trim() || discNameAr.trim(),
      name_ar: discNameAr.trim() || discNameEn.trim(),
      discount_type: discType,
      value: String(Number(discValue) || 0),
    });

    discNameEn = "";
    discNameAr = "";
    await invalidateFinanceQueries();
    await refreshOnboardingState(orgId, m.common_action_failed());
    toast.success(m.onboarding_step5_discount_created_success());
  } catch (err: any) {
    toast.error(err?.message || m.common_action_failed());
  } finally {
    isSubmittingDiscount = false;
  }
}

async function handleDeleteDiscount(id: string) {
  try {
    await api.deleteDiscountTemplate(id);
    await invalidateFinanceQueries();
    await refreshOnboardingState(orgId, m.common_action_failed());
    toast.success(m.common_docs_delete_success());
  } catch (err: any) {
    toast.error(err?.message || m.common_action_failed());
  }
}

function applyDiscountPreset(preset: (typeof PRESET_DISCOUNTS)[number]) {
  discNameEn = preset.nameEn;
  discNameAr = preset.nameAr;
  discType = preset.type;
  discValue = preset.value;
  discCategory = preset.cat;
}
</script>

{#if isLoading}
  <div class="flex flex-col items-center justify-center py-12 text-muted-foreground">
    <div class="h-7 w-7 animate-spin rounded-full border-2 border-primary border-t-transparent mb-3"></div>
    <p class="text-sm">{m.common_loading()}</p>
  </div>
{:else}
  <div class="flex flex-col gap-5">
    <!-- Chart of Accounts Status -->
    <OnboardingSection
      title={m.onboarding_step5_coa_title()}
      description={m.onboarding_step5_coa_desc()}
    >
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div class="flex items-center gap-3">
          <div class="flex h-9 w-9 shrink-0 items-center justify-center rounded-md bg-emerald-500/10 text-emerald-500">
            <CheckCircle class="h-4 w-4" />
          </div>
          <div class="space-y-0.5">
            <div class="text-sm font-medium text-foreground">
              {m.onboarding_step5_coa_active_title()}
            </div>
            <div class="text-xs text-muted-foreground">
              {accounts.length > 0
                ? m.onboarding_step5_coa_active_desc()
                : m.onboarding_step5_coa_missing()}
            </div>
          </div>
        </div>
        <Badge variant="outline" class="text-[11px] font-mono">
          {m.onboarding_step5_coa_configured_badge()} · {accounts.length}
        </Badge>
      </div>
    </OnboardingSection>

    <!-- Fee Templates -->
    <OnboardingSection
      title={m.onboarding_step5_fees_title()}
      description={m.onboarding_step5_fees_desc()}
    >
      <div class="flex flex-col gap-4">
        <OnboardingPresetBar title={m.onboarding_step5_quick_fees()}>
          {#each PRESET_FEES as preset}
            <Button
              type="button"
              variant="outline"
              size="sm"
              class="h-7 text-xs gap-1"
              onclick={() => applyFeePreset(preset)}
            >
              {preset.nameAr}
              <span class="text-muted-foreground font-mono">({preset.amount})</span>
            </Button>
          {/each}
        </OnboardingPresetBar>

        <div class="grid gap-3 md:grid-cols-2">
          <div class="md:col-span-2">
            <BilingualNameFields
              arId="onboarding_fee_name_ar"
              enId="onboarding_fee_name_en"
              arLabel={m.onboarding_step5_fee_name_ar()}
              enLabel={m.onboarding_step5_fee_name_en()}
              bind:arValue={feeNameAr}
              bind:enValue={feeNameEn}
              arPlaceholder={m.onboarding_step5_fee_name_ar_placeholder()}
              enPlaceholder={m.onboarding_step5_fee_name_en_placeholder()}
              kind="label"
              requestSuggestion={suggestLocalTranslation}
              enRequired
              disabled={isSubmittingFee}
              loadingMessage={m.bilingual_entry_loading()}
              failureMessage={m.bilingual_entry_failure()}
            />
          </div>
          <div class="space-y-1.5">
            <Label class="text-xs">{m.onboarding_step5_fee_amount()}</Label>
            <Input
              type="number"
              bind:value={feeAmount}
              min={0}
              class="h-9 text-sm font-mono"
            />
          </div>
          <div class="space-y-1.5">
            <Label class="text-xs">{m.onboarding_step5_fee_frequency()}</Label>
            <Select type="single" bind:value={feeFrequency}>
              <SelectTrigger class="h-9 w-full text-sm">
                <span>
                  {feeFrequency === "annual"
                    ? m.common_ft_frequency_yearly()
                    : feeFrequency === "per_term"
                      ? m.common_ft_frequency_termly()
                      : feeFrequency === "monthly"
                        ? m.common_ft_frequency_monthly()
                        : m.common_ft_frequency_once()}
                </span>
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="annual">{m.common_ft_frequency_yearly()}</SelectItem>
                <SelectItem value="per_term">{m.common_ft_frequency_termly()}</SelectItem>
                <SelectItem value="monthly">{m.common_ft_frequency_monthly()}</SelectItem>
                <SelectItem value="once">{m.common_ft_frequency_once()}</SelectItem>
              </SelectContent>
            </Select>
          </div>
        </div>

        <div class="flex items-center justify-end">
          <Button
            type="button"
            size="sm"
            disabled={isSubmittingFee}
            onclick={handleCreateFeeTemplate}
            class="gap-1.5"
          >
            <Plus class="h-3.5 w-3.5" />
            {isSubmittingFee
              ? m.common_saving()
              : m.onboarding_step5_add_fee_btn()}
          </Button>
        </div>

        {#if feeTemplates.length > 0}
          <div class="divide-y divide-border/50 border-t border-border/50 pt-2">
            {#each feeTemplates as fee (fee.id)}
              <div class="flex items-center justify-between gap-3 py-2.5">
                <div class="flex items-center gap-2.5 min-w-0">
                  <Banknotes class="h-4 w-4 shrink-0 text-primary/70" />
                  <div class="min-w-0">
                    <div class="text-sm font-medium truncate">
                      {fee.name_ar || fee.name}
                    </div>
                    <div class="text-[11px] text-muted-foreground font-mono">
                      {fee.code} · {fee.frequency}
                    </div>
                  </div>
                </div>
                <div class="flex items-center gap-2 shrink-0">
                  <Badge variant="outline" class="font-mono text-xs">
                    {fee.default_amount} {fee.currency}
                  </Badge>
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon"
                    class="h-7 w-7 text-muted-foreground hover:text-destructive"
                    onclick={() => handleDeleteFeeTemplate(fee.id)}
                  >
                    <Trash class="h-3.5 w-3.5" />
                  </Button>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    </OnboardingSection>

    <!-- Discount Templates -->
    <OnboardingSection
      title={m.onboarding_step5_discounts_title()}
      description={m.onboarding_step5_discounts_desc()}
    >
      <div class="flex flex-col gap-4">
        <OnboardingPresetBar title={m.onboarding_step5_quick_discounts()}>
          {#each PRESET_DISCOUNTS as preset}
            <Button
              type="button"
              variant="outline"
              size="sm"
              class="h-7 text-xs"
              onclick={() => applyDiscountPreset(preset)}
            >
              {preset.nameAr}
            </Button>
          {/each}
        </OnboardingPresetBar>

        <div class="grid gap-3 md:grid-cols-2">
          <div class="md:col-span-2">
            <BilingualNameFields
              arId="onboarding_disc_name_ar"
              enId="onboarding_disc_name_en"
              arLabel={m.onboarding_step5_fee_name_ar()}
              enLabel={m.onboarding_step5_fee_name_en()}
              bind:arValue={discNameAr}
              bind:enValue={discNameEn}
              arPlaceholder={m.onboarding_step5_fee_name_ar_placeholder()}
              enPlaceholder="Sibling Discount"
              kind="label"
              requestSuggestion={suggestLocalTranslation}
              enRequired
              disabled={isSubmittingDiscount}
              loadingMessage={m.bilingual_entry_loading()}
              failureMessage={m.bilingual_entry_failure()}
            />
          </div>
          <div class="space-y-1.5">
            <Label class="text-xs">%</Label>
            <Select type="single" bind:value={discType}>
              <SelectTrigger class="h-9 w-full text-sm">
                <span>{discType === "percentage" ? "%" : "Fixed"}</span>
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="percentage">%</SelectItem>
                <SelectItem value="fixed">Fixed</SelectItem>
              </SelectContent>
            </Select>
          </div>
          <div class="space-y-1.5">
            <Label class="text-xs">{m.onboarding_step5_fee_amount()}</Label>
            <Input
              type="number"
              bind:value={discValue}
              min={0}
              class="h-9 text-sm font-mono"
            />
          </div>
        </div>

        <div class="flex items-center justify-end">
          <Button
            type="button"
            size="sm"
            disabled={isSubmittingDiscount}
            onclick={handleCreateDiscount}
            class="gap-1.5"
          >
            <Plus class="h-3.5 w-3.5" />
            {isSubmittingDiscount ? m.common_saving() : "+"}
          </Button>
        </div>

        {#if discountTemplates.length > 0}
          <div class="divide-y divide-border/50 border-t border-border/50 pt-2">
            {#each discountTemplates as disc (disc.id)}
              <div class="flex items-center justify-between gap-3 py-2.5">
                <div class="flex items-center gap-2.5 min-w-0">
                  <Tag class="h-4 w-4 shrink-0 text-primary/70" />
                  <div class="min-w-0">
                    <div class="text-sm font-medium truncate">
                      {disc.name_ar || disc.name}
                    </div>
                    <div class="text-[11px] text-muted-foreground font-mono">
                      {disc.code}
                    </div>
                  </div>
                </div>
                <div class="flex items-center gap-2 shrink-0">
                  <Badge variant="outline" class="font-mono text-xs">
                    {disc.discount_type === "percentage"
                      ? `${disc.value}%`
                      : `${disc.value}`}
                  </Badge>
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon"
                    class="h-7 w-7 text-muted-foreground hover:text-destructive"
                    onclick={() => handleDeleteDiscount(disc.id)}
                  >
                    <Trash class="h-3.5 w-3.5" />
                  </Button>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    </OnboardingSection>
  </div>
{/if}
