import type { Snippet } from "svelte";

export type StatusStageMode = "preparing" | "complete" | "error";

export const DEFAULT_PHASE_INTERVAL_MS = 5000;

export interface StatusStageProps {
  status: StatusStageMode;
  phases?: string[];
  activePhaseIndex?: number;
  phaseIntervalMs?: number;
  fullscreen?: boolean;
  title?: string;
  dir?: "rtl" | "ltr" | "auto";
  class?: string;
  children?: Snippet;
}
