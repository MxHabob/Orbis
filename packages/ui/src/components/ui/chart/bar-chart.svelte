<script lang="ts">
import ChartTooltip from "./chart-tooltip.svelte";

export type BarDatum = {
  label: string;
  value: number;
  displayValue?: string;
  secondaryValue?: number;
  secondaryDisplay?: string;
  color?: string;
};

let {
  data = [],
  primaryLabel = "Value",
  secondaryLabel = "",
  primaryColor = "var(--chart-1)",
  secondaryColor = "var(--chart-2)",
  height = 170,
  class: className = "",
}: {
  data: BarDatum[];
  primaryLabel?: string;
  secondaryLabel?: string;
  primaryColor?: string;
  secondaryColor?: string;
  height?: number;
  class?: string;
} = $props();

const VIEW_W = 520;
const PAD_TOP = 12;
const PAD_BOTTOM = 24;
const PLOT_H = $derived(height - PAD_TOP - PAD_BOTTOM);

const hasSecondary = $derived(
  data.some((d) => typeof d.secondaryValue === "number"),
);

const maxVal = $derived(
  Math.max(1, ...data.flatMap((d) => [d.value, d.secondaryValue ?? 0])),
);

let hoveredIdx = $state<number | null>(null);
let containerEl = $state<HTMLDivElement | null>(null);
let tipPos = $state({ x: 0, y: 0 });

const step = $derived(data.length > 0 ? VIEW_W / data.length : VIEW_W);
const barWidth = $derived(
  hasSecondary
    ? Math.max(6, Math.min(22, step * 0.34))
    : Math.max(8, Math.min(34, step * 0.56)),
);

function handleEnter(idx: number, xCenter: number, yTop: number) {
  hoveredIdx = idx;
  if (containerEl) {
    const rect = containerEl.getBoundingClientRect();
    tipPos = {
      x: (xCenter / VIEW_W) * rect.width,
      y: (yTop / height) * rect.height,
    };
  }
}

const activeDatum = $derived(
  hoveredIdx !== null ? (data[hoveredIdx] ?? null) : null,
);
</script>

<div bind:this={containerEl} class="relative w-full {className}">
  <svg
    viewBox="0 0 {VIEW_W} {height}"
    class="w-full overflow-visible"
    style="height: {height}px;"
    role="img"
  >
    <!-- Horizontal dashed gridlines -->
    {#each [0, 0.25, 0.5, 0.75, 1] as ratio}
      {@const y = PAD_TOP + PLOT_H * (1 - ratio)}
      <line
        x1="0"
        y1={y}
        x2={VIEW_W}
        y2={y}
        stroke="var(--border)"
        stroke-width="1"
        stroke-dasharray={ratio === 0 ? undefined : "3 3"}
        stroke-opacity={ratio === 0 ? "0.8" : "0.5"}
      />
    {/each}

    <!-- Bars -->
    {#each data as item, i}
      {@const cx = i * step + step / 2}
      {@const h1 = Math.max(item.value > 0 ? 3 : 0, (item.value / maxVal) * PLOT_H)}
      {@const y1 = PAD_TOP + PLOT_H - h1}
      {@const x1 = hasSecondary ? cx - barWidth - 1.5 : cx - barWidth / 2}
      {@const isHovered = hoveredIdx === i}

      <rect
        x={x1}
        y={y1}
        width={barWidth}
        height={h1}
        rx="4"
        fill={item.color || primaryColor}
        opacity={hoveredIdx === null || isHovered ? 1 : 0.45}
        class="transition-opacity duration-150"
      />

      {#if hasSecondary}
        {@const v2 = item.secondaryValue ?? 0}
        {@const h2 = Math.max(v2 > 0 ? 3 : 0, (v2 / maxVal) * PLOT_H)}
        {@const y2 = PAD_TOP + PLOT_H - h2}
        <rect
          x={cx + 1.5}
          y={y2}
          width={barWidth}
          height={h2}
          rx="4"
          fill={secondaryColor}
          opacity={hoveredIdx === null || isHovered ? 0.9 : 0.4}
          class="transition-opacity duration-150"
        />
      {/if}

      <!-- X-axis label -->
      <text
        x={cx}
        y={height - 6}
        text-anchor="middle"
        class="fill-muted-foreground text-[10px] font-medium"
      >
        {item.label}
      </text>

      <!-- Hover hit column -->
      <rect
        x={i * step}
        y="0"
        width={step}
        height={height}
        fill="transparent"
        class="cursor-pointer"
        role="button"
        tabindex="-1"
        aria-label={item.label}
        onmouseenter={() => handleEnter(i, cx, y1)}
        onmouseleave={() => (hoveredIdx = null)}
      />
    {/each}
  </svg>

  <ChartTooltip
    visible={activeDatum !== null}
    x={tipPos.x}
    y={tipPos.y}
    title={activeDatum?.label ?? ""}
    rows={activeDatum
      ? [
          {
            label: primaryLabel,
            value: activeDatum.displayValue ?? activeDatum.value,
            color: activeDatum.color || primaryColor,
          },
          ...(hasSecondary && secondaryLabel
            ? [
                {
                  label: secondaryLabel,
                  value:
                    activeDatum.secondaryDisplay ??
                    (activeDatum.secondaryValue ?? 0),
                  color: secondaryColor,
                },
              ]
            : []),
        ]
      : []}
  />
</div>
