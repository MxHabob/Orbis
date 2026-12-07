<script lang="ts">
import { page } from "$app/state";
import * as m from "$lib/paraglide/messages";
import SectionSubjectDetails from "$lib/features/academics/section-subject-details.svelte";

const orgId = $derived(page.params.orgId || "");
const sectionId = $derived(page.params.sectionId || "");
const sectionSubjectId = $derived(page.params.sectionSubjectId || "");
</script>

<svelte:head>
  <title>{m.academics_overview_card_classes_desc()} | Orbis</title>
</svelte:head>

<SectionSubjectDetails {orgId} {sectionId} {sectionSubjectId} />