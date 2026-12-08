<script lang="ts">
import * as m from "$lib/paraglide/messages";
import FinanceOverview from "$lib/features/finance/finance-overview.svelte";

let { data }: { data: { orgId: string } } = $props();
</script>

<svelte:head>
  <title>{m.finance_overview_heading()} · Orbis</title>
</svelte:head>

<FinanceOverview orgId={data.orgId} />
