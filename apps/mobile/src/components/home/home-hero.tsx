/**
 * @module @orbis/mobile/components/home/home-hero
 *
 * Mobile port of Desktop `AcademicsOverview` side-by-side Avatar + Greeting + Ticker:
 * - Horizontal start-aligned row: Interactive OrbisAvatar on the start side
 * - Beside it: Time-aware greeting + User name, with animated rotating ticker
 *   subtitles and start-aligned progress indicator bars underneath
 * - Responsive sizing via `useWindowDimensions` for compact & large screens
 */

import React, { memo, useCallback, useEffect, useMemo, useState } from "react";
import { Pressable, View, useWindowDimensions } from "react-native";
import Animated, {
  Easing,
  FadeInDown,
  FadeOutUp,
  cancelAnimation,
  useAnimatedStyle,
  useReducedMotion,
  useSharedValue,
  withTiming,
} from "react-native-reanimated";
import {
  Avatar as OrbisAvatar,
  type AvatarHat,
  pickNextAvatarHat,
} from "@orbis/avatar-engine/native";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";

const TICK_DURATION_MS = 5000;
const HAT_ROTATE_MS = 12000;

interface ProgressBarPillProps {
  active: boolean;
  durationMs: number;
  label: string;
  onPress: () => void;
}

const ProgressBarPill = memo(function ProgressBarPill({
  active,
  durationMs,
  label,
  onPress,
}: ProgressBarPillProps) {
  const theme = useTheme();
  const reduceMotion = useReducedMotion();
  const progress = useSharedValue(0);

  useEffect(() => {
    cancelAnimation(progress);
    if (active) {
      if (reduceMotion) {
        progress.value = 1;
      } else {
        progress.value = 0;
        progress.value = withTiming(1, {
          duration: durationMs,
          easing: Easing.linear,
        });
      }
    } else {
      progress.value = 0;
    }
  }, [active, durationMs, progress, reduceMotion]);

  const fillStyle = useAnimatedStyle(() => ({
    width: `${progress.value * 100}%`,
  }));

  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      onPress={onPress}
      hitSlop={8}
      className="py-1"
    >
      <View
        className="h-[2px] w-4 overflow-hidden rounded-full"
        style={{ backgroundColor: `${theme.primary}26` }}
      >
        <Animated.View
          className="h-full rounded-full"
          style={[{ backgroundColor: `${theme.primary}99` }, fillStyle]}
        />
      </View>
    </Pressable>
  );
});

export interface HomeHeroProps {
  firstName?: string | null;
  institutionName?: string | null;
  institutionType?: string | null;
  totalStudents?: number | null;
  totalClasses?: number | null;
  isAiChatEnabled?: boolean;
}

