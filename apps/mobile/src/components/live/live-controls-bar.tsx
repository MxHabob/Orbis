import {
  Camera,
  ChatBubble,
  Computer,
  Mic,
  Phone,
  SoundHigh,
} from "@orbis/icons/native";
import React, { useCallback, useEffect, useMemo, useState } from "react";
import { type LayoutChangeEvent, Pressable, View } from "react-native";
import { Gesture, GestureDetector } from "react-native-gesture-handler";
import Animated, {
  Easing,
  runOnJS,
  useAnimatedStyle,
  useReducedMotion,
  useSharedValue,
  withSpring,
  withTiming,
} from "react-native-reanimated";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";
import type { ControlsDock } from "@/lib/live/preferences";
import { RaiseHandIcon } from "./live-action-icons";

const EDGE_MARGIN_Y = 12;
const BUTTON_SIZE = 44;
const BUTTON_GAP = 8;
const VERTICAL_PADDING = 20;
const GRIP_HEIGHT = 12;
const NOTCH_WIDTH = 62;
const SNAP_SPRING = {
  damping: 30,
  stiffness: 260,
  mass: 0.7,
  overshootClamping: true,
};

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

interface LiveControlsBarProps {
  visible?: boolean;
  initialDock?: ControlsDock;
  initialRatioY?: number;
  onDockChange?: (dock: ControlsDock, ratioY: number) => void;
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
  visible = true,
  initialDock = "start",
  initialRatioY = 0.5,
  onDockChange,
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
  const { t, isArabic } = useI18n();
  const theme = useTheme();
  const reduceMotion = useReducedMotion();
  const showShare = canPublishScreen && !isScreenShareEnabled;
  const showHand = !isHost && !isObserver;

  const buttonCount =
    3 +
    Number(canPublishAudio) +
    Number(canPublishVideo) +
    Number(showShare) +
    Number(showHand);
  const notchHeight =
    buttonCount * BUTTON_SIZE +
    Math.max(0, buttonCount - 1) * BUTTON_GAP +
    VERTICAL_PADDING +
    GRIP_HEIGHT;

  const [dock, setDock] = useState<ControlsDock>(initialDock);
  const [stageSize, setStageSize] = useState({ width: 0, height: 0 });
  const isBottom = dock === "bottom";

  const dragX = useSharedValue(0);
  const dragY = useSharedValue(0);
  const posY = useSharedValue(-1);
  const startY = useSharedValue(0);
  const stageW = useSharedValue(0);
  const stageH = useSharedValue(0);
  const barH = useSharedValue(notchHeight);
  const visibilityProgress = useSharedValue(visible ? 1 : 0);

  useEffect(() => {
    barH.set(notchHeight);
  }, [barH, notchHeight]);

  useEffect(() => {
    if (reduceMotion) {
      visibilityProgress.set(visible ? 1 : 0);
      return;
    }
    visibilityProgress.set(
      withTiming(visible ? 1 : 0, {
        duration: 220,
        easing: Easing.out(Easing.cubic),
      }),
    );
  }, [reduceMotion, visibilityProgress, visible]);

  useEffect(() => {
    if (stageSize.width <= 0 || stageSize.height <= 0) return;
    stageW.set(stageSize.width);
    stageH.set(stageSize.height);
    const maxY = Math.max(
      EDGE_MARGIN_Y,
      stageSize.height - notchHeight - EDGE_MARGIN_Y,
    );
    const span = Math.max(1, maxY - EDGE_MARGIN_Y);
    if (posY.value < 0) {
      posY.set(EDGE_MARGIN_Y + span * Math.max(0, Math.min(1, initialRatioY)));
    } else {
      posY.set(
        withSpring(
          Math.max(EDGE_MARGIN_Y, Math.min(maxY, posY.value)),
          SNAP_SPRING,
        ),
      );
    }
  }, [
    initialRatioY,
    notchHeight,
    posY,
    stageH,
    stageSize.height,
    stageSize.width,
    stageW,
  ]);

  const prevDock = React.useRef<ControlsDock>(initialDock);

  useEffect(() => {
    if (prevDock.current === dock) return;
    prevDock.current = dock;
    if (dock === "bottom") {
      dragY.set(32);
      dragY.set(withSpring(0, SNAP_SPRING));
      dragX.set(withSpring(0, SNAP_SPRING));
    } else {
      const isOnRight =
        (dock === "start" && isArabic) || (dock === "end" && !isArabic);
      dragX.set(isOnRight ? -32 : 32);
      dragX.set(withSpring(0, SNAP_SPRING));
      dragY.set(0);
    }
  }, [dock, dragX, dragY, isArabic]);

  const commitDock = useCallback(
    (nextDock: ControlsDock, ratioY: number) => {
      setDock(nextDock);
      onDockChange?.(nextDock, ratioY);
    },
    [onDockChange],
  );

