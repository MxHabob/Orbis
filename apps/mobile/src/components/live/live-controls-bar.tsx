import {
  ArrowUpCircle,
  ArrowsRightLeft,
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
  badgeDot?: boolean;
  badgeColor?: string;
  children: React.ReactNode;
}

function ControlCircleButton({
  label,
  onPress,
  backgroundColor,
  wide = false,
  badgeDot = false,
  badgeColor,
  children,
}: ControlCircleButtonProps) {
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      onPress={onPress}
      className={`relative h-11 ${wide ? "w-14" : "w-11"} items-center justify-center rounded-full active:opacity-80`}
      style={{ backgroundColor }}
    >
      {children}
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
  facingMode: "user" | "environment";
  isScreenShareEnabled: boolean;
  handRaised: boolean;
  speakerOn: boolean;
  unreadCount: number;
  bottomInset: number;
  onToggleMic: () => void;
  onToggleCam: () => void;
  onFlipCamera: () => void;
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
  facingMode,
  isScreenShareEnabled,
  handRaised,
  speakerOn,
  unreadCount,
  bottomInset,
  onToggleMic,
  onToggleCam,
  onFlipCamera,
  onToggleScreenShare,
  onToggleHand,
  onOpenDevices,
  onOpenChat,
  onLeave,
}: LiveControlsBarProps) {
  const { t } = useI18n();
  const theme = useTheme();

  return (
    <View
      style={{
        position: "absolute",
        left: 12,
        right: 12,
        bottom: Math.max(bottomInset, 12) + 8,
        alignItems: "center",
      }}
    >
      <View className="flex-row flex-wrap items-center justify-center gap-2 rounded-full border border-border bg-card/95 px-3 py-2 shadow-lg">
        {canPublishAudio && (
          <ControlCircleButton
            label={micActive ? t("live_mute") : t("live_mic")}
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
          <>
            <ControlCircleButton
              label={camActive ? t("live_stop_camera") : t("live_camera")}
              onPress={onToggleCam}
              backgroundColor={camActive ? theme.primary : theme.muted}
            >
              <Camera
                size={20}
                color={camActive ? theme.primaryForeground : theme.foreground}
              />
            </ControlCircleButton>

            <ControlCircleButton
              label={t("live_flip_camera")}
              onPress={onFlipCamera}
              backgroundColor={
                facingMode === "environment" ? theme.primary : theme.muted
              }
            >
              <ArrowsRightLeft
                size={20}
                color={
                  facingMode === "environment"
                    ? theme.primaryForeground
                    : theme.foreground
                }
              />
            </ControlCircleButton>
          </>
        )}

        {canPublishScreen && (
          <ControlCircleButton
            label={
              isScreenShareEnabled
                ? t("live_stop_screen_share")
                : t("live_screen_share")
            }
            onPress={onToggleScreenShare}
            backgroundColor={isScreenShareEnabled ? theme.primary : theme.muted}
          >
            <Computer
              size={20}
              color={
                isScreenShareEnabled
                  ? theme.primaryForeground
                  : theme.foreground
              }
            />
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
          <Phone size={20} color={theme.destructiveForeground} />
        </ControlCircleButton>
      </View>
    </View>
  );
}
