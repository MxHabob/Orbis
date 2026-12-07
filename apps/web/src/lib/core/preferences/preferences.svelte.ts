import { SvelteMap } from "svelte/reactivity";
import { migrateLegacyKeyIfNeeded } from "../persistence/migrations";
import {
  createEnvelope,
  isNewerEnvelope,
  parseEnvelope,
  type PreferenceEnvelope,
} from "../persistence/preference-envelope";
import {
  localStorageAdapter,
  type StorageAdapter,
} from "../persistence/storage-adapter";
import { buildStorageKey, type ScopeIds } from "../persistence/storage-key";
import {
  NoopRemotePreferenceAdapter,
  type RemotePreferenceAdapter,
} from "./remote-adapter";
import {
  PREFERENCE_DEFINITIONS,
  type PreferenceDefinition,
  type PreferenceKey,
  type PreferenceValueMap,
} from "./schema";

export class PreferencesService {
  private readonly cache = new SvelteMap<string, PreferenceEnvelope<unknown>>();
  private readonly pendingWrites = new Map<string, string>();
  private flushTimer: ReturnType<typeof setTimeout> | null = null;
  private readonly scopeState = new SvelteMap<"userId" | "orgId", string>();

  constructor(
    private readonly storage: StorageAdapter = localStorageAdapter,
    private readonly remote: RemotePreferenceAdapter = new NoopRemotePreferenceAdapter(),
  ) {
    if (typeof window !== "undefined") {
      window.addEventListener("storage", this.handleStorageEvent);
    }
  }

  private get boundUserId(): string {
    return this.scopeState.get("userId") ?? "";
  }

  private get boundOrgId(): string {
    return this.scopeState.get("orgId") ?? "";
  }

  bindScope(userId: string, orgId: string): void {
    this.scopeState.set("userId", userId);
    this.scopeState.set("orgId", orgId);
  }

  getBoundScope(): ScopeIds {
    return {
      userId: this.boundUserId,
      orgId: this.boundOrgId,
    };
  }

  private resolveStorageKey<K extends PreferenceKey>(
    def: PreferenceDefinition<K>,
    ids?: ScopeIds,
  ): string | null {
    const merged: ScopeIds = {
      userId: ids?.userId ?? this.boundUserId,
      orgId: ids?.orgId ?? this.boundOrgId,
      screenId: ids?.screenId ?? def.screenId,
    };
    return buildStorageKey(def.scope, def.domain, def.storageKeyName, merged);
  }

  private loadEnvelope<K extends PreferenceKey>(
    key: K,
    ids?: ScopeIds,
  ): PreferenceEnvelope<PreferenceValueMap[K]> | null {
    const def = PREFERENCE_DEFINITIONS[key];
    const storageKey = this.resolveStorageKey(def, ids);
    if (!storageKey) return null;

    const cached = this.cache.get(storageKey) as
      | PreferenceEnvelope<PreferenceValueMap[K]>
      | undefined;
    if (cached && def.validate(cached.data)) {
      return cached;
    }

    const mergedIds: ScopeIds = {
      userId: ids?.userId ?? this.boundUserId,
      orgId: ids?.orgId ?? this.boundOrgId,
      screenId: ids?.screenId ?? def.screenId,
    };
    migrateLegacyKeyIfNeeded(
      this.storage,
      storageKey,
      key,
      def.schemaVersion,
      def.validate,
      mergedIds,
    );

    const parsed = parseEnvelope(
      this.storage.getItem(storageKey),
      def.validate,
      undefined,
      def.schemaVersion,
    );
    return parsed;
  }

  get<K extends PreferenceKey>(key: K, ids?: ScopeIds): PreferenceValueMap[K] {
    const def = PREFERENCE_DEFINITIONS[key];
    const envelope = this.loadEnvelope(key, ids);
    return envelope ? envelope.data : def.defaultValue;
  }

  getEnvelope<K extends PreferenceKey>(
    key: K,
    ids?: ScopeIds,
  ): PreferenceEnvelope<PreferenceValueMap[K]> | null {
    return this.loadEnvelope(key, ids);
  }

