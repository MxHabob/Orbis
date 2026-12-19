import flags from "./country-flags";
import { currencies } from "./currencies";
import timezones from "./timezones.json";

export interface HeaderReader {
  get: (name: string) => string | null;
}

/**
 * Parse the primary locale from an Accept-Language header value.
 * Returns the first language tag (e.g. "en-US" from "en-US,en;q=0.9").
 */
export function parseLocale(acceptLanguage: string | null): string {
  if (!acceptLanguage) return "en-US";
  const primary = acceptLanguage.split(",")[0]?.trim();
  if (!primary) return "en-US";
  return primary.split(";")[0]?.trim() || "en-US";
}

/**
 * Extract all location values from a resolved headers object (Cloudflare headers).
 * Use this when you already have the headers and want to avoid multiple async calls.
 */
export function getLocationHeaders(headersList: HeaderReader): {
  country: string;
  timezone: string;
  locale: string;
} {
  return {
    country: headersList.get("cf-ipcountry") || "SE",
    timezone: headersList.get("cf-timezone") || "Europe/Berlin",
    locale: parseLocale(headersList.get("accept-language")),
  };
}

export function getCountryCode(headersList?: HeaderReader) {
  return headersList?.get("cf-ipcountry") || "SE";
}

export function getTimezone(headersList?: HeaderReader) {
  return headersList?.get("cf-timezone") || "Europe/Berlin";
}

export function getLocale(headersList?: HeaderReader) {
  return parseLocale(headersList?.get("accept-language") ?? null);
}

export function getTimezones() {
  return timezones;
}

export function getCurrency(headersList?: HeaderReader) {
  const countryCode = getCountryCode(headersList);

  return currencies[countryCode as keyof typeof currencies];
}

export function getDateFormat(headersList?: HeaderReader) {
  const country = getCountryCode(headersList);

  // US uses MM/dd/yyyy
  if (country === "US") {
    return "MM/dd/yyyy";
  }

  // China, Japan, Korea, Taiwan use yyyy-MM-dd
  if (["CN", "JP", "KR", "TW"].includes(country)) {
    return "yyyy-MM-dd";
  }
  // Most Latin American, African, and some Asian countries use dd/MM/yyyy
  if (["AU", "NZ", "IN", "ZA", "BR", "AR"].includes(country)) {
    return "dd/MM/yyyy";
  }

  // Default to yyyy-MM-dd for other countries
  return "yyyy-MM-dd";
}

export function getCountry(headersList?: HeaderReader) {
  const country = getCountryCode(headersList);

  // Type guard to ensure country is a key of flags
  if (country && Object.hasOwn(flags, country)) {
    return flags[country as keyof typeof flags];
  }

  return undefined;
}
