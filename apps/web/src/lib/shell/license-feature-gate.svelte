<script lang="ts">
import { goto } from "$app/navigation";
import * as m from "$lib/paraglide/messages";
import { localizeHref } from "$lib/paraglide/runtime";
import { effectiveContext, licenseStore, uiStore } from "$lib/stores";
import { Button, toast } from "@orbis/ui";
import { MULVERSE_URLS } from "@orbis/utils";
import type { Snippet } from "svelte";
import type { EntitlementKey } from "$lib/api/types";

let {
  feature = null,
  requireOperational = false,
  licenseReady,
  orgId = null,
  blockOrganizationMismatch = true,
  className = "",
  children,
}: {
  feature?: EntitlementKey | null;
  requireOperational?: boolean;
  licenseReady: boolean;
  orgId?: string | null;
  blockOrganizationMismatch?: boolean;
  className?: string;
  children: Snippet;
} = $props();

let isStartingTrial = $state(false);
let isRefreshingLicense = $state(false);
let isDeactivating = $state(false);
let confirmingDeactivate = $state(false);
const organizationMismatch = $derived(
  Boolean(
    orgId &&
      licenseStore.organizationId &&
      licenseStore.organizationId.toLowerCase() !== orgId.toLowerCase(),
  ),
);
const isTrialAwaitingOrganization = $derived(
  licenseStore.state === "pending" &&
    licenseStore.plan?.toUpperCase() === "TRIAL" &&
    !licenseStore.licenseState?.organization_id,
);
const isExpiredOrRestrictedState = $derived(
  licenseStore.hasLoaded &&
    (licenseStore.state === "expired" ||
      licenseStore.state === "suspended" ||
      licenseStore.state === "revoked" ||
      licenseStore.state === "invalid"),
);
const locked = $derived(
  licenseReady &&
    ((blockOrganizationMismatch && organizationMismatch) ||
      (requireOperational && !licenseStore.isOperational) ||
      (feature !== null && !licenseStore.isFeatureEnabled(feature))),
);
const canRenderChildren = $derived(
  !locked &&
    (!requireOperational || (licenseReady && licenseStore.isOperational)) &&
    (feature === null || licenseReady),
);
const canManageLicense = $derived(
  effectiveContext.hasPermission("organization:write"),
);
const canStartTrial = $derived(
  canManageLicense &&
    licenseStore.hasLoaded &&
    !organizationMismatch &&
    (licenseStore.state === "unavailable" || isTrialAwaitingOrganization) &&
    (feature === null || licenseStore.trialFeatures.includes(feature)),
);

async function retryLicenseState() {
  await licenseStore.loadState();
}

async function refreshLicenseState() {
  isRefreshingLicense = true;
  try {
    const refreshed = await licenseStore.refresh();
    if (!refreshed && licenseStore.error) {
      toast.error(licenseStore.error);
    }
  } finally {
    isRefreshingLicense = false;
  }
}

async function startTrial() {
  isStartingTrial = true;
  try {
    const trial = await licenseStore.startTrial();
    if (trial) {
      toast.success(m.license_trial_started());
    } else if (licenseStore.error) {
      toast.error(licenseStore.error);
    }
  } finally {
    isStartingTrial = false;
  }
}

function openLicenseAction() {
  if (
    licenseStore.isOperational &&
    !requireOperational &&
    !organizationMismatch
  ) {
    uiStore.setUpgradeDialog(true);
    return;
  }
  uiStore.setActivationDialog(true);
}

async function handleDeactivateLicense() {
  if (isDeactivating) return;
  isDeactivating = true;
  try {
    const result = await licenseStore.deactivate();
    if (result || !licenseStore.error) {
      confirmingDeactivate = false;
      toast.success(m.license_deactivated_success());
    } else if (licenseStore.error) {
      toast.error(licenseStore.error);
    }
  } finally {
    isDeactivating = false;
  }
}

function openConnectionSetup() {
  void goto(localizeHref("/connection"));
}
</script>

<div
  class="relative h-full min-h-0 min-w-0 overflow-hidden {className || 'flex-1'}"
