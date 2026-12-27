import { getSecureItem, setSecureItem, STORAGE_KEYS } from "@/lib/api/storage";

export interface MobileLivePreferences {
  facingMode: "user" | "environment";
  speakerOn: boolean;
  joinMicOn: boolean;
  joinCamOn: boolean;
}

// Input choices apply to one join only, even on shared devices.
export type LiveDeviceSettings = Pick<
  MobileLivePreferences,
  "speakerOn" | "facingMode"
>;

const DEFAULT_PREFERENCES: LiveDeviceSettings = {
  facingMode: "user",
  speakerOn: true,
};

export async function loadMobileLivePreferences(): Promise<LiveDeviceSettings> {
  try {
    const raw = await getSecureItem(STORAGE_KEYS.LIVE_PREFERENCES);
    if (!raw) return DEFAULT_PREFERENCES;
    const parsed = JSON.parse(raw) as Partial<LiveDeviceSettings>;
    return {
      facingMode: parsed.facingMode === "environment" ? "environment" : "user",
      speakerOn:
        typeof parsed.speakerOn === "boolean"
          ? parsed.speakerOn
          : DEFAULT_PREFERENCES.speakerOn,
    };
  } catch {
    return DEFAULT_PREFERENCES;
  }
}

export async function saveMobileLivePreferences({
  speakerOn,
  facingMode,
}: LiveDeviceSettings): Promise<void> {
  try {
    await setSecureItem(
      STORAGE_KEYS.LIVE_PREFERENCES,
      JSON.stringify({ speakerOn, facingMode }),
    );
  } catch {
    // Best-effort preference persistence
  }
}
