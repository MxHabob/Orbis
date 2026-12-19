// ── Theme Store ──────────────────────────────────────────────────────
// Svelte 5 Runes-based theme management (light/dark/system + CSS theme packs).

import { asset } from "$app/paths";
import { preferencesService } from "#lib/core/preferences/preferences.svelte";
import type { ThemeMode, ThemePackId } from "#lib/core/preferences/schema";
import * as m from "#lib/paraglide/messages";

type Theme = ThemeMode;

export type ThemePackMeta = {
  id: ThemePackId;
  label: () => string;
  description: () => string;
  swatches: {
    light: {
      bg: string;
      sidebar: string;
      card: string;
      primary: string;
      border: string;
    };
    dark: {
      bg: string;
      sidebar: string;
      card: string;
      primary: string;
      border: string;
    };
  };
};

export const THEME_PACKS: readonly ThemePackMeta[] = [
  {
    id: "orbis-modern",
    label: () => m.appearance_theme_orbis_modern_label(),
    description: () => m.appearance_theme_orbis_modern_desc(),
    swatches: {
      light: {
        bg: "#f8f8f8",
        sidebar: "#f3f3f3",
        card: "#ffffff",
        primary: "#5b47b0",
        border: "#dcdcdc",
      },
      dark: {
        bg: "#181818",
        sidebar: "#181818",
        card: "#1f1f1f",
        primary: "#6d56c8",
        border: "#333333",
      },
    },
  },
  {
    id: "midnight-slate",
    label: () => m.appearance_theme_midnight_slate_label(),
    description: () => m.appearance_theme_midnight_slate_desc(),
    swatches: {
      light: {
        bg: "#f5f7fa",
        sidebar: "#eef2f6",
        card: "#ffffff",
        primary: "#2b548a",
        border: "#d4dce6",
      },
      dark: {
        bg: "#141820",
        sidebar: "#161b24",
        card: "#1b212b",
        primary: "#3d6ba6",
        border: "#2e3747",
      },
    },
  },
  {
    id: "emerald-academy",
    label: () => m.appearance_theme_emerald_academy_label(),
    description: () => m.appearance_theme_emerald_academy_desc(),
    swatches: {
      light: {
        bg: "#f5f7f6",
        sidebar: "#eef2f0",
        card: "#ffffff",
        primary: "#276758",
        border: "#d2dcd7",
      },
      dark: {
        bg: "#151a18",
        sidebar: "#171d1b",
        card: "#1c2220",
        primary: "#337d6b",
        border: "#2f3b37",
      },
    },
  },
  {
    id: "warm-sand",
    label: () => m.appearance_theme_warm_sand_label(),
    description: () => m.appearance_theme_warm_sand_desc(),
    swatches: {
      light: {
        bg: "#f7f5f0",
        sidebar: "#f0ede6",
        card: "#fffefd",
        primary: "#8c542b",
        border: "#d9d3c7",
      },
      dark: {
        bg: "#1a1816",
        sidebar: "#171513",
        card: "#221f1c",
        primary: "#9e6336",
        border: "#3a352f",
      },
    },
  },
  {
    id: "github-primer",
    label: () => m.appearance_theme_github_primer_label(),
    description: () => m.appearance_theme_github_primer_desc(),
    swatches: {
      light: {
        bg: "#f5f7f9",
        sidebar: "#eef1f4",
        card: "#ffffff",
        primary: "#3a5f82",
        border: "#d3d9e0",
      },
      dark: {
        bg: "#16181c",
        sidebar: "#181a1f",
        card: "#1d2025",
        primary: "#4c779e",
        border: "#313640",
      },
    },
  },
  {
    id: "tokyo-night",
    label: () => m.appearance_theme_tokyo_night_label(),
    description: () => m.appearance_theme_tokyo_night_desc(),
    swatches: {
      light: {
        bg: "#f3f4f8",
        sidebar: "#eceef4",
        card: "#ffffff",
        primary: "#46578c",
        border: "#cfd3e0",
      },
      dark: {
        bg: "#171820",
        sidebar: "#15161d",
        card: "#1e202b",
        primary: "#576aa6",
        border: "#323647",
      },
    },
  },
  {
    id: "catppuccin",
    label: () => m.appearance_theme_catppuccin_label(),
    description: () => m.appearance_theme_catppuccin_desc(),
    swatches: {
      light: {
        bg: "#f5f5f9",
        sidebar: "#eeeef4",
        card: "#ffffff",
        primary: "#5b62a8",
        border: "#d2d4e0",
      },
      dark: {
        bg: "#181820",
        sidebar: "#16161d",
        card: "#20202b",
        primary: "#6b73bd",
        border: "#353647",
      },
    },
  },
  {
    id: "graphite-mono",
    label: () => m.appearance_theme_graphite_mono_label(),
    description: () => m.appearance_theme_graphite_mono_desc(),
    swatches: {
      light: {
        bg: "#f4f4f5",
        sidebar: "#ececee",
        card: "#ffffff",
        primary: "#18181b",
        border: "#d4d4d8",
      },
      dark: {
        bg: "#111111",
        sidebar: "#111111",
        card: "#191919",
        primary: "#e4e4e7",
        border: "#303030",
      },
    },
  },
];

