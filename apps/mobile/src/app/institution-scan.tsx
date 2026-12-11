import { Bolt, Camera, XMark } from "@orbis/icons/native";
import { CameraView, useCameraPermissions } from "expo-camera";
import { useIsFocused, useRouter } from "expo-router";
import { useEffect, useRef, useState } from "react";
import { AppState, Linking, Pressable, StyleSheet, View } from "react-native";
import Svg, { Path } from "react-native-svg";
import { Screen } from "@/components/layout/screen";
import { Button } from "@/components/ui/button";
import { LoadingIndicator } from "@/components/ui/loading-indicator";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";

const QR_SETTINGS = { barcodeTypes: ["qr" as const] };

export default function InstitutionScanScreen() {
  const router = useRouter();
  const isFocused = useIsFocused();
  const theme = useTheme();
  const { t } = useI18n();
  const [permission, requestPermission, refreshPermission] =
    useCameraPermissions();
  const [cameraState, setCameraState] = useState<"loading" | "ready" | "error">(
    "loading",
  );
  const [permissionPending, setPermissionPending] = useState(false);
  const [permissionError, setPermissionError] = useState(false);
  const [torch, setTorch] = useState(false);
  const [frameSize, setFrameSize] = useState(232);
  const scanned = useRef(false);

  useEffect(() => {
    if (!isFocused) return;
    const listener = AppState.addEventListener("change", (state) => {
      if (state === "active")
        void refreshPermission().catch(() => setPermissionError(true));
      else setTorch(false);
    });
    return () => listener.remove();
  }, [isFocused, refreshPermission]);

  const canScan = isFocused && permission?.granted && cameraState !== "error";
  const showGuide = canScan && cameraState === "ready";

  async function enableCamera() {
    setPermissionError(false);
    setPermissionPending(true);
    try {
      if (permission?.canAskAgain === false) await Linking.openSettings();
      else await requestPermission();
    } catch {
      setPermissionError(true);
    } finally {
      setPermissionPending(false);
    }
  }

  return (
    <Screen
      backgroundColor="#101012"
      statusBarStyle="light"
      style={styles.screen}
    >
      <View
        style={styles.header}
        className="flex-row items-center gap-three px-five py-two"
      >
        <Text
          accessibilityRole="header"
          className="flex-1 text-start text-xl font-bold text-white"
        >
          {t("auth_institution_local_camera_title")}
        </Text>
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={t("common_cancel")}
          onPress={() => router.back()}
          style={styles.control}
        >
          <XMark size={22} color="#fff" />
        </Pressable>
      </View>

      <View
        style={styles.stage}
        onLayout={({ nativeEvent: { layout } }) =>
          setFrameSize(
            Math.max(
              0,
              Math.min(280, layout.width * 0.72, layout.height * 0.72),
            ),
          )
        }
      >
        {canScan ? (
          <CameraView
            facing="back"
            style={StyleSheet.absoluteFill}
            enableTorch={torch}
            barcodeScannerSettings={QR_SETTINGS}
            onCameraReady={() => setCameraState("ready")}
            onMountError={() => {
              setTorch(false);
              setCameraState("error");
            }}
            onBarcodeScanned={
              showGuide
                ? ({ data }) => {
                    if (scanned.current || !data.trim()) return;
                    scanned.current = true;
                    setTorch(false);
                    router.dismissTo({
                      pathname: "/institution-select",
                      params: { institutionQr: data },
                    });
                  }
                : undefined
            }
          />
        ) : null}
        {showGuide ? (
          <View pointerEvents="none" style={styles.mask}>
            <View style={styles.shade} />
            <View style={[styles.maskRow, { height: frameSize }]}>
              <View style={styles.shade} />
              <Svg width={frameSize} height={frameSize} viewBox="0 0 240 240">
                <Path
                  d="M4 41V17Q4 4 17 4H41 M199 4H223Q236 4 236 17V41 M236 199V223Q236 236 223 236H199 M41 236H17Q4 236 4 223V199"
                  fill="none"
                  stroke="#fff"
                  strokeWidth={4}
                  strokeLinecap="round"
                />
              </Svg>
              <View style={styles.shade} />
            </View>
            <View style={styles.shade} />
          </View>
        ) : (
          <View className="items-center gap-four px-six">
            {!permission || canScan ? (
              <LoadingIndicator size="lg" color="#fff" />
            ) : (
              <Camera size={32} color="#fff" />
            )}
            <Text
              accessibilityLiveRegion="polite"
              className="text-center text-sm text-white"
            >
              {permissionError || cameraState === "error"
                ? t("auth_institution_local_camera_error")
                : permission && !permission.granted
                  ? t("auth_scan_permission")
                  : t("auth_institution_local_camera_loading")}
            </Text>
            {cameraState === "error" ? (
              <Button
                title={t("common_retry")}
                onPress={() => setCameraState("loading")}
              />
            ) : permission && !permission.granted ? (
              <Button
                loading={permissionPending}
                disabled={permissionPending}
                title={t(
                  permission.canAskAgain
                    ? "auth_institution_local_camera_enable"
                    : "auth_scan_settings",
                )}
                onPress={() => void enableCamera()}
              />
            ) : null}
          </View>
        )}
      </View>

      {showGuide ? (
        <View className="items-center gap-three px-five pb-four pt-three">
          <Text className="text-center text-sm text-white">
            {t("auth_institution_local_camera_hint")}
          </Text>
          <Pressable
            accessibilityRole="switch"
            accessibilityLabel={t("auth_scan_torch")}
            accessibilityState={{ checked: torch }}
            onPress={() => setTorch((enabled) => !enabled)}
            style={[
              styles.control,
              torch && { backgroundColor: theme.primary },
            ]}
          >
            <Bolt size={23} color={torch ? theme.primaryForeground : "#fff"} />
          </Pressable>
        </View>
      ) : null}
    </Screen>
  );
}

const styles = StyleSheet.create({
  screen: { backgroundColor: "#101012" },
  header: { backgroundColor: "#101012" },
  stage: {
    flex: 1,
    overflow: "hidden",
    justifyContent: "center",
    backgroundColor: "#080809",
  },
  mask: { ...StyleSheet.absoluteFill },
  maskRow: { flexDirection: "row" },
  shade: { flex: 1, backgroundColor: "rgba(0, 0, 0, 0.55)" },
  control: {
    width: 48,
    height: 48,
    borderRadius: 24,
    alignItems: "center",
    justifyContent: "center",
    backgroundColor: "rgba(255, 255, 255, 0.13)",
  },
});
