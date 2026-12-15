/**
 * @module @orbis/mobile/lib/i18n/types
 *
 * Types for Orbis Mobile Localization & Internationalization.
 */

import { TranslationKey } from "./dictionaries/ar";

export type SupportedLocale = "ar" | "en";

export type { TranslationKey };

export interface I18nContextValue {
  locale: SupportedLocale;
  isArabic: boolean;
  isReady: boolean;
  setLocale: (nextLocale: SupportedLocale) => Promise<void>;
  t: (key: TranslationKey, params?: Record<string, string | number>) => string;
  l: <T>(arValue: T, enValue: T) => T;
  formatCurrency: (
    amount: number | null | undefined,
    currency?: string,
    options?: {
      minimumFractionDigits?: number;
      maximumFractionDigits?: number;
    },
  ) => string;
  formatDate: (
    date: string | number | Date | null | undefined,
    type?: "date" | "datetime" | "time" | "relative",
    options?: Intl.DateTimeFormatOptions,
  ) => string;
  formatTime: (timeStr: string | null | undefined) => string;
  formatPercent: (value: number | null | undefined) => string;
  formatNumber: (
    value: number | null | undefined,
    options?: Intl.NumberFormatOptions,
  ) => string;
  formatDecimal: (
    value: number | null | undefined,
    decimals?: number,
  ) => string;
}
