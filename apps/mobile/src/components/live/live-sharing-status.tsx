import { Computer } from "@orbis/icons/native";
import React from "react";
import { ScrollView, View, useWindowDimensions } from "react-native";
import Svg, { Circle, Path, Rect } from "react-native-svg";
import { Button } from "@/components/ui/button";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";

function ScreenBroadcast({ size }: { size: number }) {
  const theme = useTheme();

  return (
    <Svg width={size} height={size} viewBox="0 0 144 144" accessible={false}>
      <Circle cx={72} cy={72} r={71} fill={theme.brandPurple} opacity={0.06} />
      <Circle cx={72} cy={72} r={55} fill={theme.brandPurple} opacity={0.12} />
      <Rect x={47} y={30} width={50} height={84} rx={12} fill={theme.primary} />
      <Path
        d="M66 38h12M67 106h10M72 85V57m-11 11 11-11 11 11"
        stroke={theme.primaryForeground}
        strokeLinecap="round"
        strokeLinejoin="round"
        strokeWidth={3.5}
      />
      <Path
        d="M36 59q-8 13 0 26m-10-33q-12 20 0 40m82-33q8 13 0 26m10-33q12 20 0 40"
        fill="none"
        stroke={theme.brandPurpleLight}
        strokeLinecap="round"
        strokeWidth={3}
      />
    </Svg>
  );
}

interface LiveSharingStatusProps {
  hasVideo: boolean;
  busy: boolean;
  onStop: () => void;
}

export function LiveSharingStatus({
  hasVideo,
  busy,
  onStop,
}: LiveSharingStatusProps) {
  const { t } = useI18n();
  const theme = useTheme();
  const { width, height, fontScale } = useWindowDimensions();
  const sideBySide = !hasVideo && height < 540 && width >= 560;

  const stop = (
    <Button
      title={t("live_stop_screen_share")}
      variant="destructive"
      size={hasVideo ? "default" : "lg"}
      loading={busy}
      onPress={onStop}
      style={{
        borderRadius: 24,
        minHeight: hasVideo ? 44 : 48,
        maxWidth: "100%",
      }}
      icon={<View className="h-3 w-3 rounded-sm bg-destructive-foreground" />}
    />
  );

  // Keep the video visible and the stop action reachable even with controls hidden.
  if (hasVideo) {
    return (
      <View className="flex-row items-center justify-between gap-2 px-four py-2">
        <View className="min-w-0 flex-1 flex-row items-center gap-2">
          <Computer size={20} color={theme.brandPurple} />
          <Text
            accessibilityLiveRegion="polite"
            numberOfLines={2}
            className="flex-1 text-sm font-semibold text-foreground"
          >
            {t("live_sharing_now")}
          </Text>
        </View>
        {stop}
      </View>
    );
  }

  // The local screen capture is intentionally excluded from the video stage.
  const compact = height < 540 || fontScale > 1.25;
  return (
    <ScrollView
      className="flex-1"
      alwaysBounceVertical={false}
      showsVerticalScrollIndicator={false}
      contentContainerStyle={{
        flexGrow: 1,
        alignItems: "center",
        justifyContent: "center",
        paddingHorizontal: 24,
        paddingVertical: 16,
      }}
    >
      <View
        className={
          sideBySide
            ? "w-full max-w-[640px] flex-row items-center justify-between gap-6"
            : "w-full max-w-[360px] items-center gap-6"
        }
      >
        <View
          className={sideBySide ? "flex-1 items-center" : "w-full items-center"}
        >
          {!compact && <ScreenBroadcast size={height < 700 ? 112 : 144} />}
          <Text
            accessibilityRole="header"
            accessibilityLiveRegion="polite"
            className="text-center text-[23px] font-bold leading-[34px] text-foreground"
            style={{ marginTop: compact ? 0 : 20 }}
          >
            {t("live_sharing_now")}
          </Text>
          <Text className="mt-2 max-w-[304px] text-center text-base leading-6 text-muted-foreground">
            {t("live_sharing_hint")}
          </Text>
        </View>
        {stop}
      </View>
    </ScrollView>
  );
}
