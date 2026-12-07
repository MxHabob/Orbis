// ── Theme Store ──────────────────────────────────────────────────────
// Svelte 5 Runes-based theme management (light/dark/system).

import { preferencesService } from "$lib/core/preferences/preferences.svelte";
import type { ThemeMode } from "$lib/core/preferences/schema";

type Theme = ThemeMode;

class ThemeStore {
  current = $state<Theme>("system");
  private systemDark = $state(false);

  resolved = $derived<"light" | "dark">(
    this.current === "system"
      ? this.systemDark
        ? "dark"
        : "light"
      : this.current,
  );

  constructor() {
    if (typeof window !== "undefined") {
      this.systemDark = window.matchMedia(
        "(prefers-color-scheme: dark)",
      ).matches;
    }
    this.restore();
  }

  set(theme: Theme) {
    this.current = theme;
    this.applyToDOM();
    preferencesService.set("device.theme", theme, undefined, {
      immediate: true,
    });
  }

  toggle() {
    this.set(this.resolved === "dark" ? "light" : "dark");
  }

  restore() {
    this.current = preferencesService.get("device.theme");
    this.applyToDOM();
  }

  applyToDOM() {
    if (typeof document === "undefined") return;
    document.documentElement.classList.toggle("dark", this.resolved === "dark");
  }

  /** Keep the selected system theme in sync while the app is open. */
  watchSystem() {
    const query = window.matchMedia("(prefers-color-scheme: dark)");
    const update = () => {
      this.systemDark = query.matches;
      this.applyToDOM();
    };
    update();
    query.addEventListener("change", update);
    return () => query.removeEventListener("change", update);
  }
}

export const themeStore = new ThemeStore();
