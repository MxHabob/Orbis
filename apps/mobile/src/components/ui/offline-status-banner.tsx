import React from "react";
import { View } from "react-native";
import Animated, {
  FadeInUp,
  FadeOutUp,
  useReducedMotion,
} from "react-native-reanimated";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { Cloud } from "@orbis/icons/native";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";

type OfflineStatusBannerProps = {
  visible: boolean;
};

export function OfflineStatusBanner({ visible }: OfflineStatusBannerProps) {
  const { t } = useI18n();
  const insets = useSafeAreaInsets();
  const theme = useTheme();
  const reduceMotion = useReducedMotion();

  if (!visible) return null;

  const title = t("network_offline_title");
  const description = t("network_offline_description");

  return (
    <Animated.View
      accessibilityRole="alert"
      accessibilityLiveRegion="polite"
      accessibilityLabel={`${title}. ${description}`}
      entering={reduceMotion ? undefined : FadeInUp.duration(180)}
      exiting={reduceMotion ? undefined : FadeOutUp.duration(150)}
      pointerEvents="none"
      style={{
        position: "absolute",
        top: insets.top + 56,
        left: 0,
        right: 0,
        zIndex: 1100,
        alignItems: "center",
      }}
    >
      <View
        className="flex-row items-center gap-2 rounded-full border border-border px-3.5 py-1.5"
        style={{ backgroundColor: theme.foreground }}
      >
        <Cloud size={14} strokeWidth={2} color={theme.background} />
        <Text
          numberOfLines={1}
          className="text-xs font-medium leading-4 text-background"
        >
          {title}
        </Text>
      </View>
    </Animated.View>
  );
}
