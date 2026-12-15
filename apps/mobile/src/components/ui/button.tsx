/**
 * @module @orbis/mobile/components/ui/button
 *
 * S.C.R.A.P.S. tactile button variants styled with the shared global tokens.
 */

import React from "react";
import { Pressable, type TextStyle, View, type ViewStyle } from "react-native";
import { useTheme } from "@/hooks/use-theme";
import { LoadingIndicator } from "./loading-indicator";
import { Text } from "@/components/ui/text";

export type ButtonVariant =
  | "default"
  | "primary"
  | "secondary"
  | "outline"
  | "destructive"
  | "danger"
  | "lime"
  | "ghost"
  | "link";

export type ButtonSize =
  | "xs"
  | "sm"
  | "default"
  | "md"
  | "lg"
  | "icon"
  | "icon-xs"
  | "icon-sm"
  | "icon-lg";

export interface ButtonProps {
  title?: string;
  onPress: () => void;
  variant?: ButtonVariant;
  size?: ButtonSize;
  loading?: boolean;
  disabled?: boolean;
  icon?: React.ReactNode;
  iconPosition?: "left" | "right";
  style?: ViewStyle;
  textStyle?: TextStyle;
  fullWidth?: boolean;
  className?: string;
  accessibilityLabel?: string;
  children?: React.ReactNode;
}

const variantClasses: Record<
  Exclude<ButtonVariant, "primary" | "danger">,
  { container: string; text: string }
> = {
  default: {
    container: "border border-primary bg-primary",
    text: "font-semibold text-primary-foreground",
  },
  secondary: {
    container: "border border-border bg-secondary",
    text: "font-semibold text-secondary-foreground",
  },
  outline: {
    container: "border border-border bg-card",
    text: "font-semibold text-foreground",
  },
  destructive: {
    container: "border border-destructive bg-destructive",
    text: "font-bold text-destructive-foreground",
  },
  lime: {
    container: "border border-brand-lime bg-brand-lime",
    text: "font-bold text-brand-lime-foreground",
  },
  ghost: {
    container: "border-0 bg-transparent",
    text: "font-medium text-foreground",
  },
  link: {
    container: "border-0 bg-transparent px-0",
    text: "font-semibold text-primary underline",
  },
};

const sizeClasses: Record<
  ButtonSize,
  {
    container: string;
    contentGap: string;
    text: string;
    iconOnly: boolean;
    hitSlop: number;
  }
> = {
  xs: {
    container: "h-8 gap-1 rounded-sm px-2.5",
    contentGap: "gap-1",
    text: "text-xs",
    iconOnly: false,
    hitSlop: 6,
  },
  sm: {
    container: "h-9 gap-1.5 rounded-sm px-3",
    contentGap: "gap-1.5",
    text: "text-[13px]",
    iconOnly: false,
    hitSlop: 4,
  },
  default: {
    container: "h-11 gap-1.5 rounded-md px-four",
    contentGap: "gap-1.5",
    text: "text-[15px]",
    iconOnly: false,
    hitSlop: 0,
  },
  md: {
    container: "h-11 gap-1.5 rounded-md px-four",
    contentGap: "gap-1.5",
    text: "text-[15px]",
    iconOnly: false,
    hitSlop: 0,
  },
  lg: {
    container: "h-12 gap-2 rounded-md px-five",
    contentGap: "gap-2",
    text: "text-base",
    iconOnly: false,
    hitSlop: 0,
  },
  icon: {
    container: "h-10 w-10 rounded-md",
    contentGap: "gap-0",
    text: "text-sm",
    iconOnly: true,
    hitSlop: 2,
  },
  "icon-xs": {
    container: "h-8 w-8 rounded-sm",
    contentGap: "gap-0",
    text: "text-xs",
    iconOnly: true,
    hitSlop: 6,
  },
  "icon-sm": {
    container: "h-9 w-9 rounded-sm",
    contentGap: "gap-0",
    text: "text-[13px]",
    iconOnly: true,
    hitSlop: 4,
  },
  "icon-lg": {
    container: "h-[46px] w-[46px] rounded-md",
    contentGap: "gap-0",
    text: "text-[15px]",
    iconOnly: true,
    hitSlop: 0,
  },
};

export const Button = React.memo<ButtonProps>(
  ({
    title,
    onPress,
    variant = "default",
    size = "default",
    loading = false,
    disabled = false,
    icon,
    iconPosition = "left",
    style,
    textStyle,
    fullWidth = false,
    className,
    accessibilityLabel,
    children,
  }) => {
    const theme = useTheme();
    const normalizedVariant =
      variant === "primary"
        ? "default"
        : variant === "danger"
          ? "destructive"
          : variant;
    const variantStyle = variantClasses[normalizedVariant];
    const sizeStyle = sizeClasses[size];
    const isDisabled = disabled || loading;
    const indicatorColor =
      normalizedVariant === "secondary"
        ? theme.secondaryForeground
        : normalizedVariant === "outline" || normalizedVariant === "ghost"
          ? theme.foreground
          : normalizedVariant === "destructive"
            ? theme.destructiveForeground
            : normalizedVariant === "lime"
              ? theme.brandLimeForeground
              : normalizedVariant === "link"
                ? theme.primary
                : theme.primaryForeground;

    // Ensure 44pt minimum touch target for small button sizes
    const hitSlop = sizeStyle.hitSlop;

    return (
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={accessibilityLabel ?? title}
        accessibilityState={{ disabled: isDisabled, busy: loading }}
        onPress={isDisabled ? undefined : onPress}
        disabled={isDisabled}
        hitSlop={hitSlop}
        className={`flex-row items-center justify-center ${sizeStyle.container} ${variantStyle.container} ${fullWidth ? "w-full" : ""} ${className ?? ""}`}
        style={({ pressed }) => [
          {
            opacity: isDisabled ? 0.45 : pressed ? 0.8 : 1,
            transform: [{ scale: !isDisabled && pressed ? 0.985 : 1 }],
          },
          style,
        ]}
      >
        {loading ? (
          <LoadingIndicator
            size="sm"
            color={indicatorColor}
            containerColor="transparent"
          />
        ) : children !== undefined ? (
          typeof children === "string" || typeof children === "number" ? (
            <Text
              className={`text-center ${sizeStyle.text} ${variantStyle.text}`}
              style={textStyle}
            >
              {children}
            </Text>
          ) : (
            children
          )
        ) : (
          <View
            className={`flex-row items-center justify-center ${sizeStyle.contentGap}`}
          >
            {icon && iconPosition === "left" && (
              <View className="items-center justify-center">{icon}</View>
            )}
            {title && (
              <Text
                className={`text-center ${sizeStyle.text} ${variantStyle.text}`}
                style={textStyle}
              >
                {title}
              </Text>
            )}
            {icon && iconPosition === "right" && (
              <View className="items-center justify-center">{icon}</View>
            )}
          </View>
        )}
      </Pressable>
    );
  },
);

Button.displayName = "Button";
