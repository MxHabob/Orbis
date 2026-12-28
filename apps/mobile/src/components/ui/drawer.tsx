/**
 * @module @orbis/mobile/components/ui/drawer
 *
 * S.C.R.A.P.S. Bottom Drawer / Sheet Component for Orbis Mobile.
 * Built with high-performance gesture physics and fluid spring curves.
 */

import { BlurView } from "expo-blur";
import type { ReactNode } from "react";
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  Keyboard,
  Modal,
  Platform,
  Pressable,
  ScrollView,
  type ScrollViewProps,
  StyleSheet,
  useWindowDimensions,
  View,
} from "react-native";
import {
  Gesture,
  GestureDetector,
  GestureHandlerRootView,
} from "react-native-gesture-handler";
import { useReanimatedKeyboardAnimation } from "react-native-keyboard-controller";
import Animated, {
  Easing,
  runOnJS,
  type SharedValue,
  useAnimatedStyle,
  useReducedMotion,
  useSharedValue,
  withSpring,
  withTiming,
} from "react-native-reanimated";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { useColorScheme } from "@/hooks/use-color-scheme";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";
import { Text } from "@/components/ui/text";

interface DrawerContextValue {
  translateY: SharedValue<number>;
  sheetHeight: SharedValue<number>;
  onClose: () => void;
  theme: ReturnType<typeof useTheme>;
  isDark: boolean;
  createPanGesture: () => ReturnType<typeof Gesture.Pan>;
  isSnapping: boolean;
  hasCloseButton: boolean;
  setHasCloseButton: (val: boolean) => void;
}

const DrawerContext = createContext<DrawerContextValue | null>(null);

export function useDrawer() {
  const context = useContext(DrawerContext);
  if (!context) {
    throw new Error(
      "Drawer compound components must be used within a <Drawer />",
    );
  }
  return context;
}

export interface DrawerProps {
  visible: boolean;
  onClose: () => void;
  onClosed?: () => void;
  children: ReactNode;
  disableContentDrag?: boolean;
  snapPoints?: readonly number[];
  onSnapChange?: (index: number) => void;
}

