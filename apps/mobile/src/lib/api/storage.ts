/**
 * @module @orbis/mobile-api/storage
 *
 * Secure persistent storage wrapper for mobile.
 * Uses hardware-backed Keychain/KeyStore via expo-secure-store on iOS/Android,
 * with graceful fallback to localStorage / in-memory on Web and unsupported platforms.
 */

import * as Crypto from "expo-crypto";
import * as SecureStore from "expo-secure-store";
import { Platform } from "react-native";

export const STORAGE_KEYS = {
  TOKEN: "orbis_token",
  REFRESH_TOKEN: "orbis_refresh_token",
  SESSION_META: "orbis_session_meta",
  LOGIN_IDENTIFIER: "orbis_login_identifier",
  USER: "orbis_user",
  EFFECTIVE_CONTEXT: "orbis_effective_context",
  DEVICE_ID: "orbis_device_id",
  ONBOARDING_COMPLETE: "orbis_mobile_onboarding_complete",
  SETUP_COMPLETE: "orbis_is_setup_complete",
  API_BASE_URL: "orbis_api_base_url",
  INSTITUTIONS: "orbis_institutions",
  ACTIVE_INSTITUTION_ID: "orbis_active_institution_id",
  INSTITUTION_SESSIONS: "orbis_institution_sessions",
  LIVE_PREFERENCES: "orbis_live_preferences",
} as const;

export interface InstitutionSessionSnapshot {
  token: string;
  refreshToken?: string | null;
  sessionMeta?: string | null;
  mfaEnrollmentRequired?: boolean;
  endpoint?: string;
  loginIdentifier?: string | null;
  user: string;
  effectiveContext: string | null;
  setupComplete: string | null;
}

const memoryFallback = new Map<string, string>();

async function isSecureStoreSupported(): Promise<boolean> {
  if (Platform.OS === "web") return false;
  try {
    return await SecureStore.isAvailableAsync();
  } catch {
    return false;
  }
}

export async function getSecureItem(key: string): Promise<string | null> {
  try {
    const supported = await isSecureStoreSupported();
    if (supported) {
      return await SecureStore.getItemAsync(key);
    }
  } catch (err) {
    console.warn(`[SecureStore] Error reading key "${key}":`, err);
  }

  // Fallback to localStorage (Web) or in-memory
  if (typeof window !== "undefined" && window.localStorage) {
    return window.localStorage.getItem(key);
  }
  return memoryFallback.get(key) ?? null;
}

export async function setSecureItem(key: string, value: string): Promise<void> {
  try {
    const supported = await isSecureStoreSupported();
    if (supported) {
      await SecureStore.setItemAsync(key, value, {
        keychainAccessible: SecureStore.WHEN_UNLOCKED_THIS_DEVICE_ONLY,
      });
      return;
    }
  } catch (err) {
    console.warn(`[SecureStore] Error writing key "${key}":`, err);
  }

  if (typeof window !== "undefined" && window.localStorage) {
    window.localStorage.setItem(key, value);
    return;
  }
  memoryFallback.set(key, value);
}

export async function deleteSecureItem(key: string): Promise<void> {
  try {
    const supported = await isSecureStoreSupported();
    if (supported) {
      await SecureStore.deleteItemAsync(key);
      return;
    }
  } catch (err) {
    console.warn(`[SecureStore] Error deleting key "${key}":`, err);
  }

  if (typeof window !== "undefined" && window.localStorage) {
    window.localStorage.removeItem(key);
    return;
  }
  memoryFallback.delete(key);
}

function isValidInstitutionSession(
  value: unknown,
): value is InstitutionSessionSnapshot {
  return (
    typeof value === "object" &&
    value !== null &&
    "token" in value &&
    typeof value.token === "string" &&
    "user" in value &&
    typeof value.user === "string" &&
    "effectiveContext" in value &&
    (typeof value.effectiveContext === "string" ||
      value.effectiveContext === null) &&
    "setupComplete" in value &&
    (typeof value.setupComplete === "string" || value.setupComplete === null)
  );
}

async function readInstitutionSessions(): Promise<
  Record<string, InstitutionSessionSnapshot>
