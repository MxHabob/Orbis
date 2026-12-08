<script lang="ts">
import OpeningClosingManager from "$lib/features/finance/opening-closing-manager.svelte";
import { isAr } from "$lib/core/i18n";

let { data }: { data: { orgId: string } } = $props();
</script>

<svelte:head>
  <title>{isAr() ? "الأرصدة والإقفال" : "Balances & Closing"} | Orbis</title>
</svelte:head>

<OpeningClosingManager orgId={data.orgId} />
