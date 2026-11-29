<script lang="ts">
import { onMount } from "svelte";
import AskOrbisSidebar from "$lib/features/ai/views/sidebar.svelte";
import { authStore } from "$lib/stores";

onMount(() => {
  void authStore.restore();
});
</script>

<div class="flex flex-col h-dvh w-dvw min-h-0 min-w-0 overflow-hidden bg-card text-card-foreground">
	<div class="flex-1 flex flex-col min-h-0 overflow-hidden relative">
		<AskOrbisSidebar isStandalone={true} />
	</div>
</div>
