// ── Theme Store ──────────────────────────────────────────────────────
// Svelte 5 Runes-based theme management (light/dark/system).

type Theme = "light" | "dark" | "system";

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
    try {
      localStorage.setItem("orbis_theme", theme);
    } catch (error) {
      console.error("Failed to save theme preference:", error);
    }
  }

  toggle() {
    this.set(this.resolved === "dark" ? "light" : "dark");
  }

  restore() {
    try {
      const saved = localStorage.getItem("orbis_theme");
      if (saved === "light" || saved === "dark" || saved === "system") {
        this.current = saved;
      }
    } catch {
      // SSR or localStorage unavailable
    }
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
