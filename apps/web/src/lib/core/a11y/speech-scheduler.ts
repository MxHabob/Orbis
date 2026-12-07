import type { SpeechDriver, SpeechSpeakOptions } from "./speech-driver";

export type SpeechPriority = "interrupt" | "queue" | "drop";

export interface SpeechRequest {
  text: string;
  priority?: SpeechPriority;
  dedupeKey?: string;
  debounceMs?: number;
  options?: SpeechSpeakOptions;
}

/**
 * Coordinates speech timing independently of UI/Grid components:
 * - Debounces rapid keyboard navigation
 * - Cancels stale queued utterances on interrupt
 * - Deduplicates repeated announcements within a short window
 */
export class SpeechScheduler {
  private pendingTimer: ReturnType<typeof setTimeout> | null = null;
  private lastDedupeKey = "";
  private lastSpokenAt = 0;

  constructor(
    private readonly driver: SpeechDriver,
    private readonly dedupeWindowMs = 250,
    private readonly nowFn: () => number = () => Date.now(),
  ) {}

  schedule(request: SpeechRequest): void {
    const text = request.text.trim();
    if (!text || !this.driver.isSupported) return;

    const priority = request.priority ?? "interrupt";
    const debounceMs = request.debounceMs ?? 0;

    if (request.dedupeKey) {
      const elapsed = this.nowFn() - this.lastSpokenAt;
      if (
        request.dedupeKey === this.lastDedupeKey &&
        elapsed >= 0 &&
        elapsed < this.dedupeWindowMs
      ) {
        return;
      }
    }

    if (priority === "drop" && this.pendingTimer !== null) {
      return;
    }

    if (priority === "interrupt" && this.pendingTimer !== null) {
      clearTimeout(this.pendingTimer);
      this.pendingTimer = null;
    }

    const execute = () => {
      this.pendingTimer = null;
      if (priority === "interrupt") {
        this.driver.cancel();
      }
      if (request.dedupeKey) {
        this.lastDedupeKey = request.dedupeKey;
        this.lastSpokenAt = this.nowFn();
      }
      this.driver.speak(text, request.options);
    };

    if (debounceMs > 0) {
      this.pendingTimer = setTimeout(execute, debounceMs);
    } else {
      execute();
    }
  }

  cancelAll(): void {
    if (this.pendingTimer !== null) {
      clearTimeout(this.pendingTimer);
      this.pendingTimer = null;
    }
    this.driver.cancel();
  }
}
