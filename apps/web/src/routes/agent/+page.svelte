<script lang="ts">
import { onMount } from "svelte";
import AskOrbisSidebar from "$lib/features/ai/views/sidebar.svelte";
import { authStore } from "$lib/stores";

let ready = $state(false);

onMount(async () => {
  try {
    await authStore.restore();
  } finally {
    ready = true;
  }
});
</script>

<div class="flex flex-col h-dvh w-dvw min-h-0 min-w-0 overflow-hidden bg-card text-card-foreground">
	<div class="flex-1 flex flex-col min-h-0 overflow-hidden relative">
		{#if ready}
			<AskOrbisSidebar isStandalone={true} />
		{/if}
	</div>
</div>
