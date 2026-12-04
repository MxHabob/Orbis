<!--
@component ActivationDialog
Product key activation dialog. Can be opened from:
- Upgrade dialog
- Settings → License & Billing
- License expired banner
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@orbis/ui/dialog";
import { Button, LoadingIndicator } from "@orbis/ui";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { toast } from "@orbis/ui";
import { confirmStore, licenseStore } from "$lib/stores";
import { Check } from "@orbis/icons";
import { MULVERSE_URLS } from "@orbis/utils";
import {
  formatLicensePlan,
  normalizeLicenseProductKey,
} from "$lib/utils/license";

let { open = $bindable(false) }: { open: boolean } = $props();

let productKey = $state("");
let isActivating = $state(false);
let isStartingTrial = $state(false);
let isDeactivating = $state(false);
let activationError = $state<string | null>(null);
let activationSuccess = $state(false);
const isSubmittingKey = $derived(isActivating || isStartingTrial);
const canStartTrialInDialog = $derived(
  licenseStore.hasLoaded &&
    (licenseStore.state === "unavailable" ||
      (licenseStore.state === "pending" &&
        licenseStore.plan?.toUpperCase() === "TRIAL" &&
        !licenseStore.licenseState?.organization_id)),
);
const planDisplay = $derived(
  formatLicensePlan(licenseStore.planName) ??
    formatLicensePlan(licenseStore.plan) ??
    formatLicensePlan(licenseStore.edition) ??
    m.settings_entitlement_plan_unavailable(),
);

function showActivationSuccess() {
  activationSuccess = true;
  toast.success(m.license_activation_success());
  setTimeout(() => {
    open = false;
    activationSuccess = false;
    productKey = "";
  }, 1500);
}

async function handleActivate() {
  const normalizedKey = normalizeLicenseProductKey(productKey);
  if (!normalizedKey) {
    activationError = m.license_invalid_key_format();
    return;
  }
  isActivating = true;
  activationError = null;
  activationSuccess = false;

  try {
    const result = await licenseStore.activateKey(normalizedKey);
    if (result) {
      showActivationSuccess();
    } else {
      activationError = licenseStore.error ?? m.license_activation_failed();
    }
  } finally {
    isActivating = false;
  }
}

async function handleStartTrial() {
  isStartingTrial = true;
  activationError = null;
  try {
    const result = await licenseStore.startTrial();
    if (result) {
      toast.success(m.license_trial_started());
      open = false;
    } else if (licenseStore.error) {
      activationError = licenseStore.error;
    }
  } finally {
    isStartingTrial = false;
  }
}

async function handleDeactivate() {
  const confirmed = await confirmStore.prompt({
    title: m.license_deactivate_title(),
    description: m.license_change_deactivate_confirm(),
    confirmText: m.license_deactivate_btn(),
    variant: "destructive",
  });
  if (!confirmed) return;

  isDeactivating = true;
  try {
    const result = await licenseStore.deactivate();
    if (result) {
      activationError = null;
      productKey = "";
      toast.info(m.license_deactivated());
    } else if (licenseStore.error) {
      toast.error(licenseStore.error);
    }
  } finally {
    isDeactivating = false;
  }
}

function handleClose() {
  open = false;
  activationError = null;
  activationSuccess = false;
  productKey = "";
}
</script>

<Dialog bind:open onOpenChange={(v) => { if (!v) handleClose(); }}>
  <DialogContent
    showCloseButton={true}
    class="sm:max-w-[30rem] w-full"
  >
    <DialogHeader>
        <DialogTitle>
          {licenseStore.isActive ? m.license_active_title() : m.license_activation_title()}
        </DialogTitle>
        <DialogDescription>
          {licenseStore.isActive ? m.license_active_description() : m.license_activation_desc()}
        </DialogDescription>
      </DialogHeader>

      <div class="flex flex-col gap-5 pt-2">
        {#if licenseStore.isActive}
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
          <Label for="product_key" class="text-[11px] font-semibold">
            {m.license_key_label()}
          </Label>
          <Input
            id="product_key"
            type="text"
            bind:value={productKey}
            placeholder={m.license_key_placeholder()}
            disabled={isSubmittingKey || activationSuccess}
            class="h-11 text-center font-mono text-[14px] tracking-[0.08em] uppercase"
            dir="ltr"
            autocapitalize="characters"
            autocorrect="off"
            autocomplete="off"
            spellcheck={false}
          />
        </div>

      <!-- Error Message -->
      {#if activationError}
        <div class="flex items-start gap-2 rounded-md bg-destructive/10 border border-destructive/20 p-3">
          <span class="text-[11px] text-destructive leading-relaxed">{activationError}</span>
        </div>
      {/if}

      <!-- Success Message -->
      {#if activationSuccess}
        <div class="flex items-center gap-2 rounded-md bg-emerald-500/10 border border-emerald-500/20 p-3">
          <Check size={14} class="text-emerald-600 dark:text-emerald-400 shrink-0" />
          <span class="text-[11px] text-emerald-700 dark:text-emerald-300 font-medium">
            {m.license_activation_success()}
          </span>
        </div>
      {/if}

      <!-- Actions -->
      <div class="flex flex-wrap items-center justify-between gap-3 pt-1">
        <a
          href={MULVERSE_URLS.orbisPricing}
          target="_blank"
          rel="noopener noreferrer"
          class="text-[11px] font-medium text-primary hover:underline"
        >
          {m.license_billing_view_plans()}
        </a>
        <div class="flex flex-wrap items-center justify-end gap-2">
          {#if licenseStore.isActive}
            <Button
              variant="destructive"
              onclick={handleDeactivate}
              disabled={isDeactivating || isSubmittingKey}
              class="text-[11px]"
            >
              {#if isDeactivating}
                <LoadingIndicator size="sm" class="me-1.5" />
                {m.license_deactivating()}
              {:else}
                {m.license_deactivate_btn()}
              {/if}
            </Button>
            <Button variant="outline" onclick={handleClose} disabled={isDeactivating || isSubmittingKey} class="text-[11px]">
              {m.common_btn_cancel()}
            </Button>
          {:else}
            {#if canStartTrialInDialog}
              <Button
                variant="outline"
                onclick={handleStartTrial}
                disabled={isSubmittingKey || activationSuccess}
                class="text-[11px]"
              >
                {#if isStartingTrial}
                  <LoadingIndicator size="sm" class="me-1.5" />
                  {m.common_saving()}
                {:else}
                  {m.license_start_trial_btn()}
                {/if}
              </Button>
            {/if}
            <Button
              variant="outline"
              onclick={handleClose}
              disabled={isSubmittingKey}
              class="text-[11px]"
            >
              {m.common_btn_cancel()}
            </Button>
          {/if}
          {#if !licenseStore.isActive}
            <Button
              onclick={handleActivate}
              disabled={isSubmittingKey || !productKey.trim() || activationSuccess}
              class="text-[11px] min-w-[7rem]"
            >
              {#if isActivating}
                <LoadingIndicator size="sm" class="me-1.5" />
                {m.license_activating()}
              {:else}
                {m.license_activate_btn()}
              {/if}
            </Button>
          {/if}
        </div>
      </div>
    </div>
  </DialogContent>
</Dialog>
