// ── Global Confirm Store ─────────────────────────────────────────────
// Svelte 5 Runes-based store for managing imperative global confirmation dialogs.
// This allows any part of the app to await a user confirmation seamlessly.
//
// Architecture:
// - Feature code calls `confirmStore.prompt(options)` and awaits a boolean.
// - For SIMPLE destructive confirmations, we use the native OS dialog via Tauri
//   when running inside the desktop shell. This gives a true native feel.
// - For COMPLEX confirmations (custom UI, forms, multi-step), or when Tauri
//   is unavailable, the GlobalConfirmDialog component renders the custom overlay.
// - Feature code does NOT know which path is taken. The abstraction owns that.

import * as m from "$lib/paraglide/messages";

export type ConfirmChoice = "confirm" | "secondary" | "cancel";

export type ConfirmOptions = {
  title: string;
  description: string;
  confirmText: string;
  secondaryText?: string;
  cancelText?: string;
  variant?:
    | "default"
    | "destructive"
    | "outline"
    | "secondary"
    | "ghost"
    | "link";
  secondaryVariant?:
    | "default"
    | "destructive"
    | "outline"
    | "secondary"
    | "ghost"
    | "link";
  requireMfa?: boolean; // Future expansion
  /**
   * When true, renders a press-and-hold confirmation button for sensitive/irreversible actions.
   */
  requireHold?: boolean;
  /** Duration in milliseconds for press-and-hold confirmation (default: 1200ms). */
  holdDurationMs?: number;
  /**
   * When true, forces the custom Orbis dialog even if Tauri native is available.
   * Use for confirmations that need rich UI (previews, forms, etc.).
   */
  forceCustomDialog?: boolean;
};

class ConfirmStore {
  isOpen = $state(false);
  options = $state<ConfirmOptions | null>(null);
  private resolvePromise: ((value: ConfirmChoice) => void) | null = null;

  async promptChoice(options: ConfirmOptions): Promise<ConfirmChoice> {
    this.options = {
      ...options,
      requireHold:
        options.requireHold ??
        (options.variant === "destructive" && !options.secondaryText),
    };
    this.isOpen = true;

    return new Promise((resolve) => {
      this.resolvePromise = resolve;
    });
  }

  async prompt(options: ConfirmOptions): Promise<boolean> {
    const choice = await this.promptChoice(options);
    return choice === "confirm";
  }

  respond(result: boolean | ConfirmChoice) {
    const choice: ConfirmChoice =
      typeof result === "boolean" ? (result ? "confirm" : "cancel") : result;
    if (this.resolvePromise) {
      this.resolvePromise(choice);
      this.resolvePromise = null;
    }
    this.isOpen = false;
  }

  /**
   * Prompts the user with a standardized version conflict (optimistic lock 409) dialog.
   * Returns true if the user confirmed reloading data.
   */
  async promptVersionConflict(message?: string): Promise<boolean> {
    return this.prompt({
      title: m.shared_ui_version_conflict_title(),
      description: message || m.shared_ui_version_conflict_description(),
      confirmText: m.shared_ui_reload_latest_data(),
      cancelText: m.common_action_cancel(),
      variant: "default",
      forceCustomDialog: true,
    });
  }
}

export const confirmStore = new ConfirmStore();
