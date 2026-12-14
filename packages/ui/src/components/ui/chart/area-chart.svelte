<script lang="ts">
import ChartTooltip from "./chart-tooltip.svelte";

export type AreaDatum = {
  label: string;
  value: number;
  displayValue?: string;
};

let {
  data = [],
  seriesLabel = "Value",
  color = "var(--chart-1)",
  height = 170,
  class: className = "",
}: {
  data: AreaDatum[];
  seriesLabel?: string;
  color?: string;
  height?: number;
  class?: string;
} = $props();

const VIEW_W = 520;
const PAD_TOP = 14;
const PAD_BOTTOM = 24;
const PLOT_H = $derived(height - PAD_TOP - PAD_BOTTOM);
const gradId = `area-grad-${Math.random().toString(36).slice(2, 9)}`;

const maxVal = $derived(Math.max(1, ...data.map((d) => d.value)));

const points = $derived(
  data.map((d, i) => {
    const x =
      data.length <= 1
        ? VIEW_W / 2
        : (i / (data.length - 1)) * (VIEW_W - 16) + 8;
    const y = PAD_TOP + PLOT_H - (d.value / maxVal) * PLOT_H;
    return { x, y, ...d };
  }),
);

const linePath = $derived(
  points.length === 0
    ? ""
    : points
        .map(
          (p, i) =>
            `${i === 0 ? "M" : "L"} ${p.x.toFixed(1)} ${p.y.toFixed(1)}`,
        )
        .join(" "),
);

const areaPath = $derived(
  points.length === 0
    ? ""
    : `${linePath} L ${points[points.length - 1].x.toFixed(1)} ${(PAD_TOP + PLOT_H).toFixed(1)} L ${points[0].x.toFixed(1)} ${(PAD_TOP + PLOT_H).toFixed(1)} Z`,
);

let hoveredIdx = $state<number | null>(null);
let containerEl = $state<HTMLDivElement | null>(null);
let tipPos = $state({ x: 0, y: 0 });

function handleEnter(idx: number, pt: { x: number; y: number }) {
  hoveredIdx = idx;
  if (containerEl) {
    const rect = containerEl.getBoundingClientRect();
    tipPos = {
      x: (pt.x / VIEW_W) * rect.width,
      y: (pt.y / height) * rect.height,
    };
  }
}

const activePoint = $derived(
  hoveredIdx !== null ? (points[hoveredIdx] ?? null) : null,
);
</script>

<div bind:this={containerEl} class="relative w-full {className}">
  <svg
    viewBox="0 0 {VIEW_W} {height}"
    class="w-full overflow-visible"
    style="height: {height}px;"
    role="img"
  >
    <defs>
      <linearGradient id={gradId} x1="0" y1="0" x2="0" y2="1">
        <stop offset="5%" stop-color={color} stop-opacity="0.32" />
        <stop offset="95%" stop-color={color} stop-opacity="0.02" />
      </linearGradient>
    </defs>

    <!-- Dashed Gridlines -->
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

    <!-- Area + Line -->
    {#if areaPath}
      <path d={areaPath} fill="url(#{gradId})" />
      <path
        d={linePath}
        fill="none"
        stroke={color}
        stroke-width="2"
        stroke-linecap="round"
        stroke-linejoin="round"
      />
    {/if}

    <!-- Active vertical cursor & dot -->
    {#if activePoint}
      <line
        x1={activePoint.x}
        y1={PAD_TOP}
        x2={activePoint.x}
        y2={PAD_TOP + PLOT_H}
        stroke="var(--border)"
        stroke-width="1"
        stroke-dasharray="3 3"
      />
      <circle
        cx={activePoint.x}
        cy={activePoint.y}
        r="4.5"
        fill={color}
        stroke="var(--card)"
        stroke-width="2"
      />
    {/if}

    <!-- X Labels + Hit Zones -->
    {#each points as pt, i}
      {@const showLabel =
        points.length <= 7 ||
        i === 0 ||
        i === points.length - 1 ||
        i % Math.ceil(points.length / 6) === 0}
      {#if showLabel}
        <text
          x={pt.x}
          y={height - 6}
          text-anchor="middle"
          class="fill-muted-foreground text-[10px] font-medium"
        >
          {pt.label}
        </text>
      {/if}
      {@const colW = VIEW_W / Math.max(1, points.length)}
      <rect
        x={pt.x - colW / 2}
        y="0"
        width={colW}
        height={height}
        fill="transparent"
        class="cursor-pointer"
        role="button"
        tabindex="-1"
        aria-label={pt.label}
        onmouseenter={() => handleEnter(i, pt)}
        onmouseleave={() => (hoveredIdx = null)}
      />
    {/each}
  </svg>

  <ChartTooltip
    visible={activePoint !== null}
    x={tipPos.x}
    y={tipPos.y}
    title={activePoint?.label ?? ""}
    rows={activePoint
      ? [
          {
            label: seriesLabel,
            value: activePoint.displayValue ?? activePoint.value,
            color,
          },
        ]
      : []}
  />
</div>
