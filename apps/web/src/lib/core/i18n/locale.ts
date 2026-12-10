import { getLocale } from "$lib/paraglide/runtime";
import { localeState } from "./locale-state.svelte";

/**
 * Returns the localized value based on the current locale.
 * Fallbacks to the other language if the current locale's value is missing.
 */
export function l<Arabic, English>(
  arValue: Arabic,
  enValue: English,
): Arabic | English {
  void localeState.revision;
  const isArabic = getLocale() === "ar";
  if (isArabic) {
    return arValue !== undefined && arValue !== null && (arValue as any) !== ""
      ? arValue
      : enValue;
  } else {
    return enValue !== undefined && enValue !== null && (enValue as any) !== ""
      ? enValue
      : arValue;
  }
}

/**
 * Checks if the current locale is Arabic.
 */
export function isAr(): boolean {
  void localeState.revision;
  return getLocale() === "ar";
}
