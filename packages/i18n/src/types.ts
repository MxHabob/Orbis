export type TextDirection = "rtl" | "ltr";

export type PluralCategory = "zero" | "one" | "two" | "few" | "many" | "other";

export type PluralForms = Partial<Record<PluralCategory, string>> & {
  other: string;
};

export type MessageValue = string | PluralForms | MessageTree;

export interface MessageTree {
  [key: string]: MessageValue;
}

export type FlatDictionary = Record<string, string | PluralForms>;

export interface LanguagePackManifest {
  code: string;
  name: string;
  nativeName: string;
  dir: TextDirection;
  version: string;
  author?: string;
}

export interface LanguagePack {
  manifest: LanguagePackManifest;
  messages: MessageTree;
}

export interface StoredLanguagePack {
  manifest: LanguagePackManifest;
  /** Pre-flattened O(1) dictionary stored locally on the user's device. */
  flatMessages: FlatDictionary;
  installedAt: string;
  source: "builtin" | "local" | "remote";
}

export interface PackStorageAdapter {
  loadAll(): Promise<StoredLanguagePack[]>;
  save(pack: StoredLanguagePack): Promise<void>;
  remove(code: string): Promise<void>;
  getActiveCode(): string | null;
  setActiveCode(code: string): void;
  /** Synchronous read for zero-FOUC startup on web/mobile. */
  getCachedActivePack?(): StoredLanguagePack | null;
  setCachedActivePack?(pack: StoredLanguagePack | null): void;
}
