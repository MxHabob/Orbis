import { preferencesService } from "../preferences/preferences.svelte";

export type SoundCue =
  | "success"
  | "error"
  | "warning"
  | "info"
  | "notification"
  | "update"
  | "ai";

export type SoundCategory = "toasts" | "tasks" | "notifications" | "updates";

export interface SoundToneStep {
  frequency: number;
  durationMs: number;
  delayMs: number;
  type?: OscillatorType;
}

export interface SoundDriver {
  readonly isSupported: boolean;
  playSteps(steps: SoundToneStep[], volume: number): void;
  stop?(): void;
}

const CUE_PATTERNS: Record<SoundCue, SoundToneStep[]> = {
  success: [
    { frequency: 587.33, durationMs: 70, delayMs: 0, type: "sine" },
    { frequency: 880, durationMs: 115, delayMs: 60, type: "sine" },
  ],
  error: [
    { frequency: 329.63, durationMs: 85, delayMs: 0, type: "triangle" },
    { frequency: 246.94, durationMs: 130, delayMs: 80, type: "triangle" },
  ],
  warning: [
    { frequency: 440, durationMs: 60, delayMs: 0, type: "sine" },
    { frequency: 440, durationMs: 60, delayMs: 85, type: "sine" },
  ],
  info: [{ frequency: 523.25, durationMs: 65, delayMs: 0, type: "sine" }],
  notification: [
    { frequency: 659.25, durationMs: 70, delayMs: 0, type: "sine" },
    { frequency: 987.77, durationMs: 130, delayMs: 65, type: "sine" },
  ],
  update: [
    { frequency: 523.25, durationMs: 65, delayMs: 0, type: "sine" },
    { frequency: 659.25, durationMs: 65, delayMs: 65, type: "sine" },
    { frequency: 783.99, durationMs: 120, delayMs: 130, type: "sine" },
  ],
  ai: [
    { frequency: 698.46, durationMs: 60, delayMs: 0, type: "sine" },
    { frequency: 880, durationMs: 105, delayMs: 60, type: "sine" },
  ],
};

class WebAudioSoundDriver implements SoundDriver {
  private ctx: AudioContext | null = null;
  private masterGain: GainNode | null = null;
  private activeOscillators = new Set<OscillatorNode>();
  private unlockBound = false;

  get isSupported(): boolean {
    if (typeof window === "undefined") return false;
    return (
      typeof window.AudioContext !== "undefined" ||
      typeof (window as unknown as { webkitAudioContext?: typeof AudioContext })
        .webkitAudioContext !== "undefined"
    );
  }

  private ensureContext(): AudioContext | null {
    if (!this.isSupported) return null;
    if (!this.ctx) {
      const Ctor =
        window.AudioContext ||
        (window as unknown as { webkitAudioContext: typeof AudioContext })
          .webkitAudioContext;
      this.ctx = new Ctor();
      this.masterGain = this.ctx.createGain();
      this.masterGain.connect(this.ctx.destination);
    }
    if (!this.unlockBound && typeof window !== "undefined") {
      this.unlockBound = true;
      const unlock = () => {
        if (this.ctx && this.ctx.state === "suspended") {
          void this.ctx.resume().catch(() => {});
        }
      };
      window.addEventListener("pointerdown", unlock, { passive: true });
      window.addEventListener("keydown", unlock, { passive: true });
    }
    if (this.ctx.state === "suspended") {
      void this.ctx.resume().catch(() => {});
    }
    return this.ctx;
  }

  stop(): void {
    const ctx = this.ctx;
    if (!ctx || this.activeOscillators.size === 0) return;
    const now = ctx.currentTime;
    for (const osc of this.activeOscillators) {
      try {
        osc.stop(now + 0.015);
      } catch {
        // Ignore already-stopped oscillator
      }
    }
    this.activeOscillators.clear();
  }

  playSteps(steps: SoundToneStep[], volume: number): void {
    const ctx = this.ensureContext();
    const master = this.masterGain;
    if (!ctx || !master) return;

    // Interrupt previous cue cleanly so rapid clicks never overlap or clip.
    this.stop();

    const now = ctx.currentTime;
    const gainPeak = Math.max(0.015, Math.min(0.22, volume * 0.22));
    master.gain.cancelScheduledValues(now);
    master.gain.setValueAtTime(gainPeak, now);

    const baseTime = now + 0.012;
    for (const step of steps) {
      const start = baseTime + step.delayMs / 1000;
      const end = start + step.durationMs / 1000;
      const osc = ctx.createOscillator();
      const env = ctx.createGain();

      osc.type = step.type ?? "sine";
      osc.frequency.setValueAtTime(step.frequency, start);

      env.gain.setValueAtTime(0.0001, start);
      env.gain.linearRampToValueAtTime(1, start + 0.012);
      env.gain.exponentialRampToValueAtTime(0.0001, end);

      osc.connect(env);
      env.connect(master);

      this.activeOscillators.add(osc);
      osc.onended = () => {
        this.activeOscillators.delete(osc);
        osc.disconnect();
        env.disconnect();
      };

      osc.start(start);
      osc.stop(end + 0.02);
    }
  }
}

