<script lang="ts">
import type { Snippet } from "svelte";

let { children }: { children: Snippet } = $props();
</script>

<div class="h-full w-full overflow-hidden bg-background">
  {@render children()}
</div>
