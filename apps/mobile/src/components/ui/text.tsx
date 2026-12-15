/**
 * @module @orbis/mobile/components/ui/text
 *
 * Global Typography System for Orbis Mobile:
 * - Uses Desktop's exact font pairing: `IBM Plex Sans Arabic` (sans) and `JetBrains Mono` (mono)
 * - Resolves exact weight-specific font faces on Android & iOS to prevent fake-bold synthesis
 * - Enforces iOS HIG / Material Design 3 readable body baseline (15sp) and accessible scaling
 */

import React from "react";
import { Text as NativeText } from "react-native";

export type TextVariant =
  | "default"
  | "heading"
  | "subheading"
  | "body"
  | "caption"
  | "label";

const variantClasses: Record<TextVariant, string> = {
  default: "",
  heading: "text-[22px] leading-[29px] font-bold tracking-tight",
  subheading: "text-[17px] leading-[24px] font-semibold",
  body: "text-[15px] leading-[22px]",
  label: "text-[14px] leading-[20px] font-medium",
  caption: "text-xs leading-[18px] text-muted-foreground",
};

type FontWeightKey = "400" | "500" | "600" | "700";

const SANS_FONTS: Record<FontWeightKey, string> = {
  "400": "IBMPlexSansArabic_400Regular",
  "500": "IBMPlexSansArabic_500Medium",
  "600": "IBMPlexSansArabic_600SemiBold",
  "700": "IBMPlexSansArabic_700Bold",
};

const MONO_FONTS: Record<FontWeightKey, string> = {
  "400": "JetBrainsMono_400Regular",
  "500": "JetBrainsMono_500Medium",
  "600": "JetBrainsMono_600SemiBold",
  "700": "JetBrainsMono_700Bold",
};

function resolveWeightKey(classes: string): FontWeightKey {
  if (/\bfont-(?:bold|extrabold|black)\b/.test(classes)) return "700";
  if (/\bfont-semibold\b/.test(classes)) return "600";
  if (/\bfont-medium\b/.test(classes)) return "500";
  return "400";
}

type TextProps = React.ComponentProps<typeof NativeText> & {
  variant?: TextVariant;
};

export const Text = React.forwardRef<
  React.ElementRef<typeof NativeText>,
  TextProps
>(
  (
    {
      variant = "default",
      className,
      style,
      maxFontSizeMultiplier = 1.4,
      ...props
    },
    ref,
  ) => {
    const variantClass = variantClasses[variant];
    const combinedInput = `${variantClass} ${className ?? ""}`.trim();
    const hasColorToken =
      combinedInput.length > 0 &&
      /(?:^|\s)(?:[\w-]+:)*text-(?:foreground|overlay|background(?:-(?:element|selected))?|card(?:-foreground|-elevated|-border)?|popover(?:-foreground)?|primary(?:-foreground|-light|-dark)?|secondary(?:-foreground)?|muted(?:-foreground)?|accent(?:-foreground)?|destructive(?:-foreground)?|border|input|ring|chart-[1-5]|sidebar(?:-[\w-]+)?|brand-[\w-]+|success(?:-light)?|warning(?:-light)?|error(?:-light)?|info(?:-light)?|btn-shadow-[\w-]+|tab-bar-[\w-]+|white|black|transparent|current|[a-z]+-\d{2,3}|\[(?:color:|#|var\(--(?:color-)?)[^\]]+\])(?:\s|$)/.test(
        combinedInput,
      );
    const hasSizeToken =
      combinedInput.length > 0 &&
      /(?:^|\s)(?:[\w-]+:)*text-(?:xs|sm|base|lg|xl|2xl|3xl|4xl|\[\d+(?:px|sp|rem)?\])(?:\s|$)/.test(
        combinedInput,
      );
    const isMono = /(?:^|\s)(?:[\w-]+:)*font-mono(?:\s|$)/.test(combinedInput);
    const weightKey = resolveWeightKey(combinedInput);
    const resolvedFontFamily = isMono
      ? MONO_FONTS[weightKey]
      : SANS_FONTS[weightKey];

    const defaultClasses = [
      isMono ? "font-mono" : "font-sans",
      hasSizeToken ? "" : "text-[15px] leading-[22px]",
      hasColorToken ? "" : "text-foreground",
    ]
      .filter(Boolean)
      .join(" ");

    return (
      <NativeText
        {...props}
        ref={ref}
        maxFontSizeMultiplier={maxFontSizeMultiplier}
        className={`${defaultClasses} ${combinedInput}`.trim()}
        style={[{ fontFamily: resolvedFontFamily }, style]}
      />
    );
  },
);

Text.displayName = "Text";
