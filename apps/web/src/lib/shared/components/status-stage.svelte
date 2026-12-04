<!--
  @component StatusStage
  Full-viewport OOBE-style status stage.
-->
<script module lang="ts">
export type { StatusStageMode } from "./status-stage/types";
</script>

<script lang="ts">
import { createPhaseRotator } from "./status-stage/phase-rotator.svelte";
import PreparingHeadline from "./status-stage/preparing-headline.svelte";
import {
  DEFAULT_PHASE_INTERVAL_MS,
  type StatusStageProps,
} from "./status-stage/types";

let {
  status,
  phases = [],
  phaseIntervalMs = DEFAULT_PHASE_INTERVAL_MS,
  fullscreen = false,
  title = "",
  dir = "auto",
  class: className = "",
  children,
}: StatusStageProps = $props();

const rotator = createPhaseRotator({
  getActive: () => status === "preparing",
  getCount: () => phases.length,
  getIntervalMs: () => phaseIntervalMs,
});

const activeHeading = $derived(
  status === "preparing" ? (phases[rotator.index] ?? title) : title,
);
</script>

<section
  class={fullscreen
    ? `fixed inset-0 z-50 flex flex-col items-center justify-center overflow-y-auto bg-background px-6 py-10 text-center ${className}`
    : `relative mx-auto flex min-h-[64vh] max-w-4xl flex-col items-center justify-center px-4 py-10 text-center ${className}`}
  role="status"
  aria-live="polite"
>
  {#if status === "preparing"}
    <PreparingHeadline
      text={activeHeading}
      transitionKey={rotator.index}
      {dir}
    />
  {:else}
    {#if activeHeading}
      <h1
        class="max-w-4xl text-4xl font-bold leading-snug tracking-tight text-foreground sm:text-5xl md:text-6xl"
        {dir}
      >
        {activeHeading}
      </h1>
    {/if}
    {#if children}
      {@render children()}
    {/if}
  {/if}
</section>
