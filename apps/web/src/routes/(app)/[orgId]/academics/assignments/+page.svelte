<script lang="ts">
import { page } from "$app/state";
import AssignmentsWorkspace from "$lib/features/academics/assignments-workspace.svelte";
import * as m from "$lib/paraglide/messages";

const orgId = $derived(page.params.orgId || "");
</script>

<svelte:head>
  <title>{m.academics_nav_assignments()} | Orbis</title>
</svelte:head>

<AssignmentsWorkspace {orgId} />
