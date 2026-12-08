<script lang="ts">
import * as m from "$lib/paraglide/messages";
import FinanceSettingsManager from "$lib/features/settings/finance-settings-manager.svelte";
</script>

<svelte:head>
  <title>{m.settings_nav_finance_tax()} | Orbis</title>
</svelte:head>

<div class="h-full w-full overflow-hidden">
  <FinanceSettingsManager />
</div>
