import type { LanguagePack, LanguagePackManifest, MessageTree } from "./types";

export const PACK_DOMAINS = [
  "common",
  "onboarding",
  "students",
  "employees",
  "academics",
  "exams",
  "finance",
  "settings",
  "other",
] as const;

export type PackDomain = (typeof PACK_DOMAINS)[number];
export type BuiltinLocale = "ar" | "en";

const domainLoaders: Record<
  BuiltinLocale,
  Record<PackDomain, () => Promise<Record<string, string>>>
> = {
  ar: {
    common: () => import("../packs/ar/common.json").then((m) => m.default),
    onboarding: () =>
      import("../packs/ar/onboarding.json").then((m) => m.default),
    students: () => import("../packs/ar/students.json").then((m) => m.default),
    employees: () =>
      import("../packs/ar/employees.json").then((m) => m.default),
    academics: () =>
      import("../packs/ar/academics.json").then((m) => m.default),
    exams: () => import("../packs/ar/exams.json").then((m) => m.default),
    finance: () => import("../packs/ar/finance.json").then((m) => m.default),
    settings: () => import("../packs/ar/settings.json").then((m) => m.default),
    other: () => import("../packs/ar/other.json").then((m) => m.default),
  },
  en: {
    common: () => import("../packs/en/common.json").then((m) => m.default),
    onboarding: () =>
      import("../packs/en/onboarding.json").then((m) => m.default),
    students: () => import("../packs/en/students.json").then((m) => m.default),
    employees: () =>
      import("../packs/en/employees.json").then((m) => m.default),
    academics: () =>
      import("../packs/en/academics.json").then((m) => m.default),
    exams: () => import("../packs/en/exams.json").then((m) => m.default),
    finance: () => import("../packs/en/finance.json").then((m) => m.default),
    settings: () => import("../packs/en/settings.json").then((m) => m.default),
    other: () => import("../packs/en/other.json").then((m) => m.default),
  },
};

/** Lazy-load a single domain pack on demand (code-split chunk). */
export async function loadDomainPack(
  locale: BuiltinLocale,
  domain: PackDomain,
): Promise<Record<string, string>> {
  return domainLoaders[locale][domain]();
}

/** Lazy-load a complete built-in LanguagePack by merging its domain chunks. */
export async function loadBuiltinLanguagePack(
  locale: BuiltinLocale,
): Promise<LanguagePack> {

  const manifestMod =
    locale === "en"
      ? await import("../packs/en/manifest.json")
      : await import("../packs/ar/manifest.json");
  const manifest = manifestMod.default as LanguagePackManifest;

  const chunks = await Promise.all(
    PACK_DOMAINS.map((domain) => loadDomainPack(locale, domain)),
  );
  const messages: MessageTree = {};
  for (const chunk of chunks) {
    Object.assign(messages, chunk);
  }

  return { manifest, messages };
}
