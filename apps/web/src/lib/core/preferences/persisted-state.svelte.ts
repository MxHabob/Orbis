import type { ScopeIds } from "../persistence/storage-key";
import { preferencesService } from "./preferences.svelte";
import type { PreferenceKey, PreferenceValueMap } from "./schema";

/**
 * Zero-$effect reactive persisted state backed by `PreferencesService`
 * (SvelteMap + immediate localStorage persistence for screen selections).
 * Survives navigation, hard refresh, and closing/reopening the app.
 */
export function usePersistedPreference<K extends PreferenceKey>(
  key: K,
  getScope?: () => ScopeIds,
  options?: { fallback?: () => PreferenceValueMap[K] },
) {
  return {
    get value(): PreferenceValueMap[K] {
      const scope = getScope?.();
      const envelope = preferencesService.getEnvelope(key, scope);
      if (envelope) return envelope.data;
      if (options?.fallback) return options.fallback();
      return preferencesService.get(key, scope);
    },
    set value(next: PreferenceValueMap[K]) {
      preferencesService.set(key, next, getScope?.());
    },
  };
}
