/**
 * @module @orbis/mobile/components/ui/animated-greeting
 *
 * Reusable ChatGPT-style cycling typewriter text component for Orbis Mobile.
 * Each phrase displays in its own calm, solid color (no continuous color shifting)
 * and respects system Reduce Motion preferences.
 */

import React, { useEffect, useMemo, useState } from "react";
import { View } from "react-native";
import Animated, { FadeIn, useReducedMotion } from "react-native-reanimated";
import { useTheme } from "@/hooks/use-theme";

export interface AnimatedBrandTextProps {
  text: string | readonly string[];
  colors?: readonly string[];
  className?: string;
  numberOfLines?: number;
  intervalMs?: number;
  accessibilityRole?: "header" | "text";
}

export function AnimatedBrandText({
  text,
  colors,
  className = "text-center text-3xl font-bold tracking-tight",
  numberOfLines = 2,
  intervalMs = 2600,
  accessibilityRole = "header",
}: AnimatedBrandTextProps) {
  const theme = useTheme();
  const reduceMotion = useReducedMotion();

  const items = useMemo(
    () => (Array.isArray(text) ? text : [text]).filter(Boolean),
    [text],
  );
  const itemsKey = items.join("\u0000");

  const palette = useMemo(
    () =>
      colors && colors.length > 0
        ? colors
        : [theme.foreground, theme.primary, theme.brandIndigo],
    [colors, theme.brandIndigo, theme.foreground, theme.primary],
  );

  const [prevKey, setPrevKey] = useState(itemsKey);
  const [activeIndex, setActiveIndex] = useState(0);
  const [charCount, setCharCount] = useState<number>(() =>
    reduceMotion ? (items[0]?.length ?? 0) : 0,
  );

  if (prevKey !== itemsKey) {
    setPrevKey(itemsKey);
    setActiveIndex(0);
    setCharCount(reduceMotion ? (items[0]?.length ?? 0) : 0);
  }

  const currentText = items[activeIndex % Math.max(1, items.length)] ?? "";
  const currentColor =
    palette[activeIndex % palette.length] ?? theme.foreground;

  // Fast, crisp character reveal
  useEffect(() => {
    if (reduceMotion || charCount >= currentText.length) return;
    const timer = setTimeout(() => {
      setCharCount((c) => c + 1);
    }, 22);
    return () => clearTimeout(timer);
  }, [charCount, currentText.length, reduceMotion]);

  // Cycle to next text smoothly after pause
  useEffect(() => {
    if (reduceMotion || items.length <= 1 || charCount < currentText.length) {
      return;
    }
    const timer = setTimeout(() => {
      setActiveIndex((idx) => (idx + 1) % items.length);
      setCharCount(0);
    }, intervalMs);
    return () => clearTimeout(timer);
  }, [charCount, currentText.length, intervalMs, items.length, reduceMotion]);

  const displayed = reduceMotion
    ? currentText
    : currentText.slice(0, charCount);
  const showDot = !reduceMotion && charCount < currentText.length;

  // Compute a stable font size from the full phrase length so neither typing
  // nor long institution names cause layout jumps or clipping.
  const adaptiveTextStyle = useMemo(() => {
    const len = currentText.length;
    if (len > 42) return { fontSize: 19, lineHeight: 26 };
    if (len > 26) return { fontSize: 22, lineHeight: 30 };
    return { fontSize: 28, lineHeight: 36 };
  }, [currentText.length]);

  return (
    <View className="h-[76px] w-full items-center justify-center overflow-hidden px-1">
      <Animated.Text
        key={activeIndex}
        entering={reduceMotion ? undefined : FadeIn.duration(180)}
        accessibilityRole={accessibilityRole}
        numberOfLines={numberOfLines}
        ellipsizeMode="tail"
        adjustsFontSizeToFit
        minimumFontScale={0.72}
        className={`w-full ${className}`}
        style={[{ color: currentColor }, adaptiveTextStyle]}
      >
        {displayed}
        {showDot ? " ●" : ""}
      </Animated.Text>
    </View>
  );
}

export interface AnimatedTypewriterTextProps {
  phrases: readonly string[];
  className?: string;
}

export function AnimatedTypewriterText({
  phrases,
  className = "text-center text-base font-semibold",
}: AnimatedTypewriterTextProps) {
  return <AnimatedBrandText text={phrases} className={className} />;
}