const CUSTOM_THEME_TOKEN_KEYS = [
  "--radius",
  "--background",
  "--foreground",
  "--card",
  "--card-foreground",
  "--popover",
  "--popover-foreground",
  "--sidebar",
  "--sidebar-foreground",
  "--sidebar-border",
  "--sidebar-accent",
  "--sidebar-accent-foreground",
  "--sidebar-primary",
  "--sidebar-primary-foreground",
  "--primary",
  "--primary-foreground",
  "--secondary",
  "--secondary-foreground",
  "--muted",
  "--muted-foreground",
  "--accent",
  "--accent-foreground",
  "--border",
  "--input",
  "--ring",
  "--destructive",
  "--destructive-foreground",
  "--success",
  "--success-foreground",
  "--warning",
  "--warning-foreground",
  "--info",
  "--info-foreground",
] as const;

class ThemeStore {
  current = $state<Theme>("system");
  pack = $state<ThemePackId>("orbis-modern");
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

  setPack(pack: ThemePackId) {
    this.pack = pack;
    this.applyToDOM();
    preferencesService.set("device.themePack", pack, undefined, {
      immediate: true,
    });
  }

  toggle() {
    this.set(this.resolved === "dark" ? "light" : "dark");
  }

  restore() {
    this.current = preferencesService.get("device.theme");
    this.pack = preferencesService.get("device.themePack");
    this.applyToDOM();
  }

  applyCustomTokens(tokens: Record<string, string> | null) {
    if (typeof document === "undefined") return;
    const style = document.documentElement.style;
    for (const key of CUSTOM_THEME_TOKEN_KEYS) {
      const value = tokens?.[key];
      if (value) {
        style.setProperty(key, value);
      } else {
        style.removeProperty(key);
      }
    }
  }

  applyToDOM() {
    if (typeof document === "undefined") return;
    const root = document.documentElement;
    root.classList.toggle("dark", this.resolved === "dark");

    const linkId = "orbis-theme-pack";
    let linkEl = document.getElementById(linkId) as HTMLLinkElement | null;
    if (this.pack === "orbis-modern") {
      root.removeAttribute("data-theme");
      linkEl?.remove();
    } else {
      root.dataset.theme = this.pack;
      const href = asset(
        `/themes/${this.pack}.css` as Parameters<typeof asset>[0],
      );
      if (!linkEl) {
        linkEl = document.createElement("link");
        linkEl.id = linkId;
        linkEl.rel = "stylesheet";
        linkEl.href = href;
        document.head.appendChild(linkEl);
      } else if (linkEl.getAttribute("href") !== href) {
        linkEl.href = href;
      }
    }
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
