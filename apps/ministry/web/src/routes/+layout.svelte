<script lang="ts">
import "./layout.css";
import { onMount } from "svelte";
import { slide } from "svelte/transition";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import * as m from "#lib/paraglide/messages";
import { locales, localizeHref } from "#lib/paraglide/runtime";
import { FormField, LoadingIndicator, Toaster, toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Card } from "@orbis/ui/card";
import { Input } from "@orbis/ui/input";
import { Database, Logo } from "@orbis/icons";
import TitleBar from "#lib/shell/title-bar.svelte";
import AppSidebar from "#lib/shell/app-sidebar.svelte";
import StatusBar from "#lib/shell/status-bar.svelte";
import { uiStore } from "#lib/stores/ui.svelte";
import { authStore } from "#lib/stores/auth.svelte";
import { ministryApi } from "#lib/api/ministry";
import { officeState } from "#lib/features/ministry/office-state.svelte";
import type { Snippet } from "svelte";

let { children }: { children: Snippet } = $props();

const isConnectionRoute = $derived(page.url.pathname.includes("/connection"));
const isBootstrapRoute = $derived(page.url.pathname.includes("/bootstrap"));
let username = $state("");
let password = $state("");
let submitting = $state(false);

$effect(() => {
  if (
    authStore.ready &&
    !authStore.isAuthenticated &&
    authStore.status?.needs_bootstrap &&
    !isBootstrapRoute &&
    !isConnectionRoute
  ) {
    void goto(localizeHref("/bootstrap"), { replaceState: true });
  }
});

onMount(() => {
  void (async () => {
    await authStore.init();
    if (authStore.isAuthenticated) {
      await officeState.ensureLoaded();
    }
  })();

  if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
    document.documentElement.classList.add("desktop");
    const handleContextMenu = (event: MouseEvent) => {
      const target = event.target as HTMLElement | null;
      if (
        target?.closest("input, textarea, select, [contenteditable='true']")
      ) {
        return;
      }
      event.preventDefault();
    };
    document.addEventListener("contextmenu", handleContextMenu, true);
    return () => {
      document.removeEventListener("contextmenu", handleContextMenu, true);
    };
  }
});

async function handleLoginSubmit(event: SubmitEvent) {
  event.preventDefault();
  submitting = true;
  try {
    const res = await ministryApi.login(username.trim(), password);
    authStore.setSession(res.token, res.user);
    password = "";
    await officeState.loadAll();
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err));
  } finally {
    submitting = false;
  }
}
</script>

<svelte:head>
	<title>{m.ministry_app_name()}</title>
</svelte:head>

<Toaster position="top-center" />

<div class="flex flex-col h-dvh w-dvw min-h-0 min-w-0 overflow-hidden bg-background font-sans text-foreground">
	<TitleBar />

	{#if isConnectionRoute || isBootstrapRoute}
		<main class="flex-1 min-h-0 overflow-hidden bg-background">
			{@render children()}
		</main>
	{:else if !authStore.ready}
		<div class="flex flex-1 items-center justify-center gap-2 text-xs text-muted-foreground">
			<LoadingIndicator size={16} />
			<span>{m.common_loading()}</span>
		</div>
	{:else if !authStore.isAuthenticated}
		<!-- Pure LoginWorkspace Card (matches apps/web) -->
		<div class="flex-1 min-h-0 w-full flex flex-col items-center justify-center p-3 sm:p-6 lg:p-10 overflow-y-auto">
			<Card class="w-full max-w-xl max-h-full bg-card border border-border shadow-2xl rounded-2xl overflow-hidden flex flex-col lg:flex-row">
				<div class="w-full lg:w-20 bg-brand-purple-dark flex lg:flex-col items-center justify-between lg:justify-start p-4 lg:py-8 gap-4 text-primary-foreground shrink-0 select-none">
					<div class="flex items-center justify-center text-primary-foreground">
						<Logo class="size-8 text-primary-foreground" dotClass="fill-white" />
					</div>
				</div>

				<div class="flex-1 p-5 sm:p-8 lg:p-10 flex flex-col justify-between min-w-0 overflow-y-auto">
					<div>
						<div class="flex flex-col text-start mb-4 select-none">
							<h2 class="text-xl sm:text-2xl font-bold tracking-tight text-foreground">
								{m.auth_login_sign_in_to_continue()}
							</h2>
						</div>

						<div class="flex items-center justify-between border-b border-border/60 pb-1 mb-6 flex-wrap gap-2">
							<div class="flex items-center gap-4">
								<span class="border-b-2 border-primary text-foreground rounded-none px-1 py-1.5 font-semibold text-xs bg-transparent uppercase tracking-wider select-none">
									{m.auth_login_submit()}
								</span>
							</div>
							<Button
								type="button"
								variant="ghost"
								size="sm"
								class="h-7 px-2 gap-1.5 text-xs text-muted-foreground hover:text-foreground"
								href={localizeHref("/connection")}
							>
								<Database class="size-3.5" />
								<span>{m.setup_connection_page_title()}</span>
							</Button>
						</div>

						<form onsubmit={handleLoginSubmit} class="space-y-4">
							<FormField id="auth-user" label={m.ministry_auth_identifier()} required>
								{#snippet children()}
									<Input
										id="auth-user"
										bind:value={username}
										dir="ltr"
										required
										class="h-9 text-xs"
									/>
								{/snippet}
							</FormField>

							<FormField id="auth-pass" label={m.ministry_auth_password()} required>
								{#snippet children()}
									<Input
										id="auth-pass"
										type="password"
										bind:value={password}
										required
										class="h-9 text-xs"
									/>
								{/snippet}
							</FormField>

							<Button type="submit" variant="default" class="w-full h-10" disabled={submitting}>
								{#if submitting}
									<LoadingIndicator size={16} />
								{/if}
								<span>{m.auth_login_submit()}</span>
							</Button>
						</form>
					</div>
				</div>
			</Card>
		</div>
	{:else}
		<div class="flex min-h-0 min-w-0 flex-1 overflow-hidden">
			{#if !uiStore.focusMode}
				<div transition:slide={{ axis: "x", duration: 200 }} class="overflow-hidden h-full flex shrink-0">
					<AppSidebar />
				</div>
			{/if}

			<div class="relative flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
				<main class="min-h-0 min-w-0 flex-1 overflow-hidden bg-background @container/workspace">
					{@render children()}
				</main>
				<StatusBar />
			</div>
		</div>
	{/if}
</div>

<!-- Hidden locale links for paraglide -->
<div style="display:none">
	{#each locales as locale (locale)}
		<a href={localizeHref(page.url.pathname || "/", { locale })}>{locale}</a>
	{/each}
</div>