export const HomeHero = memo(function HomeHero({
  firstName,
  institutionName,
  institutionType,
  totalStudents,
  totalClasses,
  isAiChatEnabled = false,
}: HomeHeroProps) {
  const theme = useTheme();
  const { t, formatNumber } = useI18n();
  const { width } = useWindowDimensions();
  const reduceMotion = useReducedMotion();

  const isCompactWidth = width < 380;
  const avatarSize = isCompactWidth ? 72 : 84;

  const [currentHat, setCurrentHat] = useState<AvatarHat>(() =>
    pickNextAvatarHat(),
  );
  const [avatarState, setAvatarState] = useState<"idle" | "happy">("idle");
  const [hourState, setHourState] = useState(() => new Date().getHours());
  const [tickerIndex, setTickerIndex] = useState(0);

  useEffect(() => {
    const minuteTimer = setInterval(() => {
      setHourState(new Date().getHours());
    }, 60000);
    const hatTimer = setInterval(() => {
      setCurrentHat((prev) => pickNextAvatarHat(prev));
    }, HAT_ROTATE_MS);
    return () => {
      clearInterval(minuteTimer);
      clearInterval(hatTimer);
    };
  }, []);

  const greeting = useMemo(() => {
    if (hourState >= 4 && hourState < 12) return t("home_greeting_morning");
    if (hourState >= 12 && hourState < 17) return t("home_greeting_afternoon");
    return t("home_greeting_evening");
  }, [hourState, t]);

  const timeSubtitle = useMemo(() => {
    const isNewOrg =
      totalStudents != null &&
      totalClasses != null &&
      totalStudents === 0 &&
      totalClasses === 0;

    if (isNewOrg) {
      if (institutionType === "university") {
        return t("home_hero_setup_univ");
      }
      if (institutionType === "institute") {
        return t("home_hero_setup_inst");
      }
      return t("home_hero_setup_school");
    }

    if (hourState >= 4 && hourState < 12) {
      return t("home_hero_morning_sub");
    }

    if (hourState >= 12 && hourState < 17) {
      return t("home_hero_afternoon_sub");
    }

    return t("home_hero_evening_sub");
  }, [hourState, institutionType, t, totalClasses, totalStudents]);

  const tickerSubtitles = useMemo(() => {
    const items: string[] = [timeSubtitle];
    if (
      totalStudents != null &&
      totalStudents > 0 &&
      totalClasses != null &&
      totalClasses > 0
    ) {
      items.push(
        t("home_hero_active_summary", {
          students: formatNumber(totalStudents),
          classes: formatNumber(totalClasses),
        }),
      );
    } else if (institutionName) {
      items.push(institutionName);
    }
    if (isAiChatEnabled) {
      items.push(t("home_hero_ai_prompt"));
    }
    return items;
  }, [
    formatNumber,
    institutionName,
    isAiChatEnabled,
    t,
    timeSubtitle,
    totalClasses,
    totalStudents,
  ]);

  useEffect(() => {
    if (tickerSubtitles.length <= 1) return;
    const timer = setInterval(() => {
      setTickerIndex((prev) => (prev + 1) % tickerSubtitles.length);
    }, TICK_DURATION_MS);
    return () => clearInterval(timer);
  }, [tickerSubtitles.length]);

  const triggerReaction = useCallback(() => {
    setAvatarState("happy");
    setTimeout(() => setAvatarState("idle"), 900);
  }, []);

  const handleAvatarPress = useCallback(() => {
    setCurrentHat((prev) => pickNextAvatarHat(prev));
    triggerReaction();
    if (tickerSubtitles.length > 1) {
      setTickerIndex((prev) => (prev + 1) % tickerSubtitles.length);
    }
  }, [tickerSubtitles.length, triggerReaction]);

  const activeText =
    tickerSubtitles[tickerIndex % Math.max(1, tickerSubtitles.length)] ?? "";

  return (
    <View className="flex-row items-center gap-3.5 pt-1">
      {/* Start-aligned Interactive OrbisAvatar */}
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={t("home_avatar_tap_hint")}
        onPress={handleAvatarPress}
        className="shrink-0 active:scale-95"
      >
        <OrbisAvatar
          state={avatarState}
          hat={currentHat}
          autoBlink
          size={avatarSize}
          faceColor={theme.background}
          featureColor={theme.foreground}
        />
      </Pressable>

      {/* Beside Avatar: Greeting + Name + Rotating Ticker + Progress Bars */}
      <View className="min-w-0 flex-1 items-start gap-1">
        <Text
          numberOfLines={2}
          className={`text-start font-bold tracking-tight text-foreground ${
            isCompactWidth ? "text-xl" : "text-2xl"
          }`}
        >
          {greeting}
          {firstName ? `, ${firstName}` : ""}
        </Text>

        {tickerSubtitles.length > 0 ? (
          <View className="w-full items-start gap-1">
            <View className="min-h-9 w-full justify-center overflow-hidden">
              <Animated.View
                key={`${tickerIndex}-${activeText}`}
                entering={reduceMotion ? undefined : FadeInDown.duration(180)}
                exiting={reduceMotion ? undefined : FadeOutUp.duration(150)}
                className="flex-row items-center gap-2"
              >
                <View
                  className="h-1.5 w-1.5 shrink-0 rounded-full"
                  style={{ backgroundColor: theme.primary }}
                />
                <Text
                  numberOfLines={2}
                  className="flex-1 text-start text-xs font-medium leading-snug text-muted-foreground"
                >
                  {activeText}
                </Text>
              </Animated.View>
            </View>

            {tickerSubtitles.length > 1 ? (
              <View className="flex-row items-center justify-start gap-1.5">
                {tickerSubtitles.map((text, idx) => (
                  <ProgressBarPill
                    key={`${idx}-${text}`}
                    active={idx === tickerIndex % tickerSubtitles.length}
                    durationMs={TICK_DURATION_MS}
                    label={text}
                    onPress={() => {
                      setTickerIndex(idx);
                      triggerReaction();
                    }}
                  />
                ))}
              </View>
            ) : null}
          </View>
        ) : null}
      </View>
    </View>
  );
});