  set<K extends PreferenceKey>(
    key: K,
    value: PreferenceValueMap[K],
    ids?: ScopeIds,
    options?: { immediate?: boolean },
  ): void {
    const def = PREFERENCE_DEFINITIONS[key];
    if (!def.validate(value)) return;

    const storageKey = this.resolveStorageKey(def, ids);
    if (!storageKey) return;

    const current = this.loadEnvelope(key, ids);
    if (current && JSON.stringify(current.data) === JSON.stringify(value)) {
      return;
    }
    const next = createEnvelope(value, def.schemaVersion, current?.rev ?? 0);
    this.cache.set(storageKey, next);

    const serialized = JSON.stringify(next);
    const shouldFlushImmediately =
      options?.immediate ?? def.scope === "user_org_screen";
    if (shouldFlushImmediately) {
      this.pendingWrites.delete(storageKey);
      this.storage.setItem(storageKey, serialized);
    } else {
      this.pendingWrites.set(storageKey, serialized);
      this.scheduleFlush();
    }

    if (def.scope !== "device") {
      const mergedIds = {
        userId: ids?.userId ?? this.boundUserId,
        orgId: ids?.orgId ?? this.boundOrgId,
      };
      void this.remote.pushPreference(mergedIds, key, next, current?.rev);
    }
  }

  /**
   * Apply an incoming envelope (from cross-tab `storage` event or remote sync).
   * Enforces the monotonic revision guard so stale updates never overwrite newer state.
   */
  applyIncoming<K extends PreferenceKey>(
    key: K,
    incoming: PreferenceEnvelope<PreferenceValueMap[K]>,
    ids?: ScopeIds,
  ): boolean {
    const def = PREFERENCE_DEFINITIONS[key];
    if (!def.validate(incoming.data)) return false;

    const storageKey = this.resolveStorageKey(def, ids);
    if (!storageKey) return false;

    const current = this.loadEnvelope(key, ids);
    if (!isNewerEnvelope(incoming, current)) {
      return false;
    }

    this.cache.set(storageKey, incoming);
    this.storage.setItem(storageKey, JSON.stringify(incoming));
    return true;
  }

  reset<K extends PreferenceKey>(key: K, ids?: ScopeIds): void {
    const def = PREFERENCE_DEFINITIONS[key];
    this.set(key, def.defaultValue, ids, { immediate: true });
  }

  resetDomain(domain: string, ids?: ScopeIds): void {
    for (const key of Object.keys(PREFERENCE_DEFINITIONS) as PreferenceKey[]) {
      const def = PREFERENCE_DEFINITIONS[key];
      if (def.domain === domain) {
        this.reset(key, ids);
      }
    }
  }

  flush(): void {
    if (this.flushTimer !== null) {
      clearTimeout(this.flushTimer);
      this.flushTimer = null;
    }
    for (const [storageKey, serialized] of this.pendingWrites.entries()) {
      this.storage.setItem(storageKey, serialized);
    }
    this.pendingWrites.clear();
  }

  /**
   * Clear in-memory non-device preference cache during logout or account switch
   * without erasing device-level preferences from storage.
   */
  clearUserMemoryCache(): void {
    this.flush();
    this.scopeState.set("userId", "");
    this.scopeState.set("orgId", "");
    for (const storageKey of [...this.cache.keys()]) {
      if (!storageKey.startsWith("orbis:v2:device:")) {
        this.cache.delete(storageKey);
      }
    }
  }

  private scheduleFlush(): void {
    if (this.flushTimer !== null) return;
    this.flushTimer = setTimeout(() => {
      this.flushTimer = null;
      this.flush();
    }, 120);
  }

  private handleStorageEvent = (event: StorageEvent): void => {
    if (!event.key || !event.key.startsWith("orbis:v2:") || !event.newValue) {
      return;
    }
    try {
      const parsed = JSON.parse(event.newValue) as PreferenceEnvelope<unknown>;
      const existing = this.cache.get(event.key);
      if (isNewerEnvelope(parsed, existing)) {
        this.cache.set(event.key, parsed);
      }
    } catch {
      // Ignore malformed cross-tab payload
    }
  };
}

export const preferencesService = new PreferencesService();
