<script lang="ts">
import ChartTooltip from "./chart-tooltip.svelte";

export type RadarDatum = {
  label: string;
  value: number;
  displayValue?: string;
  secondaryValue?: number;
  secondaryDisplay?: string;
};

let {
  data = [],
  maxValue = 100,
  primaryLabel = "Value",
  secondaryLabel = "",
  primaryColor = "var(--chart-1)",
  secondaryColor = "var(--chart-2)",
  gridType = "polygon",
  showDots = true,
  showValuesOnLabels = true,
  class: className = "",
}: {
  data: RadarDatum[];
  maxValue?: number;
  primaryLabel?: string;
  secondaryLabel?: string;
  primaryColor?: string;
  secondaryColor?: string;
  gridType?: "polygon" | "circle";
  showDots?: boolean;
  showValuesOnLabels?: boolean;
  class?: string;
} = $props();

const SIZE = 260;
const CX = SIZE / 2;
const CY = SIZE / 2;
const RADIUS = 82;
const LEVELS = 4;

let hoveredIndex = $state<number | null>(null);
let containerEl = $state<HTMLDivElement | null>(null);
let tipPos = $state({ x: 0, y: 0 });

const n = $derived(Math.max(3, data.length));

function pointAt(index: number, ratio: number): { x: number; y: number } {
  const angle = (Math.PI * 2 * index) / n - Math.PI / 2;
  return {
    x: CX + Math.cos(angle) * RADIUS * ratio,
    y: CY + Math.sin(angle) * RADIUS * ratio,
  };
}

const gridRings = $derived(
  Array.from({ length: LEVELS }, (_, idx) => {
    const ratio = (idx + 1) / LEVELS;
    const pts = Array.from({ length: n }, (__, i) => pointAt(i, ratio));
    return {
      ratio,
      pointsAttr: pts
        .map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`)
        .join(" "),
    };
  }),
);

const spokes = $derived(Array.from({ length: n }, (_, i) => pointAt(i, 1)));

const primaryPoints = $derived(
  data.map((d, i) => {
    const ratio = Math.max(0, Math.min(1, d.value / Math.max(1, maxValue)));
    return pointAt(i, ratio);
  }),
);

const primaryPolygon = $derived(
  primaryPoints.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(" "),
);

const hasSecondary = $derived(
  data.some((d) => typeof d.secondaryValue === "number"),
);

const secondaryPoints = $derived(
  hasSecondary
    ? data.map((d, i) => {
        const ratio = Math.max(
          0,
          Math.min(1, (d.secondaryValue ?? 0) / Math.max(1, maxValue)),
        );
        return pointAt(i, ratio);
      })
    : [],
);

const secondaryPolygon = $derived(
  secondaryPoints.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(" "),
);

const labelPositions = $derived(
  data.map((d, i) => {
    const angle = (Math.PI * 2 * i) / n - Math.PI / 2;
    const labelRadius = RADIUS + 24;
    const x = CX + Math.cos(angle) * labelRadius;
    const y = CY + Math.sin(angle) * labelRadius;
    const cos = Math.cos(angle);
    const anchor = Math.abs(cos) < 0.2 ? "middle" : cos > 0 ? "start" : "end";
    return { ...d, x, y, anchor };
  }),
);

function handleVertexEnter(idx: number, pt: { x: number; y: number }) {
  hoveredIndex = idx;
  if (containerEl) {
    const rect = containerEl.getBoundingClientRect();
    tipPos = {
      x: (pt.x / SIZE) * rect.width,
      y: (pt.y / SIZE) * rect.height,
    };
  }
}

const activeDatum = $derived(
  hoveredIndex !== null ? (data[hoveredIndex] ?? null) : null,
);
</script>

<div bind:this={containerEl} class="relative mx-auto w-full max-w-[300px] {className}">
  <svg
    viewBox="0 0 {SIZE} {SIZE}"
    class="h-full w-full overflow-visible"
    role="img"
  >
    <!-- Grid -->
    {#each gridRings as ring}
      {#if gridType === "circle"}
        <circle
          cx={CX}
          cy={CY}
          r={RADIUS * ring.ratio}
          fill="none"
          stroke="var(--border)"
          stroke-width="1"
          stroke-opacity="0.65"
        />
      {:else}
        <polygon
          points={ring.pointsAttr}
          fill="none"
          stroke="var(--border)"
          stroke-width="1"
          stroke-opacity="0.65"
        />
      {/if}
    {/each}

    <!-- Spokes -->
    {#each spokes as spoke}
      <line
        x1={CX}
        y1={CY}
        x2={spoke.x}
        y2={spoke.y}
        stroke="var(--border)"
        stroke-width="1"
        stroke-opacity="0.55"
      />
    {/each}

    <!-- Secondary Polygon (if any) -->
    {#if hasSecondary && secondaryPoints.length >= 3}
      <polygon
        points={secondaryPolygon}
        fill={secondaryColor}
        fill-opacity="0.22"
        stroke={secondaryColor}
        stroke-width="2"
        stroke-linejoin="round"
      />
    {/if}

    <!-- Primary Polygon -->
    {#if primaryPoints.length >= 3}
      <polygon
        points={primaryPolygon}
        fill={primaryColor}
        fill-opacity="0.28"
        stroke={primaryColor}
        stroke-width="2"
        stroke-linejoin="round"
      />
    {/if}

    <!-- Vertex Dots + Hit Targets -->
    {#each primaryPoints as pt, i}
      {#if showDots}
        <circle
          cx={pt.x}
          cy={pt.y}
          r={hoveredIndex === i ? 5 : 3.5}
          fill={primaryColor}
          stroke="var(--card)"
          stroke-width="1.5"
          class="transition-all duration-150"
        />
      {/if}
      <circle
        cx={pt.x}
        cy={pt.y}
        r="12"
        fill="transparent"
        class="cursor-pointer"
        role="button"
        tabindex="-1"
        aria-label={data[i]?.label}
        onmouseenter={() => handleVertexEnter(i, pt)}
        onmouseleave={() => (hoveredIndex = null)}
      />
    {/each}

    <!-- Axis Labels -->
    {#each labelPositions as item, i}
      <g
        role="group"
        class="cursor-pointer"
        onmouseenter={() => handleVertexEnter(i, primaryPoints[i] ?? { x: CX, y: CY })}
        onmouseleave={() => (hoveredIndex = null)}
      >
        {#if showValuesOnLabels}
          <text
            x={item.x}
            y={item.y - 5}
            text-anchor={item.anchor}
            class="fill-foreground font-mono text-[10px] font-semibold tabular-nums"
          >
            {item.displayValue ?? `${item.value}%`}
            {#if item.secondaryDisplay}
              <tspan class="fill-muted-foreground"> / {item.secondaryDisplay}</tspan>
            {/if}
          </text>
          <text
            x={item.x}
            y={item.y + 8}
            text-anchor={item.anchor}
            class="fill-muted-foreground text-[10px] font-medium"
          >
            {item.label}
          </text>
        {:else}
          <text
            x={item.x}
            y={item.y + 3}
            text-anchor={item.anchor}
            class="fill-muted-foreground text-[10px] font-medium"
          >
            {item.label}
          </text>
        {/if}
      </g>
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
            value: activeDatum.displayValue ?? `${activeDatum.value}%`,
            color: primaryColor,
          },
          ...(hasSecondary && secondaryLabel
            ? [
                {
                  label: secondaryLabel,
                  value:
                    activeDatum.secondaryDisplay ??
                    `${activeDatum.secondaryValue ?? 0}`,
                  color: secondaryColor,
                },
              ]
            : []),
        ]
      : []}
  />
</div>
