<script lang="ts">
import * as m from "$lib/paraglide/messages";
import BulkEntryStudio from "$lib/features/bulk-entry/components/bulk-entry-studio.svelte";
</script>

<svelte:head>
  <title>{m.ui_page_bulk_entry_employees()} | Orbis</title>
</svelte:head>

<div class="h-full w-full overflow-hidden">
  <BulkEntryStudio initialProfileId="employees" />
</div>
