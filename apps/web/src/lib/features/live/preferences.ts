export interface WebLivePreferences {
  chatOpen: boolean;
  sidebarTab: "chat" | "participants";
  layoutMode: "grid" | "speaker";
  joinMicOn: boolean;
  joinCamOn: boolean;
  audioInputId?: string;
  videoInputId?: string;
  audioOutputId?: string;
}

const STORAGE_KEY = "orbis.live.preferences";

const DEFAULT_PREFS: WebLivePreferences = {
  chatOpen: true,
  sidebarTab: "chat",
  layoutMode: "grid",
  joinMicOn: true,
  joinCamOn: true,
};

export function loadWebLivePreferences(): WebLivePreferences {
  if (typeof localStorage === "undefined") return DEFAULT_PREFS;
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_PREFS;
    const parsed = JSON.parse(raw) as Partial<WebLivePreferences>;
    return {
      chatOpen:
        typeof parsed.chatOpen === "boolean"
          ? parsed.chatOpen
          : DEFAULT_PREFS.chatOpen,
      sidebarTab:
        parsed.sidebarTab === "participants" ? "participants" : "chat",
      layoutMode: parsed.layoutMode === "speaker" ? "speaker" : "grid",
      joinMicOn:
        typeof parsed.joinMicOn === "boolean"
          ? parsed.joinMicOn
          : DEFAULT_PREFS.joinMicOn,
      joinCamOn:
        typeof parsed.joinCamOn === "boolean"
          ? parsed.joinCamOn
          : DEFAULT_PREFS.joinCamOn,
      audioInputId:
        typeof parsed.audioInputId === "string"
          ? parsed.audioInputId
          : undefined,
      videoInputId:
        typeof parsed.videoInputId === "string"
          ? parsed.videoInputId
          : undefined,
      audioOutputId:
        typeof parsed.audioOutputId === "string"
          ? parsed.audioOutputId
          : undefined,
    };
  } catch {
    return DEFAULT_PREFS;
  }
}

export function saveWebLivePreferences(prefs: WebLivePreferences): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(prefs));
  } catch {
    // Best-effort preference persistence
  }
}
