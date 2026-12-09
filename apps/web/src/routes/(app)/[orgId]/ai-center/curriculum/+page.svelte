<script lang="ts">
import { page } from "$app/state";
import * as m from "$lib/paraglide/messages";
import AiCurriculum from "$lib/features/ai/ai-curriculum.svelte";

const orgId = $derived(page.params.orgId || "");
</script>

<svelte:head>
  <title>{m.ai_center_nav_curriculum()} | Orbis</title>
</svelte:head>

<AiCurriculum {orgId} />
