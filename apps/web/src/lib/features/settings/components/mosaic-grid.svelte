<!-- @component Architectural 1px-bordered grid container using Orbis design tokens. -->
<script lang="ts">
import type { Snippet } from "svelte";

interface Props {
  children: Snippet;
  columns?: 2 | 3 | 4 | 6;
  class?: string;
}

let { children, columns = 6, class: className = "" }: Props = $props();

const columnClasses: Record<2 | 3 | 4 | 6, string> = {
  2: "grid-cols-1 md:grid-cols-2",
  3: "grid-cols-1 md:grid-cols-2 lg:grid-cols-3",
  4: "grid-cols-1 sm:grid-cols-2 lg:grid-cols-4",
  6: "grid-cols-2 sm:grid-cols-3 lg:grid-cols-6",
};
</script>

<div
  class="grid gap-px overflow-hidden rounded-md border border-border bg-border {columnClasses[columns]} {className}"
>
  {@render children()}
</div>
