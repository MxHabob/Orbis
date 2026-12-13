<!--
  @component OrbisBrandMark
  Displays the Orbis logo alongside the "Orbis ERP" wordmark with a subtle, smooth shimmer.
  Double-clicking opens the About / App Info dialog.
-->
<script lang="ts">
import { Logo } from "@orbis/icons";
import { AboutDialog } from "$lib/features/system";

let {
  size = 52,
  class: className = "",
}: {
  size?: number;
  class?: string;
} = $props();

let isAboutOpen = $state(false);
</script>

<div
  class="orbis-brand-shimmer inline-flex items-center gap-3.5 text-foreground/85 select-none cursor-pointer {className}"
  dir="ltr"
  role="button"
  tabindex="-1"
  ondblclick={() => (isAboutOpen = true)}
>
  <Logo {size} class="shrink-0" />
  <span class="text-2xl font-semibold tracking-tight">Orbis ERP</span>
</div>

<AboutDialog bind:open={isAboutOpen} />

<style>
  .orbis-brand-shimmer {
    -webkit-mask-image: linear-gradient(
      110deg,
      rgba(0, 0, 0, 0.7) 25%,
      rgba(0, 0, 0, 1) 50%,
      rgba(0, 0, 0, 0.7) 75%
    );
    mask-image: linear-gradient(
      110deg,
      rgba(0, 0, 0, 0.7) 25%,
      rgba(0, 0, 0, 1) 50%,
      rgba(0, 0, 0, 0.7) 75%
    );
    -webkit-mask-size: 200% 100%;
    mask-size: 200% 100%;
    animation: orbis-brand-shimmer 1.8s linear infinite;
  }

  @keyframes orbis-brand-shimmer {
    0% {
      -webkit-mask-position: 100% 0;
      mask-position: 100% 0;
    }
    100% {
      -webkit-mask-position: -100% 0;
      mask-position: -100% 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .orbis-brand-shimmer {
      animation: none;
      -webkit-mask-image: none;
      mask-image: none;
    }
  }
</style>
