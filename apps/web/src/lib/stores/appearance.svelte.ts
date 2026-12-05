export type FontSize = "default" | "comfortable" | "large" | "larger";
export type FontWeight = "default" | "medium" | "bold";
export type ContrastPreference = "normal" | "enhanced" | "high";
export type MotionPreference = "system" | "reduce" | "full";
export type ToastPosition =
  | "top-left"
  | "top-center"
  | "top-right"
  | "bottom-left"
  | "bottom-center"
  | "bottom-right";

interface AppearancePreferences {
  fontSize: FontSize;
  fontWeight: FontWeight;
  contrast: ContrastPreference;
  motion: MotionPreference;
  strongFocus: boolean;
  toastPosition: ToastPosition;
}

const STORAGE_KEY = "orbis_appearance_preferences";

const DEFAULTS: AppearancePreferences = {
  fontSize: "default",
  fontWeight: "default",
  contrast: "normal",
  motion: "system",
  strongFocus: false,
  toastPosition: "top-center",
};

function isFontSize(value: unknown): value is FontSize {
  return (
    value === "default" ||
    value === "comfortable" ||
    value === "large" ||
    value === "larger"
  );
}

function isFontWeight(value: unknown): value is FontWeight {
  return value === "default" || value === "medium" || value === "bold";
}

function isContrast(value: unknown): value is ContrastPreference {
  return value === "normal" || value === "enhanced" || value === "high";
}

function isMotionPreference(value: unknown): value is MotionPreference {
  return value === "system" || value === "reduce" || value === "full";
}

function isToastPosition(value: unknown): value is ToastPosition {
  return (
    value === "top-left" ||
    value === "top-center" ||
    value === "top-right" ||
    value === "bottom-left" ||
    value === "bottom-center" ||
    value === "bottom-right"
  );
}

class AppearanceStore {
  fontSize = $state<FontSize>(DEFAULTS.fontSize);
  fontWeight = $state<FontWeight>(DEFAULTS.fontWeight);
  contrast = $state<ContrastPreference>(DEFAULTS.contrast);
  motion = $state<MotionPreference>(DEFAULTS.motion);
  strongFocus = $state(DEFAULTS.strongFocus);
  toastPosition = $state<ToastPosition>(DEFAULTS.toastPosition);

  constructor() {
    this.restore();
  }

  setFontSize(value: FontSize) {
    this.fontSize = value;
    this.persist();
  }

  setFontWeight(value: FontWeight) {
    this.fontWeight = value;
    this.persist();
  }

  setContrast(value: ContrastPreference) {
    this.contrast = value;
    this.persist();
  }

  setMotion(value: MotionPreference) {
    this.motion = value;
    this.persist();
  }

  setStrongFocus(value: boolean) {
    this.strongFocus = value;
    this.persist();
  }

  setToastPosition(value: ToastPosition) {
    this.toastPosition = value;
    this.persist();
  }

  /** Apply the reading preset in a single preference update. */
  applyReadingPreset() {
    this.fontSize = "large";
    this.fontWeight = "medium";
    if (this.contrast === "normal") this.contrast = "enhanced";
    this.persist();
  }

  resetAccessibility() {
    this.fontSize = DEFAULTS.fontSize;
    this.fontWeight = DEFAULTS.fontWeight;
    this.contrast = DEFAULTS.contrast;
    this.motion = DEFAULTS.motion;
    this.strongFocus = DEFAULTS.strongFocus;
    this.persist();
  }

  resetVisual() {
    this.toastPosition = DEFAULTS.toastPosition;
    this.persist();
  }

  private restore() {
    if (typeof localStorage === "undefined") return;

    try {
      const saved = localStorage.getItem(STORAGE_KEY);
      if (saved) {
        const parsed: unknown = JSON.parse(saved);
        if (typeof parsed === "object" && parsed !== null) {
          const preferences = parsed as Partial<AppearancePreferences> & {
            highContrast?: unknown;
          };
          if (isFontSize(preferences.fontSize))
            this.fontSize = preferences.fontSize;
          if (isFontWeight(preferences.fontWeight))
            this.fontWeight = preferences.fontWeight;
          if (isContrast(preferences.contrast)) {
            this.contrast = preferences.contrast;
          } else if (preferences.highContrast === true) {
            this.contrast = "high";
          }
          if (isMotionPreference(preferences.motion)) {
            this.motion = preferences.motion;
          }
          if (typeof preferences.strongFocus === "boolean") {
            this.strongFocus = preferences.strongFocus;
          }
          if (isToastPosition(preferences.toastPosition)) {
            this.toastPosition = preferences.toastPosition;
          }
        }
      }
    } catch (error) {
      console.error("Failed to restore appearance preferences:", error);
    }

    this.applyToDOM();
  }

  private persist() {
    this.applyToDOM();
    if (typeof localStorage === "undefined") return;

    try {
      localStorage.setItem(
        STORAGE_KEY,
        JSON.stringify({
          fontSize: this.fontSize,
          fontWeight: this.fontWeight,
          contrast: this.contrast,
          motion: this.motion,
          strongFocus: this.strongFocus,
          toastPosition: this.toastPosition,
        } satisfies AppearancePreferences),
      );
    } catch (error) {
      console.error("Failed to save appearance preferences:", error);
    }
  }

  applyToDOM() {
    if (typeof document === "undefined") return;

    const root = document.documentElement;
    root.dataset.fontSize = this.fontSize;
    root.dataset.fontWeight = this.fontWeight;
    root.dataset.contrast = this.contrast;
    root.dataset.motion = this.motion;
    root.dataset.focusIndicator = this.strongFocus ? "strong" : "normal";
  }
}

export const appearanceStore = new AppearanceStore();
