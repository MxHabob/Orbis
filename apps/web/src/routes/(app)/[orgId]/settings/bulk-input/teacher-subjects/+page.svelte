<script lang="ts">
import * as m from "$lib/paraglide/messages";
import BulkEntryStudio from "$lib/features/bulk-entry/components/bulk-entry-studio.svelte";
</script>

<svelte:head>
  <title>{m.bulk_entry_profile_teacher_subjects()} | Orbis</title>
</svelte:head>

<div class="h-full w-full overflow-hidden">
  <BulkEntryStudio initialProfileId="teacher-subjects" />
</div>
