import { CameraView } from "expo-camera";
import { Camera, Mic } from "@orbis/icons/native";
import React from "react";
import { Pressable, StyleSheet, View } from "react-native";
import { Avatar } from "@/components/ui/avatar";
import { LoadingIndicator } from "@/components/ui/loading-indicator";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";
import { FlipCameraIcon } from "./live-action-icons";
import type { usePrejoinDevices } from "./use-prejoin-devices";

export type PreviewDevices = ReturnType<typeof usePrejoinDevices>;

function StageCircleToggle({
  label,
  active,
  disabled,
  backgroundColor,
  slashColor,
  onPress,
  children,
}: React.PropsWithChildren<{
  label: string;
  active: boolean;
  disabled: boolean;
  backgroundColor: string;
  slashColor: string;
  onPress: () => void;
}>) {
  return (
    <Pressable
      accessibilityRole="switch"
      accessibilityLabel={label}
      accessibilityState={{ checked: active, disabled }}
      disabled={disabled}
      onPress={onPress}
      className="relative h-[44px] w-[44px] items-center justify-center rounded-full active:opacity-80"
      style={{ backgroundColor, opacity: disabled ? 0.5 : 1 }}
    >
      {children}
      {!active && (
        <View
          style={{
            position: "absolute",
            width: 26,
            height: 2,
            backgroundColor: slashColor,
            transform: [{ rotate: "-45deg" }],
          }}
        />
      )}
    </Pressable>
  );
}

export const PrejoinPreview = React.memo(function PrejoinPreview({
  name,
  photo,
  video,
  audio,
  devices,
  compact,
  landscape = false,
}: {
  name: string;
  photo?: string | null;
  video: boolean;
  audio: boolean;
  devices: PreviewDevices;
  compact: boolean;
  landscape?: boolean;
}) {
  const { t } = useI18n();
  const theme = useTheme();
  const { facingMode, camOn, micOn, cameraReady } = devices;
  const front = facingMode === "user";
  const interactive = audio || video;

  return (
    <View
      style={{ minHeight: landscape ? 0 : compact ? 220 : 320 }}
      className={`relative flex-1 overflow-hidden rounded-2xl ${
        camOn ? "bg-black" : "bg-card"
      }`}
    >
      {video && camOn ? (
        <CameraView
          style={StyleSheet.absoluteFill}
          facing={front ? "front" : "back"}
          mirror={front}
          mode="picture"
          mute
          onCameraReady={devices.markCameraReady}
          onMountError={devices.cameraFailed}
        />
      ) : null}

      {camOn && !cameraReady ? (
        <View
          style={StyleSheet.absoluteFill}
          className="items-center justify-center bg-card"
          pointerEvents="none"
        >
          <LoadingIndicator size="md" />
        </View>
      ) : !camOn ? (
        <View
          style={StyleSheet.absoluteFill}
          className={`items-center justify-center gap-2.5 px-four ${
            interactive ? "pb-14" : ""
          }`}
          pointerEvents="none"
        >
          <Avatar
            name={name}
            imageUrl={photo}
            size={landscape || compact ? 68 : 88}
            style={{ backgroundColor: theme.secondary }}
          />
          <Text
            numberOfLines={2}
            className="text-center text-lg font-semibold text-foreground"
          >
            {name}
          </Text>
          <Text className="text-center text-sm text-muted-foreground">
            {!video
              ? audio
                ? t("prejoin_voice")
                : t("prejoin_listen")
              : t("prejoin_cam_off")}
          </Text>
        </View>
      ) : null}

      {/* Top-start identity pill matching the active live room */}
      {camOn && cameraReady ? (
        <View className="absolute start-3 top-3 max-w-[75%] rounded-md bg-black/60 px-2.5 py-1">
          <Text numberOfLines={1} className="text-xs font-medium text-white">
            {name}
          </Text>
        </View>
      ) : null}

      {/* Bottom-notch device controls matching the active live room */}
      {interactive ? (
        <View className="absolute inset-x-0 bottom-0 items-center">
          <View className="flex-row items-center gap-2 rounded-t-[28px] bg-background px-3 py-2">
            {audio ? (
              <StageCircleToggle
                label={micOn ? t("prejoin_mic_on") : t("prejoin_mic_off")}
                active={micOn}
                disabled={devices.busy}
                backgroundColor={micOn ? theme.foreground : theme.accent}
                slashColor={theme.foreground}
                onPress={() => devices.toggle("mic")}
              >
                <Mic
                  size={22}
                  color={micOn ? theme.background : theme.foreground}
                />
              </StageCircleToggle>
            ) : null}

            {video ? (
              <StageCircleToggle
                label={camOn ? t("prejoin_cam_on") : t("prejoin_cam_off")}
                active={camOn}
                disabled={devices.busy}
                backgroundColor={camOn ? theme.foreground : theme.accent}
                slashColor={theme.foreground}
                onPress={() => devices.toggle("camera")}
              >
                <Camera
                  size={22}
                  color={camOn ? theme.background : theme.foreground}
                />
              </StageCircleToggle>
            ) : null}

            {camOn && cameraReady ? (
              <Pressable
                accessibilityRole="button"
                accessibilityLabel={t("live_flip_camera")}
                disabled={devices.busy}
                onPress={devices.flip}
                className="h-[44px] w-[44px] items-center justify-center rounded-full bg-accent active:opacity-80"
              >
                <FlipCameraIcon color={theme.foreground} />
              </Pressable>
            ) : null}
          </View>
        </View>
      ) : null}
    </View>
  );
});
