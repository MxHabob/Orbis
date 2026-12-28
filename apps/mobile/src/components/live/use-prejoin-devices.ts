import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AppState } from "react-native";
import { useI18n } from "@/lib/i18n";
import { mediaPermission, type MediaKind } from "@/lib/live/media-permission";
import type { LiveDeviceSettings } from "@/lib/live/preferences";

type Capabilities = { audio: boolean; video: boolean };
type Issue = "mic" | "camera" | "micDenied" | "cameraDenied";

const CAMERA_READY_TIMEOUT_MS = 12_000;

export function usePrejoinDevices(
  permissions: Capabilities,
  initial?: LiveDeviceSettings,
) {
  const { t } = useI18n();
  const [micOn, setMic] = useState(false);
  const [camOn, setCam] = useState(false);
  const [cameraReady, setCameraReady] = useState(false);
  const [facingMode, setFacing] = useState<"user" | "environment">(
    initial?.facingMode ?? "user",
  );
  const [speakerOn] = useState(initial?.speakerOn ?? true);
  const [issue, setIssue] = useState<Issue>();
  const [busy, setBusy] = useState(false);

  const mounted = useRef(true);
  const locked = useRef(false);
  const requestingPermission = useRef(false);
  const current = useRef(0);
  const cameraTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const clearCameraTimeout = useCallback(() => {
    if (cameraTimeoutRef.current !== null) {
      clearTimeout(cameraTimeoutRef.current);
      cameraTimeoutRef.current = null;
    }
  }, []);

  const cameraFailed = useCallback(() => {
    clearCameraTimeout();
    if (!mounted.current) return;
    setCam(false);
    setCameraReady(false);
    setIssue("camera");
  }, [clearCameraTimeout]);

  const startCameraTimeout = useCallback(() => {
    clearCameraTimeout();
    cameraTimeoutRef.current = setTimeout(
      cameraFailed,
      CAMERA_READY_TIMEOUT_MS,
    );
  }, [cameraFailed, clearCameraTimeout]);

  const markCameraReady = useCallback(() => {
    clearCameraTimeout();
    if (mounted.current) {
      setCameraReady(true);
    }
  }, [clearCameraTimeout]);

  const release = useCallback(async () => {
    current.current++;
    locked.current = false;
    clearCameraTimeout();
    if (mounted.current) {
      setMic(false);
      setCam(false);
      setCameraReady(false);
      setBusy(false);
    }
  }, [clearCameraTimeout]);

  // Subscribe to OS AppState to release capture devices when backgrounded
  // (ignoring transitions caused by the OS permission dialog itself).
  useEffect(() => {
    mounted.current = true;
    const listener = AppState.addEventListener("change", (state) => {
      if (state === "background" && !requestingPermission.current) {
        void release();
      }
    });
    return () => {
      mounted.current = false;
      clearCameraTimeout();
      listener.remove();
    };
  }, [clearCameraTimeout, release]);

  const toggle = useCallback(
    async (kind: MediaKind) => {
      if (kind === "camera" ? !permissions.video : !permissions.audio) return;
      if (locked.current || !mounted.current) return;

      if (kind === "camera" && camOn) {
        clearCameraTimeout();
        setCam(false);
        setCameraReady(false);
        setIssue(undefined);
        return;
      }
      if (kind === "mic" && micOn) {
        setMic(false);
        setIssue(undefined);
        return;
      }

      locked.current = true;
      requestingPermission.current = true;
      const id = ++current.current;
      setBusy(true);
      setIssue(undefined);
      try {
        const response = await mediaPermission(kind, true);
        requestingPermission.current = false;
        if (!mounted.current || id !== current.current) return;
        if (!response.granted) {
          setIssue(kind === "mic" ? "micDenied" : "cameraDenied");
          return;
        }
        if (kind === "camera") {
          setCameraReady(false);
          setCam(true);
          startCameraTimeout();
        } else {
          setMic(true);
        }
      } catch {
        requestingPermission.current = false;
        if (mounted.current && id === current.current) {
          setIssue(kind);
        }
      } finally {
        requestingPermission.current = false;
        if (current.current === id && mounted.current) {
          locked.current = false;
          setBusy(false);
        }
      }
    },
    [
      camOn,
      clearCameraTimeout,
      micOn,
      permissions.audio,
      permissions.video,
      startCameraTimeout,
    ],
  );

  const flip = useCallback(() => {
    setFacing((prev) => (prev === "user" ? "environment" : "user"));
  }, []);

  const issueText = useMemo(() => {
    if (!issue) return undefined;
    const errors: Record<Issue, string> = {
      camera: t("prejoin_camera_failed"),
      mic: t("prejoin_mic_failed"),
      cameraDenied: t("prejoin_camera_denied"),
      micDenied: t("prejoin_mic_denied"),
    };
    return errors[issue];
  }, [issue, t]);

  return useMemo(
    () => ({
      camOn: camOn && permissions.video,
      micOn: micOn && permissions.audio,
      facingMode,
      speaker: speakerOn,
      cameraReady,
      joinDisabled: busy || (camOn && !cameraReady),
      busy,
      issue: issueText,
      showSettings: issue === "micDenied" || issue === "cameraDenied",
      toggle: (kind: MediaKind) => void toggle(kind),
      cameraFailed,
      markCameraReady,
      flip,
      release,
    }),
    [
      busy,
      camOn,
      cameraFailed,
      cameraReady,
      facingMode,
      flip,
      issue,
      issueText,
      markCameraReady,
      micOn,
      permissions.audio,
      permissions.video,
      release,
      speakerOn,
      toggle,
    ],
  );
}
