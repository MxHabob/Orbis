import { getSecureItem, setSecureItem, STORAGE_KEYS } from "@/lib/api/storage";

export type ControlsDock = "start" | "end" | "bottom";

export interface MobileLivePreferences {
  facingMode: "user" | "environment";
  speakerOn: boolean;
  joinMicOn: boolean;
  joinCamOn: boolean;
  controlsDock?: ControlsDock;
  controlsRatioY?: number;
}

// Input choices apply to one join only, even on shared devices.
export type LiveDeviceSettings = Pick<
  MobileLivePreferences,
  "speakerOn" | "facingMode" | "controlsDock" | "controlsRatioY"
>;

const DEFAULT_PREFERENCES: LiveDeviceSettings = {
  facingMode: "user",
  speakerOn: true,
  controlsDock: "start",
  controlsRatioY: 0.5,
};

export async function loadMobileLivePreferences(): Promise<LiveDeviceSettings> {
  try {
    const raw = await getSecureItem(STORAGE_KEYS.LIVE_PREFERENCES);
    if (!raw) return DEFAULT_PREFERENCES;
    const parsed = JSON.parse(raw) as Partial<LiveDeviceSettings>;
    const controlsDock: ControlsDock =
      parsed.controlsDock === "end" || parsed.controlsDock === "bottom"
        ? parsed.controlsDock
        : "start";
    const controlsRatioY =
      typeof parsed.controlsRatioY === "number" &&
      Number.isFinite(parsed.controlsRatioY) &&
      parsed.controlsRatioY >= 0 &&
      parsed.controlsRatioY <= 1
        ? parsed.controlsRatioY
        : DEFAULT_PREFERENCES.controlsRatioY;
    return {
      facingMode: parsed.facingMode === "environment" ? "environment" : "user",
      speakerOn:
        typeof parsed.speakerOn === "boolean"
          ? parsed.speakerOn
          : DEFAULT_PREFERENCES.speakerOn,
      controlsDock,
      controlsRatioY,
    };
  } catch {
    return DEFAULT_PREFERENCES;
  }
}

export async function saveMobileLivePreferences(
  next: Partial<LiveDeviceSettings> &
    Pick<LiveDeviceSettings, "speakerOn" | "facingMode">,
): Promise<void> {
  try {
    const current = await loadMobileLivePreferences();
    await setSecureItem(
      STORAGE_KEYS.LIVE_PREFERENCES,
      JSON.stringify({
        speakerOn: next.speakerOn,
        facingMode: next.facingMode,
        controlsDock: next.controlsDock ?? current.controlsDock ?? "start",
        controlsRatioY: next.controlsRatioY ?? current.controlsRatioY ?? 0.5,
      }),
    );
  } catch {
    // Best-effort preference persistence
  }
}