>
  {#if canRenderChildren}
    <div
      class="h-full min-h-0 min-w-0 {locked ? 'pointer-events-none select-none blur-sm' : ''}"
      aria-hidden={locked}
      inert={locked}
    >
      {@render children()}
    </div>
  {/if}

  {#if locked}
    <div
      class="absolute inset-0 z-40 flex items-center justify-center overflow-auto bg-background/75 p-6 backdrop-blur-sm"
      role="status"
    >
      <div class="flex max-w-md flex-col items-center gap-3 rounded-xl border border-border bg-card/95 p-6 text-center shadow-xl">
        <h2 class="text-base font-semibold text-foreground">
          {#if organizationMismatch}
            {m.license_wrong_organization_context_title()}
          {:else if isTrialAwaitingOrganization}
            {m.license_trial_waiting_title()}
          {:else if licenseStore.state === "expired"}
            {m.license_status_expired()}
          {:else if licenseStore.state === "suspended"}
            {m.license_status_suspended()}
          {:else if licenseStore.state === "revoked"}
            {m.license_status_revoked()}
          {:else if requireOperational}
            {m.license_setup_step_title()}
          {:else}
            {m.license_gate_title()}
          {/if}
        </h2>
        <p class="text-sm text-muted-foreground">
          {#if organizationMismatch}
            {m.license_wrong_organization_context_description()}
          {:else if !licenseStore.hasLoaded && licenseStore.error}
            {licenseStore.error}
          {:else if isTrialAwaitingOrganization}
            {m.license_trial_waiting_description()}
          {:else if licenseStore.state === "expired"}
            {m.license_banner_expired()}
          {:else if licenseStore.state === "suspended" || licenseStore.state === "revoked"}
            {m.license_banner_suspended()}
          {:else if requireOperational}
            {m.license_setup_step_description()}
          {:else}
            {m.license_gate_description()}
          {/if}
        </p>
        {#if !licenseStore.hasLoaded && licenseStore.error}
          <Button
            onclick={retryLicenseState}
            variant="outline"
            disabled={licenseStore.isLoading}
          >
            {licenseStore.isLoading ? m.common_saving() : m.common_retry()}
          </Button>
        {/if}
        <div class="flex flex-wrap items-center justify-center gap-2 pt-1">
          {#if !canManageLicense}
            <p class="text-xs text-muted-foreground">
              {m.license_admin_required_hint()}
            </p>
          {:else if organizationMismatch}
            {#if confirmingDeactivate}
              <div class="flex w-full flex-col items-center gap-3 rounded-lg border border-destructive/30 bg-destructive/5 p-3">
                <p class="text-xs text-muted-foreground">
                  {m.license_deactivate_confirm_hint()}
                </p>
                <div class="flex flex-wrap items-center justify-center gap-2">
                  <Button
                    onclick={handleDeactivateLicense}
                    variant="destructive"
                    size="sm"
                    disabled={isDeactivating}
                  >
                    {isDeactivating ? m.license_deactivating() : m.license_deactivate_confirm()}
                  </Button>
                  <Button
                    onclick={() => (confirmingDeactivate = false)}
                    variant="outline"
                    size="sm"
                    disabled={isDeactivating}
                  >
                    {m.common_action_cancel()}
                  </Button>
                </div>
              </div>
            {:else}
              <Button
                onclick={openLicenseAction}
                variant="default"
                disabled={isDeactivating}
              >
                {m.license_activate_btn()}
              </Button>
              <Button
                onclick={() => (confirmingDeactivate = true)}
                variant="outline"
                disabled={isDeactivating}
              >
                {m.license_deactivate_btn()}
              </Button>
              <Button
                onclick={openConnectionSetup}
                variant="ghost"
                disabled={isDeactivating}
              >
                {m.license_change_server_btn()}
              </Button>
            {/if}
          {:else}
            <Button
              onclick={openLicenseAction}
              variant={canStartTrial ? "outline" : "default"}
              disabled={isStartingTrial || isRefreshingLicense}
            >
              {#if requireOperational || !licenseStore.isOperational}
                {requireOperational
                  ? m.license_setup_activate_product()
                  : m.license_activate_btn()}
              {:else}
                {m.common_upgrade_btn_now()}
              {/if}
            </Button>
            {#if canStartTrial}
              <Button onclick={startTrial} disabled={isStartingTrial || isRefreshingLicense}>
                {#if isStartingTrial}
                  {m.common_saving()}
                {:else}
                  {m.license_start_trial_btn()}
                {/if}
              </Button>
            {/if}
            {#if isExpiredOrRestrictedState}
              <Button
                onclick={refreshLicenseState}
                variant="outline"
                disabled={isRefreshingLicense || isStartingTrial}
              >
                {isRefreshingLicense ? m.license_refreshing() : m.license_refresh_btn()}
              </Button>
            {/if}
          {/if}
        </div>
        {#if !organizationMismatch && canManageLicense}
          <a
            href={MULVERSE_URLS.orbisPricing}
            target="_blank"
            rel="noopener noreferrer"
            class="text-xs font-medium text-primary hover:underline"
          >
            {m.license_billing_view_plans()}
          </a>
        {/if}
      </div>
    </div>
  {/if}
</div>
