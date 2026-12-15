// components/header.tsx

/**
 * @module @orbis/mobile/components/header
 *
 * Orbis screen header.
 *
 * A minimal safe-area-aware bar with a centered title and optional circular
 * actions. The container itself is transparent so content can scroll beneath.
 */

import {
  AppNotification,
  Bell,
  Calendar,
  ClipboardCheck,
  Home,
} from "@orbis/icons/native";
import { NavigationChevron } from "@/components/ui/navigation-chevron";
import { GlassView, isLiquidGlassAvailable } from "expo-glass-effect";
import { LinearGradient } from "expo-linear-gradient";
import { useRouter } from "expo-router";
import type React from "react";
import {
  Platform,
  Pressable,
  type StyleProp,
  StyleSheet,
  View,
  type ViewStyle,
} from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { Avatar } from "@/components/ui/avatar";
import { useTheme } from "@/hooks/use-theme";
import { useAuth } from "@/lib/api";
import { getRoleWorkspace } from "@/lib/api/roles";
import { useI18n } from "@/lib/i18n";
import { useUnreadCountQuery } from "@/hooks/use-api-queries";
import { useEffectiveContext } from "@/providers/effective-context";
import { Text } from "@/components/ui/text";

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

const HEADER_LOCATIONS = [0.0, 0.12, 0.28, 0.48, 0.7, 0.88, 1.0] as const;

function buildHeaderOverlayColors(hex: string): [string, string, ...string[]] {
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
    `#${full}ff`,
    `#${full}f2`,
    `#${full}d9`,
    `#${full}a6`,
    `#${full}66`,
    `#${full}26`,
    `#${full}00`,
  ];
}

export const FLOATING_HEADER_OFFSET = 64;

export type HeaderTabRoute = "index" | "behavior";

type HeaderProps = {
  title?: string;
  subtitle?: string;

  /** When set, renders the Notion-style dynamic header with real role/entitlement page shortcuts. */
  activeTabRoute?: HeaderTabRoute;
  onSelectTab?: (route: HeaderTabRoute) => void;

  showBack?: boolean;
  onBack?: () => void;

  onProfilePress?: () => void;
  onCrownPress?: () => void;

  leftAction?: React.ReactNode;
  rightAction?: React.ReactNode;

  largeTitle?: boolean;

  /**
   * Kept for compatibility with existing screens.
   * Progress is no longer displayed in the header.
   */
  progress?: number;
  progressTotal?: number;
  onProgressPress?: () => void;

  /** Show the center page title. */
  showTitle?: boolean;

  /** Show crown on the right. */
  showCrown?: boolean;

  /** Float header with gradient overlay so scroll content passes smoothly underneath. */
  floating?: boolean;
  /** Optional explicit content height (excluding safe area top inset), matching Authen's Header. */
  height?: number;

  style?: StyleProp<ViewStyle>;
  children?: React.ReactNode;
};

// ---------------------------------------------------------------------------
// Component
// ---------------------------------------------------------------------------

