import React from "react";
import { Platform, Text as NativeText } from "react-native";
import { useI18n } from "@/lib/i18n";

type TextProps = React.ComponentProps<typeof NativeText>;

export const Text = React.forwardRef<
  React.ElementRef<typeof NativeText>,
  TextProps
>(({ className, style, ...props }, ref) => {
  const { isArabic } = useI18n();
  const logicalAlignment = className?.match(
    /(?:^|\s)text-(start|end)(?=\s|$)/,
  )?.[1];
  const nativeAlign =
    Platform.OS !== "web" && logicalAlignment
      ? {
          textAlign:
            (logicalAlignment === "start") === isArabic
              ? ("right" as const)
              : ("left" as const),
        }
      : undefined;
  const hasColorToken =
    typeof className === "string" &&
    /(?:^|\s)(?:[\w-]+:)*text-(?:foreground|overlay|background(?:-(?:element|selected))?|card(?:-foreground|-elevated|-border)?|popover(?:-foreground)?|primary(?:-foreground|-light|-dark)?|secondary(?:-foreground)?|muted(?:-foreground)?|accent(?:-foreground)?|destructive(?:-foreground)?|border|input|ring|chart-[1-5]|sidebar(?:-[\w-]+)?|brand-[\w-]+|success(?:-light)?|warning(?:-light)?|error(?:-light)?|info(?:-light)?|btn-shadow-[\w-]+|tab-bar-[\w-]+|white|black|transparent|current|[a-z]+-\d{2,3}|\[(?:color:|#|var\(--(?:color-)?)[^\]]+\])(?:\s|$)/.test(
      className,
    );
  const hasFontFamily =
    typeof className === "string" &&
    /(?:^|\s)(?:[\w-]+:)*font-(?:sans|mono|serif|\[[^\]]+\])(?:\s|$)/.test(
      className,
    );
  const defaultClasses = [
    hasFontFamily ? "" : "font-sans",
    hasColorToken ? "" : "text-foreground",
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <NativeText
      {...props}
      ref={ref}
      className={`${defaultClasses} ${nativeAlign ? className?.replace(/(?:^|\s)text-(start|end)(?=\s|$)/g, "") : (className ?? "")}`}
      style={[nativeAlign, isArabic ? { letterSpacing: 0 } : undefined, style]}
    />
  );
});

Text.displayName = "Text";
