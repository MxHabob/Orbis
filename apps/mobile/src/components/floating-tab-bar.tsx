/**
 * @module @orbis/mobile/components/floating-tab-bar
 *
 * Floating bottom pill bar for Orbis Mobile:
 * - When AI mobile chat is enabled: [ Home ] [ OrbisAvatar + Ask AI ] [ Digital ID ]
 * - When AI mobile chat is disabled: [ Home ] [ Digital ID ] [ More ]
 * Clean 1px border, zero heavy shadows, automatic hide-on-keyboard.
 */

import { Avatar as OrbisAvatar } from "@orbis/avatar-engine/native";
import { Document, Grid, Home } from "@orbis/icons/native";
import { LinearGradient } from "expo-linear-gradient";
import type { BottomTabBarProps } from "expo-router/tabs";
import { usePathname, useRouter, useSegments } from "expo-router";
import React, { useEffect, useState } from "react";
import { Keyboard, Platform, Pressable, View } from "react-native";
import Animated, {
  cancelAnimation,
  useAnimatedStyle,
  useReducedMotion,
  useSharedValue,
  withTiming,
} from "react-native-reanimated";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { Text } from "@/components/ui/text";
import { useSystemSettingsQuery } from "@/hooks/use-api-queries";
import { useTheme } from "@/hooks/use-theme";
import { isAnyAiPending, subscribeAiHistory } from "@/lib/ai/chat-history";
import { useI18n } from "@/lib/i18n";
import {
  getFloatingBarVisibility,
  resetFloatingBarVisibility,
  subscribeFloatingBarVisibility,
} from "@/lib/ui/floating-bar-visibility";

function buildBottomOverlayColors(hex: string): [string, string, ...string[]] {
  const clean = hex.startsWith("#") ? hex.slice(1) : "fcfcfc";
  const full =
    clean.length === 3
      ? clean
          .split("")
          .map((c) => c + c)
          .join("")
      : clean.length === 6
        ? clean
        : "fcfcfc";
  return [
    `#${full}00`,
    `#${full}26`,
    `#${full}66`,
    `#${full}a6`,
    `#${full}d9`,
    `#${full}f2`,
    `#${full}ff`,
  ];
}

function shouldHideFloatingBar(segments: string[], pathname: string): boolean {
  if (
    segments.includes("(modal)") ||
    segments.includes("ai-chat") ||
    segments.includes("webviewer") ||
    segments.includes("profile") ||
    (segments.includes("live") && segments.includes("[sessionId]"))
  ) {
    return true;
  }
  if (pathname.endsWith("/grades") && segments.includes("class")) {
    return true;
  }
  if (pathname.endsWith("/attendance") && segments.includes("class")) {
    return true;
  }
  return false;
}

export type FloatingTabBarProps = Partial<BottomTabBarProps> & {
  scope?: "tabs" | "stack";
};