export function Drawer({
  visible,
  onClose,
  onClosed,
  children,
  disableContentDrag = true,
  snapPoints,
  onSnapChange,
}: DrawerProps) {
  const colorScheme = useColorScheme();
  const isDark = colorScheme === "dark";
  const theme = useTheme();
  const { isArabic, t } = useI18n();
  const insets = useSafeAreaInsets();
  const { height } = useWindowDimensions();
  const reduceMotion = useReducedMotion();
  const { height: keyboardHeight, progress: keyboardProgress } =
    useReanimatedKeyboardAnimation();
  const isKeyboardVisible = useRef(false);
  const modalHeight = useSharedValue(height);
  const modalBaseHeight = useSharedValue(0);
  const closedOffset = height;
  const normalizedSnapPoints = useMemo(() => {
    if (!snapPoints?.length) return null;
    const points = [...new Set(snapPoints)]
      .filter((point) => Number.isFinite(point) && point > 0 && point <= 1)
      .sort((left, right) => left - right);
    return points.length ? points : null;
  }, [snapPoints]);
  const hasFixedHeight =
    normalizedSnapPoints !== null && normalizedSnapPoints.length === 1;
  const isFullHeight = hasFixedHeight && (normalizedSnapPoints[0] ?? 0) >= 0.99;
  const fixedSheetHeight = hasFixedHeight
    ? (normalizedSnapPoints[0] ?? 0.92) * height
    : 0;
  const isSnapping =
    normalizedSnapPoints !== null && normalizedSnapPoints.length > 1;
  const minSheetHeight = isSnapping
    ? (normalizedSnapPoints[0] ?? 0) * height
    : 0;
  const maxSheetHeight = isSnapping
    ? (normalizedSnapPoints[normalizedSnapPoints.length - 1] ?? 0) * height
    : 0;

  const [shouldRender, setShouldRender] = useState(visible);
  const [hasCloseButton, setHasCloseButton] = useState(false);
  const snapCount = normalizedSnapPoints?.length ?? 1;

  if (visible && !shouldRender) {
    setShouldRender(true);
  }

  const translateY = useSharedValue(closedOffset);
  const sheetHeight = useSharedValue(0);
  const dragStart = useSharedValue(0);

  useEffect(() => {
    const showSubscription = Keyboard.addListener("keyboardDidShow", () => {
      isKeyboardVisible.current = true;
    });
    const hideSubscription = Keyboard.addListener("keyboardDidHide", () => {
      isKeyboardVisible.current = false;
    });

    return () => {
      showSubscription.remove();
      hideSubscription.remove();
    };
  }, []);

  useEffect(() => {
    if (visible) {
      if (reduceMotion) {
        if (isSnapping) sheetHeight.value = minSheetHeight;
        else translateY.value = 0;
        return;
      }
      if (isSnapping) {
        sheetHeight.value = withTiming(minSheetHeight, {
          duration: 220,
          easing: Easing.out(Easing.cubic),
        });
      } else {
        translateY.value = withTiming(0, {
          duration: 220,
          easing: Easing.out(Easing.cubic),
        });
      }
    } else {
      const closeDuration = reduceMotion ? 0 : 160;
      const finishClose = () => {
        setShouldRender(false);
        onClosed?.();
      };
      if (isSnapping) {
        sheetHeight.value = withTiming(
          0,
          { duration: closeDuration, easing: Easing.out(Easing.cubic) },
          (finished) => {
            if (finished) runOnJS(finishClose)();
          },
        );
      } else {
        translateY.value = withTiming(
          closedOffset,
          { duration: closeDuration, easing: Easing.out(Easing.cubic) },
          (finished) => {
            if (finished) runOnJS(finishClose)();
          },
        );
      }
    }
  }, [
    closedOffset,
    isSnapping,
    minSheetHeight,
    onClosed,
    reduceMotion,
    sheetHeight,
    translateY,
    visible,
  ]);

  const animatedBackdropStyle = useAnimatedStyle(() => {
    const progress = isSnapping
      ? Math.min(1, sheetHeight.value / height)
      : Math.max(0, 1 - Math.min(1, translateY.value / height));
    const opacity = progress * 0.52;
    return { opacity };
  });

  const animatedSheetStyle = useAnimatedStyle(() => {
    const androidResizeOffset =
      modalBaseHeight.value > 0
        ? Math.max(0, modalBaseHeight.value - modalHeight.value)
        : 0;
    const keyboardOffset =
      Platform.OS === "ios"
        ? keyboardHeight.value
        : Math.min(0, keyboardHeight.value + androidResizeOffset);
    const availableHeight = Math.max(
      0,
      modalHeight.value + keyboardOffset - insets.top,
    );
    const keyboardLift = Math.max(0, -keyboardOffset);
    return isSnapping
      ? {
          height: Math.min(
            sheetHeight.value +
              (availableHeight - sheetHeight.value) * keyboardProgress.value,
            availableHeight,
          ),
          transform: [{ translateY: keyboardOffset }],
        }
      : isFullHeight
        ? {
            flex: 1,
            marginTop: insets.top,
            paddingBottom: keyboardLift,
            transform: [{ translateY: translateY.value }],
          }
        : hasFixedHeight
          ? {
              height: Math.min(
                fixedSheetHeight,
                Math.max(0, modalHeight.value - insets.top),
              ),
              paddingBottom: keyboardLift,
              transform: [{ translateY: translateY.value }],
            }
          : {
              maxHeight: Math.min(height * 0.92, availableHeight),
              transform: [{ translateY: translateY.value + keyboardOffset }],
            };
  });

  const createPanGesture = useCallback(
    () =>
      Gesture.Pan()
        .minDistance(8)
        .activeOffsetY([-12, 12])
        .failOffsetX([-20, 20])
        .onStart(() => {
          dragStart.value = isSnapping ? sheetHeight.value : translateY.value;
        })
        .onUpdate((event) => {
          if (isSnapping) {
            sheetHeight.value = Math.max(
              0,
              Math.min(maxSheetHeight, dragStart.value - event.translationY),
            );
          } else {
            translateY.value = Math.max(0, event.translationY);
          }
        })
        .onEnd((event) => {
          if (isSnapping) {
            const nextHeight = dragStart.value - event.translationY;
            const shouldClose =
              (nextHeight < minSheetHeight - height * 0.14 &&
                event.translationY > 0) ||
              (event.translationY > 40 && event.velocityY > 900) ||
              (dragStart.value <= minSheetHeight + 2 && event.velocityY > 650);
            if (shouldClose) {
              sheetHeight.value = withTiming(
                0,
                { duration: 200, easing: Easing.out(Easing.cubic) },
                (finished) => {
                  if (finished) runOnJS(onClose)();
                },
              );
              return;
            }

            const middleHeight = (minSheetHeight + maxSheetHeight) / 2;
            let targetHeight =
              nextHeight < middleHeight ? minSheetHeight : maxSheetHeight;
            if (event.velocityY > 350) targetHeight = minSheetHeight;
            if (event.velocityY < -350) targetHeight = maxSheetHeight;
            const nextIndex =
              targetHeight === maxSheetHeight ? snapCount - 1 : 0;
            if (onSnapChange) runOnJS(onSnapChange)(nextIndex);
            sheetHeight.value = withSpring(targetHeight, {
              damping: 32,
              stiffness: 380,
              mass: 0.5,
              overshootClamping: true,
            });
          } else if (
            event.translationY > height * 0.18 ||
            event.velocityY > 800
          ) {
            translateY.value = withTiming(
              closedOffset,
              { duration: 200, easing: Easing.out(Easing.cubic) },
              (finished) => {
                if (finished) runOnJS(onClose)();
              },
            );
          } else {
            translateY.value = withSpring(0, {
              damping: 32,
              stiffness: 380,
              mass: 0.5,
              overshootClamping: true,
            });
          }
        }),
    [
      closedOffset,
      dragStart,
      height,
      isSnapping,
      maxSheetHeight,
      minSheetHeight,
      onClose,
      onSnapChange,
      sheetHeight,
      snapCount,
      translateY,
    ],
  );
  const contentPan = useMemo(() => createPanGesture(), [createPanGesture]);

  if (!shouldRender) return null;

  const content = (
    <Animated.View
      style={[
        styles.sheetContainer,
        isSnapping || hasFixedHeight ? undefined : { maxHeight: height * 0.92 },
        isSnapping || hasFixedHeight
          ? styles.snappingSheetContainer
          : undefined,
        animatedSheetStyle,
      ]}
    >
      {children}
    </Animated.View>
  );

  return (
    <DrawerContext.Provider
      value={{
        translateY,
        sheetHeight,
        onClose,
        theme,
        isDark,
        createPanGesture,
        isSnapping: isSnapping || hasFixedHeight,
        hasCloseButton,
        setHasCloseButton,
      }}
    >
      <Modal
        visible
        transparent
        animationType="none"
        statusBarTranslucent
        onRequestClose={onClose}
      >
        <GestureHandlerRootView
          className={isDark ? "dark" : undefined}
          onLayout={(event) => {
            modalHeight.value = event.nativeEvent.layout.height;
            if (!isKeyboardVisible.current) {
              modalBaseHeight.value = event.nativeEvent.layout.height;
            }
          }}
          style={[
            styles.modalContainer,
            { direction: isArabic ? "rtl" : "ltr" },
          ]}
        >
          <Animated.View style={[styles.backdrop, animatedBackdropStyle]}>
            {Platform.OS === "android" ? null : (
              <BlurView
                pointerEvents="none"
                intensity={18}
                tint={isDark ? "dark" : "light"}
                style={StyleSheet.absoluteFill}
              />
            )}
            <View
              pointerEvents="none"
              style={[StyleSheet.absoluteFill, styles.backdropTint]}
            />
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={t("common_cancel")}
              style={StyleSheet.absoluteFill}
              onPress={onClose}
            />
          </Animated.View>
          {disableContentDrag ? (
            content
          ) : (
            <GestureDetector gesture={contentPan}>{content}</GestureDetector>
          )}
        </GestureHandlerRootView>
      </Modal>
    </DrawerContext.Provider>
  );
}

