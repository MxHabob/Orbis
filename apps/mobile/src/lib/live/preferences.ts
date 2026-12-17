import { getSecureItem, setSecureItem, STORAGE_KEYS } from "@/lib/api/storage";

export interface MobileLivePreferences {
  facingMode: "user" | "environment";
  speakerOn: boolean;
  joinMicOn: boolean;
  joinCamOn: boolean;
}

const DEFAULT_PREFERENCES: MobileLivePreferences = {
  facingMode: "user",
  speakerOn: true,
  joinMicOn: true,
  joinCamOn: true,
};

export async function loadMobileLivePreferences(): Promise<MobileLivePreferences> {
  try {
    const raw = await getSecureItem(STORAGE_KEYS.LIVE_PREFERENCES);
    if (!raw) return DEFAULT_PREFERENCES;
    const parsed = JSON.parse(raw) as Partial<MobileLivePreferences>;
    return {
      facingMode: parsed.facingMode === "environment" ? "environment" : "user",
      speakerOn:
        typeof parsed.speakerOn === "boolean"
          ? parsed.speakerOn
          : DEFAULT_PREFERENCES.speakerOn,
      joinMicOn:
        typeof parsed.joinMicOn === "boolean"
          ? parsed.joinMicOn
          : DEFAULT_PREFERENCES.joinMicOn,
      joinCamOn:
        typeof parsed.joinCamOn === "boolean"
          ? parsed.joinCamOn
          : DEFAULT_PREFERENCES.joinCamOn,
    };
  } catch {
    return DEFAULT_PREFERENCES;
  }
}

export async function saveMobileLivePreferences(
  prefs: MobileLivePreferences,
): Promise<void> {
  try {
    await setSecureItem(STORAGE_KEYS.LIVE_PREFERENCES, JSON.stringify(prefs));
  } catch {
    // Best-effort preference persistence
  }
}
