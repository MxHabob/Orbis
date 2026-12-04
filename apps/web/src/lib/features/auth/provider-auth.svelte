<!--
  @component ProviderAuth
  Handles OAuth login & account linking callback flows for third-party providers.
-->
<script lang="ts">
import { LoadingIndicator } from "@orbis/ui";
import * as m from "$lib/paraglide/messages";
import { onMount } from "svelte";
import { page } from "$app/state";
import { goto } from "$app/navigation";
import { api } from "$lib/api";
import { authStore } from "$lib/stores";
import { toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Card } from "@orbis/ui/card";
import { CheckCircle, InfoCircle, Refresh } from "@orbis/icons";
import { localizeHref } from "$lib/paraglide/runtime";

import { isDesktopApp } from "$lib/api/runtime";
import BackgroundPattern from "$lib/features/auth/components/background-pattern.svelte";
import MfaChallengeModal from "$lib/features/auth/components/mfa-challenge-modal.svelte";

let { provider }: { provider?: string } = $props();

type AuthStatus =
  | "idle"
  | "authenticating"
  | "linking"
  | "mfa_challenge"
  | "success"
  | "error";

let status = $state<AuthStatus>("authenticating");
let errorMessage = $state<string>("");
let isLinking = $state(false);
let showMfaChallenge = $state(false);
let mfaToken = $state("");

const providerParam = $derived(
  provider?.toLowerCase() || page.params.provider?.toLowerCase() || "google",
);

const providerConfig = $derived.by(() => {
  switch (providerParam) {
    case "google":
      return {
        name: "Google",
        brandColor: "#4285F4",
      };
    case "microsoft":
      return {
        name: "Microsoft",
        brandColor: "#00A4EF",
      };
    case "oidc":
      return {
        name: "OpenID Connect (SSO)",
        brandColor: "#6366f1",
      };
    case "github":
      return {
        name: "GitHub",
        brandColor: "#24292e",
      };
    case "apple":
      return {
        name: "Apple",
        brandColor: "#000000",
      };
    default:
      return {
        name: providerParam.charAt(0).toUpperCase() + providerParam.slice(1),
        brandColor: "#6366f1",
      };
  }
});

const PKCE_STORAGE_KEY = "orbis_oauth_pkce";

interface StoredPkceState {
  state: string;
  verifier: string;
  provider: string;
  mode: "link" | "login";
  redirectUri: string;
  orgId?: string;
}

