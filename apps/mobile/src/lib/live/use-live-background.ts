import { requireOptionalNativeModule } from "expo";
import { useEffect, useEffectEvent, useState } from "react";
import { Platform } from "react-native";

interface SessionOptions {
  connected: boolean;
  allowPip: boolean;
  mic: boolean;
  camera: boolean;
  title: string;
  stopLabel: string;
}

interface LiveSessionNative {
  addListener(
    event: "onPip",
    listener: (value: { active: boolean }) => void,
  ): { remove: () => void };
  addListener(
    event: "onStopSharing" | "onBackgroundError",
    listener: () => void,
  ): { remove: () => void };
  configure(options: SessionOptions): Promise<boolean>;
  stop(): Promise<void>;
  minimize(): Promise<boolean>;
}

const session =
  requireOptionalNativeModule<LiveSessionNative>("OrbisLiveSession");

export function useLiveBackground({
  connected,
  allowPip,
  mic,
  camera,
  title,
  stopLabel,
  stopSharing,
  onBackgroundError,
}: SessionOptions & {
  stopSharing: () => void;
  onBackgroundError: () => void;
}) {
  const onStop = useEffectEvent(stopSharing);
  const reportError = useEffectEvent(onBackgroundError);
  const [inPip, setInPip] = useState(false);
  const [supported, setSupported] = useState(false);
  const moduleUnavailable = connected && Platform.OS === "android" && !session;

  useEffect(() => {
    if (!session) return;
    const subscriptions = [
      session.addListener("onPip", ({ active }) => setInPip(active)),
      session.addListener("onStopSharing", () => onStop()),
      session.addListener("onBackgroundError", () => reportError()),
    ];
    return () => {
      for (const subscription of subscriptions) subscription.remove();
      void session
        .stop()
        .catch((error: unknown) =>
          console.warn("Live session cleanup failed", error),
        );
    };
  }, []);

  useEffect(() => {
    if (moduleUnavailable) reportError();
  }, [moduleUnavailable]);

  useEffect(() => {
    if (!session) return;
    let current = true;
    void session
      .configure({ connected, allowPip, mic, camera, title, stopLabel })
      .then((available) => {
        if (current) setSupported(available);
      })
      .catch((error: unknown) => {
        if (!current) return;
        console.warn("Live background configuration failed", error);
        setSupported(false);
        if (connected) reportError();
      });
    return () => {
      current = false;
    };
  }, [connected, allowPip, mic, camera, title, stopLabel]);

  return {
    inPip,
    canMinimize: connected && allowPip && supported,
    minimize: () => session?.minimize().catch(() => false),
  };
}
