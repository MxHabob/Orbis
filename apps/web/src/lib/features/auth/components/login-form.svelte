<script lang="ts">
import { LoadingIndicator } from "@orbis/ui";
import * as m from "#lib/paraglide/messages";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import { authStore } from "#lib/stores";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Checkbox } from "@orbis/ui/checkbox";
import { Label } from "@orbis/ui/label";
import { FormField } from "@orbis/ui";
import { Eye, EyeSlash } from "@orbis/icons";
import { localizeHref } from "#lib/paraglide/runtime";

import { toast } from "@orbis/ui";
import { createLoginInputSchema } from "@orbis/schemas";
import { FormController } from "#lib/shared/forms/form-controller.svelte";
import {
  createPasswordRecoveryRequestMutation,
  createPublicIdentityProvidersQuery,
} from "../queries";
import type { Component } from "svelte";

// No props needed
const schema = createLoginInputSchema({
  identifierRequired: m.auth_login_account_required(),
  passwordRequired: m.auth_login_password_required(),
});

let showPassword = $state(false);
let staySignedIn = $state(true);
let showMfaChallenge = $state(false);
let mfaToken = $state("");
let MfaChallengeModal = $state<Component<any> | null>(null);

const orgId = $derived(page.url.searchParams.get("org_id") || undefined);
const providersQuery = createPublicIdentityProvidersQuery(() => orgId);
const ssoProviders = $derived(
  (providersQuery.data ?? []).filter((p) => p.enabled),
);

async function openMfaChallenge(token: string) {
  if (!MfaChallengeModal) {
    const mod = await import("./mfa-challenge-modal.svelte");
    MfaChallengeModal = mod.default;
  }
  mfaToken = token;
  showMfaChallenge = true;
}

function handleSsoSignIn(providerId: string) {
  const query = new URLSearchParams({ mode: "login" });
  if (orgId) query.set("org_id", orgId);
  goto(localizeHref(`/login/${encodeURIComponent(providerId)}?${query}`));
}
const form = new FormController({
  initialValues: { identifier: "", password: "" },
  schema,
});

function fieldError(field: string): string | undefined {
  return form.errors[field]?.[0];
}

async function handleSubmit(e: SubmitEvent) {
  e.preventDefault();
  const submitted = await form.submit(async (payload) => {
    const result = await authStore.login(
      payload.identifier,
      payload.password,
      staySignedIn,
    );
    if (result.mfa_required) {
      if (!result.mfa_token) {
        throw new Error(m.auth_login_failed());
      }
      await openMfaChallenge(result.mfa_token);
      return;
    }
    const targetOrgId = authStore.orgId || "default";
    await goto(localizeHref(`/${targetOrgId}`), {
      invalidateAll: true,
      replaceState: true,
    });
  });
  if (!submitted && !form.formError && Object.keys(form.errors).length === 0) {
    form.formError = m.auth_login_failed();
  }
}

const recoveryRequest = createPasswordRecoveryRequestMutation();

function handleForgotPassword() {
  toast.info(m.auth_recovery_toast(), {
    duration: 10000,
    action: {
      label: m.auth_recovery_send(),
      onClick: () => void requestRecovery(),
    },
  });
}

async function requestRecovery() {
  const identifier = form.values.identifier.trim();
  if (!identifier) {
    toast.info(m.auth_login_account_required());
    document.getElementById("email")?.focus();
    return;
  }
  if (recoveryRequest.isPending) return;
  try {
    await recoveryRequest.mutateAsync({ identifier, orgId });
    toast.success(m.auth_recovery_requested());
  } catch {
    toast.error(m.auth_recovery_request_failed());
  }
}
</script>

