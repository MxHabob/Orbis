import type {
  FlatDictionary,
  LanguagePack,
  LanguagePackManifest,
  MessageTree,
  MessageValue,
  PluralCategory,
  PluralForms,
  StoredLanguagePack,
} from "./types";

const PLURAL_KEYS = new Set<string>([
  "zero",
  "one",
  "two",
  "few",
  "many",
  "other",
]);

function isPluralForms(value: unknown): value is PluralForms {
  if (!value || typeof value !== "object" || Array.isArray(value)) return false;
  const entries = Object.entries(value);
  if (entries.length === 0) return false;
  let hasOther = false;
  for (const [k, v] of entries) {
    if (!PLURAL_KEYS.has(k) || typeof v !== "string") return false;
    if (k === "other") hasOther = true;
  }
  return hasOther;
}

/**
 * Flatten a nested message tree into a single-level O(1) dictionary.
 * Runs once when installing or activating a pack — never during UI render.
 */
export function flattenMessages(
  tree: MessageTree,
  prefix = "",
  target: FlatDictionary = {},
): FlatDictionary {
  for (const [key, value] of Object.entries(tree)) {
    const fullKey = prefix ? `${prefix}.${key}` : key;
    if (typeof value === "string") {
      target[fullKey] = value;
    } else if (isPluralForms(value)) {
      target[fullKey] = value;
    } else if (value && typeof value === "object" && !Array.isArray(value)) {
      flattenMessages(value as MessageTree, fullKey, target);
    }
  }
  return target;
}

/**
 * Merge a base fallback dictionary, selected pack, and optional overrides
 * into a single flat dictionary for O(1) runtime lookup.
 */
export function mergeDictionaries(
  ...layers: Array<FlatDictionary | undefined | null>
): FlatDictionary {
  const merged: FlatDictionary = {};
  for (const layer of layers) {
    if (!layer) continue;
    for (const [key, value] of Object.entries(layer)) {
      merged[key] = value;
    }
  }
  return merged;
}

const pluralRulesCache = new Map<string, Intl.PluralRules>();

function getPluralRules(locale: string): Intl.PluralRules {
  let rules = pluralRulesCache.get(locale);
  if (!rules) {
    rules = new Intl.PluralRules(locale);
    pluralRulesCache.set(locale, rules);
  }
  return rules;
}

/**
 * Resolve and interpolate a message from an O(1) flat dictionary.
 */
export function formatMessage(
  dict: FlatDictionary,
  key: string,
  params?: Record<string, string | number>,
  locale = "ar",
  fallbackDict?: FlatDictionary,
): string {
  const entry = dict[key] ?? fallbackDict?.[key];
  if (entry === undefined) return key;

  let template: string;
  if (typeof entry === "string") {
    template = entry;
  } else {
    const rawCount = params?.count;
    const count =
      typeof rawCount === "number" ? rawCount : Number(rawCount ?? 0);
    const category = (
      Number.isFinite(count) ? getPluralRules(locale).select(count) : "other"
    ) as PluralCategory;
    template = entry[category] ?? entry.other;
  }

  if (!params) return template;

  return template.replace(/\{(\w+)\}/g, (match, paramName: string) => {
    const val = params[paramName];
    return val !== undefined ? String(val) : match;
  });
}

/**
 * Validate and parse an imported JSON language pack.
 */
export function parseLanguagePack(raw: unknown): LanguagePack {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) {
    throw new Error("Invalid language pack: expected a JSON object");
  }

  const record = raw as Record<string, unknown>;
  const manifest = record.manifest as Partial<LanguagePackManifest> | undefined;
  if (!manifest || typeof manifest !== "object") {
    throw new Error("Invalid language pack: missing manifest");
  }

  const code = String(manifest.code ?? "")
    .trim()
    .toLowerCase();
  const name = String(manifest.name ?? "").trim();
  const nativeName = String(manifest.nativeName ?? name).trim();
  const dir =
    manifest.dir === "rtl" ? "rtl" : manifest.dir === "ltr" ? "ltr" : null;
  const version = String(manifest.version ?? "1.0.0").trim();

  if (!code || !/^[a-z]{2,8}(-[a-z0-9]{2,8})?$/i.test(code)) {
    throw new Error("Invalid language pack: invalid manifest.code");
  }
  if (!name) {
    throw new Error("Invalid language pack: missing manifest.name");
  }
  if (!dir) {
    throw new Error(
      "Invalid language pack: manifest.dir must be 'rtl' or 'ltr'",
    );
  }

  const messages = record.messages;
  if (!messages || typeof messages !== "object" || Array.isArray(messages)) {
    throw new Error("Invalid language pack: missing messages object");
  }

  return {
    manifest: {
      code,
      name,
      nativeName: nativeName || name,
      dir,
      version: version || "1.0.0",
      ...(typeof manifest.author === "string" && manifest.author.trim()
        ? { author: manifest.author.trim() }
        : {}),
    },
    messages: messages as MessageTree,
  };
}

export function toStoredPack(
  pack: LanguagePack,
  source: StoredLanguagePack["source"] = "local",
): StoredLanguagePack {
  return {
    manifest: pack.manifest,
    flatMessages: flattenMessages(pack.messages),
    installedAt: new Date().toISOString(),
    source,
  };
}
