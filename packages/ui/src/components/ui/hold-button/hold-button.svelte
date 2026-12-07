<script lang="ts">
import type { Snippet } from "svelte";
import { onDestroy } from "svelte";
import { cn } from "../../../utils.js";
import {
  buttonVariants,
  type ButtonSize,
  type ButtonVariant,
} from "../button/variants.js";

let {
  class: className,
  variant = "destructive",
  size = "default",
  duration = 1200,
  disabled = false,
  type = "button",
  onComplete,
  onCancel,
  children,
  ...restProps
}: {
  class?: string;
  variant?: ButtonVariant;
  size?: ButtonSize;
  duration?: number;
  disabled?: boolean;
  type?: "button" | "submit" | "reset";
  onComplete?: () => void | Promise<void>;
  onCancel?: () => void;
  children?: Snippet<[{ holding: boolean; progress: number }]>;
  [key: string]: unknown;
} = $props();

let holding = $state(false);
let progress = $state(0);
let completed = false;
let rafId: number | null = null;
let startTime = 0;

function stopFrameLoop() {
  if (rafId !== null && typeof cancelAnimationFrame !== "undefined") {
    cancelAnimationFrame(rafId);
    rafId = null;
  }
}

function resetHold(notifyCancel = false) {
  const wasHolding = holding;
  stopFrameLoop();
  holding = false;
  progress = 0;
  if (wasHolding && !completed && notifyCancel) {
    onCancel?.();
  }
}

function tickFrame(now: number) {
  if (!holding) return;
  const elapsed = now - startTime;
  const safeDuration = Math.max(200, duration);
  const next = Math.min(100, (elapsed / safeDuration) * 100);
  progress = next;

  if (next >= 100) {
    completed = true;
    stopFrameLoop();
    holding = false;
    progress = 0;
    void onComplete?.();
    return;
  }

  rafId = requestAnimationFrame(tickFrame);
}

function startHold() {
  if (disabled || holding) return;
  completed = false;
  holding = true;
  progress = 0;
  startTime = performance.now();
  rafId = requestAnimationFrame(tickFrame);
}

function handlePointerDown(event: PointerEvent) {
  if (disabled || event.button !== 0) return;
  (event.currentTarget as HTMLElement | null)?.setPointerCapture?.(
    event.pointerId,
  );
  startHold();
}

function handlePointerEnd() {
  if (holding) {
    resetHold(true);
  }
}

function handleKeyDown(event: KeyboardEvent) {
  if (disabled) return;
  if ((event.key === " " || event.key === "Enter") && !event.repeat) {
    event.preventDefault();
    startHold();
  }
}

function handleKeyUp(event: KeyboardEvent) {
  if (event.key === " " || event.key === "Enter") {
    event.preventDefault();
    if (holding) {
      resetHold(true);
    }
  }
}

onDestroy(() => {
  stopFrameLoop();
});
</script>

<button
  {type}
  {disabled}
  data-slot="hold-button"
  class={cn(
    buttonVariants({ variant, size }),
    "relative overflow-hidden select-none touch-none whitespace-nowrap transition-transform active:scale-[0.98]",
    className,
  )}
  onpointerdown={handlePointerDown}
  onpointerup={handlePointerEnd}
  onpointercancel={handlePointerEnd}
  onlostpointercapture={handlePointerEnd}
  onkeydown={handleKeyDown}
  onkeyup={handleKeyUp}
  onblur={() => resetHold(true)}
  {...restProps}
>
  <span
    role="progressbar"
    aria-hidden={!holding}
    aria-valuenow={Math.round(progress)}
    aria-valuemin={0}
    aria-valuemax={100}
    class="pointer-events-none absolute inset-y-0 inset-s-0 bg-white/25 transition-none"
    style="width: {progress}%"
  ></span>
  <span class="relative z-10 inline-flex items-center gap-1.5">
    {@render children?.({ holding, progress })}
  </span>
</button>
