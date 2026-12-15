/**
 * @module @orbis/mobile/components/ui/drop-down-menu
 *
 * S.C.R.A.P.S. Tactile Dropdown Menu for Orbis Mobile.
 * Built with native Modal positioning, Reanimated spring curves, and design tokens.
 */

import React, {
  type ComponentProps,
  cloneElement,
  createContext,
  isValidElement,
  type ReactElement,
  type ReactNode,
  useCallback,
  useContext,
  useRef,
  useState,
} from "react";
import {
  type GestureResponderEvent,
  Modal,
  Platform,
  Pressable,
  StyleSheet,
  TouchableOpacity,
  useWindowDimensions,
  View,
} from "react-native";
import Animated, {
  Easing,
  runOnJS,
  useAnimatedStyle,
  useReducedMotion,
  useSharedValue,
  withTiming,
} from "react-native-reanimated";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { CheckCircle } from "@orbis/icons/native";
import { useColorScheme } from "@/hooks/use-color-scheme";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";
import { Text } from "@/components/ui/text";

// ─── Types ──────────────────────────────────────────────────────────────────────

export type DropdownMenuItemProps = ComponentProps<typeof TouchableOpacity> & {
  icon?: ReactNode | string;
  avatar?: ReactNode;
  selected?: boolean;
  disabled?: boolean;
  onSelect?: () => void;
  children: ReactNode;
};

export type DropdownMenuTriggerProps = {
  children: ReactNode;
  asChild?: boolean;
};

export type DropdownMenuContentProps = {
  children: ReactNode;
  menuWidth?: number;
};

interface DropdownMenuContextValue {
  open: boolean;
  openMenu: () => void;
  closeMenu: (callback?: () => void) => void;
  triggerRef: React.RefObject<ViewInstance | null>;
  menuPosition: {
    top: number;
    left?: number;
    right?: number;
    width: number;
  };
}

type ViewInstance = React.ComponentRef<typeof View>;

const DropdownMenuContext = createContext<DropdownMenuContextValue | null>(
  null,
);

// ─── Trigger Measurement ────────────────────────────────────────────────────────

function measureTrigger(
  ref: React.RefObject<ViewInstance | null>,
  callback: (x: number, y: number, width: number, height: number) => void,
) {
  if (!ref.current) return;

  if (Platform.OS === "android") {
    ref.current.measure((_x, _y, width, height, pageX, pageY) => {
      if (pageX === undefined || pageY === undefined) {
        ref.current?.measureInWindow((wx, wy, ww, wh) => {
          callback(wx, wy, ww, wh);
        });
        return;
      }
      callback(pageX, pageY, width, height);
    });
  } else {
    ref.current.measureInWindow((x, y, width, height) => {
      callback(x, y, width, height);
    });
  }
}

// ─── DropdownMenu Root ──────────────────────────────────────────────────────────

export type DropdownMenuProps = {
  children: React.ReactNode;
  itemCount?: number;
  menuWidth?: number;
};

export const DropdownMenu = ({
  children,
  itemCount = 1,
  menuWidth = 240,
}: DropdownMenuProps) => {
  const [visible, setVisible] = useState(false);
  const triggerRef = useRef<ViewInstance>(null);
  const { width: screenWidth, height: screenHeight } = useWindowDimensions();
  const insets = useSafeAreaInsets();

  const [menuPosition, setMenuPosition] = useState<{
    top: number;
    left?: number;
    right?: number;
    width: number;
  }>({
    top: 0,
    left: undefined,
    right: undefined,
    width: menuWidth,
  });

  const openMenu = useCallback(() => {
    if (visible) return;

    measureTrigger(triggerRef, (x, y, width, height) => {
      const itemHeight = 52;
      const verticalPadding = 16;
      const verticalOffset = 8;
      const minHorizontalGap = 16;
      const menuHeight = itemCount * itemHeight + verticalPadding;

      // Vertical: prefer below trigger
      let top = y + height + verticalOffset;
      if (top + menuHeight > screenHeight - insets.bottom - 20) {
        top = y - menuHeight - verticalOffset;
      }
      if (top < insets.top + 10) {
        top = insets.top + 10;
      }

      // Horizontal: center on trigger or snap within bounds
      const centerX = x + width / 2;
      let left: number | undefined = centerX - menuWidth / 2;

      if (left < minHorizontalGap) {
        left = minHorizontalGap;
      } else if (left + menuWidth > screenWidth - minHorizontalGap) {
        left = screenWidth - menuWidth - minHorizontalGap;
      }

      setMenuPosition({ top, left, width: menuWidth });
      setVisible(true);
    });
  }, [visible, itemCount, menuWidth, screenWidth, screenHeight, insets]);

  const closeMenu = useCallback((callback?: () => void) => {
    setVisible(false);
    callback?.();
  }, []);

  const contextValue: DropdownMenuContextValue = {
    open: visible,
    openMenu,
    closeMenu,
    triggerRef,
    menuPosition,
  };

  return (
    <DropdownMenuContext.Provider value={contextValue}>
      <View>{children}</View>
    </DropdownMenuContext.Provider>
  );
};

