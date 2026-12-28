import React from "react";
import { Linking, Pressable, View, useWindowDimensions } from "react-native";
import { Button } from "@/components/ui/button";
import { NavigationChevron } from "@/components/ui/navigation-chevron";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useAuth } from "@/lib/api";
import { useI18n } from "@/lib/i18n";
import { displayName } from "@/lib/live/participant-label";
import type {
  LiveDeviceSettings,
  MobileLivePreferences,
} from "@/lib/live/preferences";
import { PrejoinPreview } from "./prejoin-preview";
import { usePrejoinDevices } from "./use-prejoin-devices";

export interface LivePrejoinStageProps {
  title: string;
  role: string;
  participantName?: string | null;
  details?: string;
  canPublishAudio: boolean;
  canPublishVideo: boolean;
  initialPreferences?: LiveDeviceSettings;
  joining: boolean;
  onJoin: (
    prefs: MobileLivePreferences,
    release: () => Promise<void>,
  ) => Promise<void>;
  onCancel: () => void;
}

export function LivePrejoinStage({
  title,
  details,
  participantName,
  canPublishAudio,
  canPublishVideo,
  initialPreferences,
  joining,
  onJoin,
  onCancel,
}: LivePrejoinStageProps) {
  const { t, isArabic } = useI18n();
  const theme = useTheme();
  const { user } = useAuth();
  const { width, height } = useWindowDimensions();
  const isLandscape = width > height && width >= 560;
  const compact = height < 680;
  const profileName = isArabic
    ? user?.full_name_ar || user?.full_name
    : user?.full_name || user?.full_name_ar;
  const name =
    displayName(participantName ?? undefined) ||
    displayName(profileName ?? undefined) ||
    t("live_you");

  const devices = usePrejoinDevices(
    { audio: canPublishAudio, video: canPublishVideo },
    initialPreferences,
  );

  async function submit() {
    if (joining || devices.joinDisabled) return;
    const prefs: MobileLivePreferences = {
      facingMode: devices.facingMode,
      speakerOn: devices.speaker,
      joinMicOn: canPublishAudio && devices.micOn,
      joinCamOn: canPublishVideo && devices.camOn && devices.cameraReady,
      controlsDock: initialPreferences?.controlsDock,
      controlsRatioY: initialPreferences?.controlsRatioY,
    };
    await onJoin(prefs, devices.release);
  }

  const headerRow = (
    <View className="flex-row items-center gap-3">
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={t("header_back")}
        onPress={onCancel}
        disabled={joining}
        className="h-11 w-11 shrink-0 items-center justify-center rounded-full border border-border bg-card active:opacity-70"
      >
        <NavigationChevron toward="start" size={22} color={theme.foreground} />
      </Pressable>
      <View className="min-w-0 flex-1">
        <Text
          accessibilityRole="header"
          numberOfLines={isLandscape ? 2 : 1}
          variant="heading"
        >
          {title}
        </Text>
        {!!details && (
          <Text numberOfLines={1} className="text-xs text-muted-foreground">
            {details}
          </Text>
        )}
      </View>
    </View>
  );

  const joinControls = (
    <View className="w-full gap-2">
      {!!devices.issue && (
        <View accessibilityRole="alert" className="items-center gap-1">
          <Text className="text-center text-xs text-destructive">
            {devices.issue}
          </Text>
          {devices.showSettings && (
            <Button
              variant="ghost"
              size="sm"
              onPress={() => void Linking.openSettings()}
            >
              {t("prejoin_settings")}
            </Button>
          )}
        </View>
      )}

      <Button
        size="lg"
        fullWidth
        loading={joining}
        disabled={joining || devices.joinDisabled}
        onPress={() => void submit()}
        title={t("prejoin_join")}
      />
    </View>
  );

  if (isLandscape) {
    return (
      <View className="flex-1 items-center bg-background">
        <View className="w-full max-w-[1040px] flex-1 flex-row items-stretch gap-4 px-four py-three">
          <View className="min-w-0 flex-1">
            <PrejoinPreview
              name={name}
              photo={user?.avatar_url}
              video={canPublishVideo}
              audio={canPublishAudio}
              devices={devices}
              compact={compact}
              landscape
            />
          </View>

          <View className="w-[38%] min-w-[240px] max-w-[340px] justify-between py-1">
            {headerRow}
            <View className="gap-1.5 px-1">
              <Text className="text-xs font-medium text-muted-foreground">
                {devices.camOn
                  ? t("prejoin_cam_on")
                  : devices.micOn
                    ? t("prejoin_mic_on")
                    : !canPublishVideo && !canPublishAudio
                      ? t("prejoin_listen")
                      : t("prejoin_voice")}
              </Text>
            </View>
            {joinControls}
          </View>
        </View>
      </View>
    );
  }

  return (
    <View className="flex-1 items-center bg-background">
      <View className="w-full max-w-[560px] flex-1 gap-3 px-four pb-four pt-three">
        {headerRow}

        <View className="flex-1">
          <PrejoinPreview
            name={name}
            photo={user?.avatar_url}
            video={canPublishVideo}
            audio={canPublishAudio}
            devices={devices}
            compact={compact}
          />
        </View>

        {joinControls}
      </View>
    </View>
  );
}
