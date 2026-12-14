<!--
  [orgId] Grid — wraps all authenticated pages with the Chrome Shell.
  This is the equivalent of GitButler's [projectId]/+layout.svelte.
-->
<script lang="ts">
import AppChrome from "$lib/shell/app-chrome.svelte";
import { periodOverrides } from "$lib/shared/utils/period-override.svelte";
import {
  authStore,
  systemStore,
  licenseStore,
  entitlementsStore,
  uiStore,
  academicContext,
} from "$lib/stores";
import { afterNavigate, goto, replaceState } from "$app/navigation";
import { page } from "$app/state";
import { onMount } from "svelte";
import type { Snippet } from "svelte";
import type { LayoutData } from "./$types";
import { api } from "$lib/api";
import { localizeHref } from "$lib/paraglide/runtime";
import { localeState } from "$lib/core/i18n";
import { LoadingIndicator, toast } from "@orbis/ui";
import * as m from "$lib/paraglide/messages";
import LicenseFeatureGate from "$lib/shell/license-feature-gate.svelte";
import SessionWarningBanner from "$lib/shell/session-warning-banner.svelte";
import ReauthModal from "$lib/features/auth/components/reauth-modal.svelte";
import { sessionManager } from "$lib/stores";
import {
  isStandaloneWindow,
  STANDALONE_WINDOW_PARAM,
} from "$lib/shell/window-mode";

let { data, children }: { data: LayoutData; children: Snippet } = $props();
let authReady = $state(false);
let licenseReady = $state(false);

const isOnboarding = $derived(
  page.route.id?.startsWith("/(app)/[orgId]/onboarding/") ||
    page.route.id === "/(app)/[orgId]/onboarding",
);
const standaloneWindow = isStandaloneWindow(page.url);

afterNavigate(({ from, to }) => {
  if (from?.url?.pathname !== to?.url?.pathname) periodOverrides.dismiss();
  if (!standaloneWindow || !to?.url || isStandaloneWindow(to.url)) return;

  const url = new URL(to.url);
  url.searchParams.set(STANDALONE_WINDOW_PARAM, "1");
  replaceState(`${url.pathname}${url.search}${url.hash}`, page.state);
});

onMount(() => {
  sessionManager.reauthHostMounted = true;
  const initialize = async () => {
    const hasOrg = await api.systemHasOrganization().catch(() => true);
    if (!hasOrg) {
      await authStore.logout(false, true).catch(() => {});
      await goto(localizeHref("/bootstrap"), { replaceState: true });
      return;
    }

    await authStore.restore();

    if (!authStore.isAuthenticated) {
      await goto(localizeHref("/login"), { replaceState: true });
      return;
    }

    await Promise.all([
      systemStore.orgReadiness ?? systemStore.loadReadiness(),
      licenseStore.loadState(),
      entitlementsStore.load().catch(() => {}),
      academicContext.resolveContext(data.orgId),
    ]);
    licenseReady = true;
    authReady = true;
    if (authStore.mfaEnrollmentRequired) {
      toast.warning(m.auth_mfa_admin_enrollment_warning());
    }
  };

  void initialize();
});

$effect(() => {
  if (data.orgId && data.orgId !== academicContext.orgId && authReady) {
    void academicContext.resolveContext(data.orgId);
  }
});
</script>

{#if authReady}
  {#key localeState.revision}
    {#if isOnboarding}
      <LicenseFeatureGate requireOperational {licenseReady}>
        {@render children()}
      </LicenseFeatureGate>
      {#if uiStore.showActivationDialog}
        {#await import("$lib/shell/activation-dialog.svelte") then { default: ActivationDialog }}
          <ActivationDialog bind:open={uiStore.showActivationDialog} />
        {/await}
      {/if}
    {:else}
      <AppChrome
        orgId={data.orgId}
        {licenseReady}
        standalone={standaloneWindow}
      >
        {@render children()}
      </AppChrome>
      {#if periodOverrides.request}
        {#await import("$lib/shared/components/override-request-dialog.svelte") then { default: OverrideRequestDialog }}
          <OverrideRequestDialog orgId={data.orgId} />
        {/await}
      {/if}
    {/if}
  {/key}
  {#if authStore.isAuthenticated || sessionManager.reauthRequired || sessionManager.warningVisible}
    <SessionWarningBanner />
    <ReauthModal />
  {/if}
{:else}
  <div class="flex h-full w-full items-center justify-center bg-background">
    <div class="flex items-center gap-3 text-sm text-muted-foreground">
      <LoadingIndicator size="lg" label="Loading workspace" />
    </div>
  </div>
{/if}
