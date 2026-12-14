<script lang="ts">
import ChartTooltip from "./chart-tooltip.svelte";

export type DonutSlice = {
  label: string;
  value: number;
  displayValue?: string;
  color: string;
};

let {
  data = [],
  centerValue = "",
  centerLabel = "",
  activeIndex = null,
  size = 180,
  innerRadiusRatio = 0.54,
  class: className = "",
}: {
  data: DonutSlice[];
  centerValue?: string | number;
  centerLabel?: string;
  activeIndex?: number | null;
  size?: number;
  innerRadiusRatio?: number;
  class?: string;
} = $props();

const CX = 100;
const CY = 100;
const R_OUTER = 74;
const R_INNER = $derived(R_OUTER * innerRadiusRatio);

const total = $derived(data.reduce((acc, s) => acc + Math.max(0, s.value), 0));

function polar(r: number, angleDeg: number) {
  const rad = ((angleDeg - 90) * Math.PI) / 180;
  return { x: CX + r * Math.cos(rad), y: CY + r * Math.sin(rad) };
}

function arcPath(
  rOut: number,
  rIn: number,
  startDeg: number,
  endDeg: number,
): string {
  const sweep = Math.min(359.9, Math.max(0.1, endDeg - startDeg));
  const large = sweep > 180 ? 1 : 0;
  const p1 = polar(rOut, startDeg);
  const p2 = polar(rOut, startDeg + sweep);
  const p3 = polar(rIn, startDeg + sweep);
  const p4 = polar(rIn, startDeg);
  return [
    `M ${p1.x.toFixed(2)} ${p1.y.toFixed(2)}`,
    `A ${rOut} ${rOut} 0 ${large} 1 ${p2.x.toFixed(2)} ${p2.y.toFixed(2)}`,
    `L ${p3.x.toFixed(2)} ${p3.y.toFixed(2)}`,
    `A ${rIn} ${rIn} 0 ${large} 0 ${p4.x.toFixed(2)} ${p4.y.toFixed(2)}`,
    "Z",
  ].join(" ");
}

const slices = $derived.by(() => {
  if (total <= 0) return [];
  let cursor = 0;
  return data
    .filter((d) => d.value > 0)
    .map((d) => {
      const deg = (d.value / total) * 360;
      const start = cursor;
      const end = cursor + deg;
      const mid = (start + end) / 2;
      cursor = end;
      return {
        ...d,
        start,
        end,
        mid,
        pct: Math.round((d.value / total) * 100),
        path: arcPath(R_OUTER, R_INNER, start, end),
        activePath: arcPath(R_OUTER + 7, R_INNER, start, end),
        activeRingPath: arcPath(R_OUTER + 13, R_OUTER + 9, start, end),
      };
    });
});

let hoveredIdx = $state<number | null>(null);
let containerEl = $state<HTMLDivElement | null>(null);
let tipPos = $state({ x: 0, y: 0 });

function handleEnter(idx: number, midDeg: number) {
  hoveredIdx = idx;
  if (containerEl) {
    const rect = containerEl.getBoundingClientRect();
    const p = polar(R_OUTER * 0.85, midDeg);
    tipPos = {
      x: (p.x / 200) * rect.width,
      y: (p.y / 200) * rect.height,
    };
  }
}

const highlightedIndex = $derived(
  hoveredIdx !== null ? hoveredIdx : activeIndex,
);

const activeSlice = $derived(
  highlightedIndex !== null ? (slices[highlightedIndex] ?? null) : null,
);
</script>

<div
  bind:this={containerEl}
  class="relative mx-auto flex items-center justify-center {className}"
  style="width: {size}px; height: {size}px;"
>
  <svg viewBox="0 0 200 200" class="h-full w-full overflow-visible" role="img">
    {#if slices.length === 0}
      <circle
        cx={CX}
        cy={CY}
        r={(R_OUTER + R_INNER) / 2}
        fill="none"
        stroke="var(--muted)"
        stroke-width={R_OUTER - R_INNER}
      />
    {:else}
      {#each slices as slice, i}
        {@const isHighlighted = highlightedIndex === i}
        {#if isHighlighted}
          <path
            d={slice.activeRingPath}
            fill={slice.color}
            fill-opacity="0.45"
          />
        {/if}
        <path
          d={isHighlighted ? slice.activePath : slice.path}
          fill={slice.color}
          stroke="var(--card)"
          stroke-width="1.5"
          opacity={highlightedIndex === null || isHighlighted ? 1 : 0.78}
          class="cursor-pointer transition-all duration-150"
          role="button"
          tabindex="-1"
          aria-label={slice.label}
          onmouseenter={() => handleEnter(i, slice.mid)}
          onmouseleave={() => (hoveredIdx = null)}
        />
      {/each}
    {/if}
  </svg>

  {#if centerValue !== "" || centerLabel}
    <div class="pointer-events-none absolute inset-0 flex flex-col items-center justify-center text-center">
      {#if activeSlice}
        <span class="font-mono text-xl font-bold leading-none text-foreground tabular-nums">
          {activeSlice.displayValue ?? activeSlice.value}
        </span>
        <span class="mt-1 max-w-[84px] truncate text-[10px] font-medium text-muted-foreground">
          {activeSlice.label} ({activeSlice.pct}%)
        </span>
      {:else}
        <span class="font-mono text-xl font-bold leading-none text-foreground tabular-nums">
          {centerValue}
        </span>
        {#if centerLabel}
          <span class="mt-1 max-w-[84px] truncate text-[10px] font-medium text-muted-foreground">
            {centerLabel}
          </span>
        {/if}
      {/if}
    </div>
  {/if}

  <ChartTooltip
    visible={hoveredIdx !== null && activeSlice !== null}
    x={tipPos.x}
    y={tipPos.y}
    title={activeSlice?.label ?? ""}
    rows={activeSlice
      ? [
          {
            label: `${activeSlice.pct}%`,
            value: activeSlice.displayValue ?? activeSlice.value,
            color: activeSlice.color,
          },
        ]
      : []}
  />
</div>
