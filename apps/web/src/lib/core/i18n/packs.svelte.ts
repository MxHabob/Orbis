import {
  formatMessage,
  loadBuiltinLanguagePack,
  parseLanguagePack,
  toStoredPack,
  type FlatDictionary,
  type LanguagePackManifest,
  type StoredLanguagePack,
} from "@orbis/i18n";
import { getLocale, setLocale } from "#lib/paraglide/runtime";
import { saveExportedFile } from "#lib/shared/utils/download";

const ACTIVE_CODE_KEY = "orbis_i18n_active_pack_code";
const ACTIVE_CACHE_KEY = "orbis_i18n_active_pack_cache";
const IDB_NAME = "orbis_i18n_db";
const IDB_STORE = "packs";
const TAURI_PACKS_DIR = "i18n/packs";

export const BUILTIN_PACK_MANIFESTS: LanguagePackManifest[] = [
  {
    code: "ar",
    name: "Arabic",
    nativeName: "العربية",
    dir: "rtl",
    version: "1.0.0",
  },
  {
    code: "en",
    name: "English",
    nativeName: "English",
    dir: "ltr",
    version: "1.0.0",
  },
];

function resolveBaseLocale(code: string): "ar" | "en" | null {
  const normalized = code.trim().toLowerCase().replace("_", "-");
  if (normalized === "ar" || normalized.startsWith("ar-")) return "ar";
  if (normalized === "en" || normalized.startsWith("en-")) return "en";
  return null;
}

function detectInitialBrowserLocale(): "ar" | "en" {
  if (typeof navigator !== "undefined") {
    const candidates = navigator.languages?.length
      ? navigator.languages
      : navigator.language
        ? [navigator.language]
        : [];
    for (const lang of candidates) {
      const resolved = resolveBaseLocale(lang);
      if (resolved) return resolved;
    }
  }
  return "ar";
}

function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function readSyncCachedPack(): StoredLanguagePack | null {
  if (typeof localStorage === "undefined") return null;
  try {
    const raw = localStorage.getItem(ACTIVE_CACHE_KEY);
    if (!raw) return null;
    return JSON.parse(raw) as StoredLanguagePack;
  } catch {
    return null;
  }
}

function writeSyncCachedPack(pack: StoredLanguagePack | null): void {
  if (typeof localStorage === "undefined") return;
  try {
    if (pack) {
      localStorage.setItem(ACTIVE_CACHE_KEY, JSON.stringify(pack));
    } else {
      localStorage.removeItem(ACTIVE_CACHE_KEY);
    }
  } catch {
    // Ignore storage quota errors for optional sync cache
  }
}

async function openPacksDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(IDB_NAME, 1);
    req.onupgradeneeded = () => {
      const db = req.result;
      if (!db.objectStoreNames.contains(IDB_STORE)) {
        db.createObjectStore(IDB_STORE, { keyPath: "manifest.code" });
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

async function runIdb<T>(
  mode: IDBTransactionMode,
  fn: (store: IDBObjectStore) => IDBRequest<T>,
): Promise<T | undefined> {
  if (typeof indexedDB === "undefined") return undefined;
  const db = await openPacksDb();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(IDB_STORE, mode);
    const req = fn(tx.objectStore(IDB_STORE));
    req.onsuccess = () => resolve(req.result);
    tx.onerror = () => reject(tx.error ?? req.error);
  });
}

async function idbLoadAllPacks(): Promise<StoredLanguagePack[]> {
  return ((await runIdb("readonly", (s) => s.getAll())) ??
    []) as StoredLanguagePack[];
}

async function idbSavePack(pack: StoredLanguagePack): Promise<void> {
  await runIdb("readwrite", (s) => s.put(pack));
}

async function idbRemovePack(code: string): Promise<void> {
  await runIdb("readwrite", (s) => s.delete(code));
}