export interface DrawerContentProps {
  children: ReactNode;
  showDragHandle?: boolean;
  borderless?: boolean;
}

export function DrawerContent({
  children,
  showDragHandle = true,
  borderless = false,
}: DrawerContentProps) {
  const { theme, hasCloseButton, createPanGesture, isSnapping } = useDrawer();
  const insets = useSafeAreaInsets();
  const pan = useMemo(() => createPanGesture(), [createPanGesture]);

  const dragHandleNode = showDragHandle ? (
    <GestureDetector gesture={pan}>
      <View collapsable={false} style={styles.dragHandleContainer}>
        <View style={[styles.dragHandle, { backgroundColor: theme.border }]} />
      </View>
    </GestureDetector>
  ) : null;

  return (
    <View
      style={[
        styles.menuWrapper,
        borderless
          ? {
              borderTopWidth: 0,
              borderLeftWidth: 0,
              borderRightWidth: 0,
              borderTopLeftRadius: 24,
              borderTopRightRadius: 24,
            }
          : undefined,
        isSnapping ? styles.snappingMenuWrapper : undefined,
        {
          borderColor: theme.border,
          backgroundColor: theme.card,
          paddingBottom: hasCloseButton ? 0 : insets.bottom,
        },
      ]}
    >
      <View
        style={[
          styles.bodyContent,
          isSnapping ? styles.snappingBodyContent : undefined,
        ]}
      >
        {dragHandleNode}
        {children}
      </View>
    </View>
  );
}