<form class="space-y-4" onsubmit={handleSubmit}>
	{#if form.formError}
		<div class="rounded-lg border border-destructive/20 bg-destructive/5 p-3 text-xs text-destructive flex items-start gap-2 animate-in fade-in slide-in-from-top-1">
			<span>{form.formError}</span>
		</div>
	{/if}

	<!-- Account Field -->
	<FormField id="email" label={m.common_nav_account()} error={fieldError("identifier")} required>
		{#snippet children()}
			<Input
				id="email"
				type="text"
				placeholder={m.auth_login_account_placeholder()}
				bind:value={form.values.identifier}
				onblur={() => form.markTouched("identifier")}
				required
				aria-invalid={Boolean(fieldError("identifier"))}
				autocomplete="username"
				disabled={form.isSubmitting}
				class="h-10 text-xs focus-visible:ring-primary bg-background/50 border-input"
			/>
		{/snippet}
	</FormField>

	<!-- Password Field -->
	<FormField id="password" label={m.common_user_form_password()} error={fieldError("password")} required>
		{#snippet children()}
			<div class="flex items-center gap-2">
			<Input
				id="password"
				type={showPassword ? 'text' : 'password'}
				placeholder={m.common_user_form_password()}
				bind:value={form.values.password}
				onblur={() => form.markTouched("password")}
				required
				aria-invalid={Boolean(fieldError("password"))}
				autocomplete="current-password"
				disabled={form.isSubmitting}
				class="h-10 text-xs focus-visible:ring-primary bg-background/50 border-input flex-1"
			/>
			<Button
				type="button"
				variant="outline"
				size="icon"
				tabindex={-1}
				class="h-10 w-10 shrink-0 text-muted-foreground hover:text-foreground cursor-pointer rounded-md bg-background/50 border-input"
				onclick={() => (showPassword = !showPassword)}
				aria-label={showPassword ? m.auth_login_hide_password() : m.auth_login_show_password()}
			>
				{#if showPassword}
					<EyeSlash size={15} strokeWidth={2} />
				{:else}
					<Eye size={15} strokeWidth={2} />
				{/if}
			</Button>
			</div>
		{/snippet}
	</FormField>

	<!-- Actions Bar -->
	<!-- Stay Signed In -->
	<div class="flex items-center gap-2 pt-0.5">
		<Checkbox
			id="stay-signed-in"
			checked={staySignedIn}
			disabled={form.isSubmitting}
			onCheckedChange={(checked) => (staySignedIn = Boolean(checked))}
		/>
		<Label for="stay-signed-in" class="cursor-pointer text-xs text-muted-foreground select-none">
			{m.auth_login_stay_signed_in()}
		</Label>
	</div>

	<div class="flex flex-wrap items-center gap-3 sm:gap-4 pt-2">
		<Button
			type="submit"
			variant="default"
			class="h-10 gap-1.5 px-6 cursor-pointer bg-primary text-primary-foreground hover:bg-primary/95"
			aria-busy={form.isSubmitting}
			disabled={form.isSubmitting}
		>
			{#if form.isSubmitting}
				<LoadingIndicator size={13} />
			{/if}
			<span class="whitespace-nowrap font-sans text-xs leading-normal font-medium">
				{form.isSubmitting ? m.auth_login_submitting() : m.auth_login_continue()}
			</span>
		</Button>

		<Button
			type="button"
			variant="link"
			class="text-xs text-muted-foreground hover:text-foreground px-0 h-auto cursor-pointer font-normal underline underline-offset-4 hover:no-underline"
			onclick={handleForgotPassword}
		>
			{m.auth_login_forgot_password()}
		</Button>
	</div>
	{#if ssoProviders.length > 0}
		<div class="pt-3 space-y-2.5">
			<div class="relative flex items-center py-1">
				<div class="flex-grow border-t border-border/60"></div>
				<span class="px-2.5 text-[10px] font-medium uppercase tracking-wider text-muted-foreground select-none">
					{m.auth_ui_sso_separator()}
				</span>
				<div class="flex-grow border-t border-border/60"></div>
			</div>
			<div class="flex flex-col gap-2">
				{#each ssoProviders as provider (provider.id)}
					<Button
						type="button"
						variant="outline"
						class="h-10 w-full justify-center gap-2.5 text-xs font-medium bg-background/60 hover:bg-muted/60 cursor-pointer"
						disabled={form.isSubmitting}
						onclick={() => handleSsoSignIn(provider.id)}
					>
						{#if provider.id === "google"}
							<svg class="h-4 w-4 shrink-0" viewBox="0 0 24 24" aria-hidden="true">
								<path fill="#4285F4" d="M22.56 12.25c0-.78-.07-1.53-.2-2.25H12v4.26h5.92c-.26 1.37-1.04 2.53-2.21 3.31v2.77h3.57c2.08-1.92 3.28-4.74 3.28-8.09z" />
								<path fill="#34A853" d="M12 23c2.97 0 5.46-.98 7.28-2.66l-3.57-2.77c-.98.66-2.23 1.06-3.71 1.06-2.86 0-5.29-1.93-6.16-4.53H2.18v2.84C3.99 20.53 7.7 23 12 23z" />
								<path fill="#FBBC05" d="M5.84 14.09c-.22-.66-.35-1.36-.35-2.09s.13-1.43.35-2.09V7.06H2.18C1.43 8.55 1 10.22 1 12s.43 3.45 1.18 4.94l2.85-2.22.81-.63z" />
								<path fill="#EA4335" d="M12 5.38c1.62 0 3.06.56 4.21 1.64l3.15-3.15C17.45 2.09 14.97 1 12 1 7.7 1 3.99 3.47 2.18 7.06l3.66 2.84c.87-2.6 3.3-4.52 6.16-4.52z" />
							</svg>
						{:else if provider.id === "microsoft"}
							<svg class="h-4 w-4 shrink-0" viewBox="0 0 24 24" aria-hidden="true">
								<path fill="#F25022" d="M1 1h10v10H1z" />
								<path fill="#00A4EF" d="M1 13h10v10H1z" />
								<path fill="#7FBA00" d="M13 1h10v10H13z" />
								<path fill="#FFB900" d="M13 13h10v10H13z" />
							</svg>
						{:else}
							<span class="flex h-4 w-4 shrink-0 items-center justify-center rounded bg-primary/15 text-[10px] font-bold text-primary">
								{(provider.display_name || provider.name).charAt(0)}
							</span>
						{/if}
						<span>{provider.display_name || provider.name}</span>
					</Button>
				{/each}
			</div>
		</div>
	{/if}
</form>


{#if MfaChallengeModal}
  <MfaChallengeModal
    bind:open={showMfaChallenge}
    {mfaToken}
    onSuccess={async (result: any) => {
      await authStore.setSession(result);
      await goto(localizeHref(`/${authStore.orgId || "default"}`), {
        invalidateAll: true,
        replaceState: true,
      });
    }}
    onClose={() => {
      showMfaChallenge = false;
      mfaToken = "";
    }}
  />
{/if}
