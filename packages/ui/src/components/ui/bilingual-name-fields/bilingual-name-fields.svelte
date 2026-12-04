<script lang="ts">
import { onDestroy, untrack } from "svelte";
import type { Snippet } from "svelte";
import type {
  SuggestionRequest,
  SuggestionResult,
  TranslationLanguage,
} from "@orbis/translation";
import {
  canApplyTranslationSuggestion,
  detectDuplicateFallbackField,
} from "./suggestion-policy";
import { Input } from "../input/index.js";

type FieldControlArgs = {
  id: string;
  placeholder: string;
  required: boolean;
  disabled: boolean;
  ariaInvalid?: "true";
  ariaDescribedBy?: string;
  onInput: (value: string) => void;
  onBlur?: () => void;
};

type Props = {
  arId: string;
  enId: string;
  arLabel: string;
  enLabel: string;
  requestSuggestion: (
    request: SuggestionRequest,
  ) => SuggestionResult | Promise<SuggestionResult>;
  kind: SuggestionRequest["kind"];
  arValue?: string;
  enValue?: string;
  arPlaceholder?: string;
  enPlaceholder?: string;
  arDescription?: string;
  enDescription?: string;
  arControl?: Snippet<[FieldControlArgs]>;
  arError?: string;
  enError?: string;
  onArBlur?: () => void;
  onEnBlur?: () => void;
  disabled?: boolean;
  arRequired?: boolean;
  enRequired?: boolean;
  showEnglish?: boolean;
  debounceMs?: number;
  replaceUneditedInitialValues?: boolean;
  loadingMessage: string;
  failureMessage: string;
};

let {
  arId,
  enId,
  arLabel,
  enLabel,
  requestSuggestion,
  kind,
  arValue = $bindable(""),
  enValue = $bindable(""),
  arPlaceholder = "",
  enPlaceholder = "",
  arDescription = "",
  enDescription = "",
  arControl,
  arError,
  enError,
  onArBlur,
  onEnBlur,
  disabled = false,
  arRequired = false,
  enRequired = false,
  showEnglish = true,
  debounceMs = 420,
  replaceUneditedInitialValues = false,
  loadingMessage,
  failureMessage,
}: Props = $props();

// Strip DB fallback duplicates on initial mount (e.g. Arabic-only saved into both name & name_ar)
const duplicateFallback = untrack(() =>
  detectDuplicateFallbackField(arValue, enValue),
);
if (duplicateFallback === "en") {
  enValue = "";
} else if (duplicateFallback === "ar") {
  arValue = "";
}

const initialArValue = untrack(() => arValue);
const initialEnValue = untrack(() => enValue);
let manuallyEditedAr = false;
let manuallyEditedEn = false;
let isLoading = $state(false);
let requestFailed = $state(false);
let generatedLanguage = $state<TranslationLanguage | null>(null);
let generatedValue = "";
let requestSequence = 0;
let debounceTimer: ReturnType<typeof setTimeout> | undefined;

function otherLanguage(language: TranslationLanguage): TranslationLanguage {
  return language === "ar" ? "en" : "ar";
}

function valueFor(language: TranslationLanguage): string {
  return language === "ar" ? arValue : enValue;
}

function initialValueFor(language: TranslationLanguage): string {
  return language === "ar" ? initialArValue : initialEnValue;
}

function hasBeenManuallyEdited(language: TranslationLanguage): boolean {
  return language === "ar" ? manuallyEditedAr : manuallyEditedEn;
}

function setValue(language: TranslationLanguage, value: string) {
  if (language === "ar") arValue = value;
  else enValue = value;
}

function isGenerated(language: TranslationLanguage): boolean {
  return (
    generatedLanguage === language && valueFor(language) === generatedValue
  );
}

function isElementFocused(elementId: string): boolean {
  return (
    typeof document !== "undefined" && document.activeElement?.id === elementId
  );
}

function clearGeneratedLink() {
  generatedLanguage = null;
  generatedValue = "";
}

function invalidatePendingRequest() {
  requestSequence += 1;
  if (debounceTimer) clearTimeout(debounceTimer);
  debounceTimer = undefined;
  isLoading = false;
  requestFailed = false;
}

function handleInput(text: string, sourceLanguage: TranslationLanguage) {
  if (sourceLanguage === "ar") manuallyEditedAr = true;
  else manuallyEditedEn = true;

  if (!text.trim()) {
    invalidatePendingRequest();
    const targetLanguage = otherLanguage(sourceLanguage);
    // Only clear the paired field if it currently holds an auto-generated suggestion
    // (never wipe out user-authored text in the source field when clearing the target).
    if (generatedLanguage === targetLanguage && isGenerated(targetLanguage)) {
      setValue(targetLanguage, "");
    }
    clearGeneratedLink();
    return;
  }

  // If the user is editing the auto-generated field directly, unlink it so
  // it is treated as user-authored text from now on.
  if (generatedLanguage === sourceLanguage) {
    clearGeneratedLink();
  }

  scheduleSuggestion(text, sourceLanguage);
}