export function DrawerHeader({ children }: { children: ReactNode }) {
  const { theme, createPanGesture } = useDrawer();
  const pan = useMemo(() => createPanGesture(), [createPanGesture]);
  return (
    <GestureDetector gesture={pan}>
      <View
        collapsable={false}
        style={[styles.header, { borderBottomColor: theme.border }]}
      >
        {children}
      </View>
    </GestureDetector>
  );
}

export function DrawerFooter({ children }: { children: ReactNode }) {
  const { theme } = useDrawer();
  return (
    <View style={[styles.footer, { borderTopColor: theme.border }]}>
      {children}
    </View>
  );
}

export function DrawerScrollView({
  children,
  onScroll,
  ...props
}: ScrollViewProps) {
  const { translateY, onClose } = useDrawer();
  const { height } = useWindowDimensions();
  const scrollY = useSharedValue(0);
  const draggingSheet = useSharedValue(false);

  const composedGesture = useMemo(() => {
    const nativeScroll = Gesture.Native();
    const pullDownToClose = Gesture.Pan()
      .activeOffsetY(10)
      .failOffsetX([-20, 20])
      .onStart(() => {
        draggingSheet.set(scrollY.value <= 2);
      })
      .onUpdate((event) => {
        if (
          !draggingSheet.value &&
          scrollY.value <= 2 &&
          event.translationY > 0
        ) {
          draggingSheet.set(true);
        }
        if (draggingSheet.value && event.translationY > 0) {
          translateY.set(event.translationY);
        }
      })
      .onEnd((event) => {
        if (!draggingSheet.value) return;
        draggingSheet.set(false);
        if (event.translationY > height * 0.18 || event.velocityY > 650) {
          translateY.set(
            withTiming(
              height,
              { duration: 160, easing: Easing.in(Easing.cubic) },
              (finished) => {
                if (finished) runOnJS(onClose)();
              },
            ),
          );
        } else {
          translateY.set(
            withSpring(0, {
              damping: 32,
              stiffness: 380,
              mass: 0.5,
              overshootClamping: true,
            }),
          );
        }
      });

    return Gesture.Simultaneous(nativeScroll, pullDownToClose);
  }, [draggingSheet, height, onClose, scrollY, translateY]);

  return (
    <GestureDetector gesture={composedGesture}>
      <ScrollView
        keyboardShouldPersistTaps="handled"
        keyboardDismissMode="on-drag"
        showsVerticalScrollIndicator={false}
        overScrollMode="never"
        scrollEventThrottle={16}
        onScroll={(event) => {
          scrollY.set(event.nativeEvent.contentOffset.y);
          onScroll?.(event);
        }}
        {...props}
      >
        {children}
      </ScrollView>
    </GestureDetector>
  );
}

export function DrawerTitle({ children }: { children: string }) {
  const { theme } = useDrawer();
  return <Text style={[styles.title, { color: theme.text }]}>{children}</Text>;
}

