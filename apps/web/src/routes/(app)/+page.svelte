<!--
  Root page — startup orchestrator.
  Resolves the startup phase and routes to the correct screen:
  - connection_setup → /connection
  - bootstrap → /bootstrap
  - login / ready → /login or /[orgId]
  - error → /connection
-->
<script lang="ts">
import { goto } from "$app/navigation";
import { authStore } from "$lib/stores";
import { onMount } from "svelte";
import { resolveStartupPhase, type StartupState } from "$lib/core/startup";
import * as m from "$lib/paraglide/messages";
import { localizeHref } from "$lib/paraglide/runtime";
import StatusStage from "$lib/shared/components/status-stage.svelte";

let startupState: StartupState | null = $state(null);
let statusText = $state<string>(
  m.ui_onboarding_setup_getting_everything_ready(),
);

onMount(async () => {
  statusText = "Checking connection...";
  const state = await resolveStartupPhase();
  startupState = state;

  switch (state.phase) {
    case "connection_setup":
      statusText = "Setup required";
      goto(localizeHref("/connection"), { replaceState: true });
      break;

    case "bootstrap":
      statusText = "Organization setup required";
      await authStore.logout(false, true).catch(() => {});
      goto(localizeHref("/bootstrap"), { replaceState: true });
      break;

    case "login":
    case "ready":
      statusText = "Restoring session...";
      await authStore.restore();
      if (authStore.isAuthenticated && authStore.orgId) {
        goto(localizeHref(`/${authStore.orgId}`), { replaceState: true });
      } else {
        goto(localizeHref("/login"), { replaceState: true });
      }
      break;

    case "error":
      statusText = state.error ?? "An error occurred";
      goto(localizeHref("/connection"), { replaceState: true });
      break;

    default:
      // Unknown phase — fallback to login
      goto(localizeHref("/login"), { replaceState: true });
  }
});
</script>

<svelte:head>
	<title>Orbis</title>
</svelte:head>

<div class="loading-root">
	<div class="loading-content">
		<StatusStage status="preparing" phases={[statusText]} />
	</div>
</div>

<style>
	.loading-root {
		position: fixed;
		inset: 0;
		display: flex;
		align-items: center;
		justify-content: center;
		color: var(--color-muted-foreground);
		background-color: var(--color-muted);
	}

	.loading-content {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 16px;
	}
</style>
