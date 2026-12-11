// ── Unsaved Changes Guard ────────────────────────────────────────────
// Provides navigation, tab-close, and window-close protection for forms/grids
// with unsaved changes. Supports tab-scoped draft preservation so opening a new
// tab or switching tabs does not interrupt the user.

import { beforeNavigate, goto } from "$app/navigation";
import { page } from "$app/state";
import * as m from "$lib/paraglide/messages";
import { onMount, onDestroy } from "svelte";
import { confirmStore } from "./confirm.svelte";
import { tabsStore } from "./tabs.svelte";

function isTauriAvailable(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export interface UnsavedGuardOptions {
  /** Title shown in the confirmation dialog */
  title?: string;
  /** Description shown in the confirmation dialog */
  description?: string;
  /** Text for the "save & continue" button (shown when `onSave` is provided) */
  saveText?: string;
  /** Text for the "discard" button */
  discardText?: string;
  /** Text for the "stay" / cancel button */
  stayText?: string;
  /**
   * When true, opening a new tab or switching tabs preserves the draft in the
   * background (marking the tab with a dirty dot) without interrupting the user.
   */
  preserveDraftOnTabSwitch?: boolean;
  tabId?: string;
  /** Optional save callback; returns true (or resolves) if save succeeded */
  onSave?: () => Promise<boolean | void> | boolean | void;
  /** Optional callback to clear any tab-scoped draft when discarding */
  onDiscard?: () => void;
}

/**
 * Creates an unsaved-changes guard that blocks destructive navigation, tab close,
 * and window close when dirty. Must be called during component initialization.
 */
export function useUnsavedGuard(options: UnsavedGuardOptions = {}) {
  let isDirty = $state(false);
  let unlistenWindowClose: (() => void) | null = null;
  let unregisterTabGuard: (() => void) | null = null;
  let boundTabId = options.tabId ?? tabsStore.activeTabId;
  const boundOrgId = String(page.params.orgId || "");

  let pendingConfirmation: Promise<boolean> | null = null;

  function confirmLeave(): Promise<boolean> {
    if (!isDirty) return Promise.resolve(true);
    pendingConfirmation ??= promptToLeave().finally(() => {
      pendingConfirmation = null;
    });
    return pendingConfirmation;
  }

  async function promptToLeave(): Promise<boolean> {
    const title = options.title ?? m.common_unsaved_changes();
    const description = options.description ?? m.common_unsaved_changes_desc();
    const discardText = options.discardText ?? m.common_unsaved_discard();
    const stayText = options.stayText ?? m.common_unsaved_stay();

    if (options.onSave) {
      const choice = await confirmStore.promptChoice({
        title,
        description,
        confirmText: options.saveText ?? m.common_unsaved_save_and_continue(),
        secondaryText: discardText,
        secondaryVariant: "destructive",
        cancelText: stayText,
        variant: "default",
        forceCustomDialog: true,
      });

      if (choice === "confirm") {
        const result = await options.onSave();
        if (result === false) return false;
        setDirty(false);
        return true;
      }
      if (choice === "secondary") {
        options.onDiscard?.();
        setDirty(false);
        return true;
      }
      return false;
    }

    const shouldDiscard = await confirmStore.prompt({
      title,
      description,
      confirmText: discardText,
      cancelText: stayText,
      variant: "destructive",
      requireHold: false,
    });

    if (shouldDiscard) {
      options.onDiscard?.();
      setDirty(false);
      return true;
    }
    return false;
  }

  function setDirty(dirty: boolean) {
    isDirty = dirty;
    if (boundTabId) {
      tabsStore.setTabDirty(boundOrgId, boundTabId, dirty);
    }
  }

  function bindTab(tabId: string) {
    unregisterTabGuard?.();
    boundTabId = tabId;
    unregisterTabGuard = tabId
      ? tabsStore.registerGuard(tabId, {
          isDirty: () => isDirty,
          preserveDraftOnTabSwitch: options.preserveDraftOnTabSwitch,
          confirmLeave,
          onDiscard: options.onDiscard,
        })
      : null;
  }

  bindTab(boundTabId);

  // ── SvelteKit navigation guard ─────────────────────────────────
  beforeNavigate(async (navigation) => {
    if (!isDirty) return;

    // Allow switching/opening tabs seamlessly when draft preservation is enabled
    if (options.preserveDraftOnTabSwitch && tabsStore.isTabSwitchInProgress()) {
      return;
    }

    navigation.cancel();

    // Browser unloads without a destination use the browser's native confirmation.
    const target = navigation.to;
    if (!target || pendingConfirmation) return;

    if (await confirmLeave()) {
      if (target.route.id === null) {
        window.location.href = target.url.href;
      } else {
        void goto(target.url);
      }
    }
  });

  // ── Tauri window close guard ───────────────────────────────────
  onMount(async () => {
    if (!isTauriAvailable()) return;

    try {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      const win = getCurrentWindow();

      unlistenWindowClose = await win.onCloseRequested(async (event) => {
        if (!isDirty) return;

        event.preventDefault();
        const shouldClose = await confirmLeave();
        if (shouldClose) {
          await win.close();
        }
      });
    } catch {
      // Tauri not available or capability not granted — silently skip
    }
  });

  onDestroy(() => {
    unlistenWindowClose?.();
    unlistenWindowClose = null;
    unregisterTabGuard?.();
    unregisterTabGuard = null;
  });

  return {
    get isDirty() {
      return isDirty;
    },
    bindTab,
    setDirty,
    /** Mark the form as clean (e.g., after a successful save) */
    markClean() {
      setDirty(false);
    },
    /** Mark the form as dirty (e.g., after any field change) */
    markDirty() {
      setDirty(true);
    },
  };
}
