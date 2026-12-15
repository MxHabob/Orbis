/**
 * @module @orbis/mobile/components/skeleton
 *
 * Desktop-matched loading skeletons with a 2.5s linear horizontal shimmer sweep
 * (`from-transparent via-primary/10 to-transparent`) and layout-matched presets
 * so loaded data renders into the exact same geometry without layout jumps.
 */

import { LinearGradient } from "expo-linear-gradient";
import React, { useCallback, useEffect, useMemo, useState } from "react";
import { type LayoutChangeEvent, View, type ViewStyle } from "react-native";
import Animated, {
  cancelAnimation,
  Easing,
  useAnimatedStyle,
  useReducedMotion,
  useSharedValue,
  withRepeat,
  withTiming,
} from "react-native-reanimated";
import { useTheme } from "@/hooks/use-theme";

function resolveTintColor(color: string, alpha: number): string {
  const rgbMatch = color.match(/^rgb\(\s*(\d+)\s+(\d+)\s+(\d+)\s*\)$/i);
  if (rgbMatch) {
    return `rgba(${rgbMatch[1]}, ${rgbMatch[2]}, ${rgbMatch[3]}, ${alpha})`;
  }
  const clean = color.startsWith("#") ? color.slice(1) : color;
  if (clean.length === 6) {
    const r = Number.parseInt(clean.slice(0, 2), 16);
    const g = Number.parseInt(clean.slice(2, 4), 16);
    const b = Number.parseInt(clean.slice(4, 6), 16);
    if (!Number.isNaN(r) && !Number.isNaN(g) && !Number.isNaN(b)) {
      return `rgba(${r}, ${g}, ${b}, ${alpha})`;
    }
  }
  return `rgba(128, 128, 128, ${alpha})`;
}

export interface SkeletonProps {
  width?: number | `${number}%` | "auto";
  height?: number;
  borderRadius?: number;
  style?: ViewStyle;
  className?: string;
  children?: React.ReactNode;
}

export function Skeleton({
  width = "100%",
  height = 20,
  borderRadius = 4,
  style,
  className,
  children,
}: SkeletonProps) {
  const theme = useTheme();
  const reduceMotion = useReducedMotion();
  const [measuredWidth, setMeasuredWidth] = useState(
    typeof width === "number" ? width : 220,
  );
  const progress = useSharedValue(0);

  const handleLayout = useCallback(
    (event: LayoutChangeEvent) => {
      const nextWidth = event.nativeEvent.layout.width;
      if (nextWidth > 0 && Math.abs(nextWidth - measuredWidth) > 2) {
        setMeasuredWidth(nextWidth);
      }
    },
    [measuredWidth],
  );

  useEffect(() => {
    cancelAnimation(progress);
    if (reduceMotion) {
      progress.value = 0.5;
      return;
    }
    progress.value = 0;
    progress.value = withRepeat(
      withTiming(1, { duration: 2500, easing: Easing.linear }),
      -1,
      false,
    );
    return () => cancelAnimation(progress);
  }, [progress, reduceMotion]);

  const shimmerColors = useMemo<[string, string, string]>(
    () => ["transparent", resolveTintColor(theme.primary, 0.12), "transparent"],
    [theme.primary],
  );

  const sweepStyle = useAnimatedStyle(() => {
    const travel = Math.max(measuredWidth, 120);
    return {
      transform: [
        {
          translateX: -travel + progress.value * (travel * 2),
        },
      ],
    };
  }, [measuredWidth]);

  return (
    <View
      onLayout={handleLayout}
      className={`overflow-hidden bg-muted/60 ${className ?? ""}`}
      style={[{ width, height, borderRadius }, style]}
    >
      {!reduceMotion ? (
        <Animated.View
          pointerEvents="none"
          style={[
            {
              position: "absolute",
              top: 0,
              bottom: 0,
              left: 0,
              width: "100%",
            },
            sweepStyle,
          ]}
        >
          <LinearGradient
            colors={shimmerColors}
            start={{ x: 0, y: 0.5 }}
            end={{ x: 1, y: 0.5 }}
            style={{ flex: 1 }}
          />
        </Animated.View>
      ) : null}
      {children}
    </View>
  );
}

