import { CameraView } from "expo-camera";
import { LinearGradient } from "expo-linear-gradient";
import { Mic, ShieldCheck } from "@orbis/icons/native";
import React, { useEffect, useState } from "react";
import { Pressable, StyleSheet, View } from "react-native";
import { Avatar } from "@/components/ui/avatar";
import { LoadingIndicator } from "@/components/ui/loading-indicator";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";
import { previewAudio } from "@/lib/live/preview-audio";
import { FlipCameraIcon } from "./live-action-icons";
import type { usePrejoinDevices } from "./use-prejoin-devices";

export type PreviewDevices = ReturnType<typeof usePrejoinDevices>;

const bars = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

// Keep microphone updates scoped to the meter. No audio samples are stored.
export function InputMeter() {
  const { t } = useI18n();
  const [level, setLevel] = useState(0);
  useEffect(() => {
    const subscription = previewAudio?.addListener(
      "onMicLevel",
      ({ level: peak }) => {
        setLevel(Math.min(bars.length, Math.round(Math.sqrt(peak) * 18)));
      },
    );
    return () => subscription?.remove();
  }, []);
  return (
    <View className="flex-row items-center justify-center gap-2 py-1">
      <Text className="text-xs text-muted-foreground">
        {t("prejoin_mic_hint")}
      </Text>
      <View
        accessible
        accessibilityLabel={t("prejoin_mic_level")}
        accessibilityRole="progressbar"
        accessibilityValue={{ min: 0, max: bars.length, now: level }}
        className="flex-row items-center gap-1"
      >
        {bars.map((bar) => (
          <View
            key={bar}
            className={
              bar < level
                ? "h-3 w-1 rounded-full bg-success"
                : "h-3 w-1 rounded-full bg-border"
            }
          />
        ))}
      </View>
    </View>
  );
}

export function PrejoinPreview({
  name,
  photo,
  video,
  audio,
  devices,
  compact,
}: {
  name: string;
  photo?: string | null;
  video: boolean;
  audio: boolean;
  devices: PreviewDevices;
  compact: boolean;
}) {
  const { t } = useI18n();
  const theme = useTheme();
  const { facingMode, camOn, cameraReady } = devices;
  const front = facingMode === "user";

  if (!video) {
    return (
      <View className="flex-1 items-center justify-center gap-4 px-four py-five">
        <View className="items-center justify-center rounded-full bg-primary/10 p-3">
          <Avatar name={name} imageUrl={photo} size={compact ? 68 : 92} />
        </View>
        <View className="items-center gap-1">
          <Text className="text-center text-sm text-muted-foreground">
            {t("prejoin_as")}
          </Text>
          <Text
            numberOfLines={2}
            className="text-center text-xl font-bold text-foreground"
          >
            {name}
          </Text>
        </View>
        <Text className="text-center text-base leading-6 text-muted-foreground">
          {audio ? t("prejoin_voice") : t("prejoin_listen")}
        </Text>
      </View>
    );
  }

  return (
    <View
      style={{ minHeight: compact ? 196 : 260 }}
      className="flex-1 overflow-hidden rounded-3xl bg-black"
    >
      {camOn && (
        <CameraView
          key={facingMode}
          style={StyleSheet.absoluteFill}
          facing={front ? "front" : "back"}
          mirror={front}
          mode="picture"
          mute
          onCameraReady={devices.markCameraReady}
          onMountError={devices.cameraFailed}
        />
      )}
      {camOn && cameraReady ? (
        <LinearGradient
          pointerEvents="none"
          colors={[
            "rgba(0,0,0,0.42)",
            "transparent",
            "transparent",
            "rgba(0,0,0,0.74)",
          ]}
          style={StyleSheet.absoluteFill}
        />
      ) : (
        <LinearGradient
          colors={[theme.brandPurpleDark, theme.primary, theme.brandPurpleDark]}
          start={{ x: 0.06, y: 0 }}
          end={{ x: 0.93, y: 1 }}
          style={[StyleSheet.absoluteFill, styles.center]}
          pointerEvents="none"
        >
          {camOn ? (
            <LoadingIndicator color="white" size="md" />
          ) : (
            <View>
              <View className="absolute h-full w-full scale-150 rounded-full bg-white/5" />
              <View className="rounded-full bg-white/15 p-two">
                <Avatar name={name} imageUrl={photo} size={compact ? 68 : 92} />
              </View>
            </View>
          )}
        </LinearGradient>
      )}
      <View className="flex-1 justify-between p-four" pointerEvents="box-none">
        <View className="flex-row items-center justify-between gap-2">
          <View className="flex-row items-center gap-1.5 rounded-full bg-black/40 px-3 py-1.5">
            <ShieldCheck size={16} color="white" />
            <Text className="text-xs font-medium text-white">
              {t("prejoin_local")}
            </Text>
          </View>
          {camOn && (
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={t("live_flip_camera")}
              disabled={!cameraReady || devices.busy}
              onPress={devices.flip}
              className="h-[46px] w-[46px] items-center justify-center rounded-full bg-black/50 active:opacity-70"
            >
              <FlipCameraIcon color="white" />
            </Pressable>
          )}
        </View>
        <View className="flex-row items-center gap-2">
          <View className="min-w-0 flex-1">
            <Text
              numberOfLines={1}
              className="text-base font-semibold text-white"
            >
              {name}
            </Text>
            <Text className="text-xs text-white/90">
              {camOn
                ? front
                  ? t("prejoin_facing_front")
                  : t("prejoin_facing_back")
                : t("prejoin_cam_off")}
            </Text>
          </View>
          {audio && (
            <View className="h-9 w-9 items-center justify-center rounded-full bg-black/40">
              <Mic size={18} color="white" />
              {!devices.micOn && (
                <View className="absolute h-0.5 w-5 -rotate-45 bg-white" />
              )}
            </View>
          )}
        </View>
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  center: { alignItems: "center", justifyContent: "center" },
});
