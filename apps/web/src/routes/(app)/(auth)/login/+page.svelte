<script lang="ts">
import { goto } from "$app/navigation";
import { onMount } from "svelte";
import { api } from "#lib/api";
import { LoginWorkspace } from "#lib/features/auth";
import * as m from "#lib/paraglide/messages";
import { localizeHref } from "#lib/paraglide/runtime";

onMount(async () => {
  try {
    const status = await api.bootstrapGetStatus();
    if (status.status !== "completed") {
      await goto(localizeHref("/bootstrap"), { replaceState: true });
      return;
    }
  } catch {
    try {
      const hasOrg = await api.systemHasOrganization();
      if (!hasOrg) {
        await goto(localizeHref("/bootstrap"), { replaceState: true });
      }
    } catch {
      // Let LoginWorkspace handle offline/error states normally
    }
  }
});
</script>

<svelte:head>
  <title>{m.common_login_title()}</title>
</svelte:head>

<LoginWorkspace />
