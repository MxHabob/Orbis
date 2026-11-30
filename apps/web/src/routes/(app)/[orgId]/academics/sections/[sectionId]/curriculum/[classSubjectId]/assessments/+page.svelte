<script lang="ts">
import { page } from "$app/state";
import * as m from "$lib/paraglide/messages";
import SectionSubjectResults from "$lib/features/academics/class-subject-results.svelte";

const orgId = $derived(page.params.orgId || "");
const sectionId = $derived(page.params.sectionId || "");
const SectionSubjectId = $derived(page.params.classSubjectId || "");
</script>

<svelte:head>
  <title>{m.academics_overview_card_classes_desc()} | Orbis</title>
</svelte:head>

<SectionSubjectResults {orgId} classId={sectionId} {SectionSubjectId} />