> {
  const stored = await getSecureItem(STORAGE_KEYS.INSTITUTION_SESSIONS);
  if (!stored) return {};

  try {
    const parsed: unknown = JSON.parse(stored);
    if (
      typeof parsed !== "object" ||
      parsed === null ||
      Array.isArray(parsed)
    ) {
      return {};
    }

    const valid: Record<string, InstitutionSessionSnapshot> = {};
    for (const [id, snapshot] of Object.entries(parsed)) {
      if (isValidInstitutionSession(snapshot)) {
        valid[id] = snapshot;
      }
    }
    return valid;
  } catch (err) {
    console.warn("[SecureStore] Corrupted institution sessions cache:", err);
    return {};
  }
}

function institutionSessionKey(institutionId: string) {
  const id = Array.from(institutionId, (char) =>
    char.codePointAt(0)!.toString(16),
  ).join("-");
  return `orbis_institution_session_${id}`;
}

export async function getInstitutionSession(
  institutionId: string,
): Promise<InstitutionSessionSnapshot | null> {
  const stored = await getSecureItem(institutionSessionKey(institutionId));
  if (stored) {
    try {
      const parsed: unknown = JSON.parse(stored);
      return isValidInstitutionSession(parsed) ? parsed : null;
    } catch {
      return null;
    }
  }
  const legacy = (await readInstitutionSessions())[institutionId];
  if (!legacy) return null;
  await setInstitutionSession(institutionId, legacy);
  return legacy;
}

export async function setInstitutionSession(
  institutionId: string,
  snapshot: InstitutionSessionSnapshot,
): Promise<void> {
  await setSecureItem(
    institutionSessionKey(institutionId),
    JSON.stringify(snapshot),
  );
}

export async function deleteInstitutionSession(
  institutionId: string,
): Promise<void> {
  await deleteSecureItem(institutionSessionKey(institutionId));
  const legacy = await readInstitutionSessions();
  if (!(institutionId in legacy)) return;
  delete legacy[institutionId];
  await setSecureItem(
    STORAGE_KEYS.INSTITUTION_SESSIONS,
    JSON.stringify(legacy),
  );
}

let deviceIdRequest: Promise<string> | undefined;

async function readOrCreateDeviceId() {
  const existing = await getSecureItem(STORAGE_KEYS.DEVICE_ID);
  if (existing) return existing;
  const randomBytes = await Crypto.getRandomBytesAsync(12);
  const hexSuffix = Array.from(randomBytes, (b) =>
    b.toString(16).padStart(2, "0"),
  ).join("");
  const generated = `mob-${hexSuffix}`;
  await setSecureItem(STORAGE_KEYS.DEVICE_ID, generated);
  return generated;
}

export const authStorage = {
  getAccessToken: () => getSecureItem(STORAGE_KEYS.TOKEN),
  setAccessToken: (token: string) => setSecureItem(STORAGE_KEYS.TOKEN, token),
  getRefreshToken: () => getSecureItem(STORAGE_KEYS.REFRESH_TOKEN),
  setRefreshToken: (token: string) =>
    setSecureItem(STORAGE_KEYS.REFRESH_TOKEN, token),
  getLoginIdentifier: () => getSecureItem(STORAGE_KEYS.LOGIN_IDENTIFIER),
  setLoginIdentifier: (identifier: string) =>
    setSecureItem(STORAGE_KEYS.LOGIN_IDENTIFIER, identifier),
  getOrCreateDeviceId: () => {
    // Login and SDK headers can both request an installation ID on first use.
    deviceIdRequest ??= readOrCreateDeviceId().finally(() => {
      deviceIdRequest = undefined;
    });
    return deviceIdRequest;
  },
  clear: async () => {
    await Promise.all([
      deleteSecureItem(STORAGE_KEYS.TOKEN),
      deleteSecureItem(STORAGE_KEYS.REFRESH_TOKEN),
      deleteSecureItem(STORAGE_KEYS.SESSION_META),
      deleteSecureItem(STORAGE_KEYS.LOGIN_IDENTIFIER),
      deleteSecureItem(STORAGE_KEYS.USER),
      deleteSecureItem(STORAGE_KEYS.EFFECTIVE_CONTEXT),
    ]);
  },
};