export function SkeletonBubble({ size = 100 }: { size?: number }) {
  return (
    <View className="items-center gap-two">
      <Skeleton width={size} height={size} borderRadius={size / 2} />
      <Skeleton width={size * 0.75} height={18} borderRadius={4} />
    </View>
  );
}

export function SkeletonFeedCard({ size = 74 }: { size?: number }) {
  return (
    <View className="items-center gap-[6px]">
      <Skeleton width={size} height={size} borderRadius={8} />
      <Skeleton width={size * 0.8} height={12} borderRadius={4} />
    </View>
  );
}

export function SkeletonCard() {
  return (
    <View className="mb-three rounded-md border border-border bg-card p-four">
      <View className="flex-row items-center">
        <Skeleton width={44} height={44} borderRadius={22} />
        <View className="ms-three flex-1">
          <Skeleton width="60%" height={16} borderRadius={4} />
          <Skeleton
            width="40%"
            height={12}
            borderRadius={4}
            style={{ marginTop: 6 }}
          />
        </View>
      </View>
      <Skeleton
        width="90%"
        height={14}
        borderRadius={4}
        style={{ marginTop: 14 }}
      />
      <Skeleton
        width="75%"
        height={14}
        borderRadius={4}
        style={{ marginTop: 8 }}
      />
    </View>
  );
}

export function SkeletonList({ rows = 5 }: { rows?: number }) {
  return (
    <View className="overflow-hidden rounded-md border border-border bg-card">
      {Array.from({ length: rows }).map((_, index) => (
        <View
          key={index}
          className={`flex-row items-center gap-3 px-four py-3 ${
            index < rows - 1 ? "border-b border-border/60" : ""
          }`}
        >
          <Skeleton width={36} height={36} borderRadius={18} />
          <View className="flex-1 gap-1.5">
            <Skeleton width="62%" height={14} borderRadius={4} />
            <Skeleton width="38%" height={11} borderRadius={4} />
          </View>
        </View>
      ))}
    </View>
  );
}

export function SkeletonSchedule({ rows = 4 }: { rows?: number }) {
  return (
    <View className="gap-four">
      <View className="flex-row items-center justify-between gap-2 px-one">
        {Array.from({ length: 5 }).map((_, index) => (
          <Skeleton key={index} width={48} height={24} borderRadius={4} />
        ))}
      </View>
      <View className="gap-2.5">
        {Array.from({ length: rows }).map((_, index) => (
          <Skeleton key={index} width="100%" height={60} borderRadius={6} />
        ))}
      </View>
    </View>
  );
}

export function SkeletonStatsCard() {
  return (
    <View className="gap-four rounded-md border border-border bg-card p-four">
      <View className="flex-row items-center gap-five">
        <Skeleton width={88} height={88} borderRadius={44} />
        <View className="flex-1 gap-2.5">
          <Skeleton width="70%" height={13} borderRadius={4} />
          <Skeleton width="55%" height={13} borderRadius={4} />
          <Skeleton width="60%" height={13} borderRadius={4} />
        </View>
      </View>
      <View className="flex-row gap-two">
        {Array.from({ length: 3 }).map((_, index) => (
          <Skeleton
            key={index}
            width="31%"
            height={52}
            borderRadius={6}
            style={{ flex: 1 }}
          />
        ))}
      </View>
    </View>
  );
}

/**
 * Matches Instagram-style Notifications rows (44x44 circle + 2 text lines + trailing archive)
 */
export function SkeletonNotificationsList({ rows = 6 }: { rows?: number }) {
  return (
    <View className="w-full gap-1">
      {Array.from({ length: rows }).map((_, index) => (
        <View
          key={index}
          className="min-h-[64px] flex-row items-center gap-3 px-four py-2.5"
        >
          <Skeleton width={44} height={44} borderRadius={22} />
          <View className="flex-1 gap-1.5">
            <Skeleton width="78%" height={13} borderRadius={4} />
            <Skeleton width="48%" height={11} borderRadius={4} />
          </View>
          <Skeleton width={28} height={28} borderRadius={14} />
        </View>
      ))}
    </View>
  );
}

