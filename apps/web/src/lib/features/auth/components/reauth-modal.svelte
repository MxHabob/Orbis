<script lang="ts">
import { LoadingIndicator, toast } from "@orbis/ui";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@orbis/ui/dialog";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { OtpInput } from "@orbis/ui/otp-input";
import { Label } from "@orbis/ui/label";
import { Lock, Eye, EyeSlash } from "@orbis/icons";
import { api, extractErrorMessage } from "#lib/api";
import { authStore, sessionManager } from "#lib/stores";
import * as m from "#lib/paraglide/messages";
import { goto } from "$app/navigation";
import { localizeHref } from "#lib/paraglide/runtime";

let identifierInput = $state("");
let password = $state("");
let mfaCode = $state("");
let mfaToken = $state<string | null>(null);
let showPassword = $state(false);
let isSubmitting = $state(false);
let errorMessage = $state<string | null>(null);

const accountIdentifier = $derived(
  authStore.lastLoginIdentifier ||
    authStore.user?.email ||
    identifierInput.trim(),
);
const displayName = $derived(authStore.user?.full_name || accountIdentifier);

const reasonTitle = $derived.by(() => {
  switch (sessionManager.reauthReasonCode) {
    case "SESSION_IDLE_EXPIRED":
      return m.auth_reauth_reason_idle();
    case "SESSION_ABSOLUTE_EXPIRED":
      return m.auth_reauth_reason_absolute();
    case "SESSION_REVOKED":
    case "TOKEN_REUSE_DETECTED":
      return m.auth_reauth_reason_security();
    default:
      return m.auth_reauth_reason_default();
  }
});

const reasonDescription = $derived.by(() => m.auth_reauth_desc_preserved());

async function handleSubmit(e?: SubmitEvent) {
  e?.preventDefault();
  if (!accountIdentifier) {
    errorMessage = m.auth_reauth_enter_identifier();
    return;
  }

  isSubmitting = true;
  errorMessage = null;
  try {
    if (mfaToken) {
      const mfaRes = await api.mfaChallenge({
        mfa_token: mfaToken,
        code: mfaCode.trim(),
        remember_device: true,
      });
      if (!mfaRes.token) {
        throw new Error(m.auth_reauth_invalid_code());
      }
      await authStore.setSession({
        token: mfaRes.token,
        refresh_token: mfaRes.refresh_token,
        user: mfaRes.user,
        effective_context: mfaRes.effective_context,
        session: mfaRes.session,
        identifier: accountIdentifier,
      });
      sessionManager.completeReauth(
        mfaRes.token,
        mfaRes.refresh_token ?? null,
        mfaRes.session ?? null,
      );
    } else {
      const res = await api.login({
        email: accountIdentifier,
        password,
        stay_signed_in: authStore.staySignedIn,
      });
      if (res.mfa_required && res.mfa_token) {
        mfaToken = res.mfa_token;
        mfaCode = "";
        isSubmitting = false;
        return;
      }
      if (!res.token) {
        throw new Error(m.auth_reauth_renew_failed());
      }
      await authStore.setSession({
        token: res.token,
        refresh_token: res.refresh_token,
        user: res.user,
        effective_context: res.effective_context,
        session: res.session,
        identifier: accountIdentifier,
      });
      sessionManager.completeReauth(
        res.token,
        res.refresh_token ?? null,
        res.session ?? null,
      );
    }
    password = "";
    mfaCode = "";
    mfaToken = null;
    toast.success(m.auth_reauth_renew_success());
  } catch (err) {
    errorMessage = extractErrorMessage(err);
  } finally {
    isSubmitting = false;
  }
}

async function handleSignOut() {
  password = "";
  mfaCode = "";
  mfaToken = null;
  sessionManager.cancelReauthAndLogout();
  await authStore.logout(true, true);
  await goto(localizeHref("/"), { replaceState: true });
}
</script>

<Dialog
  open={sessionManager.reauthRequired}
  onOpenChange={(open) => {
    if (!open && sessionManager.reauthRequired) {
      // Prevent accidental dismissal while work is paused; user can explicitly Sign Out or Verify.
      sessionManager.reauthRequired = true;
    }
  }}
