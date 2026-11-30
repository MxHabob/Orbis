<script lang="ts">
import { page } from "$app/state";
import * as m from "$lib/paraglide/messages";
import BulkEntryStudio from "$lib/features/bulk-entry/components/bulk-entry-studio.svelte";
import type { BulkProfileId } from "$lib/features/bulk-entry/types";

const validProfiles: ReadonlySet<string> = new Set([
  "students",
  "employees",
  "grades",
  "teacher-subjects",
]);

const initialProfileId = $derived.by((): BulkProfileId => {
  const requested = page.url.searchParams.get("profile") ?? "";
  return validProfiles.has(requested)
    ? (requested as BulkProfileId)
    : "students";
});
</script>

<svelte:head>
  <title>{m.ui_page_bulk_entry()} | Orbis</title>
</svelte:head>

<div class="h-full w-full overflow-hidden">
  {#key initialProfileId}
    <BulkEntryStudio {initialProfileId} />
  {/key}
</div>
