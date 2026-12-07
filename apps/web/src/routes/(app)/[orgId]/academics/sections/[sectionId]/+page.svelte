<script lang="ts">
import { page } from "$app/state";
import * as m from "$lib/paraglide/messages";
import SectionDetails from "$lib/features/academics/section-details.svelte";

const orgId = $derived(page.params.orgId || "");
const sectionId = $derived(page.params.sectionId || "");
</script>

<svelte:head>
  <title>{m.common_card_active_classes()} | Orbis</title>
</svelte:head>

<SectionDetails {orgId} {sectionId} />
