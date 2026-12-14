<script lang="ts">
import type { Snippet } from "svelte";
import { cn } from "../../../utils";
import type { ChartConfig } from "./types";

let {
  config = {},
  class: className = "",
  children,
}: {
  config?: ChartConfig;
  class?: string;
  children?: Snippet;
} = $props();

const styleVars = $derived(
  Object.entries(config)
    .map(([key, item]) => (item.color ? `--color-${key}: ${item.color};` : ""))
    .filter(Boolean)
    .join(" "),
);
</script>

<div
  class={cn("relative w-full font-sans select-none", className)}
  style={styleVars}
>
  {@render children?.()}
</div>
