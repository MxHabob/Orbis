<!--
  @component PreparingHeadline
  Text-only OOBE-style headline with an unhurried, overlapping crossfade.
-->
<script lang="ts">
import { cubicOut, sineInOut } from "svelte/easing";
import { fly } from "svelte/transition";

let {
  text,
  transitionKey,
  dir = "auto",
}: {
  text: string;
  transitionKey: number | string;
  dir?: "rtl" | "ltr" | "auto";
} = $props();

const prefersReducedMotion =
  typeof window !== "undefined" &&
  window.matchMedia("(prefers-reduced-motion: reduce)").matches;

const inParams = prefersReducedMotion
  ? { y: 0, duration: 0, delay: 0 }
  : { y: 10, duration: 950, delay: 120, easing: cubicOut, opacity: 0 };

const outParams = prefersReducedMotion
  ? { y: 0, duration: 0 }
  : { y: -8, duration: 750, easing: sineInOut, opacity: 0 };
</script>

<div class="grid min-h-28 w-full max-w-3xl place-items-center">
  {#key transitionKey}
    <h1
      in:fly={inParams}
      out:fly={outParams}
      class="col-start-1 row-start-1 text-3xl font-bold leading-snug tracking-tight text-foreground sm:text-5xl md:text-6xl"
      {dir}
    >
      {text}
    </h1>
  {/key}
</div>
