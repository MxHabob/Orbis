/**
 * @module @orbis/mobile/lib/i18n/format
 *
 * Centralized, organization-aware formatting for dates, times, numbers,
 * currency, and percentages — matching Desktop (`apps/web/src/lib/core/i18n/format.ts`).
 */

import type { OrgDto } from "@/lib/api/types";
import { getLocale } from "./locale";

export interface OrgFormattingConfig {
  intlLocale: string;
  timezone: string;
  dateFormat: string;
  timeFormat: string;
  baseCurrencyCode: string;
  isHijriEnabled: boolean;
}

const listeners = new Set<() => void>();
let currentConfig: OrgFormattingConfig | null = null;
const dateFormatterCache = new Map<string, Intl.DateTimeFormat>();

function resolveIntlLocale(orgLocale: string): string {
  if (orgLocale.includes("-")) return orgLocale;
  const defaults: Record<string, string> = {
    ar: "ar-SA",
    en: "en-US",
    fr: "fr-FR",
    es: "es-ES",
    tr: "tr-TR",
    ur: "ur-PK",
  };
  return defaults[orgLocale] ?? orgLocale;
}

export function setFormattingConfig(org?: OrgDto | null): void {
  if (!org) {
    if (currentConfig !== null) {
      currentConfig = null;
      dateFormatterCache.clear();
      listeners.forEach((cb) => cb());
    }
    return;
  }

  const rawLocale =
    org.format_locale && org.format_locale !== "auto"
      ? org.format_locale
      : org.locale || "ar";

  const next: OrgFormattingConfig = {
    intlLocale: resolveIntlLocale(rawLocale),
    timezone:
      org.timezone || Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC",
    dateFormat: org.date_format || "DD/MM/YYYY",
    timeFormat: org.time_format || "locale",
    baseCurrencyCode: (org.base_currency_code || "YER").trim().toUpperCase(),
    isHijriEnabled: Boolean(org.is_hijri_enabled),
  };

  const changed =
    !currentConfig ||
    currentConfig.intlLocale !== next.intlLocale ||
    currentConfig.timezone !== next.timezone ||
    currentConfig.dateFormat !== next.dateFormat ||
    currentConfig.timeFormat !== next.timeFormat ||
    currentConfig.baseCurrencyCode !== next.baseCurrencyCode ||
    currentConfig.isHijriEnabled !== next.isHijriEnabled;

  if (changed) {
    currentConfig = next;
    dateFormatterCache.clear();
    listeners.forEach((cb) => cb());
  }
}

