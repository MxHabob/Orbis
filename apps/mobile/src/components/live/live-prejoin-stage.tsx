import {
  Headphone,
  LockClosed,
  Mic,
  Phone,
  Play,
  SoundHigh,
} from "@orbis/icons/native";
import React from "react";
import {
  Linking,
  Pressable,
  ScrollView,
  View,
  useWindowDimensions,
} from "react-native";
import { Button } from "@/components/ui/button";
import { NavigationChevron } from "@/components/ui/navigation-chevron";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useAuth } from "@/lib/api";
import { useI18n } from "@/lib/i18n";
import type {
  LiveDeviceSettings,
  MobileLivePreferences,
} from "@/lib/live/preferences";
import { VideoCameraIcon } from "./live-action-icons";
import {
  InputMeter,
  PrejoinPreview,
  type PreviewDevices,
} from "./prejoin-preview";
import { displayName } from "@/lib/live/participant-label";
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

function DeviceToggle({
  label,
  active,
  disabled,
  onPress,
  children,
}: React.PropsWithChildren<{
  label: string;
  active: boolean;
  disabled: boolean;
  onPress: () => void;
}>) {
  return (
    <Pressable
      accessibilityRole="switch"
      accessibilityLabel={label}
      accessibilityState={{ checked: active, disabled }}
      disabled={disabled}
      onPress={onPress}
      className="min-h-[72px] flex-1 items-center justify-center gap-2 active:opacity-70"
    >
      <View
        className={
          active
            ? "h-12 w-12 items-center justify-center rounded-full bg-primary"
            : "h-12 w-12 items-center justify-center rounded-full bg-accent"
        }
      >
        {children}
        {!active && (
          <View className="absolute h-0.5 w-7 -rotate-45 rounded-full bg-foreground" />
        )}
      </View>
      <Text className="text-center text-sm font-medium text-foreground">
        {label}
      </Text>
    </Pressable>
  );
}

function AudioOutput({ devices }: { devices: PreviewDevices }) {
  const theme = useTheme();
  const { t } = useI18n();
  const Icon = devices.external
    ? Headphone
    : devices.speaker
      ? SoundHigh
      : Phone;
  const switchLabel = devices.speaker ? t("live_earpiece") : t("live_speaker");

  return (
    <View className="flex-row items-center gap-2 rounded-xl bg-muted px-three py-two">
      <Pressable
        accessibilityRole={devices.canSwitch ? "button" : "text"}
        accessibilityLabel={devices.outputLabel}
        accessibilityHint={devices.canSwitch ? switchLabel : undefined}
        onPress={devices.toggleSpeaker}
        disabled={!devices.canSwitch || devices.busy}
        className="min-h-[48px] min-w-0 flex-1 flex-row items-center gap-3 active:opacity-70"
      >
        <Icon size={23} color={theme.foreground} />
        <View className="min-w-0 flex-1">
          <Text className="text-xs text-muted-foreground">
            {t("prejoin_output")}
          </Text>
          <Text
            numberOfLines={1}
            className="text-sm font-semibold text-foreground"
          >
            {devices.outputLabel}
          </Text>
        </View>
        {devices.canSwitch && (
          <NavigationChevron size={16} color={theme.mutedForeground} />
        )}
      </Pressable>
      {devices.hasAudioPreview && (
        <>
          <View className="h-6 w-px bg-border" />
          <Pressable
            accessibilityRole="button"
            onPress={devices.testSound}
            disabled={devices.busy}
            className="min-h-[46px] flex-row items-center justify-center gap-1.5 px-2 active:opacity-70"
          >
            <Play size={16} color={theme.brandPurple} />
            <Text className="text-sm font-semibold text-brand-purple">
              {t("prejoin_test")}
            </Text>
          </Pressable>
        </>
      )}
    </View>
  );
}

