// ═══════════════════════════════════════════════════════════════
// @docforge/core — Supported Engine Fonts Registry
//
// Canonical list of font families embedded in `docforge-engine`.
// Only fonts listed here are guaranteed to render identically across
// web canvases, desktop apps, and server-side PDF output.
// ═══════════════════════════════════════════════════════════════

export const DEFAULT_FONT_FAMILY = "Noto Sans Arabic" as const;

export interface SupportedFontOption {
  id: string;
  label: string;
  value: string;
}

export const SUPPORTED_FONT_FAMILIES: readonly SupportedFontOption[] = [
  {
    id: "noto-sans-arabic",
    label: "Noto Sans Arabic",
    value: "Noto Sans Arabic",
  },
  {
    id: "dejavu-sans",
    label: "DejaVu Sans",
    value: "DejaVu Sans",
  },
] as const;

/**
 * Resolves any legacy or unsupported font family name to the closest
 * engine-embedded font so canvas previews match PDF output.
 */
export function resolveSupportedFontFamily(fontFamily?: string | null): string {
  if (!fontFamily) return DEFAULT_FONT_FAMILY;
  const normalized = fontFamily.trim();
  if (
    normalized === "Noto Sans Arabic" ||
    normalized === "DejaVu Sans"
  ) {
    return normalized;
  }
  if (normalized.toLowerCase() === "dejavusans") {
    return "DejaVu Sans";
  }
  return DEFAULT_FONT_FAMILY;
}