export function subscribeFormattingConfig(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

function getFormattingLocale(): string {
  if (currentConfig) return currentConfig.intlLocale;
  return getLocale() === "ar" ? "ar-SA" : "en-US";
}

function getFormattingTimezone(): string {
  if (currentConfig) return currentConfig.timezone;
  return Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC";
}

function getDateFormatter(
  locale: string,
  options: Intl.DateTimeFormatOptions,
): Intl.DateTimeFormat {
  const normalizedOptions: Intl.DateTimeFormatOptions = {
    numberingSystem: "latn",
    ...options,
  };
  const key = `${locale}:${JSON.stringify(normalizedOptions)}`;
  let formatter = dateFormatterCache.get(key);
  if (!formatter) {
    formatter = new Intl.DateTimeFormat(locale, normalizedOptions);
    dateFormatterCache.set(key, formatter);
  }
  return formatter;
}

function getHourCycle(): "h12" | "h23" | undefined {
  if (currentConfig?.timeFormat === "12-hour") return "h12";
  if (currentConfig?.timeFormat === "24-hour") return "h23";
  return undefined;
}

export function formatCurrency(
  amount: number | null | undefined,
  currency?: string,
  options?: { minimumFractionDigits?: number; maximumFractionDigits?: number },
): string {
  if (amount === null || amount === undefined) return "";
  const locale = getFormattingLocale();
  const currencyCode = (currency ?? currentConfig?.baseCurrencyCode ?? "YER")
    .trim()
    .toUpperCase();
  try {
    return new Intl.NumberFormat(locale, {
      style: "currency",
      currency: currencyCode,
      numberingSystem: "latn",
      minimumFractionDigits: options?.minimumFractionDigits ?? 0,
      maximumFractionDigits: options?.maximumFractionDigits ?? 2,
    }).format(amount);
  } catch {
    return `${new Intl.NumberFormat(locale, {
      style: "decimal",
      numberingSystem: "latn",
      minimumFractionDigits: 0,
      maximumFractionDigits: 2,
    }).format(amount)} ${currencyCode}`;
  }
}

export function formatDateKey(
  date: Date,
  timeZone = getFormattingTimezone(),
): string {
  const parts = new Intl.DateTimeFormat("en", {
    calendar: "gregory",
    numberingSystem: "latn",
    timeZone,
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
  }).formatToParts(date);
  const part = (type: "year" | "month" | "day") =>
    parts.find((entry) => entry.type === type)?.value;
  return `${part("year")}-${part("month")}-${part("day")}`;
}

const dateFormatToken = /YYYY|MMMM|MMM|MM|DD|D|EEEE/g;

function supportsOrganizationDateFormat(
  options?: Intl.DateTimeFormatOptions,
): boolean {
  if (!options) return true;
  const formatFields = new Set([
    "year",
    "month",
    "day",
    "weekday",
    "calendar",
    "timeZone",
    "numberingSystem",
  ]);
  return (
    Object.keys(options).every((key) => formatFields.has(key)) &&
    options.year === "numeric" &&
    options.day !== undefined &&
    options.month !== undefined
  );
}

function formatWithOrganizationDateFormat(
  date: Date,
  locale: string,
  dateFormat: string,
  options?: Intl.DateTimeFormatOptions,
): string {
  dateFormatToken.lastIndex = 0;
  if (!dateFormatToken.test(dateFormat)) {
    return getDateFormatter(locale, {
      ...options,
      ...(!options?.year && { dateStyle: "medium" }),
    }).format(date);
  }
  dateFormatToken.lastIndex = 0;

  const timezone = options?.timeZone ?? getFormattingTimezone();
  const parts = getDateFormatter(locale, {
    calendar: options?.calendar,
    numberingSystem: options?.numberingSystem,
    timeZone: timezone,
    year: "numeric",
    month: "long",
    day: "2-digit",
    weekday: "long",
  }).formatToParts(date);
  const values: Record<string, string> = {};
  for (const part of parts) {
    if (
      part.type === "day" ||
      part.type === "month" ||
      part.type === "year" ||
      part.type === "weekday"
    ) {
      values[part.type] = part.value;
    }
  }
  values.monthShort = getDateFormatter(locale, {
    calendar: options?.calendar,
    numberingSystem: options?.numberingSystem,
    timeZone: timezone,
    month: "short",
  }).format(date);
  values.monthNumeric = getDateFormatter(locale, {
    calendar: options?.calendar,
    numberingSystem: options?.numberingSystem,
    timeZone: timezone,
    month: "2-digit",
  }).format(date);
  values.dayNumeric = getDateFormatter(locale, {
    calendar: options?.calendar,
    numberingSystem: options?.numberingSystem,
    timeZone: timezone,
    day: "numeric",
  }).format(date);

  return dateFormat.replace(dateFormatToken, (token) => {
    switch (token) {
      case "YYYY":
        return values.year ?? "";
      case "MMMM":
        return values.month ?? "";
      case "MMM":
        return values.monthShort ?? "";
      case "MM":
        return values.monthNumeric ?? "";
      case "DD":
        return values.day ?? "";
      case "D":
        return values.dayNumeric ?? "";
      case "EEEE":
        return values.weekday ?? "";
      default:
        return token;
    }
  });
}

function formatRelativeTime(date: Date, locale: string): string {
  const now = Date.now();
  const diffMs = now - date.getTime();
  const diffSec = Math.floor(diffMs / 1000);
  const diffMin = Math.floor(diffSec / 60);
  const diffHour = Math.floor(diffMin / 60);
  const diffDay = Math.floor(diffHour / 24);

  try {
    const rtfLocale = locale.includes("-u-") ? locale : `${locale}-u-nu-latn`;
    const rtf = new Intl.RelativeTimeFormat(rtfLocale, { numeric: "auto" });
    if (diffDay > 30) return formatDate(date, "date");
    if (diffDay > 0) return rtf.format(-diffDay, "day");
    if (diffHour > 0) return rtf.format(-diffHour, "hour");
    if (diffMin > 0) return rtf.format(-diffMin, "minute");
    return rtf.format(-diffSec, "second");
  } catch {
    if (diffDay > 0) return `${diffDay}d ago`;
    if (diffHour > 0) return `${diffHour}h ago`;
    return `${diffMin}m ago`;
  }
}

export function formatDate(
  value: string | number | Date | null | undefined,
  type: "date" | "datetime" | "time" | "relative" = "date",
  options?: Intl.DateTimeFormatOptions,
): string {
  if (value === null || value === undefined || value === "") return "";

  let d: Date;
  let dateOnly = false;
  if (value instanceof Date) {
    d = value;
  } else if (typeof value === "number") {
    const normalized =
      Number.isFinite(value) && value < 1e12 ? value * 1000 : value;
    d = new Date(normalized);
  } else if (/^\d{4}-\d{2}-\d{2}$/.test(value)) {
    const [year, month, day] = value.split("-").map(Number);
    d = new Date(Date.UTC(year, month - 1, day));
    dateOnly = true;
  } else {
    d = new Date(value);
  }

  if (Number.isNaN(d.getTime())) return "";

  const locale = getFormattingLocale();
  const timezone = getFormattingTimezone();

  if (type === "relative") {
    return formatRelativeTime(d, locale);
  }

  if (type === "date" && supportsOrganizationDateFormat(options)) {
    return formatWithOrganizationDateFormat(
      d,
      locale,
      currentConfig?.dateFormat ?? "DD/MM/YYYY",
      {
        ...options,
        timeZone: options?.timeZone ?? (dateOnly ? "UTC" : timezone),
      },
    );
  }

  if (type === "datetime" && !options) {
    return `${formatDate(d, "date", {
      timeZone: timezone,
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
    })} ${formatDate(d, "time")}`;
  }

  const dateTimezone = options?.timeZone ?? (dateOnly ? "UTC" : timezone);
  const hasGranularFields = Boolean(
    options &&
      ("year" in options ||
        "month" in options ||
        "day" in options ||
        "hour" in options ||
        "minute" in options ||
        "second" in options ||
        "weekday" in options),
  );

  const hourCycle = getHourCycle();
  const baseOptions: Intl.DateTimeFormatOptions = {
    ...(!hasGranularFields &&
      type === "date" && { dateStyle: "medium" as const }),
    ...(!hasGranularFields &&
      type === "datetime" && {
        dateStyle: "medium" as const,
        timeStyle: "short" as const,
        timeZone: timezone,
      }),
    ...(!hasGranularFields &&
      type === "time" && {
        hour: "numeric" as const,
        minute: "2-digit" as const,
        timeZone: timezone,
      }),
    ...(hasGranularFields && { timeZone: dateTimezone }),
    ...options,
    ...((type === "time" || type === "datetime") && hourCycle && { hourCycle }),
  };

  return getDateFormatter(locale, baseOptions).format(d);
}

/**
 * Formats a time-only string (`HH:MM` or `HH:MM:SS` from NaiveTime) using
 * the organization's locale, time_format (12h/24h/locale), and Latin digits.
 */
export function formatTime(timeStr: string | null | undefined): string {
  if (!timeStr) return "";
  const match = /^(\d{1,2}):(\d{2})(?::(\d{2}))?/.exec(timeStr.trim());
  if (!match) return timeStr;
  const hours = Number(match[1]);
  const minutes = Number(match[2]);
  if (
    !Number.isInteger(hours) ||
    !Number.isInteger(minutes) ||
    hours < 0 ||
    hours > 23 ||
    minutes < 0 ||
    minutes > 59
  ) {
    return timeStr;
  }
  const d = new Date(Date.UTC(2023, 0, 1, hours, minutes, 0));
  const locale = getFormattingLocale();
  const hourCycle = getHourCycle();
  return getDateFormatter(locale, {
    timeZone: "UTC",
    hour: "numeric",
    minute: "2-digit",
    ...(hourCycle && { hourCycle }),
  }).format(d);
}

export function formatPercent(value: number | null | undefined): string {
  if (value === null || value === undefined) return "";
  const locale = getFormattingLocale();
  return new Intl.NumberFormat(locale, {
    style: "percent",
    numberingSystem: "latn",
    minimumFractionDigits: 0,
    maximumFractionDigits: 1,
  }).format(value / 100);
}

export function formatNumber(
  value: number | null | undefined,
  options?: Intl.NumberFormatOptions,
): string {
  if (value === null || value === undefined) return "";
  const locale = getFormattingLocale();
  return new Intl.NumberFormat(locale, {
    numberingSystem: "latn",
    ...options,
  }).format(value);
}

export function formatDecimal(
  value: number | null | undefined,
  decimals: number = 2,
): string {
  if (value === null || value === undefined) return "";
  const locale = getFormattingLocale();
  return new Intl.NumberFormat(locale, {
    numberingSystem: "latn",
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  }).format(value);
}
