/**
 * @module @orbis/mobile/components/ui/switch
 *
 * Calm, RTL-safe Switch aligned with the mobile design system.
 */

import React, { useEffect } from "react";
import { Pressable } from "react-native";
import Animated, {
  Easing,
  useAnimatedStyle,
  useReducedMotion,
  useSharedValue,
  withTiming,
} from "react-native-reanimated";
import { useI18n } from "@/lib/i18n";

export interface SwitchProps {
  value: boolean;
  onValueChange?: (value: boolean) => void;
  disabled?: boolean;
  accessibilityLabel?: string;
}

export function Switch({
  value,
  onValueChange,
  disabled = false,
  accessibilityLabel,
}: SwitchProps) {
  const { isArabic } = useI18n();
  const reduceMotion = useReducedMotion();
  const progress = useSharedValue(value ? 1 : 0);

  useEffect(() => {
    progress.set(
      withTiming(value ? 1 : 0, {
        duration: reduceMotion ? 0 : 140,
        easing: Easing.out(Easing.cubic),
      }),
    );
  }, [progress, reduceMotion, value]);

  const thumbStyle = useAnimatedStyle(() => ({
    transform: [{ translateX: progress.value * (isArabic ? -20 : 20) }],
  }));

  return (
    <Pressable
      accessibilityRole="switch"
      accessibilityState={{ checked: value, disabled }}
      accessibilityLabel={accessibilityLabel}
      disabled={disabled}
      onPress={() => onValueChange?.(!value)}
      hitSlop={{ top: 8, bottom: 8, left: 4, right: 4 }}
      className={`h-7 w-12 justify-center rounded-full p-0.5 ${
        value ? "bg-primary" : "border border-border bg-muted"
      } ${disabled ? "opacity-45" : "active:opacity-85"}`}
    >
      <Animated.View
        className="h-6 w-6 rounded-full bg-background shadow-sm"
        style={thumbStyle}
      />
    </Pressable>
  );
}