/**
 * Matches Class Attendance screen geometry
 */
export function SkeletonAttendanceScreen({ rows = 5 }: { rows?: number }) {
  return (
    <View className="gap-3">
      <View className="h-11 flex-row items-center justify-between rounded-md border border-border bg-card px-3">
        <Skeleton width={28} height={28} borderRadius={4} />
        <Skeleton width="45%" height={15} borderRadius={4} />
        <Skeleton width={28} height={28} borderRadius={4} />
      </View>

      <View className="min-h-[48px] flex-row items-center justify-between rounded-md border border-border bg-card px-3.5 py-2">
        <View className="flex-row items-center gap-2">
          <Skeleton width={110} height={14} borderRadius={4} />
          <Skeleton width={76} height={12} borderRadius={4} />
        </View>
        <Skeleton width={32} height={32} borderRadius={6} />
      </View>

      {Array.from({ length: rows }).map((_, index) => (
        <View
          key={index}
          className="gap-2.5 rounded-md border border-border bg-card p-3"
        >
          <View className="flex-row items-center justify-between gap-2">
            <Skeleton width="52%" height={14} borderRadius={4} />
            <Skeleton width={68} height={12} borderRadius={4} />
          </View>
          <View className="flex-row gap-1.5">
            {Array.from({ length: 4 }).map((__, btnIdx) => (
              <Skeleton
                key={btnIdx}
                height={40}
                borderRadius={6}
                style={{ flex: 1 }}
              />
            ))}
          </View>
        </View>
      ))}
    </View>
  );
}

/**
 * Matches Class Grades screen geometry
 */
export function SkeletonGradesScreen({ rows = 6 }: { rows?: number }) {
  return (
    <View className="gap-3">
      <View className="flex-row gap-2">
        <Skeleton width={88} height={34} borderRadius={999} />
        <Skeleton width={104} height={34} borderRadius={999} />
        <Skeleton width={92} height={34} borderRadius={999} />
      </View>

      <Skeleton width="100%" height={44} borderRadius={6} />

      {Array.from({ length: rows }).map((_, index) => (
        <View
          key={index}
          className="flex-row items-center justify-between gap-2.5 rounded-md border border-border bg-card px-3 py-2.5"
        >
          <View className="flex-1 flex-row items-center gap-2.5">
            <Skeleton width={28} height={28} borderRadius={4} />
            <View className="flex-1 gap-1.5">
              <Skeleton width="65%" height={14} borderRadius={4} />
              <Skeleton width="40%" height={11} borderRadius={4} />
            </View>
          </View>
          <View className="flex-row items-center gap-1">
            <Skeleton width={32} height={40} borderRadius={4} />
            <Skeleton width={32} height={40} borderRadius={4} />
            <Skeleton width={32} height={40} borderRadius={4} />
          </View>
          <Skeleton width={72} height={40} borderRadius={4} />
        </View>
      ))}
    </View>
  );
}

/**
 * Matches Class Overview screen geometry
 */
export function SkeletonClassOverview({ rows = 6 }: { rows?: number }) {
  return (
    <View className="gap-4">
      <View className="flex-row items-center gap-3.5 pt-1">
        <Skeleton width={56} height={56} borderRadius={6} />
        <View className="flex-1 gap-2">
          <Skeleton width="55%" height={20} borderRadius={4} />
          <Skeleton width="38%" height={13} borderRadius={4} />
        </View>
      </View>

      <View className="flex-row gap-2">
        <Skeleton height={40} borderRadius={6} style={{ flex: 1 }} />
        <Skeleton height={40} borderRadius={6} style={{ flex: 1 }} />
      </View>

      <Skeleton width="100%" height={44} borderRadius={6} />

      <SkeletonList rows={rows} />
    </View>
  );
}
