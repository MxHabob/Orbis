<script lang="ts">
import { page } from "$app/state";
import * as m from "$lib/paraglide/messages";
import SectionCurriculum from "$lib/features/academics/section-curriculum.svelte";

const orgId = $derived(page.params.orgId || "");
const sectionId = $derived(page.params.sectionId || "");
</script>

<svelte:head>
  <title>{m.academics_overview_card_classes_desc()} | Orbis</title>
</svelte:head>

<SectionCurriculum {orgId} {sectionId} />
