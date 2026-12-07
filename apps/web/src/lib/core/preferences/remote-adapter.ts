import type { PreferenceEnvelope } from "../persistence/preference-envelope";
import type { ScopeIds } from "../persistence/storage-key";
import type { PreferenceKey, PreferenceValueMap } from "./schema";

/**
 * Future backend synchronization contract (Phase 2).
 * Phase 1 uses local-first persistence only; device-scoped keys never sync remotely.
 */
export interface RemotePreferenceAdapter {
  pullUserPreferences(
    scope: Pick<ScopeIds, "userId" | "orgId">,
  ): Promise<Partial<Record<PreferenceKey, PreferenceEnvelope<unknown>>>>;

  pushPreference<K extends PreferenceKey>(
    scope: Pick<ScopeIds, "userId" | "orgId">,
    key: K,
    envelope: PreferenceEnvelope<PreferenceValueMap[K]>,
    expectedRev?: number,
  ): Promise<{
    accepted: boolean;
    latest?: PreferenceEnvelope<PreferenceValueMap[K]>;
  }>;
}

export class NoopRemotePreferenceAdapter implements RemotePreferenceAdapter {
  async pullUserPreferences(): Promise<
    Partial<Record<PreferenceKey, PreferenceEnvelope<unknown>>>
  > {
    return {};
  }

  async pushPreference<K extends PreferenceKey>(
    _scope: Pick<ScopeIds, "userId" | "orgId">,
    _key: K,
    envelope: PreferenceEnvelope<PreferenceValueMap[K]>,
  ): Promise<{
    accepted: boolean;
    latest?: PreferenceEnvelope<PreferenceValueMap[K]>;
  }> {
    return { accepted: true, latest: envelope };
  }
}
