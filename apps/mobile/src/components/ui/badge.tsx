/**
 * @module @orbis/mobile/components/ui/badge
 *
 * S.C.R.A.P.S. Badge component for Orbis Mobile.
 * Synchronized with @orbis/ui badge variants, rounded-md shape, and design tokens.
 */

import React from "react";
import { View, type ViewStyle, type TextStyle } from "react-native";
import { Text } from "@/components/ui/text";

export type BadgeVariant =
  | "default"
  | "primary"
  | "secondary"
  | "outline"
  | "ghost"
  | "destructive"
  | "error"
  | "failure"
  | "warning"
  | "success"
  | "info"
  | "lime"
  | "brand"
  | "pink"
  | "purple"
  | "neutral";

export interface BadgeProps {
  label?: string;
  variant?: BadgeVariant;
  size?: "sm" | "md";
  icon?: React.ReactNode;
  style?: ViewStyle;
  textStyle?: TextStyle;
  className?: string;
  children?: React.ReactNode;
}

const badgeVariantClasses: Record<
  BadgeVariant,
  { container: string; text: string }
> = {
  default: {
    container: "border-primary/20 bg-primary/10",
    text: "text-primary",
  },
  primary: {
    container: "border-primary/20 bg-primary/10",
    text: "text-primary",
  },
  secondary: {
    container: "border-border/60 bg-secondary",
    text: "text-secondary-foreground",
  },
  outline: {
    container: "border-border bg-background",
    text: "text-foreground",
  },
  ghost: {
    container: "border-transparent bg-transparent",
    text: "text-muted-foreground",
  },
  destructive: {
    container: "border-destructive/20 bg-destructive/10",
    text: "text-destructive",
  },
  error: {
    container: "border-destructive/20 bg-destructive/10",
    text: "text-destructive",
  },
  failure: {
    container: "border-destructive/20 bg-destructive/10",
    text: "text-destructive",
  },
  warning: {
    container: "border-warning/30 bg-warning-light",
    text: "text-warning",
  },
  success: {
    container: "border-success/30 bg-success-light",
    text: "text-success",
  },
  info: {
    container: "border-info/25 bg-info-light",
    text: "text-info",
  },
  lime: {
    container: "border-brand-lime/25 bg-brand-lime/15",
    text: "text-brand-lime-dark dark:text-brand-lime",
  },
  brand: {
    container: "border-primary/20 bg-primary/10",
    text: "text-primary",
  },
  pink: {
    container: "border-brand-pink/20 bg-brand-pink/10",
    text: "text-brand-pink",
  },
  purple: {
    container: "border-primary/20 bg-primary/10",
    text: "text-primary",
  },
  neutral: {
    container: "border-border/60 bg-secondary",
    text: "text-secondary-foreground",
  },
};

export const Badge = React.memo<BadgeProps>(
  ({
    label,
    variant = "default",
    size = "md",
    icon,
    style,
    textStyle,
    className,
    children,
  }) => {
    const isSm = size === "sm";
    const variantClasses = badgeVariantClasses[variant];

    return (
      <View
        className={`flex-row items-center self-start gap-1 rounded-md border ${isSm ? "px-two py-half" : "px-2.5 py-one"} ${variantClasses.container} ${className ?? ""}`}
        style={style}
      >
        {icon && <View className="mr-0.5">{icon}</View>}
        {children !== undefined ? (
          typeof children === "string" || typeof children === "number" ? (
            <Text
              className={`text-center text-xs leading-4 font-semibold ${variantClasses.text}`}
              style={textStyle}
            >
              {children}
            </Text>
          ) : (
            children
          )
        ) : label ? (
          <Text
            className={`text-center ${isSm ? "text-xs leading-4 font-medium" : "text-xs leading-4 font-semibold"} ${variantClasses.text}`}
            style={textStyle}
          >
            {label}
          </Text>
        ) : null}
      </View>
    );
  },
);

Badge.displayName = "Badge";
