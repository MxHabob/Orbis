/**
 * @module @orbis/mobile/components/ui/toast
 *
 * Calm centered pill Toast for Orbis Mobile, matching Authen's exact design & Reanimated motion.
 */

import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react";
import { Pressable, StyleSheet, Text, View } from "react-native";
import Animated, {
  Easing,
  runOnJS,
  useAnimatedStyle,
  useReducedMotion,
  useSharedValue,
  withTiming,
} from "react-native-reanimated";
import { useColorScheme } from "@/hooks/use-color-scheme";

// ─── Types ───────────────────────────────────────────────────────────────────

export type ToastVariant = "default" | "success" | "error" | "warning" | "info";

export interface ToastPayload {
  message: string;
  variant?: ToastVariant;
  duration?: number;
  action?: { label: string; onPress: () => void };
}

export interface ToastContextValue {
  toast: {
    (payload: string | ToastPayload): void;
    success: (message: string, duration?: number) => void;
    error: (message: string, duration?: number) => void;
    warning: (message: string, duration?: number) => void;
    info: (message: string, duration?: number) => void;
  };
}

// ─── Context ─────────────────────────────────────────────────────────────────

const ToastContext = createContext<ToastContextValue | null>(null);

export function useToast(): ToastContextValue["toast"] {
  const ctx = useContext(ToastContext);
  if (!ctx) {
    throw new Error("useToast must be used within a <ToastProvider />");
  }
  return ctx.toast;
}

// ─── Provider ────────────────────────────────────────────────────────────────

interface ToastItem {
  id: string;
  message: string;
  variant: ToastVariant;
  action?: ToastPayload["action"];
}

export function ToastProvider({ children }: { children: React.ReactNode }) {
  const isDark = useColorScheme() === "dark";
  const reduceMotion = useReducedMotion();
  const [current, setCurrent] = useState<ToastItem | null>(null);
  const timeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const opacity = useSharedValue(0);
  const scale = useSharedValue(0.92);

  useEffect(
    () => () => {
      if (timeoutRef.current) {
        clearTimeout(timeoutRef.current);
      }
    },
    [],
  );

  const dismiss = useCallback(() => {
    const duration = reduceMotion ? 0 : 130;
    opacity.set(
      withTiming(0, {
        duration,
        easing: Easing.out(Easing.ease),
      }),
    );
    scale.set(
      withTiming(
        0.92,
        { duration, easing: Easing.out(Easing.ease) },
        (finished) => {
          if (finished) runOnJS(setCurrent)(null);
        },
      ),
    );
  }, [opacity, reduceMotion, scale]);

  const showToast = useCallback(
    (payload: string | ToastPayload) => {
      if (timeoutRef.current) {
        clearTimeout(timeoutRef.current);
        timeoutRef.current = null;
      }

      const message = typeof payload === "string" ? payload : payload.message;
      const variant =
        typeof payload === "string" ? "default" : payload.variant || "default";
      const duration =
        typeof payload === "string" ? 2200 : (payload.duration ?? 2200);

      setCurrent({
        id: Date.now().toString(),
        message,
        variant,
        action: typeof payload === "string" ? undefined : payload.action,
      });

      const enterDuration = reduceMotion ? 0 : 180;
      opacity.set(
        withTiming(1, {
          duration: enterDuration,
          easing: Easing.out(Easing.ease),
        }),
      );
      scale.set(
        withTiming(1, {
          duration: enterDuration,
          easing: Easing.out(Easing.ease),
        }),
      );

      timeoutRef.current = setTimeout(() => {
        timeoutRef.current = null;
        dismiss();
      }, duration);
    },
    [dismiss, opacity, reduceMotion, scale],
  );

  const toastHandler = React.useMemo(() => {
    const handler = (payload: string | ToastPayload) => showToast(payload);
    // eslint-disable-next-line react-hooks/refs
    return Object.assign(handler, {
      success: (message: string, duration?: number) =>
        showToast({ message, variant: "success", duration }),
      error: (message: string, duration?: number) =>
        showToast({ message, variant: "error", duration }),
      warning: (message: string, duration?: number) =>
        showToast({ message, variant: "warning", duration }),
      info: (message: string, duration?: number) =>
        showToast({ message, variant: "info", duration }),
    });
  }, [showToast]);

  const animatedStyle = useAnimatedStyle(() => ({
    opacity: opacity.value,
    transform: [{ scale: scale.value }],
  }));

  return (
    <ToastContext.Provider value={{ toast: toastHandler }}>
      {children}
      {current && (
        <View
          pointerEvents={current.action ? "box-none" : "none"}
          style={styles.container}
        >
          <Animated.View
            accessibilityRole="alert"
            accessibilityLiveRegion="polite"
            style={[
              styles.toast,
              {
                backgroundColor: isDark
                  ? "rgba(35, 35, 35, 0.95)"
                  : "rgba(15, 15, 15, 0.92)",
              },
              animatedStyle,
            ]}
          >
            <Text style={styles.message}>{current.message}</Text>
            {current.action ? (
              <Pressable
                accessibilityRole="button"
                onPress={() => {
                  const action = current.action;
                  if (timeoutRef.current) clearTimeout(timeoutRef.current);
                  timeoutRef.current = null;
                  dismiss();
                  action?.onPress();
                }}
                style={styles.actionBtn}
              >
                <Text style={styles.actionText}>{current.action.label}</Text>
              </Pressable>
            ) : null}
          </Animated.View>
        </View>
      )}
    </ToastContext.Provider>
  );
}

// ─── Styles ──────────────────────────────────────────────────────────────────

const styles = StyleSheet.create({
  container: {
    position: "absolute",
    left: 0,
    right: 0,
    top: 0,
    bottom: 0,
    justifyContent: "center",
    alignItems: "center",
    zIndex: 99999,
    elevation: 99999,
    paddingHorizontal: 32,
  },
  toast: {
    paddingVertical: 10,
    paddingHorizontal: 16,
    borderRadius: 12,
    maxWidth: "80%",
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "center",
    gap: 10,
    shadowColor: "#000",
    shadowOffset: { width: 0, height: 3 },
    shadowOpacity: 0.12,
    shadowRadius: 6,
    elevation: 4,
  },
  message: {
    color: "#ffffff",
    fontSize: 13,
    fontWeight: "500",
    textAlign: "center",
    lineHeight: 18,
  },
  actionBtn: {
    paddingHorizontal: 4,
    paddingVertical: 2,
  },
  actionText: {
    color: "#93c5fd",
    fontSize: 13,
    fontWeight: "600",
  },
});
