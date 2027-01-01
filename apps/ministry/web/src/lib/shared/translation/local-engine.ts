import type {
  SuggestionRequest,
  SuggestionResult,
  TranslationEngine,
} from "@orbis/translation";

let enginePromise: Promise<TranslationEngine> | undefined;

async function getEngine(): Promise<TranslationEngine> {
  if (!enginePromise) {
    enginePromise = Promise.all([
      import("@orbis/translation"),
      import("@orbis/translation/academic"),
    ])
      .then(([translation, academic]) =>
        translation.createTranslationEngine([academic.academicDictionaryPack]),
      )
      .catch((error: unknown) => {
        enginePromise = undefined;
        throw error;
      });
  }

  return enginePromise;
}

export async function suggestLocalTranslation(
  request: SuggestionRequest,
): Promise<SuggestionResult> {
  const engine = await getEngine();
  const result = engine.suggest(request);
  if (
    request.kind !== "label" ||
    result.status !== "unavailable" ||
    result.reason !== "unknown-term"
  ) {
    return result;
  }

  const { suggestPhoneticTransliteration } = await import("@orbis/translation");
  return suggestPhoneticTransliteration(request.text, request.sourceLanguage);
}