export function Header({
  title,
  subtitle,
  activeTabRoute,
  onSelectTab,

  showBack = false,
  onBack,

  onProfilePress,
  onCrownPress,

  leftAction,
  rightAction,

  largeTitle = false,

  showTitle = true,
  showCrown = false,
  floating = false,
  height,

  style,
  children,
}: HeaderProps) {
  const router = useRouter();
  const theme = useTheme();
  const insets = useSafeAreaInsets();
  const { user, effectiveContext } = useAuth();
  const { t, isArabic } = useI18n();
  const useNativeGlass = Platform.OS === "ios" && isLiquidGlassAvailable();

  const overlayColors = buildHeaderOverlayColors(theme.background);
  const floatingWrapperStyle: ViewStyle | undefined = floating
    ? {
        position: "absolute",
        top: 0,
        left: 0,
        right: 0,
        zIndex: 1000,
        ...(Platform.OS === "android" ? { elevation: 1000 } : {}),
      }
    : undefined;

  const sideSize = 44;

  const handleBack = () => {
    if (onBack) {
      onBack();
      return;
    }

    router.back();
  };

  const handleProfile = () => {
    if (onProfilePress) {
      onProfilePress();
      return;
    }

    router.push("/profile");
  };

  const handleCrown = () => {
    if (onCrownPress) {
      onCrownPress();
      return;
    }

    router.push("/notifications");
  };

  const { data: unreadCount } = useUnreadCountQuery();
  const { activeRole, selectedDependent, selectedClassId, targetStudentId } =
    useEffectiveContext();
  const leftLabel = showBack ? t("header_back") : t("header_profile");

  if (activeTabRoute && onSelectTab) {
    const workspace = getRoleWorkspace(activeRole);
    const studentRouteId =
      workspace === "student"
        ? targetStudentId
          ? "me"
          : undefined
        : workspace === "guardian"
          ? selectedDependent?.student_id
          : undefined;
    const sections = effectiveContext?.teaching_classes ?? [];
    const activeSection =
      sections.find(({ section_id }) => section_id === selectedClassId) ??
      sections[0];

    const activeMeta =
      activeTabRoute === "behavior"
        ? { label: t("tab_behavior_ai"), Icon: ClipboardCheck }
        : { label: t("tab_home"), Icon: Home };
    const ActiveIcon = activeMeta.Icon;

    const pageActions: {
      id: string;
      label: string;
      Icon: React.ComponentType<{
        size?: number;
        color?: string;
        strokeWidth?: number;
      }>;
      badge?: boolean;
      onPress: () => void;
    }[] = [];

    if (activeTabRoute !== "index") {
      pageActions.push({
        id: "home",
        label: t("tab_home"),
        Icon: Home,
        onPress: () => onSelectTab("index"),
      });
    } else if (
      (workspace === "student" || workspace === "guardian") &&
      studentRouteId
    ) {
      pageActions.push({
        id: "schedule",
        label: t("student_schedule"),
        Icon: Calendar,
        onPress: () =>
          router.push({
            pathname: "/(app)/student/[id]/schedule",
            params: { id: studentRouteId },
          }),
      });
    } else if (workspace === "teacher" && activeSection) {
      pageActions.push({
        id: "class-schedule",
        label: t("student_schedule"),
        Icon: Calendar,
        onPress: () =>
          router.push({
            pathname: "/(app)/class/[id]/schedule",
            params: { id: activeSection.section_id },
          }),
      });
    }

    pageActions.push({
      id: "notifications",
      label: t("home_notifications"),
      Icon: Bell,
      badge: Boolean(unreadCount && unreadCount > 0),
      onPress: () => router.push("/(app)/notifications"),
    });

    if (children && !showBack && !title && !leftAction && !rightAction) {
      const totalHeight = height ? height + insets.top : undefined;
      return (
        <View
          pointerEvents="box-none"
          style={[
            floatingWrapperStyle ?? { position: "relative" },
            totalHeight !== undefined ? { height: totalHeight } : undefined,
            style,
          ]}
        >
          <LinearGradient
            pointerEvents="none"
            colors={overlayColors}
            locations={[...HEADER_LOCATIONS]}
            style={StyleSheet.absoluteFill}
          />
          <View
            pointerEvents="box-none"
            style={{
              flex: totalHeight !== undefined ? 1 : undefined,
              paddingTop: insets.top,
            }}
          >
            {children}
          </View>
        </View>
      );
    }

    return (
      <View
        pointerEvents="box-none"
        className="w-full px-four pb-four"
        style={[floatingWrapperStyle, { paddingTop: insets.top + 6 }, style]}
      >
        <LinearGradient
          pointerEvents="none"
          colors={overlayColors}
          locations={[...HEADER_LOCATIONS]}
          style={StyleSheet.absoluteFill}
        />
        <View
          pointerEvents="box-none"
          className="min-h-11 flex-row items-center gap-2"
        >
          {/* Wide Active Tab Pill (Notion-style) */}
          <View className="h-11 min-w-0 flex-1 flex-row items-center justify-center gap-2 rounded-full bg-secondary px-4">
            <ActiveIcon size={21} color={theme.foreground} strokeWidth={2.2} />
            <Text
              numberOfLines={1}
              className="shrink text-[15px] font-semibold text-foreground"
            >
              {activeMeta.label}
            </Text>
          </View>

          {/* End: 44x44 Circular Real-Page Buttons */}
          <View className="flex-row items-center gap-2">
            {pageActions
              .slice(0, 2)
              .map(({ id, label, Icon, badge, onPress }) => (
                <Pressable
                  key={id}
                  accessibilityRole="button"
                  accessibilityLabel={label}
                  onPress={onPress}
                  className="relative h-11 w-11 shrink-0 items-center justify-center rounded-full bg-secondary active:opacity-75"
                >
                  <Icon
                    size={22}
                    color={theme.mutedForeground}
                    strokeWidth={1.9}
                  />
                  {badge ? (
                    <View
                      className="absolute right-2.5 top-2.5 h-2 w-2 rounded-full"
                      style={{ backgroundColor: theme.destructive }}
                    />
                  ) : null}
                </Pressable>
              ))}
          </View>
        </View>
      </View>
    );
  }

  if (children && !showBack && !title && !leftAction && !rightAction) {
    const totalHeight = height ? height + insets.top : undefined;
    return (
      <View
        pointerEvents="box-none"
        style={[
          floatingWrapperStyle ?? { position: "relative" },
          totalHeight !== undefined ? { height: totalHeight } : undefined,
          style,
        ]}
      >
        <LinearGradient
          pointerEvents="none"
          colors={overlayColors}
          locations={[...HEADER_LOCATIONS]}
          style={StyleSheet.absoluteFill}
        />
        <View
          pointerEvents="box-none"
          style={{
            flex: totalHeight !== undefined ? 1 : undefined,
            paddingTop: insets.top,
          }}
        >
          {children}
        </View>
      </View>
    );
  }

  return (
    <View
      pointerEvents="box-none"
      className="w-full"
      style={[
        floatingWrapperStyle ?? { position: "relative" },
        {
          paddingTop: insets.top + 4,
          paddingHorizontal: 16,
          paddingBottom: floating ? 16 : 6,
        },
        style,
      ]}
    >
      <LinearGradient
        pointerEvents="none"
        colors={overlayColors}
        locations={[...HEADER_LOCATIONS]}
        style={StyleSheet.absoluteFill}
      />
      <View
        pointerEvents="box-none"
        className="min-h-11 w-full flex-row items-center justify-between"
      >
        {/* LEFT */}
        <View
          pointerEvents="box-none"
          className="shrink-0 items-center justify-center"
          style={{ width: sideSize, height: sideSize }}
        >
          {leftAction ? (
            leftAction
          ) : (
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={leftLabel}
              hitSlop={8}
              onPress={showBack ? handleBack : handleProfile}
              style={({ pressed }) => [
                styles.floatingSurface,
                {
                  width: sideSize,
                  height: sideSize,
                  minWidth: sideSize,
                  minHeight: sideSize,
                  flexShrink: 0,
                  aspectRatio: 1,
                  borderRadius: sideSize / 2,
                  overflow: "hidden",
                },
                pressed && styles.pressed,
              ]}
            >
              {showBack && useNativeGlass ? (
                <GlassView
                  pointerEvents="none"
                  glassEffectStyle="regular"
                  tintColor={theme.secondary}
                  style={[StyleSheet.absoluteFill, { borderRadius: 9999 }]}
                />
              ) : showBack ? (
                <View
                  pointerEvents="none"
                  className="bg-secondary"
                  style={[StyleSheet.absoluteFill, { borderRadius: 9999 }]}
                />
              ) : null}
              {showBack ? (
                <NavigationChevron
                  toward="start"
                  size={22}
                  color={theme.foreground}
                />
              ) : (
                <Avatar
                  name={
                    isArabic
                      ? user?.full_name_ar || user?.full_name
                      : user?.full_name
                  }
                  imageUrl={user?.avatar_url}
                  size={42}
                />
              )}
            </Pressable>
          )}
        </View>

        {/* CENTER — PAGE TITLE */}
        <View pointerEvents="none" style={[styles.titleContainer]}>
          {showTitle && title && !largeTitle ? (
            <View className="max-w-full items-center justify-center">
              <Text
                numberOfLines={1}
                ellipsizeMode="tail"
                className="text-center font-semibold"
                style={[styles.pageTitle, { color: theme.foreground }]}
              >
                {title}
              </Text>
              {subtitle ? (
                <Text
                  numberOfLines={1}
                  ellipsizeMode="tail"
                  className="text-center"
                  style={[
                    styles.pageSubtitle,
                    { color: theme.mutedForeground },
                  ]}
                >
                  {subtitle}
                </Text>
              ) : null}
            </View>
          ) : null}
        </View>

        {/* RIGHT */}
        <View
          pointerEvents="box-none"
          className="shrink-0 items-center justify-center"
          style={{ width: sideSize, height: sideSize }}
        >
          {rightAction ? (
            rightAction
          ) : showCrown ? (
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={t("home_notifications")}
              hitSlop={8}
              onPress={handleCrown}
              style={({ pressed }) => [
                styles.floatingSurface,
                {
                  width: sideSize,
                  height: sideSize,
                  flexShrink: 0,
                  borderRadius: sideSize / 2,
                  backgroundColor: theme.cardElevated,
                  borderWidth: StyleSheet.hairlineWidth,
                  borderColor: theme.cardBorder,
                },
                pressed && styles.pressed,
              ]}
              className="items-center justify-center"
            >
              <AppNotification size={22} color={theme.foreground} />
              {(unreadCount ?? 0) > 0 && (
                <View
                  style={{
                    position: "absolute",
                    top: 10,
                    right: 10,
                    width: 8,
                    height: 8,
                    borderRadius: 4,
                    backgroundColor: theme.destructive,
                    borderWidth: 1.5,
                    borderColor: theme.cardElevated,
                  }}
                />
              )}
            </Pressable>
          ) : (
            <View
              className="shrink-0"
              style={{ width: sideSize, height: sideSize }}
            />
          )}
        </View>
      </View>

      {largeTitle && title ? (
        <View pointerEvents="none" className="mt-3 px-1">
          <Text
            style={[
              {
                color: theme.foreground,
                ...{ fontSize: 24, lineHeight: 30, fontWeight: "800" },
              },
            ]}
          >
            {title}
          </Text>
          {subtitle ? (
            <Text
              style={[
                {
                  color: theme.mutedForeground,
                  ...{ fontSize: 13, lineHeight: 18, fontWeight: "400" },
                  marginTop: 2,
                },
              ]}
            >
              {subtitle}
            </Text>
          ) : null}
        </View>
      ) : null}

      {children}
    </View>
  );
}

// ---------------------------------------------------------------------------
// Styles
// ---------------------------------------------------------------------------

const styles = StyleSheet.create({
  glassSurface: {
    borderRadius: 9999,
    borderWidth: 1,
  },
  floatingSurface: {
    alignItems: "center",
    justifyContent: "center",
  },
  titleContainer: {
    position: "absolute",
    left: 56,
    right: 56,
    alignItems: "center",
    justifyContent: "center",
  },
  pageTitle: {
    fontSize: 17,
    lineHeight: 24,
    fontWeight: "700",
    maxWidth: "100%",
  },
  pageSubtitle: {
    fontSize: 12,
    lineHeight: 16,
  },
  pressed: {
    transform: [{ scale: 0.96 }],
  },
});

export default Header;