function toBase64Url(bytes: Uint8Array): string {
  let binary = "";
  for (let i = 0; i < bytes.length; i++) {
    binary += String.fromCharCode(bytes[i]);
  }
  return btoa(binary)
    .replace(/\+/g, "-")
    .replace(/\//g, "_")
    .replace(/=+$/, "");
}

function generateRandomToken(byteLength = 32): string {
  const bytes = new Uint8Array(byteLength);
  crypto.getRandomValues(bytes);
  return toBase64Url(bytes);
}

async function computePkceChallenge(
  verifier: string,
): Promise<string | undefined> {
  if (typeof crypto === "undefined" || !crypto.subtle) return undefined;
  const encoded = new TextEncoder().encode(verifier);
  const digest = await crypto.subtle.digest("SHA-256", encoded);
  return toBase64Url(new Uint8Array(digest));
}

function readStoredPkce(): StoredPkceState | null {
  if (typeof sessionStorage === "undefined") return null;
  try {
    const raw = sessionStorage.getItem(PKCE_STORAGE_KEY);
    if (!raw) return null;
    return JSON.parse(raw) as StoredPkceState;
  } catch {
    return null;
  }
}

function clearStoredPkce() {
  if (typeof sessionStorage !== "undefined") {
    sessionStorage.removeItem(PKCE_STORAGE_KEY);
  }
}

async function completeProviderLogin(res: any) {
  if (res?.mfa_required && res?.mfa_token) {
    mfaToken = res.mfa_token;
    showMfaChallenge = true;
    status = "mfa_challenge";
    return;
  }
  if (!res?.token || !res?.user) {
    throw new Error(m.auth_ui_invalid_login_response());
  }

  await authStore.setSession(res);
  status = "success";
  toast.success(
    m.auth_provider_login_success({ provider: providerConfig.name }),
  );
  setTimeout(() => {
    if (window.opener) {
      window.close();
    } else {
      goto(localizeHref(`/${res.user.org_id}`), { replaceState: true });
    }
  }, 1000);
}

function parseHashParams(hash: string): Record<string, string> {
  const cleanHash = hash.startsWith("#") ? hash.slice(1) : hash;
  const params: Record<string, string> = {};
  if (!cleanHash) return params;
  for (const pair of cleanHash.split("&")) {
    const [key, value] = pair.split("=");
    if (key && value) {
      params[decodeURIComponent(key)] = decodeURIComponent(value);
    }
  }
  return params;
}

function navigateAfterLink() {
  setTimeout(() => {
    if (window.opener) {
      window.close();
    } else {
      const orgId = authStore.orgId;
      const targetUrl = orgId ? `/${orgId}/account/security` : "/";
      goto(localizeHref(targetUrl), { replaceState: true });
    }
  }, 1200);
}

async function processAuth() {
  status = "authenticating";
  errorMessage = "";

  const urlParams = page.url.searchParams;
  const hashParams =
    typeof window !== "undefined" ? parseHashParams(window.location.hash) : {};

  // Check for error parameters returned by the external IdP
  const errorParam = urlParams.get("error") || hashParams.error;
  const errorDesc =
    urlParams.get("error_description") || hashParams.error_description;
  if (errorParam) {
    clearStoredPkce();
    status = "error";
    errorMessage = errorDesc || errorParam || m.auth_provider_failed();
    return;
  }

  const idToken =
    urlParams.get("id_token") || hashParams.id_token || urlParams.get("token");
  const code = urlParams.get("code");
  const returnedState = urlParams.get("state");
  const mode = urlParams.get("mode") || urlParams.get("action");

  await authStore.restore();
  const storedPkce = readStoredPkce();
  const effectiveMode =
    mode ||
    (returnedState && storedPkce?.state === returnedState
      ? storedPkce.mode
      : null);
  isLinking =
    effectiveMode === "link" ||
    (authStore.isAuthenticated && effectiveMode !== "login");

  if (idToken) {
    try {
      if (isLinking) {
        status = "linking";
        await api.linkIdentity(providerParam, { id_token: idToken });
        status = "success";
        toast.success(
          m.auth_provider_linking_success({ provider: providerConfig.name }),
        );
        navigateAfterLink();
      } else {
        status = "authenticating";
        const res = await api.loginWithIdentity(providerParam, {
          id_token: idToken,
          org_id: urlParams.get("org_id") || undefined,
          client_platform: isDesktopApp ? "desktop" : "web",
          stay_signed_in: true,
        });
        await completeProviderLogin(res);
      }
    } catch (err: any) {
      status = "error";
      errorMessage = err?.message || m.auth_provider_failed();
      toast.error(errorMessage);
    }
    return;
  }

  if (code) {
    status = isLinking ? "linking" : "authenticating";
    try {
      if (
        !storedPkce ||
        storedPkce.provider !== providerParam ||
        !returnedState ||
        storedPkce.state !== returnedState
      ) {
        throw new Error(m.auth_ui_oauth_state_mismatch());
      }
      const redirectUri = storedPkce.redirectUri;
      const codeVerifier = storedPkce.verifier;
      clearStoredPkce();

      if (isLinking) {
        await api.linkIdentity(providerParam, {
          code,
          redirect_uri: redirectUri,
          code_verifier: codeVerifier,
        });
        status = "success";
        toast.success(
          m.auth_provider_linking_success({ provider: providerConfig.name }),
        );
        navigateAfterLink();
      } else {
        const res = await api.callbackIdentity(providerParam, {
          code,
          redirect_uri: redirectUri,
          code_verifier: codeVerifier,
          org_id: storedPkce.orgId,
          client_platform: isDesktopApp ? "desktop" : "web",
          stay_signed_in: true,
        });
        await completeProviderLogin(res);
      }
    } catch (err: any) {
      clearStoredPkce();
      status = "error";
      errorMessage = err?.message || m.auth_provider_failed();
      toast.error(errorMessage);
    }
    return;
  }

  if (mode === "link" || mode === "login") {
    await handleInitiateOAuth();
  } else {
    status = "idle";
  }
}

async function handleInitiateOAuth() {
  status = isLinking ? "linking" : "authenticating";
  errorMessage = "";

  try {
    const redirectUri =
      typeof window !== "undefined"
        ? `${window.location.origin}/login/${providerParam}`
        : `/login/${providerParam}`;
    const state = generateRandomToken(24);
    const verifier = generateRandomToken(48);
    const codeChallenge = await computePkceChallenge(verifier);
    const nonce = generateRandomToken(16);
    const orgId = isLinking
      ? authStore.orgId || undefined
      : page.url.searchParams.get("org_id") || undefined;

    if (typeof sessionStorage !== "undefined") {
      const pkcePayload: StoredPkceState = {
        state,
        verifier,
        provider: providerParam,
        mode: isLinking ? "link" : "login",
        redirectUri,
        orgId,
      };
      sessionStorage.setItem(PKCE_STORAGE_KEY, JSON.stringify(pkcePayload));
    }

    const { authorization_url } = await api.authorizeIdentity(providerParam, {
      redirect_uri: redirectUri,
      org_id: orgId,
      state,
      code_challenge: codeChallenge,
      nonce,
    });
    window.location.assign(authorization_url);
  } catch (err: any) {
    clearStoredPkce();
    status = "error";
    errorMessage = err?.message || m.auth_provider_failed();
    toast.error(errorMessage);
  }
}

function handleRetry() {
  processAuth();
}

function handleGoBack() {
  if (isLinking && authStore.orgId) {
    goto(localizeHref(`/${authStore.orgId}/account/security`));
  } else {
    goto(localizeHref("/login"));
  }
}

onMount(() => {
  processAuth();
});
</script>

<div class="h-full min-h-0 w-full bg-background flex flex-col items-center justify-center relative overflow-hidden p-4 sm:p-6">
  <BackgroundPattern />

  <div class="w-full max-w-md relative z-10">
    <Card class="bg-card border border-border shadow-2xl rounded-2xl overflow-hidden p-6 sm:p-8 flex flex-col items-center text-center">
      <!-- Provider Icon Header -->
      <div class="w-16 h-16 rounded-2xl bg-muted/60 border border-border flex items-center justify-center mb-6 shadow-sm">
        {#if providerParam === "google"}
          <svg class="w-8 h-8" viewBox="0 0 24 24">
            <path fill="#4285F4" d="M22.56 12.25c0-.78-.07-1.53-.2-2.25H12v4.26h5.92c-.26 1.37-1.04 2.53-2.21 3.31v2.77h3.57c2.08-1.92 3.28-4.74 3.28-8.09z" />
            <path fill="#34A853" d="M12 23c2.97 0 5.46-.98 7.28-2.66l-3.57-2.77c-.98.66-2.23 1.06-3.71 1.06-2.86 0-5.29-1.93-6.16-4.53H2.18v2.84C3.99 20.53 7.7 23 12 23z" />
            <path fill="#FBBC05" d="M5.84 14.09c-.22-.66-.35-1.36-.35-2.09s.13-1.43.35-2.09V7.06H2.18C1.43 8.55 1 10.22 1 12s.43 3.45 1.18 4.94l2.85-2.22.81-.63z" />
            <path fill="#EA4335" d="M12 5.38c1.62 0 3.06.56 4.21 1.64l3.15-3.15C17.45 2.09 14.97 1 12 1 7.7 1 3.99 3.47 2.18 7.06l3.66 2.84c.87-2.6 3.3-4.52 6.16-4.52z" />
          </svg>
        {:else if providerParam === "microsoft"}
          <svg class="w-8 h-8" viewBox="0 0 24 24">
            <path fill="#F25022" d="M1 1h10v10H1z" />
            <path fill="#00A4EF" d="M1 13h10v10H1z" />
            <path fill="#7FBA00" d="M13 1h10v10H13z" />
            <path fill="#FFB900" d="M13 13h10v10H13z" />
          </svg>
        {:else if providerParam === "github"}
          <svg class="w-8 h-8 fill-foreground" viewBox="0 0 24 24">
            <path d="M12 0C5.37 0 0 5.37 0 12c0 5.31 3.435 9.795 8.205 11.385.6.105.825-.255.825-.57 0-.285-.015-1.23-.015-2.235-3.015.555-3.795-.735-4.035-1.41-.135-.345-.72-1.41-1.23-1.695-.42-.225-1.02-.78-.015-.795.945-.015 1.62.87 1.845 1.23 1.08 1.815 2.805 1.305 3.495.99.105-.78.42-1.305.765-1.605-2.67-.3-5.46-1.335-5.46-5.925 0-1.305.465-2.385 1.23-3.225-.12-.3-.54-1.53.12-3.18 0 0 1.005-.315 3.3 1.23.96-.27 1.98-.405 3-.405s2.04.135 3 .405c2.295-1.56 3.3-1.23 3.3-1.23.66 1.65.24 2.88.12 3.18.765.84 1.23 1.905 1.23 3.225 0 4.605-2.805 5.625-5.475 5.925.435.375.81 1.095.81 2.22 0 1.605-.015 2.895-.015 3.3 0 .315.225.69.825.57A12.02 12.02 0 0024 12c0-6.63-5.37-12-12-12z"/>
          </svg>
        {:else}
          <div class="w-8 h-8 rounded-full bg-primary/20 flex items-center justify-center text-primary font-bold text-lg">
            {providerConfig.name.charAt(0)}
          </div>
        {/if}
      </div>

      <h2 class="text-xl font-bold tracking-tight text-foreground mb-2">
        {providerConfig.name}
      </h2>

      {#if status === "authenticating" || status === "linking"}
        <div class="flex flex-col items-center gap-3 my-4">
          <LoadingIndicator size="lg" label={isLinking ? m.auth_provider_verifying() : m.auth_provider_connecting({ provider: providerConfig.name })} />
          <p class="text-xs text-muted-foreground">
            {isLinking ? m.auth_provider_verifying() : m.auth_provider_connecting({ provider: providerConfig.name })}
          </p>
        </div>
      {:else if status === "success"}
        <div class="flex flex-col items-center gap-3 my-4">
          <div class="w-10 h-10 rounded-full bg-emerald-500/15 border border-emerald-500/30 flex items-center justify-center text-emerald-600 dark:text-emerald-400">
            <CheckCircle class="w-6 h-6" />
          </div>
          <p class="text-xs font-medium text-emerald-600 dark:text-emerald-400">
            {isLinking
              ? m.auth_provider_linking_success({ provider: providerConfig.name })
              : m.auth_provider_login_success({ provider: providerConfig.name })}
          </p>
          <span class="text-[11px] text-muted-foreground">{m.auth_provider_redirecting()}</span>
        </div>
      {:else if status === "error"}
        <div class="flex flex-col items-center gap-3 my-4">
          <div class="w-10 h-10 rounded-full bg-destructive/15 border border-destructive/30 flex items-center justify-center text-destructive">
            <InfoCircle class="w-6 h-6" />
          </div>
          <p class="text-xs font-semibold text-destructive">
            {m.auth_provider_failed()}
          </p>
          {#if errorMessage}
            <p class="text-[11px] text-muted-foreground max-w-xs leading-relaxed">
              {errorMessage}
            </p>
          {/if}
        </div>

        <div class="flex flex-col w-full gap-2 mt-4">
          <Button
            type="button"
            class="w-full h-9 text-xs font-semibold"
            onclick={handleRetry}
          >
            <Refresh class="w-3.5 h-3.5 me-1.5" />
            <span>{m.auth_provider_try_again()}</span>
          </Button>

          <Button
            type="button"
            variant="outline"
            class="w-full h-9 text-xs font-medium"
            onclick={handleGoBack}
          >
            <span>{isLinking ? m.auth_provider_back_to_settings() : m.auth_provider_back_to_login()}</span>
          </Button>
        </div>
      {:else if status === "idle"}
        <p class="text-xs text-muted-foreground mb-6">
          {m.auth_provider_continue_with({ provider: providerConfig.name })}
        </p>

        <div class="flex flex-col w-full gap-2">
          <Button
            type="button"
            class="w-full h-10 text-xs font-semibold gap-2"
            onclick={handleInitiateOAuth}
          >
            <span>{m.auth_provider_continue_with({ provider: providerConfig.name })}</span>
          </Button>

          <Button
            type="button"
            variant="ghost"
            class="w-full h-9 text-xs font-medium text-muted-foreground"
            onclick={handleGoBack}
          >
            <span>{m.auth_provider_cancel()}</span>
          </Button>
        </div>
      {/if}
    </Card>
  </div>
</div>

<MfaChallengeModal
  bind:open={showMfaChallenge}
  {mfaToken}
  onSuccess={async (result) => {
    await authStore.setSession(result);
    if (typeof window !== "undefined") {
      // session state persisted cleanly via authStore.setSession
      if (result.user.email) {
      // email stored via authenticated identity record
      }
      localStorage.setItem("orbis_mfa_enabled", "true");
    }
    status = "success";
    setTimeout(() => {
      if (window.opener) {
        window.close();
      } else {
        goto(localizeHref(`/${result.user.org_id}`), { replaceState: true });
      }
    }, 1000);
  }}
  onClose={() => {
    showMfaChallenge = false;
    mfaToken = "";
    goto(localizeHref("/login"), { replaceState: true });
  }}
/>