function scheduleSuggestion(text: string, sourceLanguage: TranslationLanguage) {
  invalidatePendingRequest();
  if (disabled || !showEnglish) return;

  const sequence = requestSequence;
  const targetLanguage = otherLanguage(sourceLanguage);
  const targetElementId = targetLanguage === "ar" ? arId : enId;

  isLoading = true;
  debounceTimer = setTimeout(async () => {
    try {
      const result = await requestSuggestion({
        text,
        sourceLanguage,
        kind,
      });
      if (
        sequence !== requestSequence ||
        valueFor(sourceLanguage) !== text ||
        isElementFocused(targetElementId)
      ) {
        return;
      }

      if (result.status !== "suggestion") {
        if (
          isGenerated(targetLanguage) &&
          !hasBeenManuallyEdited(targetLanguage)
        ) {
          setValue(targetLanguage, "");
          clearGeneratedLink();
        }
        return;
      }

      const targetValue = valueFor(targetLanguage);
      const canReplaceUneditedInitialValue =
        replaceUneditedInitialValues &&
        !hasBeenManuallyEdited(targetLanguage) &&
        targetValue === initialValueFor(targetLanguage);

      if (
        !canApplyTranslationSuggestion({
          targetValue,
          targetContainsCurrentSuggestion: isGenerated(targetLanguage),
          linkedSourceStillMatches: false,
          mayReplaceUneditedInitialValue: canReplaceUneditedInitialValue,
          targetWasManuallyEdited: hasBeenManuallyEdited(targetLanguage),
        })
      ) {
        return;
      }

      setValue(targetLanguage, result.text);
      generatedLanguage = targetLanguage;
      generatedValue = result.text;
    } catch {
      if (sequence === requestSequence) requestFailed = true;
    } finally {
      if (sequence === requestSequence) isLoading = false;
    }
  }, debounceMs);
}

onDestroy(() => {
  invalidatePendingRequest();
});
</script>

<div class="grid grid-cols-1 gap-4 {showEnglish ? 'md:grid-cols-2' : ''}">
  <div class="flex flex-col gap-1.5">
    <label for={arId} class="text-xs font-semibold text-muted-foreground">
      {arLabel}{#if arRequired}<span class="text-destructive" aria-hidden="true"> *</span>{/if}
    </label>
    {#if arDescription}
      <p id={`${arId}-description`} class="text-[11px] leading-5 text-muted-foreground">
        {arDescription}
      </p>
    {/if}
    <div class="relative">
      {#if arControl}
        {@render arControl({
          id: arId,
          placeholder: arPlaceholder,
          required: arRequired,
          disabled,
          ariaInvalid: arError ? "true" : undefined,
          ariaDescribedBy: [
            arDescription ? `${arId}-description` : "",
            arError ? `${arId}-error` : "",
          ].filter(Boolean).join(" ") || undefined,
          onInput: (value) => handleInput(value, "ar"),
          onBlur: onArBlur,
        })}
      {:else}
        <Input
          id={arId}
          type="text"
          dir="rtl"
          bind:value={arValue}
          oninput={(event) => handleInput(event.currentTarget.value, "ar")}
          onblur={onArBlur}
          placeholder={arPlaceholder}
          aria-invalid={arError ? "true" : undefined}
          aria-describedby={[
            arDescription ? `${arId}-description` : "",
            arError ? `${arId}-error` : "",
          ].filter(Boolean).join(" ") || undefined}
          required={arRequired}
          {disabled}
          autocomplete="off"
        />
      {/if}
    </div>
    {#if arError}
      <p id={`${arId}-error`} class="text-xs text-destructive" role="alert">{arError}</p>
    {/if}
  </div>

  {#if showEnglish}
    <div class="flex flex-col gap-1.5">
      <label for={enId} class="text-xs font-semibold text-muted-foreground">
        {enLabel}{#if enRequired}<span class="text-destructive" aria-hidden="true"> *</span>{/if}
      </label>
      {#if enDescription}
        <p id={`${enId}-description`} class="text-[11px] leading-5 text-muted-foreground">
          {enDescription}
        </p>
      {/if}
      <div class="relative">
        <Input
          id={enId}
          type="text"
          dir="ltr"
          bind:value={enValue}
          oninput={(event) => handleInput(event.currentTarget.value, "en")}
          onblur={onEnBlur}
          placeholder={enPlaceholder}
          aria-invalid={enError ? "true" : undefined}
          aria-describedby={[
            enDescription ? `${enId}-description` : "",
            enError ? `${enId}-error` : "",
          ].filter(Boolean).join(" ") || undefined}
          required={enRequired}
          {disabled}
          autocomplete="off"
        />
      </div>
      {#if enError}
        <p id={`${enId}-error`} class="text-xs text-destructive" role="alert">{enError}</p>
      {/if}
    </div>
  {/if}
</div>

{#if isLoading || requestFailed}
  <div class="mt-1" role="status" aria-live="polite" aria-atomic="true">
    {#if isLoading}
      <span class="sr-only">{loadingMessage}</span>
    {:else if requestFailed}
      <p class="text-xs text-muted-foreground">{failureMessage}</p>
    {/if}
  </div>
{/if}
