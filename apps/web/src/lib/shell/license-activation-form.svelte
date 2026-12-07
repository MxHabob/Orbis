<!--
@component LicenseActivationForm
Unified system activation & trial form shared across ActivationDialog and Bootstrap StepReview.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { Button, LoadingIndicator, toast } from "@orbis/ui";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { confirmStore, licenseStore } from "$lib/stores";
import { Check } from "@orbis/icons";
import { MULVERSE_URLS } from "@orbis/utils";
import {
  formatLicensePlan,
  normalizeLicenseProductKey,
} from "$lib/utils/license";

let {
  showPlanSummary = false,
  showPricingLink = true,
  showDeactivate = false,
  onCancel,
  onSuccess,
}: {
  showPlanSummary?: boolean;
  showPricingLink?: boolean;
  showDeactivate?: boolean;
  onCancel?: () => void;
  onSuccess?: (action: "activate" | "trial" | "deactivate") => void;
} = $props();

let productKey = $state("");
let localError = $state<string | null>(null);
let pendingAction = $state<"activate" | "trial" | "deactivate" | null>(null);
let activationSuccess = $state(false);

const isBusy = $derived(pendingAction !== null || licenseStore.isLoading);
const displayedError = $derived(localError ?? licenseStore.error);

const canStartTrial = $derived(
  (!licenseStore.hasLoaded ||
    licenseStore.state === "unavailable" ||
    (licenseStore.state === "pending" &&
      licenseStore.plan?.toUpperCase() === "TRIAL" &&
      !licenseStore.licenseState?.organization_id)) &&
    !licenseStore.isActive,
);

const planDisplay = $derived(
  formatLicensePlan(licenseStore.planName) ??
    formatLicensePlan(licenseStore.plan) ??
    formatLicensePlan(licenseStore.edition) ??
    m.settings_entitlement_plan_unavailable(),
);

export function reset() {
  productKey = "";
  localError = null;
  pendingAction = null;
  activationSuccess = false;
  licenseStore.clearError();
}

function handleKeyInput() {
  if (localError) localError = null;
  if (licenseStore.error) licenseStore.clearError();
}

async function handleActivate(event?: SubmitEvent) {
  event?.preventDefault();
  if (isBusy) return;

  const normalizedKey = normalizeLicenseProductKey(productKey);
  if (!normalizedKey) {
    localError = m.license_invalid_key_format();
    return;
  }

  localError = null;
  activationSuccess = false;
  pendingAction = "activate";
  try {
    const result = await licenseStore.activateKey(normalizedKey);
    if (result) {
      activationSuccess = true;
      productKey = "";
      toast.success(m.license_activation_success());
      onSuccess?.("activate");
    }
  } finally {
    pendingAction = null;
  }
}

async function handleStartTrial() {
  if (isBusy) return;
  localError = null;
  activationSuccess = false;
  pendingAction = "trial";
  try {
    const result = await licenseStore.startTrial();
    if (result) {
      toast.success(m.license_trial_started());
      onSuccess?.("trial");
    }
  } finally {
    pendingAction = null;
  }
}

async function handleDeactivate() {
  if (isBusy) return;
  const confirmed = await confirmStore.prompt({
    title: m.license_deactivate_title(),
    description: m.license_change_deactivate_confirm(),
    confirmText: m.license_deactivate_btn(),
    variant: "destructive",
  });
  if (!confirmed) return;

  localError = null;
  pendingAction = "deactivate";
  try {
    const result = await licenseStore.deactivate();
    if (result) {
      productKey = "";
      activationSuccess = false;
      toast.info(m.license_deactivated());
      onSuccess?.("deactivate");
    } else if (licenseStore.error) {
      toast.error(licenseStore.error);
    }
  } finally {
    pendingAction = null;
  }
}
</script>

