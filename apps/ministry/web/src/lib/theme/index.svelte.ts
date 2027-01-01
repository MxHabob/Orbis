export type ThemeMode = "light" | "dark" | "system";

const STORAGE_KEY = "orbis_ministry_theme";

function loadInitialTheme(): ThemeMode {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved === "light" || saved === "dark" || saved === "system")
      return saved;
  } catch {
    // ignore
  }
  return "system";
}

let mode = $state<ThemeMode>(loadInitialTheme());

function resolveDark(m: ThemeMode): boolean {
  if (m === "dark") return true;
  if (m === "light") return false;
  if (typeof window !== "undefined") {
    return window.matchMedia("(prefers-color-scheme: dark)").matches;
  }
  return false;
}

function applyTheme(m: ThemeMode) {
  if (typeof document !== "undefined") {
    document.documentElement.classList.toggle("dark", resolveDark(m));
  }
}

applyTheme(mode);

export function getThemeMode(): ThemeMode {
  return mode;
}

export function isDark(): boolean {
  return resolveDark(mode);
}

export function setThemeMode(next: ThemeMode) {
  mode = next;
  applyTheme(next);
  try {
    localStorage.setItem(STORAGE_KEY, next);
  } catch {
    // ignore
  }
}

export function toggleTheme() {
  setThemeMode(resolveDark(mode) ? "light" : "dark");
}
