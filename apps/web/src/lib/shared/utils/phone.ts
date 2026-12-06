import { countries } from "@orbis/location/countries-intl";

export interface CountryPhoneRule {
  dialCode: string;
  groups: number[];
  example: string;
}

/**
 * Dial codes for countries in @orbis/location/countries-intl.
 * Priority Arab & common international countries include explicit grouping & examples.
 */
export const COUNTRY_PHONE_RULES: Record<string, CountryPhoneRule> = {
  YE: { dialCode: "+967", groups: [3, 3, 3], example: "777 000 000" },
  SA: { dialCode: "+966", groups: [2, 3, 4], example: "50 123 4567" },
  AE: { dialCode: "+971", groups: [2, 3, 4], example: "50 123 4567" },
  EG: { dialCode: "+20", groups: [2, 4, 4], example: "10 1234 5678" },
  JO: { dialCode: "+962", groups: [1, 4, 4], example: "7 9012 3456" },
  KW: { dialCode: "+965", groups: [4, 4], example: "5012 3456" },
  QA: { dialCode: "+974", groups: [4, 4], example: "3312 3456" },
  BH: { dialCode: "+973", groups: [4, 4], example: "3612 3456" },
  OM: { dialCode: "+968", groups: [4, 4], example: "9212 3456" },
  IQ: { dialCode: "+964", groups: [3, 3, 4], example: "770 123 4567" },
  SY: { dialCode: "+963", groups: [3, 3, 3], example: "933 123 456" },
  LB: { dialCode: "+961", groups: [2, 3, 3], example: "71 123 456" },
  PS: { dialCode: "+970", groups: [2, 3, 4], example: "59 123 4567" },
  SD: { dialCode: "+249", groups: [2, 3, 4], example: "91 123 4567" },
  MA: { dialCode: "+212", groups: [3, 2, 2, 2], example: "612 34 56 78" },
  DZ: { dialCode: "+213", groups: [3, 2, 2, 2], example: "551 23 45 67" },
  TN: { dialCode: "+216", groups: [2, 3, 3], example: "20 123 456" },
  LY: { dialCode: "+218", groups: [2, 3, 4], example: "91 123 4567" },
  MR: { dialCode: "+222", groups: [2, 2, 2, 2], example: "22 12 34 56" },
  SO: { dialCode: "+252", groups: [2, 3, 4], example: "61 123 4567" },
  DJ: { dialCode: "+253", groups: [2, 2, 2, 2], example: "77 12 34 56" },
  KM: { dialCode: "+269", groups: [3, 2, 2], example: "321 23 45" },
  TR: { dialCode: "+90", groups: [3, 3, 2, 2], example: "532 123 45 67" },
  US: { dialCode: "+1", groups: [3, 3, 4], example: "555 123 4567" },
  CA: { dialCode: "+1", groups: [3, 3, 4], example: "555 123 4567" },
  GB: { dialCode: "+44", groups: [4, 6], example: "7700 900123" },
  DE: { dialCode: "+49", groups: [3, 4, 4], example: "151 1234 5678" },
  FR: { dialCode: "+33", groups: [1, 2, 2, 2, 2], example: "6 12 34 56 78" },
  IN: { dialCode: "+91", groups: [5, 5], example: "98765 43210" },
  PK: { dialCode: "+92", groups: [3, 7], example: "300 1234567" },
  BD: { dialCode: "+880", groups: [4, 6], example: "1712 345678" },
  PH: { dialCode: "+63", groups: [3, 3, 4], example: "917 123 4567" },
  ID: { dialCode: "+62", groups: [3, 4, 4], example: "812 3456 7890" },
  MY: { dialCode: "+60", groups: [2, 4, 4], example: "12 3456 7890" },
  CN: { dialCode: "+86", groups: [3, 4, 4], example: "138 0013 8000" },
  JP: { dialCode: "+81", groups: [2, 4, 4], example: "90 1234 5678" },
  KR: { dialCode: "+82", groups: [2, 4, 4], example: "10 1234 5678" },
  AU: { dialCode: "+61", groups: [3, 3, 3], example: "412 345 678" },
  AF: { dialCode: "+93", groups: [2, 3, 4], example: "70 123 4567" },
  AL: { dialCode: "+355", groups: [2, 3, 4], example: "67 212 3456" },
  AR: { dialCode: "+54", groups: [2, 4, 4], example: "11 1234 5678" },
  AT: { dialCode: "+43", groups: [3, 3, 4], example: "664 123 4567" },
  AZ: { dialCode: "+994", groups: [2, 3, 2, 2], example: "50 123 45 67" },
  BE: { dialCode: "+32", groups: [3, 2, 2, 2], example: "470 12 34 56" },
  BR: { dialCode: "+55", groups: [2, 5, 4], example: "11 91234 5678" },
  CH: { dialCode: "+41", groups: [2, 3, 2, 2], example: "78 123 45 67" },
  ES: { dialCode: "+34", groups: [3, 3, 3], example: "612 345 678" },
  ET: { dialCode: "+251", groups: [2, 3, 4], example: "91 123 4567" },
  GH: { dialCode: "+233", groups: [2, 3, 4], example: "24 123 4567" },
  GR: { dialCode: "+30", groups: [3, 3, 4], example: "691 234 5678" },
  HK: { dialCode: "+852", groups: [4, 4], example: "5123 4567" },
  IE: { dialCode: "+353", groups: [2, 3, 4], example: "85 123 4567" },
  IR: { dialCode: "+98", groups: [3, 3, 4], example: "912 345 6789" },
  IT: { dialCode: "+39", groups: [3, 3, 4], example: "312 345 6789" },
  KE: { dialCode: "+254", groups: [3, 6], example: "712 345678" },
  MX: { dialCode: "+52", groups: [2, 4, 4], example: "55 1234 5678" },
  NG: { dialCode: "+234", groups: [3, 3, 4], example: "802 123 4567" },
  NL: { dialCode: "+31", groups: [1, 4, 4], example: "6 1234 5678" },
  NO: { dialCode: "+47", groups: [3, 2, 3], example: "406 12 345" },
  NZ: { dialCode: "+64", groups: [2, 3, 4], example: "21 123 4567" },
  PL: { dialCode: "+48", groups: [3, 3, 3], example: "512 345 678" },
  PT: { dialCode: "+351", groups: [3, 3, 3], example: "912 345 678" },
  RU: { dialCode: "+7", groups: [3, 3, 2, 2], example: "912 345 67 89" },
  SE: { dialCode: "+46", groups: [2, 3, 2, 2], example: "70 123 45 67" },
  SG: { dialCode: "+65", groups: [4, 4], example: "8123 4567" },
  TH: { dialCode: "+66", groups: [2, 3, 4], example: "81 234 5678" },
  TZ: { dialCode: "+255", groups: [3, 3, 3], example: "712 345 678" },
  UA: { dialCode: "+380", groups: [2, 3, 2, 2], example: "50 123 45 67" },
  UG: { dialCode: "+256", groups: [3, 6], example: "712 345678" },
  ZA: { dialCode: "+27", groups: [2, 3, 4], example: "71 123 4567" },
};

