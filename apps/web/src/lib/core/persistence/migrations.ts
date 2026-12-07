import type { StorageAdapter } from "./storage-adapter";
import { buildStorageKey, type ScopeIds } from "./storage-key";
import { createEnvelope } from "./preference-envelope";

const RENAMED_SECTION_KEYS: Record<string, { screenId: string; key: string }> =
  {
    "grades.selectedSectionId": {
      screenId: "grades",
      key: "selected_class_id",
    },
    "results.selectedSectionId": {
      screenId: "results",
      key: "selected_class_id",
    },
    "assignments.selectedSectionId": {
      screenId: "assignments",
      key: "selected_class_id",
    },
    "students.sectionId": { screenId: "students", key: "class_id" },
  };

/**
 * Lazy, non-destructive migration from legacy keys (`orbis_theme`, `orbis_appearance_preferences`,
 * `orbis:ui-preferences:v1:...`) into versioned `v2` envelopes.
 * Legacy keys are kept intact during the transition window so older tabs/builds never break.
 */
export function readLegacyPreferenceFallback(
  storage: StorageAdapter,
  key: string,
  ids: ScopeIds,
): unknown {
  if (key === "device.theme") {
    const raw = storage.getItem("orbis_theme");
    if (raw === "light" || raw === "dark" || raw === "system") {
      return raw;
    }
    return undefined;
  }

  if (key === "device.toastPosition") {
    const raw = storage.getItem("orbis_appearance_preferences");
    if (!raw) return undefined;
    try {
      const parsed = JSON.parse(raw) as Record<string, unknown>;
      return parsed.toastPosition;
    } catch {
      return undefined;
    }
  }

  if (
    key === "a11y.fontSize" ||
    key === "a11y.fontWeight" ||
    key === "a11y.contrast" ||
    key === "a11y.motion" ||
    key === "a11y.strongFocus"
  ) {
    const raw = storage.getItem("orbis_appearance_preferences");
    if (!raw) return undefined;
    try {
      const parsed = JSON.parse(raw) as Record<string, unknown>;
      const field = key.split(".")[1];
      return field ? parsed[field] : undefined;
    } catch {
      return undefined;
    }
  }

  // Legacy AI provider/model keys (`orbis_ai_provider_{orgId}`, `orbis_ai_model_{orgId}`)
  if (ids.orgId) {
    const encodedOrg = encodeURIComponent(ids.orgId);
    if (key === "ai.provider") {
      return storage.getItem(`orbis_ai_provider_${encodedOrg}`) ?? undefined;
    }
    if (key === "ai.model") {
      return storage.getItem(`orbis_ai_model_${encodedOrg}`) ?? undefined;
    }
  }

  // Legacy v2 renamed section preference keys (`selected_class_id` -> `selected_section_id`, `class_id` -> `section_id`)
  const legacyScreen = RENAMED_SECTION_KEYS[key];
  if (legacyScreen) {
    const oldV2Key = buildStorageKey(
      "user_org_screen",
      "selection",
      legacyScreen.key,
      { ...ids, screenId: legacyScreen.screenId },
    );
    if (oldV2Key) {
      const raw = storage.getItem(oldV2Key);
      if (raw !== null) {
        try {
          const parsed = JSON.parse(raw) as { value?: unknown };
          if (parsed && "value" in parsed) return parsed.value;
        } catch {
          return undefined;
        }
      }
    }
  }

  // Legacy v1 ui.svelte.ts keys (`orbis:ui-preferences:v1:{userId}:{orgId}:{key}`)
  if (ids.userId && ids.orgId) {
    const v1Key = `orbis:ui-preferences:v1:${encodeURIComponent(ids.userId)}:${encodeURIComponent(ids.orgId)}:${key}`;
    const raw = storage.getItem(v1Key);
    if (raw !== null) {
      try {
        return JSON.parse(raw);
      } catch {
        return undefined;
      }
    }
  }

  return undefined;
}

export function migrateLegacyKeyIfNeeded<T>(
  storage: StorageAdapter,
  v2Key: string,
  prefKey: string,
  schemaVersion: number,
  validate: (value: unknown) => value is T,
  ids: ScopeIds,
): T | undefined {
  if (storage.getItem(v2Key) !== null) return undefined;
  const legacy = readLegacyPreferenceFallback(storage, prefKey, ids);
  if (legacy === undefined || !validate(legacy)) return undefined;
  const envelope = createEnvelope(legacy, schemaVersion, 0);
  storage.setItem(v2Key, JSON.stringify(envelope));
  return legacy;
}

export function resolveLegacyV2Key(
  scope: "device" | "user" | "user_org" | "user_org_screen",
  domain: string,
  key: string,
  ids: ScopeIds,
): string | null {
  return buildStorageKey(scope, domain, key, ids);
}
