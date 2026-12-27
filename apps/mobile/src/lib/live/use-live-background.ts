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
}

const session =
  requireOptionalNativeModule<LiveSessionNative>("OrbisLiveSession");

const proximity = requireOptionalNativeModule<{
  monitor(enabled: boolean, speaker: boolean): Promise<void>;
}>("OrbisCallProximity");

export function useLiveBackground({
  connected,
  allowPip,
  speaker,
  mic,
  camera,
  title,
  stopLabel,
  stopSharing,
  onBackgroundError,
}: SessionOptions & {
  speaker: boolean;
  stopSharing: () => void;
  onBackgroundError: () => void;
}) {
  useEffect(() => {
    void proximity
      ?.monitor(connected, speaker)
      .catch((error: unknown) =>
        console.warn("Call proximity unavailable", error),
      );
  }, [connected, speaker]);

  useEffect(() => {
    return () => {
      void proximity
        ?.monitor(false, false)
        .catch((error: unknown) =>
          console.warn("Could not release call proximity", error),
        );
    };
  }, []);

  const onStop = useEffectEvent(stopSharing);
  const reportError = useEffectEvent(onBackgroundError);
  const [inPip, setInPip] = useState(false);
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
      .catch((error: unknown) => {
        if (!current) return;
        console.warn("Live background configuration failed", error);
        if (connected) reportError();
      });
    return () => {
      current = false;
    };
  }, [connected, allowPip, mic, camera, title, stopLabel]);

  return { inPip };
}