export const PHONE_PRIORITY_CODES = [
  "YE",
  "SA",
  "EG",
  "AE",
  "JO",
  "SY",
  "LB",
  "PS",
  "KW",
  "QA",
  "BH",
  "OM",
  "IQ",
  "SD",
  "MA",
  "DZ",
  "TN",
  "LY",
  "TR",
  "US",
  "GB",
  "IN",
  "PK",
];

export interface PhoneCountryItem {
  alpha2: string;
  name: string;
  name_ar: string;
  emoji: string;
  dialCode: string;
  groups: number[];
  example: string;
}

const DEFAULT_GROUPS = [3, 3, 4];

let arDisplayNames: Intl.DisplayNames | null = null;
try {
  arDisplayNames = new Intl.DisplayNames(["ar"], { type: "region" });
} catch {
  arDisplayNames = null;
}

export function getPhoneCountries(): PhoneCountryItem[] {
  const list: PhoneCountryItem[] = [];
  for (const c of countries) {
    const rule = COUNTRY_PHONE_RULES[c.alpha2];
    if (!rule) continue;
    let nameAr = c.name;
    try {
      nameAr = arDisplayNames?.of(c.alpha2) || c.name;
    } catch {
      nameAr = c.name;
    }
    list.push({
      alpha2: c.alpha2,
      name: c.name,
      name_ar: nameAr,
      emoji: c.emoji ?? "",
      dialCode: rule.dialCode,
      groups: rule.groups,
      example: rule.example,
    });
  }

  return list.sort((a, b) => {
    const idxA = PHONE_PRIORITY_CODES.indexOf(a.alpha2);
    const idxB = PHONE_PRIORITY_CODES.indexOf(b.alpha2);
    if (idxA !== -1 && idxB !== -1) return idxA - idxB;
    if (idxA !== -1) return -1;
    if (idxB !== -1) return 1;
    return a.name.localeCompare(b.name);
  });
}

export function getMaxDigits(groups: number[] = DEFAULT_GROUPS): number {
  const total = groups.reduce((sum, size) => sum + size, 0);
  return total > 0 ? total : 15;
}

export function formatLocalDigits(
  digits: string,
  groups: number[] = DEFAULT_GROUPS,
): string {
  const maxDigits = getMaxDigits(groups);
  const clean = digits.replace(/\D/g, "").slice(0, maxDigits);
  if (!clean) return "";
  const parts: string[] = [];
  let offset = 0;
  for (const size of groups) {
    if (offset >= clean.length) break;
    parts.push(clean.slice(offset, offset + size));
    offset += size;
  }
  return parts.join(" ");
}

export function parsePhoneValue(
  raw: string | null | undefined,
  items: PhoneCountryItem[],
  fallbackAlpha2 = "YE",
): { country: PhoneCountryItem; localDigits: string; formattedLocal: string } {
  const trimmed = (raw ?? "").trim();
  const fallback =
    items.find((c) => c.alpha2 === fallbackAlpha2.toUpperCase()) ??
    items.find((c) => c.alpha2 === "YE") ??
    items[0];

  if (!trimmed) {
    return { country: fallback, localDigits: "", formattedLocal: "" };
  }

  if (trimmed.startsWith("+") || trimmed.startsWith("00")) {
    const normalized = trimmed.startsWith("00")
      ? `+${trimmed.slice(2)}`
      : trimmed;
    const digitsOnly = normalized.replace(/[^\d+]/g, "");
    // Match longest dial code first
    const sortedByDialLen = [...items].sort(
      (a, b) => b.dialCode.length - a.dialCode.length,
    );
    const matched = sortedByDialLen.find((c) =>
      digitsOnly.startsWith(c.dialCode),
    );
    if (matched) {
      const localDigits = digitsOnly.slice(matched.dialCode.length);
      return {
        country: matched,
        localDigits,
        formattedLocal: formatLocalDigits(localDigits, matched.groups),
      };
    }
  }

  const localDigits = trimmed.replace(/\D/g, "");
  return {
    country: fallback,
    localDigits,
    formattedLocal: formatLocalDigits(localDigits, fallback.groups),
  };
}
