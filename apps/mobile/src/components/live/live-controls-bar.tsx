import {
  ArrowUpCircle,
  Camera,
  ChatBubble,
  Computer,
  Headphone,
  Mic,
  Phone,
  SoundHigh,
} from "@orbis/icons/native";
import React from "react";
import { Pressable, View } from "react-native";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";

interface ControlCircleButtonProps {
  label: string;
  onPress: () => void;
  backgroundColor: string;
  wide?: boolean;
  inactive?: boolean;
  disabled?: boolean;
  badgeDot?: boolean;
  badgeColor?: string;
  children: React.ReactNode;
}

function ControlCircleButton({
  label,
  onPress,
  backgroundColor,
  wide = false,
  inactive = false,
  disabled = false,
  badgeDot = false,
  badgeColor,
  children,
}: ControlCircleButtonProps) {
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      disabled={disabled}
      accessibilityState={{ disabled }}
      onPress={onPress}
      className={`relative h-11 ${wide ? "w-14" : "w-11"} items-center justify-center rounded-full active:opacity-80`}
      style={{ backgroundColor, opacity: disabled ? 0.5 : 1 }}
    >
      {children}
      {inactive && (
        <View
          style={{
            position: "absolute",
            width: 26,
            height: 2,
            backgroundColor: badgeColor,
            transform: [{ rotate: "-45deg" }],
          }}
        />
      )}
      {badgeDot && badgeColor ? (
        <View
          className="absolute right-2 top-2 h-2.5 w-2.5 rounded-full"
          style={{ backgroundColor: badgeColor }}
        />
      ) : null}
    </Pressable>
  );
}

export interface LiveControlsBarProps {
  isHost: boolean;
  isObserver?: boolean;
  canPublishAudio?: boolean;
  canPublishVideo?: boolean;
  canPublishScreen?: boolean;
  micActive: boolean;
  camActive: boolean;
  isScreenShareEnabled: boolean;
  handRaised: boolean;
  speakerOn: boolean;
  unreadCount: number;
  sharingBusy: boolean;
  onToggleMic: () => void;
  onToggleCam: () => void;
  onToggleScreenShare: () => void;
  onToggleHand: () => void;
  onOpenDevices: () => void;
  onOpenChat: () => void;
  onLeave: () => void;
}

export function LiveControlsBar({
  isHost,
  isObserver = false,
  canPublishAudio = isHost,
  canPublishVideo = isHost,
  canPublishScreen = isHost,
  micActive,
  camActive,
  isScreenShareEnabled,
  handRaised,
  speakerOn,
  unreadCount,
  sharingBusy,
  onToggleMic,
  onToggleCam,
  onToggleScreenShare,
  onToggleHand,
  onOpenDevices,
  onOpenChat,
  onLeave,
}: LiveControlsBarProps) {
  const { t } = useI18n();
  const theme = useTheme();

  return (
    <View className="items-center px-2 py-2">
      <View className="max-w-full flex-row flex-wrap items-center justify-center gap-2 rounded-2xl border border-border bg-card px-2 py-2">
        {canPublishAudio && (
          <ControlCircleButton
            label={micActive ? t("live_mute") : t("live_mic")}
            inactive={!micActive}
            badgeColor={theme.foreground}
            onPress={onToggleMic}
            backgroundColor={micActive ? theme.primary : theme.muted}
          >
            <Mic
              size={20}
              color={micActive ? theme.primaryForeground : theme.foreground}
            />
          </ControlCircleButton>
        )}

        {canPublishVideo && (
          <ControlCircleButton
            label={camActive ? t("live_stop_camera") : t("live_camera")}
            inactive={!camActive}
            badgeColor={theme.foreground}
            onPress={onToggleCam}
            backgroundColor={camActive ? theme.primary : theme.muted}
          >
            <Camera
              size={20}
              color={camActive ? theme.primaryForeground : theme.foreground}
            />
          </ControlCircleButton>
        )}

        {canPublishScreen && !isScreenShareEnabled && (
          <ControlCircleButton
            label={t("live_screen_share")}
            disabled={sharingBusy}
            onPress={onToggleScreenShare}
            backgroundColor={theme.muted}
          >
            <Computer size={22} color={theme.foreground} />
          </ControlCircleButton>
        )}

        {!isHost && !isObserver && (
          <ControlCircleButton
            label={handRaised ? t("live_lower_hand") : t("live_raise_hand")}
            onPress={onToggleHand}
            backgroundColor={handRaised ? theme.warning : theme.muted}
          >
            <ArrowUpCircle
              size={20}
              color={handRaised ? theme.primaryForeground : theme.foreground}
            />
          </ControlCircleButton>
        )}

        <ControlCircleButton
          label={speakerOn ? t("live_speaker") : t("live_earpiece")}
          onPress={onOpenDevices}
          backgroundColor={theme.muted}
        >
          {speakerOn ? (
            <SoundHigh size={20} color={theme.foreground} />
          ) : (
            <Headphone size={20} color={theme.foreground} />
          )}
        </ControlCircleButton>

        <ControlCircleButton
          label={t("live_chat")}
          onPress={onOpenChat}
          backgroundColor={theme.muted}
          badgeDot={unreadCount > 0}
          badgeColor={theme.primary}
        >
          <ChatBubble size={20} color={theme.foreground} />
        </ControlCircleButton>

        <ControlCircleButton
          label={t("live_leave")}
          onPress={onLeave}
          backgroundColor={theme.destructive}
          wide
        >
          <Phone
            style={{ transform: [{ rotate: "135deg" }] }}
            size={22}
            color={theme.destructiveForeground}
          />
        </ControlCircleButton>
      </View>
    </View>
  );
}
