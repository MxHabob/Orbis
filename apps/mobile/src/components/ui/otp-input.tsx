/**
 * @module @orbis/mobile/components/ui/otp-input
 *
 * Authen-style 6-slot OTP Input with single hidden TextInput for seamless
 * OS AutoFill/paste, animated blinking caret, and inline verifying state.
 */

import React, { useEffect, useRef, useState } from "react";
import {
  Pressable,
  StyleSheet,
  TextInput,
  type TextInputInstance,
  useWindowDimensions,
  View,
} from "react-native";
import Animated, {
  cancelAnimation,
  useAnimatedStyle,
  useReducedMotion,
  useSharedValue,
  withRepeat,
  withSequence,
  withTiming,
} from "react-native-reanimated";
import { LoadingIndicator } from "@/components/ui/loading-indicator";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";

export interface OtpInputProps {
  value: string;
  onChangeText: (code: string) => void;
  onComplete?: (code: string) => void;
  length?: number;
  isLoading?: boolean;
  verifyingLabel?: string;
  error?: string | null;
  autoFocus?: boolean;
}

function normalizeDigits(raw: string, maxLength: number): string {
  return raw
    .replace(/[٠-٩۰-۹]/g, (digit) => String(digit.charCodeAt(0) & 15))
    .replace(/[^0-9]/g, "")
    .slice(0, maxLength);
}

export function OtpInput({
  value,
  onChangeText,
  onComplete,
  length = 6,
  isLoading = false,
  verifyingLabel = "Verifying...",
  error,
  autoFocus = true,
}: OtpInputProps) {
  const theme = useTheme();
  const { width: screenWidth } = useWindowDimensions();
  const reduceMotion = useReducedMotion();
  const inputRef = useRef<TextInputInstance>(null);
  const [isFocused, setIsFocused] = useState(autoFocus);

  const slotWidth = Math.min(54, Math.floor((screenWidth - 72) / length));
  const slotFontSize = Math.max(18, Math.floor(slotWidth * 0.4));

  const caretOpacity = useSharedValue(1);

  useEffect(() => {
    if (reduceMotion || isLoading) {
      caretOpacity.value = 1;
      return;
    }
    caretOpacity.value = withRepeat(
      withSequence(
        withTiming(1, { duration: 600 }),
        withTiming(0, { duration: 250 }),
        withTiming(0, { duration: 350 }),
        withTiming(1, { duration: 150 }),
      ),
      -1,
      false,
    );
    return () => {
      cancelAnimation(caretOpacity);
    };
  }, [caretOpacity, isLoading, reduceMotion]);

  const caretStyle = useAnimatedStyle(() => ({
    opacity: caretOpacity.value,
  }));

  const handleChange = (raw: string) => {
    const clean = normalizeDigits(raw, length);
    onChangeText(clean);
    if (clean.length === length) {
      onComplete?.(clean);
    }
  };

  return (
    <View className="w-full items-center gap-2">
      <TextInput
        ref={inputRef}
        value={value}
        onChangeText={handleChange}
        maxLength={length}
        keyboardType="number-pad"
        textContentType="oneTimeCode"
        autoComplete="one-time-code"
        editable={!isLoading}
        autoFocus={autoFocus}
        onFocus={() => setIsFocused(true)}
        onBlur={() => setIsFocused(false)}
        style={styles.hiddenInput}
        accessibilityLabel="Verification code"
      />

      <Pressable
        onPress={() => inputRef.current?.focus()}
        style={[styles.wrapper, { height: slotWidth }]}
        accessibilityRole="button"
      >
        {isLoading ? (
          <View
            style={[
              styles.verifyingBox,
              {
                borderColor: theme.border,
                backgroundColor: theme.card,
                height: slotWidth,
                width: slotWidth * length,
              },
            ]}
          >
            <LoadingIndicator size="sm" color={theme.primary} />
            <Text className="text-sm font-medium text-foreground">
              {verifyingLabel}
            </Text>
          </View>
        ) : (
          <View style={styles.slotsRow}>
            {Array.from({ length }, (_, index) => {
              const char = value[index] ?? "";
              const isActive =
                isFocused &&
                (index === value.length ||
                  (value.length === length && index === length - 1));
              const isFirst = index === 0;
              const isLast = index === length - 1;

              return (
                <View
                  key={index}
                  style={[
                    styles.slot,
                    {
                      width: slotWidth,
                      height: slotWidth,
                      backgroundColor: theme.card,
                      borderColor: error
                        ? theme.destructive
                        : isActive
                          ? theme.primary
                          : theme.border,
                      borderLeftWidth: isFirst ? 1 : 0,
                      borderTopLeftRadius: isFirst ? 8 : 0,
                      borderBottomLeftRadius: isFirst ? 8 : 0,
                      borderTopRightRadius: isLast ? 8 : 0,
                      borderBottomRightRadius: isLast ? 8 : 0,
                    },
                  ]}
                >
                  {char ? (
                    <Text
                      className="text-center font-semibold text-foreground"
                      style={{
                        fontSize: slotFontSize,
                        lineHeight: slotFontSize + 6,
                      }}
                    >
                      {char}
                    </Text>
                  ) : isActive ? (
                    <Animated.View
                      style={[
                        styles.caret,
                        { backgroundColor: theme.primary },
                        caretStyle,
                      ]}
                    />
                  ) : null}
                </View>
              );
            })}
          </View>
        )}
      </Pressable>

      {error ? (
        <Text
          accessibilityRole="alert"
          className="text-center text-xs font-medium text-destructive"
        >
          {error}
        </Text>
      ) : null}
    </View>
  );
}

const styles = StyleSheet.create({
  hiddenInput: {
    position: "absolute",
    opacity: 0,
    width: 1,
    height: 1,
  },
  wrapper: {
    width: "100%",
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "center",
  },
  slotsRow: {
    flexDirection: "row",
    alignItems: "center",
    direction: "ltr",
  },
  slot: {
    borderTopWidth: 1,
    borderBottomWidth: 1,
    borderRightWidth: 1,
    alignItems: "center",
    justifyContent: "center",
  },
  caret: {
    width: 1.5,
    height: 20,
    borderRadius: 1,
  },
  verifyingBox: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "center",
    gap: 8,
    borderWidth: 1,
    borderRadius: 8,
  },
});