// ─── DropdownMenuTrigger ────────────────────────────────────────────────────────

export const DropdownMenuTrigger = ({
  children,
  asChild = false,
}: DropdownMenuTriggerProps) => {
  const context = useContext(DropdownMenuContext);

  if (!context) {
    return null;
  }

  const { openMenu, triggerRef } = context;
  const handlePress = () => openMenu();
  const suppressLongPress = () => undefined;

  if (asChild && isValidElement(children)) {
    const childElement = children as ReactElement<{
      onPress?: (event: GestureResponderEvent) => void;
      onLongPress?: () => void;
      delayLongPress?: number;
    }>;
    return (
      <View ref={triggerRef} collapsable={false}>
        {cloneElement(childElement, {
          onPress: (event: GestureResponderEvent) => {
            childElement.props?.onPress?.(event);
            handlePress();
          },
          onLongPress: suppressLongPress,
          delayLongPress: 1000000,
        })}
      </View>
    );
  }

  return (
    <View ref={triggerRef} collapsable={false}>
      <TouchableOpacity
        activeOpacity={0.7}
        onPress={handlePress}
        onLongPress={suppressLongPress}
        delayLongPress={1000000}
        accessibilityRole="button"
        accessibilityLabel="Open dropdown menu"
      >
        {children}
      </TouchableOpacity>
    </View>
  );
};

// ─── DropdownMenuContent ────────────────────────────────────────────────────────

export const DropdownMenuContent = ({
  children,
  menuWidth = 240,
}: DropdownMenuContentProps) => {
  const isDark = useColorScheme() === "dark";
  const { isArabic } = useI18n();
  const theme = useTheme();
  const reduceMotion = useReducedMotion();
  const context = useContext(DropdownMenuContext);

  const open = Boolean(context?.open);
  const [shouldRender, setShouldRender] = useState(open);
  const animProgress = useSharedValue(0);

  if (open && !shouldRender) {
    setShouldRender(true);
  }

  React.useEffect(() => {
    if (open) {
      animProgress.value = withTiming(1, {
        duration: reduceMotion ? 0 : 150,
        easing: Easing.out(Easing.cubic),
      });
    } else if (shouldRender) {
      animProgress.value = withTiming(
        0,
        {
          duration: reduceMotion ? 0 : 110,
          easing: Easing.in(Easing.cubic),
        },
        (finished) => {
          if (finished) runOnJS(setShouldRender)(false);
        },
      );
    }
  }, [animProgress, open, reduceMotion, shouldRender]);

  const animatedMenuStyle = useAnimatedStyle(() => ({
    opacity: animProgress.value,
    transform: [
      { scale: 0.95 + animProgress.value * 0.05 },
      { translateY: -6 + animProgress.value * 6 },
    ],
  }));

  if (!context) {
    return null;
  }

  const { closeMenu, menuPosition } = context;

  if (!shouldRender && !open) return null;

  return (
    <Modal
      visible={shouldRender}
      transparent
      animationType="none"
      statusBarTranslucent
      onRequestClose={() => closeMenu()}
    >
      <DropdownMenuContext.Provider value={context}>
        <View
          className={isDark ? "dark" : undefined}
          style={[
            styles.modalContainer,
            { direction: isArabic ? "rtl" : "ltr" },
          ]}
        >
          {/* Backdrop */}
          <Pressable
            style={StyleSheet.absoluteFill}
            onPress={() => closeMenu()}
            accessibilityRole="button"
            accessibilityLabel="Close dropdown"
          />

          {/* Menu Content */}
          <Animated.View
            collapsable={false}
            accessibilityRole="menu"
            style={[
              styles.menuContainer,
              {
                top: menuPosition.top,
                left: menuPosition.left,
                right: menuPosition.right,
                width: menuPosition.width || menuWidth,
                borderColor: theme.border,
                backgroundColor: theme.cardElevated,
              },
              animatedMenuStyle,
            ]}
          >
            <View style={styles.menuBody}>{children}</View>
          </Animated.View>
        </View>
      </DropdownMenuContext.Provider>
    </Modal>
  );
};