<form class="flex flex-col gap-4" onsubmit={handleActivate}>
  {#if showPlanSummary && licenseStore.isActive}
    <div class="flex flex-col gap-3 rounded-lg border border-emerald-500/25 bg-emerald-500/5 p-4">
      <div class="flex items-center gap-2 text-sm font-semibold text-emerald-700 dark:text-emerald-400">
        <Check size={16} />
        <span>{m.license_active_title()}</span>
      </div>
      <dl class="grid gap-2 text-sm">
        <div class="flex items-center justify-between gap-4">
          <dt class="text-muted-foreground">{m.license_plan_label()}</dt>
          <dd class="text-end font-medium text-foreground">{planDisplay}</dd>
        </div>
        <div class="flex items-center justify-between gap-4">
          <dt class="text-muted-foreground">{m.license_status_title()}</dt>
          <dd class="font-medium text-foreground">
            {licenseStore.state === "offline_grace"
              ? m.license_status_offline_grace()
              : licenseStore.state === "expiring"
                ? m.license_status_expiring()
                : m.license_status_active()}
          </dd>
        </div>
      </dl>
      <p class="text-xs leading-relaxed text-muted-foreground">
        {m.license_active_change_plan_hint()}
      </p>
    </div>
  {/if}

  <div class="flex flex-col gap-2">
    <Label for="orbis-license-product-key" class="text-[11px] font-semibold">
      {m.license_key_label()}
    </Label>
    <Input
      id="orbis-license-product-key"
      type="text"
      bind:value={productKey}
      oninput={handleKeyInput}
      placeholder={m.license_key_placeholder()}
      disabled={isBusy || activationSuccess}
      class="h-11 text-center font-mono text-[14px] tracking-[0.08em] uppercase"
      dir="ltr"
      autocapitalize="characters"
      autocorrect="off"
      autocomplete="off"
      spellcheck={false}
    />
  </div>

  {#if displayedError}
    <div
      class="flex items-start gap-2 rounded-md border border-destructive/20 bg-destructive/10 p-3"
      role="alert"
    >
      <span class="text-[11px] leading-relaxed text-destructive">{displayedError}</span>
    </div>
  {/if}

  {#if activationSuccess || (licenseStore.isOperational && !showPlanSummary)}
    <div
      class="flex items-center gap-2 rounded-md border border-emerald-500/20 bg-emerald-500/10 p-3"
      role="status"
    >
      <Check size={14} class="shrink-0 text-emerald-600 dark:text-emerald-400" />
      <span class="text-[11px] font-medium text-emerald-700 dark:text-emerald-300">
        {m.license_activation_success()}
      </span>
    </div>
  {/if}

  <div class="flex flex-wrap items-center justify-between gap-3 pt-1">
    {#if showPricingLink}
      <a
        href={MULVERSE_URLS.orbisPricing}
        target="_blank"
        rel="noopener noreferrer"
        class="text-[11px] font-medium text-primary hover:underline"
      >
        {m.license_billing_view_plans()}
      </a>
    {:else}
      <div></div>
    {/if}

    <div class="flex flex-wrap items-center justify-end gap-2">
      {#if showDeactivate && licenseStore.isActive}
        <Button
          type="button"
          variant="destructive"
          onclick={handleDeactivate}
          disabled={isBusy}
          class="text-[11px]"
        >
          {#if pendingAction === "deactivate"}
            <LoadingIndicator size="sm" class="me-1.5" />
            {m.license_deactivating()}
          {:else}
            {m.license_deactivate_btn()}
          {/if}
        </Button>
      {:else if canStartTrial}
        <Button
          type="button"
          variant="outline"
          onclick={handleStartTrial}
          disabled={isBusy || activationSuccess}
          class="text-[11px]"
        >
          {#if pendingAction === "trial"}
            <LoadingIndicator size="sm" class="me-1.5" />
            {m.common_saving()}
          {:else}
            {m.license_start_trial_btn()}
          {/if}
        </Button>
      {/if}

      {#if onCancel}
        <Button
          type="button"
          variant="outline"
          onclick={onCancel}
          disabled={isBusy}
          class="text-[11px]"
        >
          {m.common_btn_cancel()}
        </Button>
      {/if}

      <Button
        type="submit"
        disabled={isBusy || !productKey.trim() || activationSuccess}
        class="min-w-[7rem] text-[11px]"
      >
        {#if pendingAction === "activate"}
          <LoadingIndicator size="sm" class="me-1.5" />
          {m.license_activating()}
        {:else}
          {m.license_activate_btn()}
        {/if}
      </Button>
    </div>
  </div>
</form>
