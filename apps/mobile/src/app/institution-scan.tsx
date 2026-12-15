import { Bolt, Camera, XMark } from "@orbis/icons/native";
import { CameraView, useCameraPermissions } from "expo-camera";
import { useIsFocused, useRouter } from "expo-router";
import { useCallback, useEffect, useRef, useState } from "react";
import { AppState, Linking, StyleSheet, View } from "react-native";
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
  const [frameSize, setFrameSize] = useState(224);
  const scanned = useRef(false);

  useEffect(() => {
    if (!isFocused) return;
    const listener = AppState.addEventListener("change", (state) => {
      if (state === "active") {
        void refreshPermission().catch(() => setPermissionError(true));
      } else {
        setTorch(false);
      }
    });
    return () => listener.remove();
  }, [isFocused, refreshPermission]);

  const canScan = isFocused && permission?.granted && cameraState !== "error";
  const showGuide = canScan && cameraState === "ready";

  async function enableCamera() {
    setPermissionError(false);
    setPermissionPending(true);
    try {
      if (permission?.canAskAgain === false) {
        await Linking.openSettings();
      } else {
        await requestPermission();
      }
    } catch {
      setPermissionError(true);
    } finally {
      setPermissionPending(false);
    }
  }

  const handleBarcodeScanned = useCallback(
    ({ data }: { data: string }) => {
      if (scanned.current || !data.trim()) return;
      scanned.current = true;
      setTorch(false);
      router.dismissTo({
        pathname: "/institution-select",
        params: { institutionQr: data },
      });
    },
    [router],
  );

  return (
    <Screen edges={["top", "bottom", "left", "right"]}>
      {/* Instagram-style Full-Height Rounded Camera Card */}
      <View
        className="mx-three mb-three mt-two flex-1 justify-center overflow-hidden bg-card"
        style={{ borderRadius: 32 }}
        onLayout={({ nativeEvent: { layout } }) =>
          setFrameSize(
            Math.max(
              0,
              Math.min(252, layout.width * 0.68, layout.height * 0.56),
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
            onBarcodeScanned={showGuide ? handleBarcodeScanned : undefined}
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
              <LoadingIndicator size="lg" />
            ) : (
              <Camera size={32} color={theme.mutedForeground} />
            )}
            <Text
              accessibilityLiveRegion="polite"
              className="text-center text-sm text-muted-foreground"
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

        {/* Top Floating Close Button (Ghost, No Background) */}
        <View pointerEvents="box-none" style={styles.topControls}>
          <Button
            variant="ghost"
            size="icon-lg"
            accessibilityLabel={t("common_cancel")}
            onPress={() => router.back()}
            icon={<XMark size={24} color="#fff" />}
          />
        </View>

        {/* Bottom Floating Hint + Flash Button (Ghost, No Background) */}
        {showGuide ? (
          <View pointerEvents="box-none" style={styles.bottomControls}>
            <Text className="text-center text-sm font-medium text-white">
              {t("auth_institution_local_camera_hint")}
            </Text>
            <Button
              variant="ghost"
              size="icon-lg"
              accessibilityLabel={t("auth_scan_torch")}
              onPress={() => setTorch((enabled) => !enabled)}
              icon={<Bolt size={26} color={torch ? theme.primary : "#fff"} />}
            />
          </View>
        ) : null}
      </View>
    </Screen>
  );
}

const styles = StyleSheet.create({
  mask: { ...StyleSheet.absoluteFill },
  maskRow: { flexDirection: "row" },
  shade: { flex: 1, backgroundColor: "rgba(0, 0, 0, 0.35)" },
  topControls: {
    position: "absolute",
    top: 14,
    left: 14,
    right: 14,
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "flex-start",
  },
  bottomControls: {
    position: "absolute",
    bottom: 24,
    left: 20,
    right: 20,
    alignItems: "center",
    gap: 10,
  },
});
