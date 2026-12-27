import { useIsFocused } from "expo-router";
import { useCallback, useEffect, useRef, useState } from "react";
import { AppState } from "react-native";
import { mediaPermission, type MediaKind } from "@/lib/live/media-permission";
import {
  PreviewAudioSession,
  previewAudio,
  type PreviewOutput,
} from "@/lib/live/preview-audio";
import type { LiveDeviceSettings } from "@/lib/live/preferences";
import { useI18n } from "@/lib/i18n";

type Capabilities = { audio: boolean; video: boolean };
type Issue = "mic" | "camera" | "micDenied" | "cameraDenied" | "output";

export function usePrejoinDevices(
  permissions: Capabilities,
  initial?: LiveDeviceSettings,
) {
  const { t } = useI18n();
  const focused = useIsFocused();
  const [audio] = useState(() => new PreviewAudioSession());
  const [micOn, setMic] = useState(false);
  const [camOn, setCam] = useState(false);
  const [cameraReady, setCameraReady] = useState(false);
  const [facingMode, setFacing] = useState(initial?.facingMode ?? "user");
  const [speakerOn, setSpeaker] = useState(initial?.speakerOn ?? true);
  const [output, setOutput] = useState<PreviewOutput>();
  const [issue, setIssue] = useState<Issue>();
  const [busy, setBusy] = useState(false);
  const locked = useRef(false);
  const current = useRef(0);
  const active = useRef(false);

  const release = useCallback(() => {
    current.current++;
    locked.current = false;
    setMic(false);
    setCam(false);
    setCameraReady(false);
    setBusy(false);
    return audio.stop();
  }, [audio]);

  // Never revive capture after navigating away, locking the phone or opening settings.
  useEffect(() => {
    if (!focused) return;
    active.current = AppState.currentState !== "background";
    const listener = AppState.addEventListener("change", (state) => {
      active.current = state === "active";
      if (state === "background") void release();
    });
    return () => {
      active.current = false;
      listener.remove();
      void release();
    };
  }, [focused, release]);

  useEffect(() => {
    if (!focused || !previewAudio) return;
    let alive = true;
    const refresh = () => {
      void previewAudio
        ?.output()
        .then((value) => {
          if (alive) setOutput(value);
        })
        .catch(() => {
          if (alive) setOutput(undefined);
        });
    };
    const devices = previewAudio.addListener("onOutputChanged", refresh);
    const interrupted = previewAudio.addListener("onMicInterrupted", () => {
      if (!alive) return;
      setMic(false);
      setIssue("mic");
      void audio.stop();
    });
    refresh();
    return () => {
      alive = false;
      devices.remove();
      interrupted.remove();
    };
  }, [audio, focused]);

  async function run(
    kind: MediaKind | "output",
    task: (valid: () => boolean) => Promise<void>,
  ) {
    if (locked.current || !active.current) return;
    locked.current = true;
    const id = ++current.current;
    const valid = () => id === current.current && active.current;
    setBusy(true);
    setIssue(undefined);
    try {
      await task(valid);
    } catch {
      if (valid()) setIssue(kind);
    } finally {
      if (current.current === id) {
        locked.current = false;
        setBusy(false);
      }
    }
  }

  async function enable(kind: MediaKind, valid: () => boolean) {
    const response = await mediaPermission(kind, true);
    if (!valid()) return;
    if (!response.granted) {
      setIssue(kind === "mic" ? "micDenied" : "cameraDenied");
      return;
    }
    if (kind === "camera") {
      setCameraReady(false);
      setCam(true);
    } else {
      if (previewAudio) await audio.monitor(speakerOn);
      if (valid()) setMic(true);
      else await audio.stop();
    }
  }

  const cameraFailed = useCallback(() => {
    setCam(false);
    setCameraReady(false);
    setIssue("camera");
  }, []);

  useEffect(() => {
    if (!camOn || cameraReady) return;
    const timeout = setTimeout(cameraFailed, 12000);
    return () => clearTimeout(timeout);
  }, [camOn, cameraReady, cameraFailed]);

  function toggle(kind: MediaKind) {
    if (kind === "camera" ? !permissions.video : !permissions.audio) return;
    void run(kind, async (valid) => {
      if (kind === "camera" && camOn) {
        setCam(false);
        setCameraReady(false);
      } else if (kind === "mic" && micOn) {
        setMic(false);
        await audio.stop();
      } else {
        await enable(kind, valid);
      }
    });
  }

  const external = output?.kind === "headset";
  const speaker = output?.hasReceiver === false || speakerOn;
  const errors = {
    camera: t("prejoin_camera_failed"),
    mic: t("prejoin_mic_failed"),
    cameraDenied: t("prejoin_camera_denied"),
    micDenied: t("prejoin_mic_denied"),
    output: t("live_audio_failed"),
  };
  return {
    camOn: camOn && focused && permissions.video,
    micOn: micOn && focused && permissions.audio,
    facingMode,
    speaker,
    cameraReady,
    joinDisabled: busy || (camOn && !cameraReady),
    busy,
    issue: issue && errors[issue],
    showSettings: issue === "micDenied" || issue === "cameraDenied",
    outputLabel: external
      ? output.name || t("prejoin_headset")
      : speaker
        ? t("live_speaker")
        : t("live_earpiece"),
    external,
    hasAudioPreview: Boolean(previewAudio),
    canSwitch: !external && output?.hasReceiver !== false,
    toggle,
    cameraFailed,
    markCameraReady: () => setCameraReady(true),
    flip: () => {
      setCameraReady(false);
      setFacing(facingMode === "user" ? "environment" : "user");
    },
    toggleSpeaker: () =>
      void run("output", async (valid) => {
        await audio.switchOutput(!speaker);
        if (valid()) setSpeaker(!speaker);
      }),
    testSound: () => void run("output", () => audio.test(speaker)),
    release,
  };
}
