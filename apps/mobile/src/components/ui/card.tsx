/**
 * @module @orbis/mobile/components/ui/card
 *
 * Native counterpart to the @orbis/ui Card root: a compact, bordered surface
 * with an optional tactile press affordance for interactive cards.
 */

import React from "react";
import { Pressable, View, type ViewProps } from "react-native";

type SpacingScale =
  | "none"
  | "half"
  | "one"
  | "two"
  | "three"
  | "four"
  | "five"
  | "six"
  | "eight"
  | "ten"
  | "twelve"
  | "sixteen";

const paddingClasses: Record<SpacingScale, string> = {
  none: "p-0",
  half: "p-half",
  one: "p-one",
  two: "p-two",
  three: "p-three",
  four: "p-four",
  five: "p-five",
  six: "p-six",
  eight: "p-eight",
  ten: "p-ten",
  twelve: "p-twelve",
  sixteen: "p-sixteen",
};

export interface CardProps extends ViewProps {
  variant?: "default" | "elevated" | "outline" | "flat" | "interactive";
  onPress?: () => void;
  padding?: SpacingScale;
  className?: string;
  children?: React.ReactNode;
}

export const Card = React.memo<CardProps>(
  ({
    variant = "default",
    onPress,
    padding = "four",
    className: customClassName,
    style,
    children,
    ...props
  }) => {
    const variantClasses: Record<NonNullable<CardProps["variant"]>, string> = {
      default: "overflow-hidden rounded-md border border-border bg-card",
      elevated:
        "overflow-hidden rounded-md border border-border bg-card shadow-sm",
      outline: "overflow-hidden rounded-md border border-border bg-transparent",
      flat: "bg-transparent",
      interactive:
        "overflow-hidden rounded-md border border-border bg-card active:opacity-85 active:scale-[0.99]",
    };
    const className = [
      paddingClasses[padding],
      variantClasses[variant],
      onPress && variant !== "interactive"
        ? "active:opacity-85 active:scale-[0.99]"
        : "",
      customClassName,
    ]
      .filter(Boolean)
      .join(" ");

    if (onPress) {
      return (
        <Pressable
          className={className}
          onPress={onPress}
          style={style}
          {...props}
        >
          {children}
        </Pressable>
      );
    }

    return (
      <View className={className} style={style} {...props}>
        {children}
      </View>
    );
  },
);

Card.displayName = "Card";
