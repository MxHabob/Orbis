import { getLocale } from "#lib/paraglide/runtime";

export function formatDate(
  value: Date | string | number,
  mode: "date" | "time" | "datetime" = "date",
  options: Intl.DateTimeFormatOptions = {},
): string {
  const date = value instanceof Date ? value : new Date(value);
  if (Number.isNaN(date.getTime())) return String(value);

  const locale = getLocale() === "en" ? "en-US" : "ar-YE";
  const defaults: Intl.DateTimeFormatOptions =
    mode === "time"
      ? { hour: "2-digit", minute: "2-digit" }
      : mode === "datetime"
        ? {
            year: "numeric",
            month: "short",
            day: "numeric",
            hour: "2-digit",
            minute: "2-digit",
          }
        : { year: "numeric", month: "short", day: "numeric" };

  return new Intl.DateTimeFormat(locale, { ...defaults, ...options }).format(
    date,
  );
}

export function formatNumber(value: number): string {
  const locale = getLocale() === "en" ? "en-US" : "ar-YE";
  return new Intl.NumberFormat(locale).format(value);
}

export function l(arValue?: string | null, enValue?: string | null): string {
  if (getLocale() === "en") {
    return enValue || arValue || "";
  }
  return arValue || enValue || "";
}
