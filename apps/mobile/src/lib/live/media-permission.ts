import { Camera } from "expo-camera";

export type MediaKind = "mic" | "camera";

export function mediaPermission(kind: MediaKind, request: boolean) {
  if (kind === "camera") {
    return request
      ? Camera.requestCameraPermissionsAsync()
      : Camera.getCameraPermissionsAsync();
  }
  return request
    ? Camera.requestMicrophonePermissionsAsync()
    : Camera.getMicrophonePermissionsAsync();
}

export async function ensureMediaPermission(kind: MediaKind) {
  return (await mediaPermission(kind, true)).granted;
}
