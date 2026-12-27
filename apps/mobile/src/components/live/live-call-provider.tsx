import React, { useCallback, useMemo, useState } from "react";
import type { MobileJoinTokenResponse } from "@/lib/api/live";
import type { MobileLivePreferences } from "@/lib/live/preferences";

const ActiveCall = React.lazy(() => import("./active-live-call"));

export interface ActiveLiveCall {
  sessionId: string;
  title: string;
  room: MobileJoinTokenResponse & { server_url: string; token: string };
  prefs: MobileLivePreferences;
}

const CallContext = React.createContext<{
  activeSessionId?: string;
  start: (call: ActiveLiveCall) => void;
} | null>(null);

export function useLiveCall() {
  const value = React.useContext(CallContext);
  if (!value) throw new Error("LiveCallProvider is missing");
  return value;
}

export function LiveCallProvider({ children }: React.PropsWithChildren) {
  const [call, setCall] = useState<ActiveLiveCall | null>(null);
  const start = useCallback((incoming: ActiveLiveCall) => {
    setCall((current) => current ?? incoming);
  }, []);
  const value = useMemo(
    () => ({ activeSessionId: call?.sessionId, start }),
    [call, start],
  );
  const end = useCallback(() => {
    setCall((current) => (current === call ? null : current));
  }, [call]);

  return (
    <CallContext.Provider value={value}>
      {children}
      {call && (
        <React.Suspense fallback={null}>
          <ActiveCall call={call} end={end} />
        </React.Suspense>
      )}
    </CallContext.Provider>
  );
}
