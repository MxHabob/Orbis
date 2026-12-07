import { preferencesService } from "$lib/core/preferences/preferences.svelte";
import type {
  ContrastPreference,
  FontSize,
  FontWeight,
  MotionPreference,
  ToastPosition,
} from "$lib/core/preferences/schema";

export type {
  ContrastPreference,
  FontSize,
  FontWeight,
  MotionPreference,
  ToastPosition,
};

/**
 * Facade over `preferencesService` for visual & accessibility DOM attributes.
 * All persistence and legacy migration (`orbis_appearance_preferences`) live in
 * `PreferencesService` — zero duplicate storage logic here.
 */
class AppearanceStore {
  get fontSize(): FontSize {
    return preferencesService.get("a11y.fontSize");
  }

  get fontWeight(): FontWeight {
    return preferencesService.get("a11y.fontWeight");
  }

  get contrast(): ContrastPreference {
    return preferencesService.get("a11y.contrast");
  }

  get motion(): MotionPreference {
    return preferencesService.get("a11y.motion");
  }

  get strongFocus(): boolean {
    return preferencesService.get("a11y.strongFocus");
  }

  get toastPosition(): ToastPosition {
    return preferencesService.get("device.toastPosition");
  }

  constructor() {
    this.applyToDOM();
  }

  setFontSize(value: FontSize) {
    preferencesService.set("a11y.fontSize", value, undefined, {
      immediate: true,
    });
    this.applyToDOM();
  }

  setFontWeight(value: FontWeight) {
    preferencesService.set("a11y.fontWeight", value, undefined, {
      immediate: true,
    });
    this.applyToDOM();
  }

  setContrast(value: ContrastPreference) {
    preferencesService.set("a11y.contrast", value, undefined, {
      immediate: true,
    });
    this.applyToDOM();
  }

  setMotion(value: MotionPreference) {
    preferencesService.set("a11y.motion", value, undefined, {
      immediate: true,
    });
    this.applyToDOM();
  }

  setStrongFocus(value: boolean) {
    preferencesService.set("a11y.strongFocus", value, undefined, {
      immediate: true,
    });
    this.applyToDOM();
  }

  setToastPosition(value: ToastPosition) {
    preferencesService.set("device.toastPosition", value, undefined, {
      immediate: true,
    });
  }

  /** Apply the reading preset in a single preference update. */
  applyReadingPreset() {
    preferencesService.set("a11y.fontSize", "large", undefined, {
      immediate: true,
    });
    preferencesService.set("a11y.fontWeight", "medium", undefined, {
      immediate: true,
    });
    if (this.contrast === "normal") {
      preferencesService.set("a11y.contrast", "enhanced", undefined, {
        immediate: true,
      });
    }
    this.applyToDOM();
  }

  resetAccessibility() {
    preferencesService.reset("a11y.fontSize");
    preferencesService.reset("a11y.fontWeight");
    preferencesService.reset("a11y.contrast");
    preferencesService.reset("a11y.motion");
    preferencesService.reset("a11y.strongFocus");
    this.applyToDOM();
  }

  resetVisual() {
    preferencesService.reset("device.toastPosition");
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