const DEFAULT_COOLDOWN_MS = 350;
const GLOBAL_MIN_GAP_MS = 140;
const FORCE_MIN_GAP_MS = 70;

export class SoundEngine {
  private readonly driver: SoundDriver;
  private readonly now: () => number;
  private lastPlayedAt = new Map<string, number>();
  private lastAnyPlayedAt = 0;
  private lastForcePlayedAt = 0;

  constructor(
    driver: SoundDriver = new WebAudioSoundDriver(),
    now: () => number = () => Date.now(),
  ) {
    this.driver = driver;
    this.now = now;
  }

  get isSupported(): boolean {
    return this.driver.isSupported;
  }

  get enabled(): boolean {
    return preferencesService.get("device.sound.enabled");
  }

  get volume(): number {
    return preferencesService.get("device.sound.volume");
  }

  get toastsEnabled(): boolean {
    return preferencesService.get("device.sound.toasts");
  }

  get tasksEnabled(): boolean {
    return preferencesService.get("device.sound.tasks");
  }

  get notificationsEnabled(): boolean {
    return preferencesService.get("device.sound.notifications");
  }

  get updatesEnabled(): boolean {
    return preferencesService.get("device.sound.updates");
  }

  setEnabled(value: boolean): void {
    preferencesService.set("device.sound.enabled", value, undefined, {
      immediate: true,
    });
    if (!value) {
      this.driver.stop?.();
    }
  }

  setVolume(value: number): void {
    preferencesService.set(
      "device.sound.volume",
      Math.max(0, Math.min(1, value)),
      undefined,
      { immediate: true },
    );
  }

  setCategoryEnabled(category: SoundCategory, value: boolean): void {
    const key =
      category === "toasts"
        ? "device.sound.toasts"
        : category === "tasks"
          ? "device.sound.tasks"
          : category === "notifications"
            ? "device.sound.notifications"
            : "device.sound.updates";
    preferencesService.set(key, value, undefined, { immediate: true });
  }

  isCategoryEnabled(category: SoundCategory): boolean {
    if (!this.enabled || this.volume <= 0) return false;
    if (category === "toasts") return this.toastsEnabled;
    if (category === "tasks") return this.tasksEnabled;
    if (category === "notifications") return this.notificationsEnabled;
    return this.updatesEnabled;
  }

  play(
    cue: SoundCue,
    options: {
      category?: SoundCategory;
      force?: boolean;
      dedupeKey?: string;
      cooldownMs?: number;
    } = {},
  ): boolean {
    if (!this.driver.isSupported) return false;
    if (!options.force) {
      if (options.category && !this.isCategoryEnabled(options.category)) {
        return false;
      }
      if (!options.category && (!this.enabled || this.volume <= 0)) {
        return false;
      }
    }

    const now = this.now();
    if (options.force) {
      if (now - this.lastForcePlayedAt < FORCE_MIN_GAP_MS) {
        return false;
      }
      this.lastForcePlayedAt = now;
    } else {
      if (now - this.lastAnyPlayedAt < GLOBAL_MIN_GAP_MS) {
        return false;
      }
      const key = options.dedupeKey ?? `${options.category ?? "global"}:${cue}`;
      const cooldown = options.cooldownMs ?? DEFAULT_COOLDOWN_MS;
      const prev = this.lastPlayedAt.get(key) ?? 0;
      if (now - prev < cooldown) {
        return false;
      }
      this.lastPlayedAt.set(key, now);
      if (this.lastPlayedAt.size > 32) {
        for (const [k, ts] of this.lastPlayedAt) {
          if (now - ts >= DEFAULT_COOLDOWN_MS * 2) {
            this.lastPlayedAt.delete(k);
          }
        }
      }
      this.lastAnyPlayedAt = now;
    }

    const steps = CUE_PATTERNS[cue];
    this.driver.playSteps(steps, Math.max(0.1, this.volume));
    return true;
  }

  playForToast(variant: string): boolean {
    if (
      variant === "spinner" ||
      variant === "progress" ||
      variant === "default"
    ) {
      return false;
    }
    const cue: SoundCue =
      variant === "success"
        ? "success"
        : variant === "error" || variant === "destructive"
          ? "error"
          : variant === "warning"
            ? "warning"
            : variant === "ai"
              ? "ai"
              : "info";
    return this.play(cue, { category: "toasts" });
  }
}

export const soundEngine = new SoundEngine();