>
  <DialogContent class="max-w-md font-sans text-start" showCloseButton={false}>
    <DialogHeader>
      <DialogTitle class="flex items-center gap-2 text-base font-semibold">
        <span class="flex h-8 w-8 items-center justify-center rounded-md bg-primary/10 text-primary">
          <Lock size={16} />
        </span>
        <span>{reasonTitle}</span>
      </DialogTitle>
      <DialogDescription class="pt-1 text-xs leading-relaxed text-muted-foreground">
        {reasonDescription}
      </DialogDescription>
    </DialogHeader>

    <form class="flex flex-col gap-4 py-2" onsubmit={handleSubmit}>
      <div class="rounded-md border border-border bg-muted/40 px-3 py-2 text-xs">
        <div class="font-medium text-foreground">{displayName}</div>
        {#if accountIdentifier && displayName !== accountIdentifier}
          <div class="font-mono text-[11px] text-muted-foreground">{accountIdentifier}</div>
        {/if}
      </div>

      {#if !authStore.lastLoginIdentifier && !authStore.user?.email}
        <div class="flex flex-col gap-1.5">
          <Label for="reauth-identifier" class="text-xs font-medium">
            {m.auth_reauth_identifier_label()}
          </Label>
          <Input
            id="reauth-identifier"
            type="text"
            bind:value={identifierInput}
            autocomplete="username"
            required
            disabled={isSubmitting}
            class="h-9 text-xs"
          />
        </div>
      {/if}

      {#if !mfaToken}
        <div class="flex flex-col gap-1.5">
          <Label for="reauth-password" class="text-xs font-medium">
            {m.auth_reauth_password_label()}
          </Label>
          <div class="flex items-center gap-2">
            <Input
              id="reauth-password"
              type={showPassword ? "text" : "password"}
              bind:value={password}
              autocomplete="current-password"
              autofocus
              required
              disabled={isSubmitting}
              class="h-9 flex-1 text-xs"
            />
            <Button
              type="button"
              variant="outline"
              size="icon"
              tabindex={-1}
              class="h-9 w-9 shrink-0"
              onclick={() => (showPassword = !showPassword)}
              aria-label={showPassword ? "Hide password" : "Show password"}
            >
              {#if showPassword}
                <EyeSlash size={14} />
              {:else}
                <Eye size={14} />
              {/if}
            </Button>
          </div>
        </div>
      {:else}
        <div class="flex flex-col items-center gap-2.5 py-1">
          <Label for="reauth-mfa" class="text-xs font-medium text-muted-foreground">
            {m.auth_reauth_mfa_label()}
          </Label>
          <OtpInput
            bind:value={mfaCode}
            autofocus={Boolean(mfaToken)}
            invalid={Boolean(errorMessage)}
            disabled={isSubmitting}
            onInput={() => {
              errorMessage = null;
            }}
            onComplete={() => {
              void handleSubmit();
            }}
            onSubmit={() => {
              void handleSubmit();
            }}
          />
        </div>
      {/if}

      {#if errorMessage}
        <div class="rounded-md border border-destructive/25 bg-destructive/10 px-3 py-2 text-xs text-destructive">
          {errorMessage}
        </div>
      {/if}

      <DialogFooter class="flex items-center justify-between gap-2 pt-2">
        <Button
          type="button"
          variant="ghost"
          size="sm"
          class="text-xs text-muted-foreground hover:text-destructive"
          disabled={isSubmitting}
          onclick={handleSignOut}
        >
          {m.auth_reauth_sign_out()}
        </Button>
        <Button
          type="submit"
          size="sm"
          class="gap-1.5 text-xs font-semibold"
          disabled={isSubmitting || (!mfaToken ? !password : !mfaCode.trim())}
        >
          {#if isSubmitting}
            <LoadingIndicator size={13} />
          {/if}
          <span>
            {mfaToken
              ? m.auth_reauth_verify_continue()
              : m.auth_reauth_continue_resume()}
          </span>
        </Button>
      </DialogFooter>
    </form>
  </DialogContent>
</Dialog>
