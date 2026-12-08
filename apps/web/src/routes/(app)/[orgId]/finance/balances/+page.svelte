<script lang="ts">
import OpeningClosingManager from "$lib/features/finance/opening-closing-manager.svelte";
import * as m from "$lib/paraglide/messages";

let { data }: { data: { orgId: string } } = $props();
</script>

<svelte:head>
  <title>{m.finance_layout_nav_balances()} | Orbis</title>
</svelte:head>

<OpeningClosingManager orgId={data.orgId} />
