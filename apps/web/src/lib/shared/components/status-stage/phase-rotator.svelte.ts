import { DEFAULT_PHASE_INTERVAL_MS } from "./types";

interface PhaseRotatorOptions {
  getActive: () => boolean;
  getCount: () => number;
  getIntervalMs?: () => number;
}

/**
 * Manages calm, periodic rotation across status phrases.
 * Resets cleanly to index 0 whenever rotation becomes inactive or the list changes.
 */
export function createPhaseRotator(options: PhaseRotatorOptions) {
  let index = $state(0);

  $effect(() => {
    const active = options.getActive();
    const count = options.getCount();
    const intervalMs = Math.max(
      1000,
      options.getIntervalMs?.() ?? DEFAULT_PHASE_INTERVAL_MS,
    );

    if (!active || count <= 1) {
      index = 0;
      return;
    }

    const timer = setInterval(() => {
      index = (index + 1) % count;
    }, intervalMs);

    return () => clearInterval(timer);
  });

  return {
    get index() {
      return index;
    },
  };
}