  const dragGesture = useMemo(
    () =>
      Gesture.Pan()
        .minDistance(8)
        .onStart(() => {
          startY.set(isBottom ? 0 : posY.value);
        })
        .onUpdate((event) => {
          dragX.set(event.translationX);
          if (isBottom) {
            dragY.set(Math.min(18, event.translationY));
          } else {
            const maxY = Math.max(
              EDGE_MARGIN_Y,
              stageH.value - barH.value - EDGE_MARGIN_Y,
            );
            posY.set(
              Math.max(
                EDGE_MARGIN_Y,
                Math.min(maxY, startY.value + event.translationY),
              ),
            );
          }
        })
        .onEnd((event) => {
          const maxY = Math.max(
            EDGE_MARGIN_Y,
            stageH.value - barH.value - EDGE_MARGIN_Y,
          );
          const span = Math.max(1, maxY - EDGE_MARGIN_Y);

          if (isBottom) {
            if (event.translationY < -56 || event.velocityY < -500) {
              const isRightSwipe =
                event.translationX + event.velocityX * 0.05 >= 0;
              const nextDock: ControlsDock = isRightSwipe
                ? isArabic
                  ? "start"
                  : "end"
                : isArabic
                  ? "end"
                  : "start";
              const targetY = Math.max(
                EDGE_MARGIN_Y,
                Math.min(
                  maxY,
                  stageH.value + event.translationY - barH.value / 2,
                ),
              );
              const ratioY = (targetY - EDGE_MARGIN_Y) / span;
              posY.set(targetY);
              runOnJS(commitDock)(nextDock, ratioY);
              return;
            }
            dragX.set(withSpring(0, SNAP_SPRING));
            dragY.set(withSpring(0, SNAP_SPRING));
            return;
          }

          const projectedBottom =
            posY.value + barH.value + event.velocityY * 0.05;
          if (projectedBottom > stageH.value - 36 && event.translationY > 32) {
            runOnJS(commitDock)("bottom", 1);
            return;
          }

          const targetY = Math.max(
            EDGE_MARGIN_Y,
            Math.min(maxY, posY.value + event.velocityY * 0.04),
          );
          const ratioY = (targetY - EDGE_MARGIN_Y) / span;
          posY.set(withSpring(targetY, SNAP_SPRING));

          const switchedSide =
            Math.abs(event.translationX) > stageW.value * 0.35;
          const nextDock: ControlsDock = switchedSide
            ? dock === "start"
              ? "end"
              : "start"
            : dock;
          dragX.set(withSpring(0, SNAP_SPRING));
          runOnJS(commitDock)(nextDock, ratioY);
        }),
    [
      barH,
      commitDock,
      dock,
      dragX,
      dragY,
      isArabic,
      isBottom,
      posY,
      stageH,
      stageW,
      startY,
    ],
  );

  const animatedStyle = useAnimatedStyle(() => {
    if (isBottom) {
      const hiddenY = 72;
      const slideY = (1 - visibilityProgress.value) * hiddenY;
      return {
        opacity: visibilityProgress.value,
        transform: [
          { translateX: dragX.value },
          { translateY: dragY.value + slideY },
        ],
      };
    }

    const y = posY.value < 0 ? EDGE_MARGIN_Y : posY.value;
    const isOnRight =
      (dock === "start" && isArabic) || (dock === "end" && !isArabic);
    const hiddenShift = (isOnRight ? 1 : -1) * (NOTCH_WIDTH + 12);
    const slideOffset = (1 - visibilityProgress.value) * hiddenShift;
    return {
      opacity: visibilityProgress.value,
      transform: [{ translateX: dragX.value + slideOffset }, { translateY: y }],
    };
  });

  function handleStageLayout(e: LayoutChangeEvent) {
    const { width, height } = e.nativeEvent.layout;
    if (width > 0 && height > 0) {
      setStageSize((prev) =>
        prev.width === width && prev.height === height
          ? prev
          : { width, height },
      );
    }
  }

  return (
    <View
      pointerEvents="box-none"
      onLayout={handleStageLayout}
      className="absolute inset-0 items-center"
    >
      <GestureDetector gesture={dragGesture}>
        <Animated.View
          pointerEvents={visible ? "auto" : "none"}
          className={
            isBottom
              ? "absolute bottom-0 flex-row items-center gap-2 rounded-t-[28px] bg-background px-3 py-2"
              : `absolute top-0 items-center gap-2 bg-background py-2.5 ${
                  dock === "start"
                    ? "start-0 rounded-e-[28px]"
                    : "end-0 rounded-s-[28px]"
                }`
          }
          style={[isBottom ? undefined : { width: NOTCH_WIDTH }, animatedStyle]}
        >
          <View
            className={`rounded-full bg-muted-foreground/40 ${
              isBottom ? "h-5 w-1" : "h-1 w-5"
            }`}
          />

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
            inactive={!speakerOn}
            badgeColor={theme.foreground}
            onPress={onToggleSpeaker}
            backgroundColor={speakerOn ? theme.primary : theme.accent}
          >
            <SoundHigh
              size={22}
              color={speakerOn ? theme.primaryForeground : theme.foreground}
            />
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
        </Animated.View>
      </GestureDetector>
    </View>
  );
}
