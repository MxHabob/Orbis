/**
 * @module @orbis/mobile/components/ai/ai-sheet-header
 *
 * Reusable Notion-AI-style floating Sheet Header with LinearGradient fade,
 * centered large borderless OrbisAvatar, overlapping title pill, and circular action buttons.
 */

import { Avatar as OrbisAvatar } from "@orbis/avatar-engine/native";
import { Clock, Pencil, XMark } from "@orbis/icons/native";
import { LinearGradient } from "expo-linear-gradient";
import React, { useMemo } from "react";
import { Pressable, StyleSheet, View } from "react-native";
import { GestureDetector } from "react-native-gesture-handler";
import { useDrawer } from "@/components/ui/drawer";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";

export const AI_SHEET_HEADER_OFFSET = 114;

const HEADER_LOCATIONS = [0.0, 0.2, 0.45, 0.72, 0.9, 1.0] as const;

function buildCardOverlayColors(hex: string): [string, string, ...string[]] {
  const clean = hex.startsWith("#") ? hex.slice(1) : "ffffff";
  const full =
    clean.length === 3
      ? clean
          .split("")
          .map((c) => c + c)
          .join("")
      : clean.length === 6
        ? clean
        : "ffffff";
  return [
    `#${full}ff`,
    `#${full}f2`,
    `#${full}d9`,
    `#${full}99`,
    `#${full}33`,
    `#${full}00`,
  ];
}

export interface AiSheetHeaderProps {
  title: string;
  isThinking?: boolean;
  onLeftPress: () => void;
  leftLabel: string;
  isHistoryOpen?: boolean;
  showHistoryButton?: boolean;
  onNewChat?: () => void;
  newChatLabel?: string;
  canNewChat?: boolean;
}

export function AiSheetHeader({
  title,
  isThinking = false,
  onLeftPress,
  leftLabel,
  isHistoryOpen = false,
  showHistoryButton = true,
  onNewChat,
  newChatLabel,
  canNewChat = true,
}: AiSheetHeaderProps) {
  const theme = useTheme();
  const { createPanGesture } = useDrawer();
  const pan = useMemo(() => createPanGesture(), [createPanGesture]);
  const overlayColors = useMemo(
    () => buildCardOverlayColors(theme.card),
    [theme.card],
  );

  return (
    <GestureDetector gesture={pan}>
      <View
        collapsable={false}
        pointerEvents="box-none"
        style={styles.floatingHeader}
        className="px-four pb-4 pt-2"
      >
        <LinearGradient
          pointerEvents="none"
          colors={overlayColors}
          locations={[...HEADER_LOCATIONS]}
          style={StyleSheet.absoluteFill}
        />

        <View className="items-center pb-1">
          <View className="h-1 w-9 rounded-full bg-border" />
        </View>

        <View
          pointerEvents="box-none"
          className="flex-row items-start justify-between"
        >
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={leftLabel}
            onPress={onLeftPress}
            className="mt-1 h-11 w-11 items-center justify-center rounded-full border border-border bg-card active:scale-95"
          >
            {showHistoryButton && !isHistoryOpen ? (
              <Clock size={18} color={theme.foreground} />
            ) : (
              <XMark size={18} color={theme.foreground} />
            )}
          </Pressable>

          <View pointerEvents="none" className="-mt-1 items-center">
            <OrbisAvatar
              state={isThinking ? "thinking" : "idle"}
              hat="crown"
              autoBlink
              size={76}
              faceColor={theme.card}
              featureColor={theme.foreground}
              borderColor={theme.border}
            />
            <View className="-mt-2 rounded-full border border-border bg-card px-3.5 py-1">
              <Text className="text-[13px] font-bold tracking-tight text-foreground">
                {title}
              </Text>
            </View>
          </View>

          {onNewChat ? (
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={newChatLabel}
              disabled={!canNewChat}
              onPress={onNewChat}
              className="mt-1 h-11 w-11 items-center justify-center rounded-full border border-border bg-card active:scale-95"
              style={{ opacity: canNewChat ? 1 : 0.45 }}
            >
              <Pencil size={17} color={theme.foreground} />
            </Pressable>
          ) : (
            <View className="h-11 w-11" />
          )}
        </View>
      </View>
    </GestureDetector>
  );
}

const styles = StyleSheet.create({
  floatingHeader: {
    position: "absolute",
    top: 0,
    left: 0,
    right: 0,
    zIndex: 20,
    elevation: 20,
  },
});
