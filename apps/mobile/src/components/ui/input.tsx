/**
 * @module @orbis/mobile/components/ui/input
 *
 * S.C.R.A.P.S. Sunken Input Component for Orbis Mobile.
 * 100% synchronized with @orbis/ui (packages/ui/src/components/ui/input/input.svelte & globals.css).
 *
 * Features:
 * - Sunken recessed surface styling with theme borders
 * - Focus ring state matching desktop `--ring`
 * - Clear icon slots and secure entry eye toggle
 * - Clean RTL / LTR layout and transparent native input surface
 */

import React, { useState } from "react";
import {
  View,
  TextInput,
  type TextInputProps,
  Pressable,
  type ViewStyle,
} from "react-native";
import { Eye, EyeSlash } from "@orbis/icons/native";
import { useTheme } from "@/hooks/use-theme";
import { useColorScheme } from "@/hooks/use-color-scheme";
import { useI18n } from "@/lib/i18n";
import { Text } from "@/components/ui/text";

export interface InputProps extends TextInputProps {
  label?: string;
  error?: string | null;
  hint?: string;
  icon?: React.ReactNode;
  containerStyle?: ViewStyle;
  inputDirection?: "ltr" | "rtl";
}

export const Input = React.memo<InputProps>(
  ({
    label,
    error,
    hint,
    icon,
    secureTextEntry,
    containerStyle,
    inputDirection,
    style,
    ...props
  }) => {
    const theme = useTheme();
    const { isArabic, t } = useI18n();
    const colorScheme = useColorScheme();
    const isDark = colorScheme === "dark";

    const [isFocused, setIsFocused] = useState(false);
    const [showPassword, setShowPassword] = useState(false);

    const isPassword = !!secureTextEntry;
    const isActualSecure = isPassword && !showPassword;
    const isStructured =
      isPassword ||
      props.keyboardType === "email-address" ||
      props.keyboardType === "url" ||
      props.keyboardType === "phone-pad" ||
      props.keyboardType === "numeric" ||
      props.keyboardType === "number-pad" ||
      props.keyboardType === "decimal-pad";
    const hasValue = Boolean(props.value && String(props.value).length > 0);
    const writingDirection =
      hasValue && (inputDirection || isStructured)
        ? (inputDirection ?? "ltr")
        : isArabic
          ? "rtl"
          : "ltr";
    const resolvedTextAlign =
      hasValue && inputDirection
        ? inputDirection === "rtl"
          ? "right"
          : "left"
        : isArabic
          ? "right"
          : "left";

    return (
      <View className="w-full gap-1" style={containerStyle}>
        {label && (
          <Text className="mb-0.5 text-start text-sm leading-5 font-semibold text-foreground">
            {label}
          </Text>
        )}

        {/* Sunken Recessed Input Container */}
        <View
          className={`min-h-12 flex-row items-center rounded-md border px-3.5 ${error ? "border-error" : isFocused ? "border-primary" : "border-border"} ${isDark ? "bg-background-element" : "bg-background"}`}
          style={[
            {
              shadowColor: isFocused ? theme.primary : "#000000",
              shadowOffset: { width: 0, height: 1 },
              shadowOpacity: isFocused ? 0.15 : isDark ? 0.2 : 0.04,
              shadowRadius: isFocused ? 4 : 2,
              elevation: isFocused ? 2 : 1,
            },
          ]}
        >
          {icon && (
            <View className="me-2 items-center justify-center">{icon}</View>
          )}

          <TextInput
            {...props}
            accessibilityLabel={props.accessibilityLabel ?? label}
            scrollEnabled={props.scrollEnabled ?? Boolean(props.multiline)}
            className="min-w-0 flex-1 py-2.5 font-sans text-[16px] leading-5 text-foreground"
            style={[
              {
                backgroundColor: "transparent",
                writingDirection,
                textAlign: resolvedTextAlign,
                textAlignVertical: props.multiline ? "top" : "center",
                includeFontPadding: false,
              },
              style,
            ]}
            placeholderTextColor={theme.textMuted}
            secureTextEntry={isActualSecure}
            onFocus={(event) => {
              setIsFocused(true);
              props.onFocus?.(event);
            }}
            onBlur={(event) => {
              setIsFocused(false);
              props.onBlur?.(event);
            }}
            cursorColor={theme.primary}
            selectionColor={theme.primaryLight}
            underlineColorAndroid="transparent"
          />

          {isPassword && (
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={t(
                showPassword ? "auth_hide_password" : "auth_show_password",
              )}
              className="min-h-11 min-w-11 items-center justify-center"
              onPress={() => setShowPassword(!showPassword)}
              hitSlop={8}
            >
              {showPassword ? (
                <EyeSlash size={18} color={theme.textSecondary} />
              ) : (
                <Eye size={18} color={theme.textSecondary} />
              )}
            </Pressable>
          )}
        </View>

        {error ? (
          <Text className="mt-0.5 text-start text-xs leading-4 font-medium text-error">
            {error}
          </Text>
        ) : hint ? (
          <Text className="mt-0.5 text-start text-xs leading-4 font-medium text-muted-foreground">
            {hint}
          </Text>
        ) : null}
      </View>
    );
  },
);

Input.displayName = "Input";
