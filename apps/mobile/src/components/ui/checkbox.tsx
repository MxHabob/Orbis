/**
 * @module @orbis/mobile/components/ui/checkbox
 *
 * Clean, accessible Checkbox aligned with @orbis/ui tokens and natural
 * CSS direction flow (RTL & LTR) with 44pt minimum touch target.
 */

import { Check } from "@orbis/icons/native";
import React from "react";
import { Pressable, View } from "react-native";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";

export interface CheckboxProps {
  value: boolean;
  onValueChange?: (value: boolean) => void;
  label?: string;
  disabled?: boolean;
  accessibilityLabel?: string;
}

export function Checkbox({
  value,
  onValueChange,
  label,
  disabled = false,
  accessibilityLabel,
}: CheckboxProps) {
  const theme = useTheme();

  const box = (
    <View
      className={`h-5 w-5 shrink-0 items-center justify-center rounded-sm border ${
        value ? "border-primary bg-primary" : "border-input bg-background"
      }`}
    >
      {value ? (
        <Check size={13} color={theme.primaryForeground} strokeWidth={2.6} />
      ) : null}
    </View>
  );

  return (
    <Pressable
      accessibilityRole="checkbox"
      accessibilityState={{ checked: value, disabled }}
      accessibilityLabel={accessibilityLabel ?? label}
      disabled={disabled}
      onPress={() => onValueChange?.(!value)}
      hitSlop={12}
      className={`flex-row items-center gap-2.5 ${
        label ? "min-h-11" : ""
      } ${!disabled ? "active:opacity-75" : ""}`}
      style={disabled ? { opacity: 0.45 } : undefined}
    >
      {box}
      {label ? (
        <Text className="flex-1 text-start text-sm font-medium text-foreground">
          {label}
        </Text>
      ) : null}
    </Pressable>
  );
}
