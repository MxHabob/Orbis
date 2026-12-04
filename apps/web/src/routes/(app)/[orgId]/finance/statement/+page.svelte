<script lang="ts">
import { page } from "$app/state";
import * as m from "$lib/paraglide/messages";
import AccountStatement from "$lib/features/finance/account-statement.svelte";

let { data }: { data: { orgId: string } } = $props();
</script>

<svelte:head>
  <title>{m.ui_page_finance_statement()} | Orbis</title>
</svelte:head>

{#key page.url.searchParams.get("account")}
  <AccountStatement orgId={data.orgId} accountId={page.url.searchParams.get("account") ?? undefined} />
{/key}
