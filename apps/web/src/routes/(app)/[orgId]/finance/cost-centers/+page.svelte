<script lang="ts">
import CostCentersManager from "$lib/features/finance/cost-centers-manager.svelte";
import * as m from "$lib/paraglide/messages";

let { data }: { data: { orgId: string } } = $props();
</script>

<svelte:head>
  <title>{m.finance_layout_nav_cost_centers()} | Orbis</title>
</svelte:head>

<CostCentersManager orgId={data.orgId} />
