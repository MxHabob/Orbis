import {
  getLocale as paraglideGetLocale,
  getTextDirection,
  setLocale as paraglideSetLocale,
} from "#lib/paraglide/runtime";

export type Locale = "ar" | "en";

const STORAGE_KEY = "orbis_ministry_locale";

let currentLocale = $state<Locale>(paraglideGetLocale() === "en" ? "en" : "ar");

function applyDocumentLocale(loc: Locale) {
  if (typeof document !== "undefined") {
    document.documentElement.lang = loc;
    document.documentElement.dir = getTextDirection(loc);
  }
}

if (typeof window !== "undefined") {
  const saved = window.localStorage.getItem(STORAGE_KEY);
  const initial: Locale =
    saved === "en" || saved === "ar"
      ? saved
      : paraglideGetLocale() === "en"
        ? "en"
        : "ar";
  currentLocale = initial;
  void paraglideSetLocale(initial, { reload: false });
  applyDocumentLocale(initial);
}

export function getLocale(): Locale {
  return currentLocale;
}

export function setLocale(loc: Locale) {
  currentLocale = loc;
  void paraglideSetLocale(loc, { reload: false });
  if (typeof window !== "undefined") {
    window.localStorage.setItem(STORAGE_KEY, loc);
  }
  applyDocumentLocale(loc);
}

export function toggleLocale() {
  setLocale(currentLocale === "ar" ? "en" : "ar");
}

export function isArabic(): boolean {
  return currentLocale === "ar";
}
