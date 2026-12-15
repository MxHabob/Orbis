/**
 * @module @orbis/mobile/components/ui/dialog
 *
 * S.C.R.A.P.S. Modal Dialog Component for Orbis Mobile.
 * Synchronized with @orbis/ui design system tokens.
 */

import React, { createContext, useContext, useEffect, useState } from "react";
import {
  Modal,
  Pressable,
  type StyleProp,
  StyleSheet,
  type TextStyle,
  View,
  type ViewStyle,
} from "react-native";
import Animated, {
  Easing,
  runOnJS,
  type SharedValue,
  useAnimatedStyle,
  useReducedMotion,
  useSharedValue,
  withTiming,
} from "react-native-reanimated";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";
import { useColorScheme } from "@/hooks/use-color-scheme";
import { Text } from "@/components/ui/text";

// ─── Dialog Context ─────────────────────────────────────────────────────────

interface DialogContextValue {
  onClose: () => void;
  theme: ReturnType<typeof useTheme>;
  isDark: boolean;
  progress: SharedValue<number>;
}

const DialogContext = createContext<DialogContextValue | null>(null);

export function useDialog() {
  const context = useContext(DialogContext);
  if (!context) {
    throw new Error(
      "Dialog compound components must be used within a <Dialog />",
    );
  }
  return context;
}

// ─── Dialog Root ────────────────────────────────────────────────────────────

export interface DialogProps {
  visible: boolean;
  onClose: () => void;
  children: React.ReactNode;
}

export function Dialog({ visible, onClose, children }: DialogProps) {
  const theme = useTheme();
  const { isArabic, t } = useI18n();
  const colorScheme = useColorScheme();
  const isDark = colorScheme === "dark";
  const reduceMotion = useReducedMotion();
  const [shouldRender, setShouldRender] = useState(visible);
  const progress = useSharedValue(0);

  if (visible && !shouldRender) {
    setShouldRender(true);
  }

  useEffect(() => {
    if (visible) {
      progress.value = withTiming(1, {
        duration: reduceMotion ? 0 : 160,
        easing: Easing.out(Easing.cubic),
      });
    } else if (shouldRender) {
      progress.value = withTiming(
        0,
        {
          duration: reduceMotion ? 0 : 120,
          easing: Easing.in(Easing.cubic),
        },
        (finished) => {
          if (finished) runOnJS(setShouldRender)(false);
        },
      );
    }
  }, [progress, reduceMotion, shouldRender, visible]);

  const backdropAnimatedStyle = useAnimatedStyle(() => ({
    opacity: progress.value,
  }));

  if (!shouldRender && !visible) return null;

  return (
    <DialogContext.Provider value={{ onClose, theme, isDark, progress }}>
      <Modal
        visible={shouldRender}
        transparent
        animationType="none"
        statusBarTranslucent
        onRequestClose={onClose}
      >
        <Animated.View
          className={isDark ? "dark" : undefined}
          style={[
            styles.backdrop,
            { direction: isArabic ? "rtl" : "ltr" },
            backdropAnimatedStyle,
          ]}
        >
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={t("common_cancel")}
            style={StyleSheet.absoluteFill}
            onPress={onClose}
          />
          {children}
        </Animated.View>
      </Modal>
    </DialogContext.Provider>
  );
}

// ─── Dialog Content ─────────────────────────────────────────────────────────

export interface DialogContentProps {
  children: React.ReactNode;
  style?: StyleProp<ViewStyle>;
}

export function DialogContent({ children, style }: DialogContentProps) {
  const { theme, progress } = useDialog();

  const contentAnimatedStyle = useAnimatedStyle(() => ({
    opacity: progress.value,
    transform: [{ scale: 0.95 + progress.value * 0.05 }],
  }));

  return (
    <Animated.View
      style={[
        styles.container,
        {
          backgroundColor: theme.backgroundElement ?? theme.background,
          borderColor: theme.border,
        },
        contentAnimatedStyle,
        style,
      ]}
    >
      {children}
    </Animated.View>
  );
}

// ─── Dialog Header ──────────────────────────────────────────────────────────

export interface DialogHeaderProps {
  children: React.ReactNode;
  style?: StyleProp<ViewStyle>;
}

export function DialogHeader({ children, style }: DialogHeaderProps) {
  return <View style={[styles.header, style]}>{children}</View>;
}

// ─── Dialog Footer ──────────────────────────────────────────────────────────

export interface DialogFooterProps {
  children: React.ReactNode;
  style?: StyleProp<ViewStyle>;
}

export function DialogFooter({ children, style }: DialogFooterProps) {
  return <View style={[styles.footer, style]}>{children}</View>;
}

// ─── Dialog Title ───────────────────────────────────────────────────────────

export interface DialogTitleProps {
  children: React.ReactNode;
  style?: StyleProp<TextStyle>;
}

export function DialogTitle({ children, style }: DialogTitleProps) {
  const { theme } = useDialog();

  return (
    <Text style={[styles.title, { color: theme.text }, style]}>{children}</Text>
  );
}

// ─── Dialog Description ─────────────────────────────────────────────────────

export interface DialogDescriptionProps {
  children: React.ReactNode;
  style?: StyleProp<TextStyle>;
}

export function DialogDescription({ children, style }: DialogDescriptionProps) {
  const { theme } = useDialog();

  return (
    <Text style={[styles.description, { color: theme.textSecondary }, style]}>
      {children}
    </Text>
  );
}

// ─── Dialog Close Wrapper ───────────────────────────────────────────────────

export interface DialogCloseProps {
  children: React.ReactElement<{ onPress?: () => void }>;
}

export function DialogClose({ children }: DialogCloseProps) {
  const { onClose } = useDialog();

  if (React.isValidElement(children)) {
    const child = children as React.ReactElement<{ onPress?: () => void }>;
    return React.cloneElement(child, {
      onPress: () => {
        if (child.props.onPress) {
          child.props.onPress();
        }
        onClose();
      },
    });
  }

  return children;
}

// ─── Styles ──────────────────────────────────────────────────────────────────

const styles = StyleSheet.create({
  backdrop: {
    flex: 1,
    backgroundColor: "rgba(0, 0, 0, 0.62)",
    justifyContent: "center",
    alignItems: "center",
    padding: 24,
  },
  container: {
    width: "100%",
    maxWidth: 340,
    borderRadius: 10,
    borderWidth: 1,
    padding: 20,
    shadowColor: "#000000",
    shadowOffset: { width: 0, height: 4 },
    shadowOpacity: 0.15,
    shadowRadius: 12,
    elevation: 8,
  },
  header: {
    marginBottom: 16,
    gap: 4,
  },
  title: {
    fontSize: 18,
    fontWeight: "700",
    letterSpacing: -0.4,
  },
  description: {
    fontSize: 14,
    lineHeight: 20,
  },
  footer: {
    flexDirection: "row",
    justifyContent: "flex-end",
    gap: 10,
    marginTop: 20,
  },
});