export function DrawerDescription({ children }: { children: string }) {
  const { theme } = useDrawer();
  return (
    <Text style={[styles.description, { color: theme.textSecondary }]}>
      {children}
    </Text>
  );
}

export function DrawerSeparator() {
  const { theme } = useDrawer();
  return <View style={[styles.separator, { backgroundColor: theme.border }]} />;
}

export function DrawerCloseButton({ title = "Cancel" }: { title?: string }) {
  const { onClose, theme, setHasCloseButton } = useDrawer();
  const insets = useSafeAreaInsets();

  useEffect(() => {
    setHasCloseButton(true);
    return () => {
      setHasCloseButton(false);
    };
  }, [setHasCloseButton]);

  return (
    <View
      style={[
        styles.cancelWrapper,
        {
          borderColor: theme.border,
          backgroundColor: theme.card,
          paddingBottom: insets.bottom,
        },
      ]}
    >
      <Pressable
        style={({ pressed }) => [
          styles.menuItem,
          pressed && { backgroundColor: theme.accent },
        ]}
        onPress={onClose}
      >
        <Text
          style={[
            styles.menuItemText,
            {
              color: theme.text,
              fontWeight: "700",
              textAlign: "center",
              flex: 1,
            },
          ]}
        >
          {title}
        </Text>
      </Pressable>
    </View>
  );
}

const styles = StyleSheet.create({
  modalContainer: {
    flex: 1,
    justifyContent: "flex-end",
    alignItems: "center",
  },
  backdrop: {
    position: "absolute",
    left: 0,
    right: 0,
    top: 0,
    bottom: 0,
    backgroundColor: "rgba(0, 0, 0, 0.12)",
  },
  backdropTint: {
    backgroundColor: "rgba(0, 0, 0, 0.4)",
  },
  sheetContainer: {
    width: "100%",
    maxWidth: 540,
    zIndex: 1,
    shadowColor: "#000000",
    shadowOpacity: 0.2,
    shadowRadius: 20,
    elevation: 16,
  },
  snappingSheetContainer: {
    overflow: "hidden",
  },
  menuWrapper: {
    overflow: "hidden",
    borderTopWidth: StyleSheet.hairlineWidth,
    borderLeftWidth: StyleSheet.hairlineWidth,
    borderRightWidth: StyleSheet.hairlineWidth,
    borderBottomWidth: 0,
    borderTopLeftRadius: 14,
    borderTopRightRadius: 14,
  },
  snappingMenuWrapper: {
    flex: 1,
  },
  cancelWrapper: {
    overflow: "hidden",
    marginTop: 12,
    borderTopWidth: 1,
    borderLeftWidth: 1,
    borderRightWidth: 1,
    borderBottomWidth: 0,
    borderTopLeftRadius: 16,
    borderTopRightRadius: 16,
  },
  bodyContent: {
    paddingVertical: 0,
  },
  snappingBodyContent: {
    flex: 1,
  },
  dragHandleContainer: {
    width: "100%",
    height: 48,
    alignItems: "center",
    justifyContent: "center",
  },
  dragHandle: {
    width: 38,
    height: 5,
    borderRadius: 9999,
  },
  header: {
    paddingHorizontal: 20,
    paddingTop: 8,
    paddingBottom: 16,
    alignItems: "center",
    gap: 2,
    borderBottomWidth: StyleSheet.hairlineWidth,
  },
  footer: {
    paddingHorizontal: 20,
    paddingTop: 16,
    paddingBottom: 16,
    borderTopWidth: StyleSheet.hairlineWidth,
  },
  title: {
    ...{ fontSize: 16, lineHeight: 22, fontWeight: "600" },
    fontWeight: "700",
    textAlign: "center",
  },
  description: {
    ...{ fontSize: 12, lineHeight: 14, fontWeight: "500" },
    marginTop: 2,
    textAlign: "center",
  },
  menuItem: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingHorizontal: 20,
    paddingVertical: 16,
  },
  menuItemText: {
    ...{ fontSize: 14, lineHeight: 20, fontWeight: "600" },
  },
  separator: {
    height: StyleSheet.hairlineWidth,
    marginLeft: 16,
  },
});
