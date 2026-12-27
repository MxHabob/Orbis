import {
  Camera,
  ChatBubble,
  Computer,
  Mic,
  Phone,
  SoundHigh,
} from "@orbis/icons/native";
import { RaiseHandIcon } from "./live-action-icons";
import React from "react";
import { Pressable, View } from "react-native";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";

interface ControlCircleButtonProps {
  label: string;
  onPress: () => void;
  backgroundColor: string;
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
      className="relative h-[44px] w-[44px] items-center justify-center rounded-full active:opacity-80"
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
  onToggleSpeaker: () => void;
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
  onToggleSpeaker,
  onOpenChat,
  onLeave,
}: LiveControlsBarProps) {
  const { t } = useI18n();
  const theme = useTheme();
  const showShare = canPublishScreen && !isScreenShareEnabled;
  const showHand = !isHost && !isObserver;
  const count =
    3 +
    Number(canPublishAudio) +
    Number(canPublishVideo) +
    Number(showShare) +
    Number(showHand);

  return (
    <View className="items-center px-four py-3">
      <View
        className="w-full flex-row flex-wrap items-center justify-between gap-1"
        style={{ maxWidth: count * 76 }}
      >
        {canPublishAudio && (
          <ControlCircleButton
            label={micActive ? t("live_mute") : t("live_mic")}
            inactive={!micActive}
            badgeColor={theme.foreground}
            onPress={onToggleMic}
            backgroundColor={micActive ? theme.foreground : theme.accent}
          >
            <Mic
              size={22}
              color={micActive ? theme.background : theme.foreground}
            />
          </ControlCircleButton>
        )}

        {canPublishVideo && (
          <ControlCircleButton
            label={camActive ? t("live_stop_camera") : t("live_camera")}
            inactive={!camActive}
            badgeColor={theme.foreground}
            onPress={onToggleCam}
            backgroundColor={camActive ? theme.foreground : theme.accent}
          >
            <Camera
              size={22}
              color={camActive ? theme.background : theme.foreground}
            />
          </ControlCircleButton>
        )}

        {showShare && (
          <ControlCircleButton
            label={t("live_screen_share")}
            disabled={sharingBusy}
            onPress={onToggleScreenShare}
            backgroundColor={theme.accent}
          >
            <Computer size={22} color={theme.foreground} />
          </ControlCircleButton>
        )}

        {showHand && (
          <ControlCircleButton
            label={handRaised ? t("live_lower_hand") : t("live_raise_hand")}
            onPress={onToggleHand}
            backgroundColor={handRaised ? theme.warning : theme.accent}
          >
            <RaiseHandIcon
              color={handRaised ? theme.background : theme.foreground}
            />
          </ControlCircleButton>
        )}

        <ControlCircleButton
          label={speakerOn ? t("live_earpiece") : t("live_speaker")}
          onPress={onToggleSpeaker}
          backgroundColor={speakerOn ? theme.primary : theme.accent}
        >
          {speakerOn ? (
            <SoundHigh size={22} color={theme.primaryForeground} />
          ) : (
            <Phone size={22} color={theme.foreground} />
          )}
        </ControlCircleButton>

        <ControlCircleButton
          label={t("live_chat")}
          onPress={onOpenChat}
          backgroundColor={theme.accent}
          badgeDot={unreadCount > 0}
          badgeColor={theme.primary}
        >
          <ChatBubble size={22} color={theme.foreground} />
        </ControlCircleButton>

        <ControlCircleButton
          label={t("live_leave")}
          onPress={onLeave}
          backgroundColor={theme.destructive}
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