// ─── DropdownMenuItem ───────────────────────────────────────────────────────────

export const DropdownMenuItem = ({
  children,
  avatar,
  selected = false,
  disabled = false,
  onSelect,
  onPress,
  style,
  ...rest
}: DropdownMenuItemProps) => {
  const theme = useTheme();
  const context = useContext(DropdownMenuContext);

  if (!context) {
    return null;
  }

  const handlePress = (event: GestureResponderEvent) => {
    if (disabled) return;
    onSelect?.();
    context.closeMenu();
    onPress?.(event);
  };

  return (
    <TouchableOpacity
      activeOpacity={0.72}
      onPress={handlePress}
      disabled={disabled}
      accessibilityRole="menuitem"
      accessibilityState={{ selected, disabled }}
      style={[
        styles.menuItem,
        selected && { backgroundColor: theme.backgroundSelected },
        disabled && { opacity: 0.5 },
        style,
      ]}
      {...rest}
    >
      <View style={styles.menuItemLeading}>
        {avatar ? <View style={styles.menuAvatar}>{avatar}</View> : null}
        <Text
          style={[
            styles.menuItemText,
            {
              color: selected ? theme.text : theme.textSecondary,
              fontWeight: selected ? "600" : "400",
            },
          ]}
        >
          {children}
        </Text>
      </View>

      {selected ? <CheckCircle size={18} color={theme.text} /> : null}
    </TouchableOpacity>
  );
};

// ─── DropdownMenuSeparator ──────────────────────────────────────────────────────

export const DropdownMenuSeparator = () => {
  const theme = useTheme();

  return <View style={[styles.separator, { backgroundColor: theme.border }]} />;
};

// ─── DropdownMenuLabel ──────────────────────────────────────────────────────────

export const DropdownMenuLabel = ({
  children,
}: {
  children: React.ReactNode;
}) => {
  const theme = useTheme();

  return (
    <View style={styles.labelContainer}>
      <Text style={[styles.labelText, { color: theme.textSecondary }]}>
        {children}
      </Text>
    </View>
  );
};

// Legacy alias for backwards compatibility
export const DropDownMenu = DropdownMenu;

// ─── Styles ─────────────────────────────────────────────────────────────────────

const styles = StyleSheet.create({
  modalContainer: {
    position: "absolute",
    left: 0,
    right: 0,
    top: 0,
    bottom: 0,
    zIndex: 99998,
    elevation: 99998,
  },
  menuContainer: {
    position: "absolute",
    borderRadius: 16,
    overflow: "hidden",
    borderWidth: StyleSheet.hairlineWidth,
    ...Platform.select({
      ios: {
        shadowColor: "#000000",
        shadowOffset: { width: 0, height: 8 },
        shadowOpacity: 0.18,
        shadowRadius: 24,
      },
      android: {
        elevation: 12,
      },
    }),
  },
  menuBody: {
    paddingVertical: 6,
  },
  menuItem: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingHorizontal: 14,
    paddingVertical: 12,
    marginHorizontal: 6,
    borderRadius: 8,
    minHeight: 44,
  },
  menuItemLeading: {
    flexDirection: "row",
    alignItems: "center",
    gap: 10,
    flex: 1,
  },
  menuItemText: {
    fontSize: 14,
    letterSpacing: -0.1,
    flexShrink: 1,
  },
  menuAvatar: {
    marginRight: 0,
  },
  separator: {
    height: StyleSheet.hairlineWidth,
    marginHorizontal: 16,
    marginVertical: 4,
  },
  labelContainer: {
    paddingHorizontal: 16,
    paddingTop: 8,
    paddingBottom: 4,
  },
  labelText: {
    ...{ fontSize: 12, lineHeight: 16, fontWeight: "600" },
    textTransform: "uppercase",
    letterSpacing: 0.5,
  },
});
