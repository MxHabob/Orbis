<script lang="ts">
import { cn } from "../../../utils";

export type TooltipRow = {
  label: string;
  value: string | number;
  color?: string;
};

let {
  visible = false,
  x = 0,
  y = 0,
  title = "",
  rows = [],
  class: className = "",
}: {
  visible?: boolean;
  x?: number;
  y?: number;
  title?: string;
  rows?: TooltipRow[];
  class?: string;
} = $props();
</script>

{#if visible}
  <div
    class={cn(
      "pointer-events-none absolute z-30 min-w-[120px] rounded-lg border border-border/60 bg-popover/95 px-2.5 py-2 text-xs text-popover-foreground shadow-md backdrop-blur-sm transition-opacity duration-75",
      className,
    )}
    style="left: {x}px; top: {y}px; transform: translate(-50%, calc(-100% - 10px));"
  >
    {#if title}
      <div class="mb-1 font-medium text-foreground">{title}</div>
    {/if}
    <div class="flex flex-col gap-1">
      {#each rows as row}
        <div class="flex items-center justify-between gap-3">
          <div class="flex items-center gap-1.5 min-w-0">
            {#if row.color}
              <span
                class="h-2 w-2 shrink-0 rounded-[2px]"
                style="background-color: {row.color};"
              ></span>
            {/if}
            <span class="truncate text-muted-foreground">{row.label}</span>
          </div>
          <span class="font-mono font-semibold tabular-nums text-foreground">
            {row.value}
          </span>
        </div>
      {/each}
    </div>
  </div>
{/if}
