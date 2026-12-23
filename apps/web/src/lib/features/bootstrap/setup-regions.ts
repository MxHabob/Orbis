import setupRegions from "@orbis/location/setup-regions";
import { getLocale } from "#lib/paraglide/runtime";
import type { OnboardingFormModel } from "./types";

type SetupRegion = (typeof setupRegions)[number];

export interface EnvironmentSignals {
  os_locale?: string | null;
  timezone?: string | null;
  navigator_languages?: readonly string[];
}

export type RegionDerivedField =
  | "ministryName"
  | "timezone"
  | "baseCurrencyCode"
  | "dateFormat"
  | "isHijriEnabled"
  | "formatLocale";

export { setupRegions };
export const setupCurrencies = [
  ...new Set(setupRegions.map((region) => region.currency)),
  "EUR",
].sort();

export function regionName(region: SetupRegion, language: string): string {
  return language.startsWith("ar") ? region.name_ar : region.name;
}

export function regionMinistryName(
  region: SetupRegion,
  language: string,
): string {
  return language.startsWith("ar")
    ? region.ministry_name_ar
    : region.ministry_name;
}

export function applySetupRegion(
  form: OnboardingFormModel,
  code: string,
  language?: string,
  dirtyFields?: ReadonlySet<RegionDerivedField>,
): void {
  const region = setupRegions.find((entry) => entry.code === code);
  if (!region) return;

  const activeLanguage = language || getLocale() || form.locale || "ar";
  form.countryCode = region.code;
  form.countryName = regionName(region, activeLanguage);

  if (!dirtyFields?.has("ministryName")) {
    form.ministryName = regionMinistryName(region, activeLanguage);
  }
  if (!dirtyFields?.has("timezone")) {
    form.timezone = region.timezone;
  }
  if (!dirtyFields?.has("baseCurrencyCode")) {
    form.baseCurrencyCode = region.currency;
  }
  if (!dirtyFields?.has("dateFormat")) {
    form.dateFormat = region.date_format;
  }
  if (!dirtyFields?.has("isHijriEnabled")) {
    form.isHijriEnabled = region.hijri;
  }
  if (!dirtyFields?.has("formatLocale")) {
    const lang = form.locale.split("-")[0] || "ar";
    form.formatLocale = `${lang}-${region.code}`;
  }
}

export function detectSetupRegion(
  env?: EnvironmentSignals | null,
  activeLanguageOverride?: string,
): string | undefined {
  // 1. Authoritative OS / runtime IANA timezone
  const tz =
    env?.timezone ||
    (() => {
      try {
        return Intl.DateTimeFormat().resolvedOptions().timeZone;
      } catch {
        return undefined;
      }
    })();

  if (tz) {
    const byTz = setupRegions.find((region) => region.timezone === tz);
    if (byTz) return byTz.code;
  }

  // 2. Gather locale candidates (OS locale first, then browser navigator.languages)
  const candidates: string[] = [];
  if (env?.os_locale) candidates.push(env.os_locale);
  if (env?.navigator_languages) {
    candidates.push(...env.navigator_languages);
  } else if (typeof navigator !== "undefined" && navigator.languages) {
    candidates.push(...navigator.languages);
  }

  const activeLang = (activeLanguageOverride || getLocale() || "ar")
    .split("-")[0]
    ?.toLowerCase();

  // Prefer region tags whose language matches the active app language
  for (const language of candidates) {
    try {
      const loc = new Intl.Locale(language.replace("_", "-"));
      if (
        loc.language === activeLang &&
        loc.region &&
        setupRegions.some((region) => region.code === loc.region)
      ) {
        return loc.region;
      }
    } catch {
      // Ignore malformed locale strings
    }
  }

  // 3. Only fall back to non-matching locale regions (e.g. en-US) when UI is not Arabic
  if (activeLang !== "ar") {
    for (const language of candidates) {
      try {
        const code = new Intl.Locale(language.replace("_", "-")).region;
        if (setupRegions.some((region) => region.code === code)) return code;
      } catch {
        // Ignore malformed locale strings
      }
    }
  }

  return undefined;
}
