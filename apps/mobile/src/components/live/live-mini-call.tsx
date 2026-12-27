import { Expand, Mic, Phone } from "@orbis/icons/native";
import React from "react";
import { Pressable, View, useWindowDimensions } from "react-native";
import { Gesture, GestureDetector } from "react-native-gesture-handler";
import Animated, {
  clamp,
  useAnimatedStyle,
  useSharedValue,
  withSpring,
} from "react-native-reanimated";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { useI18n } from "@/lib/i18n";
import { Text } from "@/components/ui/text";

interface MiniCallProps extends React.PropsWithChildren {
  title: string;
  muted: boolean;
  onRestore: () => void;
  onLeave: () => void;
  onToggleMic?: () => void;
  onStopSharing?: () => void;
}

export function LiveMiniCall({
  children,
  title,
  muted,
  onRestore,
  onLeave,
  onToggleMic,
  onStopSharing,
}: MiniCallProps) {
  const { t, isArabic } = useI18n();
  const { width, height } = useWindowDimensions();
  const insets = useSafeAreaInsets();
  const cardWidth = 132;
  const top = insets.top + 8;
  const left = insets.left + 8;
  const right = Math.max(left, width - insets.right - cardWidth - 8);
  const footer = onStopSharing ? 88 : 44;
  const cardHeight = Math.max(
    footer + 44,
    Math.min(229, height - top - insets.bottom - 12),
  );
  const bottom = Math.max(top, height - insets.bottom - cardHeight - 8);
  const x = useSharedValue(right);
  const y = useSharedValue(Math.max(top, bottom - 80));
  const pan = React.useMemo(
    () =>
      Gesture.Pan()
        .minDistance(6)
        .onChange(({ changeX, changeY }) => {
          x.set(clamp(x.get() + changeX, left, right));
          y.set(clamp(y.get() + changeY, top, bottom));
        })
        .onEnd(() => {
          const edge = x.get() < (left + right) / 2 ? left : right;
          x.set(withSpring(edge, { overshootClamping: true }));
        }),
    [bottom, left, right, top, x, y],
  );
  const position = useAnimatedStyle(() => ({
    transform: [
      { translateX: clamp(x.get(), left, right) },
      { translateY: clamp(y.get(), top, bottom) },
    ],
  }));

  return (
    <View
      pointerEvents="box-none"
      className="absolute inset-0"
      style={{ direction: "ltr" }}
    >
      <GestureDetector gesture={pan}>
        <Animated.View
          style={[{ width: cardWidth, height: cardHeight }, position]}
          className="absolute left-0 top-0 overflow-hidden rounded-2xl bg-neutral-900 shadow-lg"
        >
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={t("live_restore") + " " + title}
            onPress={onRestore}
            style={{ height: cardHeight - footer }}
          >
            <View pointerEvents="none" className="flex-1">
              {children}
            </View>
            <View className="absolute end-2 top-2 rounded-full bg-black/60 p-1.5">
              <Expand size={16} color="white" />
            </View>
          </Pressable>
          {onStopSharing && (
            <Pressable
              accessibilityRole="button"
              onPress={onStopSharing}
              className="h-11 items-center justify-center bg-red-700"
            >
              <Text
                numberOfLines={1}
                className="text-xs font-semibold text-white"
              >
                {t("live_stop_screen_share")}
              </Text>
            </Pressable>
          )}
          <View
            style={{ direction: isArabic ? "rtl" : "ltr" }}
            className="h-11 flex-row items-center justify-evenly"
          >
            {onToggleMic && (
              <Pressable
                accessibilityRole="button"
                accessibilityLabel={muted ? t("live_mic") : t("live_mute")}
                onPress={onToggleMic}
                className="h-11 w-11 items-center justify-center"
              >
                <Mic size={21} color="white" />
                {muted && (
                  <View className="absolute h-0.5 w-6 -rotate-45 bg-white" />
                )}
              </Pressable>
            )}
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={t("live_leave")}
              onPress={onLeave}
              className="h-11 w-11 items-center justify-center"
            >
              <Phone
                size={22}
                color="#ff6262"
                style={{ transform: [{ rotate: "135deg" }] }}
              />
            </Pressable>
          </View>
        </Animated.View>
      </GestureDetector>
    </View>
  );
}
