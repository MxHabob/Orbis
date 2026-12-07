<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { page } from "$app/state";
import UnifiedTrashCenter from "$lib/features/settings/unified-trash-center.svelte";

const orgId = $derived(page.params.orgId || "");
</script>

<svelte:head>
  <title>{m.ui_page_settings_archive_trash()} | Orbis</title>
</svelte:head>

<div class="h-full w-full overflow-hidden">
  <UnifiedTrashCenter {orgId} />
</div>