export function FloatingTabBar({
  state,
  navigateToTab,
  scope = "stack",
}: FloatingTabBarProps) {
  const insets = useSafeAreaInsets();
  const theme = useTheme();
  const router = useRouter();
  const pathname = usePathname();
  const segments = useSegments() as string[];
  const { t } = useI18n();
  const reduceMotion = useReducedMotion();
  const { data: systemSettings } = useSystemSettingsQuery();
  const isAiChatEnabled = Boolean(systemSettings?.ai?.mobile_chat_enabled);
  const [isAiThinking, setIsAiThinking] = useState(() => isAnyAiPending());
  const [isKeyboardOpen, setIsKeyboardOpen] = useState(false);
  const [isScrollVisible, setIsScrollVisible] = useState(() =>
    getFloatingBarVisibility(),
  );

  useEffect(() => {
    return subscribeAiHistory(() => {
      setIsAiThinking(isAnyAiPending());
    });
  }, []);

  useEffect(() => {
    resetFloatingBarVisibility();
  }, [pathname]);

  useEffect(() => {
    return subscribeFloatingBarVisibility(setIsScrollVisible);
  }, []);

  const translateY = useSharedValue(0);
  const opacity = useSharedValue(1);

  useEffect(() => {
    const showEvent =
      Platform.OS === "ios" ? "keyboardWillShow" : "keyboardDidShow";
    const hideEvent =
      Platform.OS === "ios" ? "keyboardWillHide" : "keyboardDidHide";

    const showSub = Keyboard.addListener(showEvent, () => {
      setIsKeyboardOpen(true);
    });

    const hideSub = Keyboard.addListener(hideEvent, () => {
      setIsKeyboardOpen(false);
    });

    return () => {
      showSub.remove();
      hideSub.remove();
    };
  }, []);

  const isHiddenByContext = isKeyboardOpen || !isScrollVisible;

  useEffect(() => {
    if (reduceMotion) {
      translateY.value = isHiddenByContext ? 96 : 0;
      opacity.value = isHiddenByContext ? 0 : 1;
      return;
    }
    translateY.value = withTiming(isHiddenByContext ? 96 : 0, {
      duration: isHiddenByContext ? 180 : 220,
    });
    opacity.value = withTiming(isHiddenByContext ? 0 : 1, {
      duration: isHiddenByContext ? 140 : 180,
    });

    return () => {
      cancelAnimation(translateY);
      cancelAnimation(opacity);
    };
  }, [isHiddenByContext, opacity, reduceMotion, translateY]);

  const barAnimatedStyle = useAnimatedStyle(() => ({
    transform: [{ translateY: translateY.value }],
    opacity: opacity.value,
  }));

  const navigateToRoute = (name: string) => {
    if (navigateToTab && state) {
      const route = state.routes.find((r) => r.name === name);
      if (route) {
        navigateToTab(route.key);
        return;
      }
    }
    router.push("/(app)/(tabs)");
  };

  const bottom = Math.max(insets.bottom, 12) + 4;
  const isHomeFocused = state
    ? state.routes[state.index]?.name === "index"
    : pathname === "/" || pathname === "/(app)/(tabs)";
  const overlayColors = buildBottomOverlayColors(theme.background);

  if (scope === "stack" && segments.includes("(tabs)")) {
    return null;
  }

  if (shouldHideFloatingBar(segments, pathname)) {
    return null;
  }

  return (
    <Animated.View
      pointerEvents={isHiddenByContext ? "none" : "box-none"}
      className="absolute inset-x-0 bottom-0 z-50"
      style={barAnimatedStyle}
    >
      <LinearGradient
        colors={overlayColors}
        locations={[0, 0.2, 0.4, 0.6, 0.8, 0.92, 1]}
        pointerEvents="none"
        style={{
          position: "absolute",
          left: 0,
          right: 0,
          bottom: 0,
          height: bottom + 72,
        }}
      />
      <View
        pointerEvents="box-none"
        className="flex-row items-center gap-2.5 px-four"
        style={{ paddingBottom: bottom }}
      >
        {/* Left Circle: Home */}
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={t("tab_home")}
          accessibilityState={{ selected: isHomeFocused }}
          onPress={() => navigateToRoute("index")}
          className="h-[52px] w-[52px] shrink-0 items-center justify-center rounded-full border border-border bg-card active:scale-95 active:opacity-80"
        >
          <Home
            size={23}
            color={isHomeFocused ? theme.primary : theme.foreground}
            strokeWidth={1.9}
          />
        </Pressable>

        {/* Center Wide Pill: Ask AI (if enabled) OR Digital ID (if disabled) */}
        {isAiChatEnabled ? (
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={t("ai_chat_title")}
            onPress={() => router.push("/(app)/ai-chat")}
            className="h-[52px] min-w-0 flex-1 flex-row items-center gap-2.5 rounded-full border border-border bg-card px-3.5 active:scale-[0.98] active:opacity-85"
          >
            <View className="h-9 w-9 shrink-0 items-center justify-center overflow-hidden rounded-full">
              <OrbisAvatar
                state={isAiThinking ? "thinking" : "idle"}
                hat="crown"
                autoBlink
                size={34}
                faceColor={theme.background}
                featureColor={theme.foreground}
              />
            </View>
            <Text
              numberOfLines={1}
              className="flex-1 text-base font-medium text-muted-foreground"
            >
              {t("ai_chat_title")}
            </Text>
          </Pressable>
        ) : (
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={t("tab_digital_id")}
            onPress={() => router.push("/Id")}
            className="h-[52px] min-w-0 flex-1 flex-row items-center justify-center gap-2.5 rounded-full border border-border bg-card px-4 active:scale-[0.98] active:opacity-85"
          >
            <Document size={22} color={theme.foreground} strokeWidth={1.8} />
            <Text
              numberOfLines={1}
              className="shrink text-base font-medium text-foreground"
            >
              {t("tab_digital_id")}
            </Text>
          </Pressable>
        )}

        {/* Right Circle: Digital ID (when AI enabled) OR Settings/Profile (when AI disabled) */}
        {isAiChatEnabled ? (
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={t("tab_digital_id")}
            onPress={() => router.push("/Id")}
            className="h-[52px] w-[52px] shrink-0 items-center justify-center rounded-full border border-border bg-card active:scale-95 active:opacity-80"
          >
            <Document size={23} color={theme.foreground} strokeWidth={1.8} />
          </Pressable>
        ) : (
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={t("header_profile")}
            onPress={() => router.push("/profile")}
            className="h-[52px] w-[52px] shrink-0 items-center justify-center rounded-full border border-border bg-card active:scale-95 active:opacity-80"
          >
            <Grid size={23} color={theme.foreground} strokeWidth={1.8} />
          </Pressable>
        )}
      </View>
    </Animated.View>
  );
}

export default FloatingTabBar;
