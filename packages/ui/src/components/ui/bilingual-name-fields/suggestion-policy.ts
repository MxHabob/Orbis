export interface SuggestionTargetState {
  targetValue: string;
  targetContainsCurrentSuggestion: boolean;
  linkedSourceStillMatches: boolean;
  mayReplaceUneditedInitialValue: boolean;
  targetWasManuallyEdited?: boolean;
}

const arabicScriptPattern = /\p{Script=Arabic}/u;
const latinScriptPattern = /\p{Script=Latin}/u;

/**
 * Determines whether an incoming translation suggestion may be written into
 * the target field without overwriting user-authored or explicitly cleared text.
 */
export function canApplyTranslationSuggestion(
  state: SuggestionTargetState,
): boolean {
  if (state.targetContainsCurrentSuggestion || state.linkedSourceStillMatches) {
    return true;
  }
  if (state.mayReplaceUneditedInitialValue) {
    return true;
  }
  if (!(state.targetValue ?? "").trim()) {
    return !state.targetWasManuallyEdited;
  }
  return false;
}

/**
 * Detects when a backend record persisted the same single-language string into
 * both `name` and `name_ar` as a fallback (e.g. Arabic-only input saved into `name`).
 * Returns the field whose value is a duplicate fallback and should be cleared, or `null`.
 */
export function detectDuplicateFallbackField(
  arValue?: string | null,
  enValue?: string | null,
): "ar" | "en" | null {
  const ar = (arValue ?? "").trim();
  const en = (enValue ?? "").trim();
  if (!ar || ar !== en) return null;

  const hasArabic = arabicScriptPattern.test(ar);
  const hasLatin = latinScriptPattern.test(ar);

  if (hasArabic && !hasLatin) return "en";
  if (hasLatin && !hasArabic) return "ar";
  return null;
}