async function tauriLoadAllPacks(): Promise<StoredLanguagePack[]> {
  const fs = await import("@tauri-apps/plugin-fs");
  const baseDir = fs.BaseDirectory.AppData;
  const exists = await fs.exists(TAURI_PACKS_DIR, { baseDir });
  if (!exists) return [];
  const entries = await fs.readDir(TAURI_PACKS_DIR, { baseDir });
  const packs: StoredLanguagePack[] = [];
  for (const entry of entries) {
    if (!entry.isFile || !entry.name.endsWith(".json")) continue;
    try {
      const content = await fs.readTextFile(
        `${TAURI_PACKS_DIR}/${entry.name}`,
        { baseDir },
      );
      packs.push(JSON.parse(content) as StoredLanguagePack);
    } catch {
      // Skip malformed local pack file
    }
  }
  return packs;
}

async function tauriSavePack(pack: StoredLanguagePack): Promise<void> {
  const fs = await import("@tauri-apps/plugin-fs");
  const baseDir = fs.BaseDirectory.AppData;
  await fs.mkdir(TAURI_PACKS_DIR, { baseDir, recursive: true });
  await fs.writeTextFile(
    `${TAURI_PACKS_DIR}/${pack.manifest.code}.json`,
    JSON.stringify(pack),
    { baseDir },
  );
}

async function tauriRemovePack(code: string): Promise<void> {
  const fs = await import("@tauri-apps/plugin-fs");
  const baseDir = fs.BaseDirectory.AppData;
  const filePath = `${TAURI_PACKS_DIR}/${code}.json`;
  if (await fs.exists(filePath, { baseDir })) {
    await fs.remove(filePath, { baseDir });
  }
}

function syncGlobalOverride(flatDict: FlatDictionary, code: string): void {
  const g = globalThis as {
    __orbis_i18n_override?: (
      key: string,
      params?: Record<string, string | number>,
    ) => string | undefined;
  };
  if (Object.keys(flatDict).length === 0) {
    g.__orbis_i18n_override = undefined;
    return;
  }
  g.__orbis_i18n_override = (key, params) => {
    if (flatDict[key] === undefined) return undefined;
    return formatMessage(flatDict, key, params, code);
  };
}

class LanguagePackStore {
  private initialCached = readSyncCachedPack();

  installedPacks = $state<StoredLanguagePack[]>([]);
  activeCode = $state<string>(
    (typeof localStorage !== "undefined"
      ? localStorage.getItem(ACTIVE_CODE_KEY)
      : null) ??
      this.initialCached?.manifest.code ??
      detectInitialBrowserLocale(),
  );
  /** O(1) flat dictionary of the active local pack. */
  activeFlatDict = $state<FlatDictionary>(
    this.initialCached?.flatMessages ?? {},
  );
  isInitialized = $state(false);

  constructor() {
    syncGlobalOverride(this.activeFlatDict, this.activeCode);
  }

  get availableManifests(): LanguagePackManifest[] {
    const byCode = new Map<string, LanguagePackManifest>();
    for (const builtin of BUILTIN_PACK_MANIFESTS) {
      byCode.set(builtin.code, builtin);
    }
    for (const pack of this.installedPacks) {
      byCode.set(pack.manifest.code, pack.manifest);
    }
    return [...byCode.values()];
  }

  get activeManifest(): LanguagePackManifest {
    return (
      this.availableManifests.find((m) => m.code === this.activeCode) ??
      BUILTIN_PACK_MANIFESTS[0]!
    );
  }

