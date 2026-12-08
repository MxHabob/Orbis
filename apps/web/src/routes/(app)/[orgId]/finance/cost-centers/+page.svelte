<script lang="ts">
import CostCentersManager from "$lib/features/finance/cost-centers-manager.svelte";
import { isAr } from "$lib/core/i18n";

let { data }: { data: { orgId: string } } = $props();
</script>

<svelte:head>
  <title>{isAr() ? "مراكز التكلفة" : "Cost Centers"} | Orbis</title>
</svelte:head>

<CostCentersManager orgId={data.orgId} />