export function LivePrejoinStage({
  title,
  details,
  role,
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
  const split = width >= 700 && width > height;
  const compact = height < 680;
  const profileName = isArabic
    ? user?.full_name_ar || user?.full_name
    : user?.full_name || user?.full_name_ar;
  const name =
    displayName(participantName ?? undefined) ||
    displayName(profileName ?? undefined) ||
    t("live_you");
  const roleLabel =
    role === "host"
      ? t("prejoin_host")
      : role === "observer"
        ? t("prejoin_observer")
        : t("prejoin_student");
  const interactive = canPublishAudio || canPublishVideo;
  const devices = usePrejoinDevices(
    { audio: canPublishAudio, video: canPublishVideo },
    initialPreferences,
  );
  async function submit() {
    if (joining || devices.joinDisabled) return;
    const prefs = {
      facingMode: devices.facingMode,
      speakerOn: devices.speaker,
      joinMicOn: canPublishAudio && devices.micOn,
      joinCamOn: canPublishVideo && devices.camOn && devices.cameraReady,
    };
    await onJoin(prefs, devices.release);
  }

  return (
    <View className="flex-1 items-center">
      <View className="w-full max-w-[980px] flex-1 px-four">
        <View className="flex-row items-center gap-3 py-three">
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={t("header_back")}
            onPress={onCancel}
            disabled={joining}
            className="h-[46px] w-[46px] items-center justify-center rounded-full bg-muted active:opacity-70"
          >
            <NavigationChevron
              toward="start"
              size={23}
              color={theme.foreground}
            />
          </Pressable>
          <View className="min-w-0 flex-1">
            <Text
              accessibilityRole="header"
              numberOfLines={2}
              variant="heading"
            >
              {title}
            </Text>
            {!!details && (
              <Text numberOfLines={2} className="text-sm text-muted-foreground">
                {details}
              </Text>
            )}
          </View>
        </View>
        <ScrollView
          className="flex-1"
          keyboardShouldPersistTaps="handled"
          contentContainerStyle={{
            flexGrow: 1,
            alignItems: "center",
            paddingBottom: 12,
          }}
          alwaysBounceVertical={false}
          showsVerticalScrollIndicator={false}
        >
          <View
            className={
              split
                ? "w-full flex-1 flex-row items-stretch gap-six"
                : "w-full max-w-[540px] flex-1 gap-four"
            }
          >
            <PrejoinPreview
              name={name}
              photo={user?.avatar_url}
              video={canPublishVideo}
              audio={canPublishAudio}
              devices={devices}
              compact={compact}
            />
            <View
              className={
                split ? "w-[42%] justify-center gap-three" : "w-full gap-three"
              }
              pointerEvents={joining ? "none" : "auto"}
            >
              {interactive && (
                <View className="gap-2">
                  <View className="flex-row items-center justify-center">
                    {canPublishAudio && (
                      <DeviceToggle
                        label={
                          devices.micOn
                            ? t("prejoin_mic_on")
                            : t("prejoin_mic_off")
                        }
                        active={devices.micOn}
                        onPress={() => devices.toggle("mic")}
                        disabled={devices.busy}
                      >
                        <Mic
                          size={23}
                          color={
                            devices.micOn
                              ? theme.primaryForeground
                              : theme.foreground
                          }
                        />
                      </DeviceToggle>
                    )}
                    {canPublishVideo && (
                      <DeviceToggle
                        label={
                          devices.camOn
                            ? t("prejoin_cam_on")
                            : t("prejoin_cam_off")
                        }
                        active={devices.camOn}
                        onPress={() => devices.toggle("camera")}
                        disabled={devices.busy}
                      >
                        <VideoCameraIcon
                          color={
                            devices.camOn
                              ? theme.primaryForeground
                              : theme.foreground
                          }
                        />
                      </DeviceToggle>
                    )}
                  </View>
                  {canPublishAudio &&
                    devices.hasAudioPreview &&
                    devices.micOn && <InputMeter />}
                </View>
              )}
              <AudioOutput devices={devices} />
              {!!devices.issue && (
                <View accessibilityRole="alert" className="gap-1">
                  <Text className="text-center text-sm text-error">
                    {devices.issue}
                  </Text>
                  {devices.showSettings && (
                    <Button
                      variant="ghost"
                      onPress={() => void Linking.openSettings()}
                    >
                      {t("prejoin_settings")}
                    </Button>
                  )}
                </View>
              )}
            </View>
          </View>
        </ScrollView>
        <View className="w-full max-w-[540px] self-center gap-2 pb-three">
          <View className="flex-row items-center justify-center gap-1.5">
            <LockClosed size={15} color={theme.mutedForeground} />
            <Text
              numberOfLines={2}
              className="shrink text-center text-sm text-muted-foreground"
            >
              {interactive ? t("prejoin_privacy") : roleLabel}
            </Text>
          </View>
          <Button
            size="lg"
            fullWidth
            style={{ minHeight: 52, borderRadius: 16 }}
            loading={joining}
            disabled={joining || devices.joinDisabled}
            onPress={() => void submit()}
            title={t("prejoin_join")}
          />
        </View>
      </View>
    </View>
  );
}