  async init(): Promise<void> {
    if (this.isInitialized || typeof window === "undefined") return;
    try {
      const hasExplicitUserLocale =
        typeof localStorage !== "undefined" &&
        localStorage.getItem(ACTIVE_CODE_KEY) !== null;

      if (!hasExplicitUserLocale && isTauriRuntime()) {
        try {
          const { invoke } = await import("@tauri-apps/api/core");
          const env = await invoke<{ os_locale?: string | null }>(
            "system_get_environment",
          );
          const osLocale = env?.os_locale
            ? resolveBaseLocale(env.os_locale)
            : null;
          if (osLocale && osLocale !== this.activeCode) {
            this.activeCode = osLocale;
          }
        } catch {
          // Ignore if command is unavailable during early startup
        }
      }

      const packs = isTauriRuntime()
        ? await tauriLoadAllPacks()
        : await idbLoadAllPacks();
      this.installedPacks = packs;
      const active = packs.find((p) => p.manifest.code === this.activeCode);
      if (active) {
        this.activeFlatDict = active.flatMessages;
        syncGlobalOverride(active.flatMessages, this.activeCode);
        writeSyncCachedPack(active);
      }
      const baseLocale = resolveBaseLocale(this.activeCode);
      if (baseLocale && getLocale() !== baseLocale) {
        await setLocale(baseLocale, { reload: false });
      }
    } catch (error) {
      console.warn("Failed to hydrate local language packs:", error);
    } finally {
      this.isInitialized = true;
    }
  }

  async installRawPack(raw: unknown): Promise<StoredLanguagePack> {
    const parsed = parseLanguagePack(raw);
    const stored = toStoredPack(parsed, "local");

    if (isTauriRuntime()) {
      await tauriSavePack(stored);
    } else {
      await idbSavePack(stored);
    }

    const next = this.installedPacks.filter(
      (p) => p.manifest.code !== stored.manifest.code,
    );
    next.push(stored);
    this.installedPacks = next;

    if (this.activeCode === stored.manifest.code) {
      this.activeFlatDict = stored.flatMessages;
      syncGlobalOverride(stored.flatMessages, this.activeCode);
      writeSyncCachedPack(stored);
    }

    return stored;
  }

  async importFromFile(file: File): Promise<StoredLanguagePack> {
    const text = await file.text();
    const json = JSON.parse(text) as unknown;
    return this.installRawPack(json);
  }

  async activatePack(code: string): Promise<void> {
    const normalized = code.trim().toLowerCase();
    this.activeCode = normalized;
    if (typeof localStorage !== "undefined") {
      localStorage.setItem(ACTIVE_CODE_KEY, normalized);
    }

    const localPack = this.installedPacks.find(
      (p) => p.manifest.code === normalized,
    );
    this.activeFlatDict = localPack?.flatMessages ?? {};
    syncGlobalOverride(this.activeFlatDict, normalized);
    writeSyncCachedPack(localPack ?? null);

    const baseLocale = resolveBaseLocale(normalized);
    if (baseLocale) {
      await setLocale(baseLocale, { reload: false });
    }

    if (typeof document !== "undefined") {
      const manifest = this.activeManifest;
      document.documentElement.lang = manifest.code;
      document.documentElement.dir = manifest.dir;
    }
  }

  async removePack(code: string): Promise<void> {
    if (isTauriRuntime()) {
      await tauriRemovePack(code);
    } else {
      await idbRemovePack(code);
    }

    this.installedPacks = this.installedPacks.filter(
      (p) => p.manifest.code !== code,
    );

    if (this.activeCode === code) {
      await this.activatePack("ar");
    }
  }

  /** Fast O(1) lookup from the locally cached flat dictionary. */
  t(key: string, params?: Record<string, string | number>): string {
    return formatMessage(this.activeFlatDict, key, params, this.activeCode);
  }

  /** Lazy-load a built-in dictionary from @orbis/i18n domain packs when exporting a template pack. */
  async exportPackTemplate(baseCode: "ar" | "en" = "ar"): Promise<void> {
    const pack = await loadBuiltinLanguagePack(baseCode);
    const payload = JSON.stringify(pack, null, 2);

    await saveExportedFile({
      data: payload,
      filename: `orbis-language-pack-${baseCode}.json`,
      mimeType: "application/json",
      filterName: "JSON",
      extensions: ["json"],
    });
  }
}

export const languagePackStore = new LanguagePackStore();
