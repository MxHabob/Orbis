<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { licenseStore, uiStore } from "$lib/stores";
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
  !requireOperational || (licenseReady && licenseStore.isOperational),
);
const canStartTrial = $derived(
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
  if (organizationMismatch) return;
  if (licenseStore.isOperational && !requireOperational) {
    uiStore.setUpgradeDialog(true);
    return;
  }
  uiStore.setActivationDialog(true);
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
          {#if !organizationMismatch}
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
          {/if}
          {#if !organizationMismatch && canStartTrial}
            <Button onclick={startTrial} disabled={isStartingTrial || isRefreshingLicense}>
              {#if isStartingTrial}
                {m.common_saving()}
              {:else}
                {m.license_start_trial_btn()}
              {/if}
            </Button>
          {/if}
          {#if !organizationMismatch && isExpiredOrRestrictedState}
            <Button
              onclick={refreshLicenseState}
              variant="outline"
              disabled={isRefreshingLicense || isStartingTrial}
            >
              {isRefreshingLicense ? m.license_refreshing() : m.license_refresh_btn()}
            </Button>
          {/if}
        </div>
        <a
          href={MULVERSE_URLS.orbisPricing}
          target="_blank"
          rel="noopener noreferrer"
          class="text-xs font-medium text-primary hover:underline"
        >
          {m.license_billing_view_plans()}
        </a>
      </div>
    </div>
  {/if}
</div>
