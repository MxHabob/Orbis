export declare const baseLocale = "ar";
export declare const locales: readonly ["ar", "en"];
export type Locale = (typeof locales)[number];
export declare const cookieName = "PARAGLIDE_LOCALE";
export declare const cookieMaxAge = 34560000;
export declare const localStorageKey = "PARAGLIDE_LOCALE";
export declare function isLocale(value: unknown): value is Locale;
export declare function assertIsLocale(value: unknown): Locale;
export declare function registerLocaleLoader(
  loader: (locale: Locale) => Promise<void>,
): void;
export declare function ensureLocale(locale: Locale): Promise<void>;
export declare function getLocale(): Locale;
export declare function setLocale(
  newLocale: Locale,
  options?: { reload?: boolean },
): Promise<void>;
export declare function getTextDirection(locale?: string): "rtl" | "ltr";
export declare function localizeHref(
  href: string,
  options?: { locale?: string },
): string;
export declare function deLocalizeUrl(url: string | URL): URL;
export declare function extractLocaleFromRequest(request: Request): Locale;
