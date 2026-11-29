import { describe, expect, test } from "bun:test";
import {
  canApplyTranslationSuggestion,
  detectDuplicateFallbackField,
} from "./suggestion-policy";

describe("canApplyTranslationSuggestion", () => {
  test("allows a suggestion when the target field is empty and unedited", () => {
    expect(
      canApplyTranslationSuggestion({
        targetValue: " ",
        targetContainsCurrentSuggestion: false,
        linkedSourceStillMatches: false,
        mayReplaceUneditedInitialValue: false,
      }),
    ).toBe(true);
  });

  test("respects an empty target field that the user explicitly cleared", () => {
    expect(
      canApplyTranslationSuggestion({
        targetValue: "",
        targetContainsCurrentSuggestion: false,
        linkedSourceStillMatches: false,
        mayReplaceUneditedInitialValue: false,
        targetWasManuallyEdited: true,
      }),
    ).toBe(false);
  });

  test("preserves a target value edited by the user", () => {
    expect(
      canApplyTranslationSuggestion({
        targetValue: "My preferred spelling",
        targetContainsCurrentSuggestion: false,
        linkedSourceStillMatches: false,
        mayReplaceUneditedInitialValue: false,
      }),
    ).toBe(false);
  });

  test("does not replace a non-empty initial value unless it is known to be untouched", () => {
    expect(
      canApplyTranslationSuggestion({
        targetValue: "Existing name",
        targetContainsCurrentSuggestion: false,
        linkedSourceStillMatches: false,
        mayReplaceUneditedInitialValue: false,
      }),
    ).toBe(false);
  });

  test("allows replacing an untouched initial value when explicitly enabled", () => {
    expect(
      canApplyTranslationSuggestion({
        targetValue: "Existing name",
        targetContainsCurrentSuggestion: false,
        linkedSourceStillMatches: false,
        mayReplaceUneditedInitialValue: true,
      }),
    ).toBe(true);
  });

  test("allows refreshing a target generated from the current source", () => {
    expect(
      canApplyTranslationSuggestion({
        targetValue: "Old suggestion",
        targetContainsCurrentSuggestion: true,
        linkedSourceStillMatches: false,
        mayReplaceUneditedInitialValue: false,
      }),
    ).toBe(true);
  });
});

describe("detectDuplicateFallbackField", () => {
  test("identifies English field as fallback when both fields hold identical Arabic text", () => {
    expect(detectDuplicateFallbackField("شعبة أ", "شعبة أ")).toBe("en");
  });

  test("identifies Arabic field as fallback when both fields hold identical Latin text", () => {
    expect(detectDuplicateFallbackField("Section A", "Section A")).toBe("ar");
  });

  test("returns null for numeric/symbolic identical codes or distinct values", () => {
    expect(detectDuplicateFallbackField("101", "101")).toBeNull();
    expect(detectDuplicateFallbackField("شعبة أ", "Section A")).toBeNull();
    expect(detectDuplicateFallbackField("شعبة أ", "")).toBeNull();
  });
});
