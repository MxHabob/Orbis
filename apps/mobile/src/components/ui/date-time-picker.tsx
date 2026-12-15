/**
 * @module @orbis/mobile/components/ui/date-time-picker
 *
 * Reusable iOS/Discord-style Wheel Date & Time Picker Drawer for Orbis Mobile.
 * Supports `date`, `time`, and `datetime` modes with 60fps Reanimated wheel physics,
 * light/dark theme tokens, RTL & Arabic/English localization, and a matching form field.
 */

import { Calendar, Clock } from "@orbis/icons/native";
import { LinearGradient } from "expo-linear-gradient";
import React, {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  FlatList,
  Modal,
  type NativeScrollEvent,
  type NativeSyntheticEvent,
  Pressable,
  StyleSheet,
  useWindowDimensions,
  View,
  type ViewStyle,
} from "react-native";
import Animated, {
  Easing,
  Extrapolation,
  interpolate,
  runOnJS,
  type SharedValue,
  useAnimatedScrollHandler,
  useAnimatedStyle,
  useReducedMotion,
  useSharedValue,
  withSpring,
  withTiming,
} from "react-native-reanimated";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { Text } from "@/components/ui/text";
import { useColorScheme } from "@/hooks/use-color-scheme";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";

const ITEM_HEIGHT = 40;
const VISIBLE_ITEMS = 7;
const PADDING_ITEMS = Math.floor(VISIBLE_ITEMS / 2); // 3
const WHEEL_HEIGHT = ITEM_HEIGHT * VISIBLE_ITEMS; // 280

const AnimatedFlatList = Animated.FlatList as unknown as typeof FlatList;

export type DateTimePickerMode = "date" | "time" | "datetime";

export interface DateTimePickerDrawerProps {
  visible: boolean;
  value: Date;
  mode?: DateTimePickerMode;
  title?: string;
  confirmLabel?: string;
  cancelLabel?: string;
  minimumDate?: Date;
  maximumDate?: Date;
  minuteInterval?: number;
  use24Hour?: boolean;
  onConfirm: (date: Date) => void;
  onCancel: () => void;
}

interface WheelOption<T extends string | number> {
  value: T;
  label: string;
}

interface WheelItemProps<T extends string | number> {
  item: WheelOption<T>;
  index: number;
  scrollY: SharedValue<number>;
  align: "left" | "center" | "right";
  textColor: string;
  onPress: (index: number) => void;
}

function WheelItem<T extends string | number>({
  item,
  index,
  scrollY,
  align,
  textColor,
  onPress,
}: WheelItemProps<T>) {
  const animatedStyle = useAnimatedStyle(() => {
    const centerOffset = index * ITEM_HEIGHT;
    const distance = (scrollY.value - centerOffset) / ITEM_HEIGHT;
    const absDist = Math.abs(distance);

    const opacity = interpolate(
      absDist,
      [0, 1, 2, 3],
      [1, 0.5, 0.26, 0.12],
      Extrapolation.CLAMP,
    );
    const scale = interpolate(
      absDist,
      [0, 1, 2, 3],
      [1, 0.88, 0.78, 0.7],
      Extrapolation.CLAMP,
    );
    const rotateX = interpolate(
      distance,
      [-3, -2, -1, 0, 1, 2, 3],
      [-40, -26, -13, 0, 13, 26, 40],
      Extrapolation.CLAMP,
    );

    return {
      opacity,
      transform: [
        { perspective: 700 },
        { rotateX: `${rotateX}deg` },
        { scale },
      ],
    };
  });

  const textAlign =
    align === "left" ? "left" : align === "right" ? "right" : "center";

  return (
    <Pressable
      onPress={() => onPress(index)}
      style={styles.wheelItemPressable}
      accessibilityRole="button"
      accessibilityLabel={item.label}
    >
      <Animated.View style={[styles.wheelItemInner, animatedStyle]}>
        <Text
          numberOfLines={1}
          style={[
            styles.wheelItemText,
            {
              color: textColor,
              textAlign,
            },
          ]}
        >
          {item.label}
        </Text>
      </Animated.View>
    </Pressable>
  );
}

interface WheelColumnProps<T extends string | number> {
  items: readonly WheelOption<T>[];
  selectedValue: T;
  onValueChange: (value: T) => void;
  flex?: number;
  align?: "left" | "center" | "right";
  textColor: string;
  accessibilityLabel?: string;
}

function WheelColumn<T extends string | number>({
  items,
  selectedValue,
  onValueChange,
  flex = 1,
  align = "center",
  textColor,
  accessibilityLabel,
}: WheelColumnProps<T>) {
  const listRef = useRef<FlatList<WheelOption<T>>>(null);
  const selectedIndex = Math.max(
    0,
    items.findIndex((item) => item.value === selectedValue),
  );
  const scrollY = useSharedValue(selectedIndex * ITEM_HEIGHT);
  const isUserScrolling = useRef(false);

  const scrollHandler = useAnimatedScrollHandler({
    onScroll: (event) => {
      scrollY.value = event.contentOffset.y;
    },
  });

  useEffect(() => {
    if (isUserScrolling.current) return;
    const targetOffset = selectedIndex * ITEM_HEIGHT;
    scrollY.value = targetOffset;
    listRef.current?.scrollToOffset({
      offset: targetOffset,
      animated: false,
    });
  }, [selectedIndex, items.length, scrollY]);

  const commitScrollIndex = useCallback(
    (offsetY: number) => {
      isUserScrolling.current = false;
      if (items.length === 0) return;
      const index = Math.min(
        items.length - 1,
        Math.max(0, Math.round(offsetY / ITEM_HEIGHT)),
      );
      const next = items[index];
      if (next && next.value !== selectedValue) {
        onValueChange(next.value);
      }
    },
    [items, onValueChange, selectedValue],
  );

  const handleMomentumEnd = useCallback(
    (e: NativeSyntheticEvent<NativeScrollEvent>) => {
      commitScrollIndex(e.nativeEvent.contentOffset.y);
    },
    [commitScrollIndex],
  );

  const handleScrollEndDrag = useCallback(
    (e: NativeSyntheticEvent<NativeScrollEvent>) => {
      const velocityY = e.nativeEvent.velocity?.y ?? 0;
      if (Math.abs(velocityY) < 0.05) {
        commitScrollIndex(e.nativeEvent.contentOffset.y);
      }
    },
    [commitScrollIndex],
  );

  const handleItemPress = useCallback(
    (index: number) => {
      const targetOffset = index * ITEM_HEIGHT;
      listRef.current?.scrollToOffset({
        offset: targetOffset,
        animated: true,
      });
      const next = items[index];
      if (next && next.value !== selectedValue) {
        onValueChange(next.value);
      }
    },
    [items, onValueChange, selectedValue],
  );

  return (
    <View style={{ flex, height: WHEEL_HEIGHT }}>
      <AnimatedFlatList
        ref={listRef}
        data={items as WheelOption<T>[]}
        keyExtractor={(item) => String(item.value)}
        showsVerticalScrollIndicator={false}
        snapToInterval={ITEM_HEIGHT}
        decelerationRate="fast"
        bounces
        nestedScrollEnabled
        accessibilityLabel={accessibilityLabel}
        initialScrollIndex={selectedIndex}
        getItemLayout={(_, index) => ({
          length: ITEM_HEIGHT,
          offset: ITEM_HEIGHT * index,
          index,
        })}
        contentContainerStyle={{
          paddingVertical: ITEM_HEIGHT * PADDING_ITEMS,
        }}
        onScrollBeginDrag={() => {
          isUserScrolling.current = true;
        }}
        onScroll={scrollHandler}
        scrollEventThrottle={16}
        onMomentumScrollEnd={handleMomentumEnd}
        onScrollEndDrag={handleScrollEndDrag}
        renderItem={({ item, index }) => (
          <WheelItem
            item={item}
            index={index}
            scrollY={scrollY}
            align={align}
            textColor={textColor}
            onPress={handleItemPress}
          />
        )}
      />
    </View>
  );
}

function getDaysInMonth(year: number, monthIndex: number): number {
  return new Date(year, monthIndex + 1, 0).getDate();
}

function clampDate(date: Date, min?: Date, max?: Date): Date {
  let time = date.getTime();
  if (min && time < min.getTime()) time = min.getTime();
  if (max && time > max.getTime()) time = max.getTime();
  return new Date(time);
}

function addOpacityToColor(color: string, alpha: number): string {
  // Theme colors in Orbis are hex (`#xxxxxx`) or `rgb(...)`
  if (color.startsWith("#")) {
    const hex = color.slice(1);
    const fullHex =
      hex.length === 3
        ? hex
            .split("")
            .map((c) => c + c)
            .join("")
        : hex;
    const r = Number.parseInt(fullHex.slice(0, 2), 16);
    const g = Number.parseInt(fullHex.slice(2, 4), 16);
    const b = Number.parseInt(fullHex.slice(4, 6), 16);
    if (!Number.isNaN(r) && !Number.isNaN(g) && !Number.isNaN(b)) {
      return `rgba(${r}, ${g}, ${b}, ${alpha})`;
    }
  }
  return color;
}

export function DateTimePickerDrawer({
  visible,
  value,
  mode = "date",
  title,
  confirmLabel,
  cancelLabel,
  minimumDate,
  maximumDate,
  minuteInterval = 1,
  use24Hour = false,
  onConfirm,
  onCancel,
}: DateTimePickerDrawerProps) {
  const theme = useTheme();
  const colorScheme = useColorScheme();
  const isDark = colorScheme === "dark";
  const { t, isArabic, locale } = useI18n();
  const insets = useSafeAreaInsets();
  const { height: windowHeight } = useWindowDimensions();
  const reduceMotion = useReducedMotion();

  const [shouldRender, setShouldRender] = useState(visible);
  const [draft, setDraft] = useState<Date>(() =>
    clampDate(value, minimumDate, maximumDate),
  );

  if (visible && !shouldRender) {
    setShouldRender(true);
    setDraft(clampDate(value, minimumDate, maximumDate));
  }

  const backdropOpacity = useSharedValue(0);
  const translateY = useSharedValue(windowHeight);

  // Animate drawer open/close
  useEffect(() => {
    if (visible) {
      if (reduceMotion) {
        backdropOpacity.value = 1;
        translateY.value = 0;
        return;
      }
      backdropOpacity.value = withTiming(1, {
        duration: 220,
        easing: Easing.out(Easing.cubic),
      });
      translateY.value = withSpring(0, {
        damping: 26,
        stiffness: 280,
        mass: 0.9,
      });
    } else if (shouldRender) {
      backdropOpacity.value = withTiming(0, {
        duration: reduceMotion ? 0 : 180,
        easing: Easing.in(Easing.cubic),
      });
      translateY.value = withTiming(
        windowHeight,
        {
          duration: reduceMotion ? 0 : 200,
          easing: Easing.in(Easing.cubic),
        },
        (finished) => {
          if (finished) {
            runOnJS(setShouldRender)(false);
          }
        },
      );
    }
  }, [
    visible,
    windowHeight,
    shouldRender,
    reduceMotion,
    backdropOpacity,
    translateY,
  ]);

  const backdropStyle = useAnimatedStyle(() => ({
    opacity: backdropOpacity.value,
  }));

  const sheetStyle = useAnimatedStyle(() => ({
    transform: [{ translateY: translateY.value }],
  }));

  const cardBg = isDark ? theme.cardElevated : theme.card;
  const cardBgTransparent = addOpacityToColor(cardBg, 0);
  const pillBg = isDark ? "rgba(255, 255, 255, 0.08)" : "rgba(0, 0, 0, 0.055)";

  // ── Date options ──────────────────────────────────────────────────────────
  const minYear = minimumDate ? minimumDate.getFullYear() : 1940;
  const maxYear = maximumDate
    ? maximumDate.getFullYear()
    : new Date().getFullYear() + 15;

  const yearOptions = useMemo<WheelOption<number>[]>(() => {
    const list: WheelOption<number>[] = [];
    for (let y = minYear; y <= maxYear; y++) {
      list.push({ value: y, label: String(y) });
    }
    return list;
  }, [minYear, maxYear]);

  const monthOptions = useMemo<WheelOption<number>[]>(() => {
    const formatter = new Intl.DateTimeFormat(locale, { month: "long" });
    return Array.from({ length: 12 }, (_, m) => ({
      value: m,
      label: formatter.format(new Date(2024, m, 1)),
    }));
  }, [locale]);

  const daysInCurrentMonth = getDaysInMonth(
    draft.getFullYear(),
    draft.getMonth(),
  );

  const dayOptions = useMemo<WheelOption<number>[]>(() => {
    return Array.from({ length: daysInCurrentMonth }, (_, i) => ({
      value: i + 1,
      label: String(i + 1),
    }));
  }, [daysInCurrentMonth]);

  // ── DateTime day-list options (for `mode === "datetime"`) ─────────────────
  const dateDayOptions = useMemo<WheelOption<string>[]>(() => {
    const base = new Date(draft);
    base.setHours(0, 0, 0, 0);
    const formatter = new Intl.DateTimeFormat(locale, {
      weekday: "short",
      month: "short",
      day: "numeric",
    });
    const list: WheelOption<string>[] = [];
    for (let offset = -60; offset <= 60; offset++) {
      const d = new Date(base);
      d.setDate(base.getDate() + offset);
      if (minimumDate) {
        const minDay = new Date(minimumDate);
        minDay.setHours(0, 0, 0, 0);
        if (d < minDay) continue;
      }
      if (maximumDate) {
        const maxDay = new Date(maximumDate);
        maxDay.setHours(0, 0, 0, 0);
        if (d > maxDay) continue;
      }
      const key = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
      list.push({ value: key, label: formatter.format(d) });
    }
    return list;
  }, [draft, locale, minimumDate, maximumDate]);

  const currentDateKey = `${draft.getFullYear()}-${String(draft.getMonth() + 1).padStart(2, "0")}-${String(draft.getDate()).padStart(2, "0")}`;

  // ── Time options ──────────────────────────────────────────────────────────
  const hourOptions = useMemo<WheelOption<number>[]>(() => {
    if (use24Hour) {
      return Array.from({ length: 24 }, (_, h) => ({
        value: h,
        label: String(h).padStart(2, "0"),
      }));
    }
    return Array.from({ length: 12 }, (_, i) => {
      const h = i === 0 ? 12 : i;
      return { value: h, label: String(h) };
    });
  }, [use24Hour]);

  const step = Math.max(1, Math.min(30, minuteInterval));
  const minuteOptions = useMemo<WheelOption<number>[]>(() => {
    const list: WheelOption<number>[] = [];
    for (let m = 0; m < 60; m += step) {
      list.push({ value: m, label: String(m).padStart(2, "0") });
    }
    return list;
  }, [step]);

  const periodOptions = useMemo<WheelOption<"AM" | "PM">[]>(() => {
    return [
      { value: "AM", label: isArabic ? "ص" : "AM" },
      { value: "PM", label: isArabic ? "م" : "PM" },
    ];
  }, [isArabic]);

  // Derived time state
  const rawHours = draft.getHours();
  const selectedPeriod: "AM" | "PM" = rawHours >= 12 ? "PM" : "AM";
  const selectedHour12 = rawHours % 12 === 0 ? 12 : rawHours % 12;
  const selectedMinute = Math.floor(draft.getMinutes() / step) * step;

  // ── Updaters ──────────────────────────────────────────────────────────────
  const updateDatePart = useCallback(
    (part: "year" | "month" | "day", nextVal: number) => {
      setDraft((prev) => {
        const nextYear = part === "year" ? nextVal : prev.getFullYear();
        const nextMonth = part === "month" ? nextVal : prev.getMonth();
        const maxDays = getDaysInMonth(nextYear, nextMonth);
        const nextDay = Math.min(
          part === "day" ? nextVal : prev.getDate(),
          maxDays,
        );
        const updated = new Date(
          nextYear,
          nextMonth,
          nextDay,
          prev.getHours(),
          prev.getMinutes(),
          0,
          0,
        );
        return clampDate(updated, minimumDate, maximumDate);
      });
    },
    [minimumDate, maximumDate],
  );

  const updateDateTimeDay = useCallback(
    (dateKey: string) => {
      const [y, m, d] = dateKey.split("-").map(Number);
      if (!y || !m || !d) return;
      setDraft((prev) => {
        const updated = new Date(
          y,
          m - 1,
          d,
          prev.getHours(),
          prev.getMinutes(),
          0,
          0,
        );
        return clampDate(updated, minimumDate, maximumDate);
      });
    },
    [minimumDate, maximumDate],
  );

  const updateTimePart = useCallback(
    (part: "hour" | "minute" | "period", nextVal: number | "AM" | "PM") => {
      setDraft((prev) => {
        const updated = new Date(prev);
        if (part === "minute" && typeof nextVal === "number") {
          updated.setMinutes(nextVal, 0, 0);
        } else if (part === "hour" && typeof nextVal === "number") {
          if (use24Hour) {
            updated.setHours(nextVal);
          } else {
            const isPM = prev.getHours() >= 12;
            const h24 =
              nextVal === 12 ? (isPM ? 12 : 0) : isPM ? nextVal + 12 : nextVal;
            updated.setHours(h24);
          }
        } else if (part === "period" && typeof nextVal === "string") {
          const curH = prev.getHours();
          if (nextVal === "AM" && curH >= 12) {
            updated.setHours(curH - 12);
          } else if (nextVal === "PM" && curH < 12) {
            updated.setHours(curH + 12);
          }
        }
        return clampDate(updated, minimumDate, maximumDate);
      });
    },
    [use24Hour, minimumDate, maximumDate],
  );

  const defaultTitle =
    mode === "time"
      ? isArabic
        ? "اختر الوقت"
        : "Select Time"
      : mode === "datetime"
        ? isArabic
          ? "اختر التاريخ والوقت"
          : "Select Date & Time"
        : isArabic
          ? "اختر التاريخ"
          : "Select Date";

  const resolvedTitle = title ?? defaultTitle;
  const resolvedConfirm = confirmLabel ?? t("common_confirm");
  const resolvedCancel = cancelLabel ?? t("common_cancel");

  if (!shouldRender) return null;

  return (
    <Modal
      transparent
      visible={shouldRender}
      animationType="none"
      statusBarTranslucent
      onRequestClose={onCancel}
    >
      <View
        className={isDark ? "dark" : undefined}
        style={[styles.modalRoot, { direction: isArabic ? "rtl" : "ltr" }]}
      >
        {/* Dimmed Backdrop */}
        <Animated.View style={[styles.backdrop, backdropStyle]}>
          <Pressable
            style={StyleSheet.absoluteFill}
            onPress={onCancel}
            accessibilityRole="button"
            accessibilityLabel={resolvedCancel}
          />
        </Animated.View>

        {/* Bottom Floating Drawer Cards */}
        <Animated.View
          style={[
            styles.sheetWrapper,
            { paddingBottom: Math.max(insets.bottom, 12) },
            sheetStyle,
          ]}
        >
          {/* Main Wheel Card */}
          <View
            style={[
              styles.mainCard,
              {
                backgroundColor: cardBg,
                borderColor: theme.border,
              },
            ]}
          >
            {/* Title */}
            <View style={styles.header}>
              <Text
                className="text-center font-sans text-sm font-medium"
                style={{ color: theme.mutedForeground }}
              >
                {resolvedTitle}
              </Text>
            </View>

            {/* Wheel Area */}
            <View style={styles.wheelContainer}>
              {/* Center Selection Highlight Pill */}
              <View
                pointerEvents="none"
                style={[styles.selectionPill, { backgroundColor: pillBg }]}
              />

              {/* Columns */}
              <View
                style={[
                  styles.columnsRow,
                  { direction: isArabic ? "rtl" : "ltr" },
                ]}
              >
                {mode === "date" && (
                  <>
                    <WheelColumn
                      items={monthOptions}
                      selectedValue={draft.getMonth()}
                      onValueChange={(m) => updateDatePart("month", m)}
                      flex={1.7}
                      align="center"
                      textColor={theme.foreground}
                    />
                    <WheelColumn
                      items={dayOptions}
                      selectedValue={draft.getDate()}
                      onValueChange={(d) => updateDatePart("day", d)}
                      flex={0.85}
                      align="center"
                      textColor={theme.foreground}
                    />
                    <WheelColumn
                      items={yearOptions}
                      selectedValue={draft.getFullYear()}
                      onValueChange={(y) => updateDatePart("year", y)}
                      flex={1.15}
                      align="center"
                      textColor={theme.foreground}
                    />
                  </>
                )}

                {mode === "time" && (
                  <>
                    <WheelColumn
                      items={hourOptions}
                      selectedValue={use24Hour ? rawHours : selectedHour12}
                      onValueChange={(h) => updateTimePart("hour", h)}
                      flex={1}
                      align="center"
                      textColor={theme.foreground}
                    />
                    <WheelColumn
                      items={minuteOptions}
                      selectedValue={selectedMinute}
                      onValueChange={(m) => updateTimePart("minute", m)}
                      flex={1}
                      align="center"
                      textColor={theme.foreground}
                    />
                    {!use24Hour && (
                      <WheelColumn
                        items={periodOptions}
                        selectedValue={selectedPeriod}
                        onValueChange={(p) => updateTimePart("period", p)}
                        flex={1}
                        align="center"
                        textColor={theme.foreground}
                      />
                    )}
                  </>
                )}

                {mode === "datetime" && (
                  <>
                    <WheelColumn
                      items={dateDayOptions}
                      selectedValue={currentDateKey}
                      onValueChange={updateDateTimeDay}
                      flex={2}
                      align="center"
                      textColor={theme.foreground}
                    />
                    <WheelColumn
                      items={hourOptions}
                      selectedValue={use24Hour ? rawHours : selectedHour12}
                      onValueChange={(h) => updateTimePart("hour", h)}
                      flex={0.75}
                      align="center"
                      textColor={theme.foreground}
                    />
                    <WheelColumn
                      items={minuteOptions}
                      selectedValue={selectedMinute}
                      onValueChange={(m) => updateTimePart("minute", m)}
                      flex={0.75}
                      align="center"
                      textColor={theme.foreground}
                    />
                    {!use24Hour && (
                      <WheelColumn
                        items={periodOptions}
                        selectedValue={selectedPeriod}
                        onValueChange={(p) => updateTimePart("period", p)}
                        flex={0.75}
                        align="center"
                        textColor={theme.foreground}
                      />
                    )}
                  </>
                )}
              </View>

              {/* Top & Bottom Fade Gradients */}
              <LinearGradient
                pointerEvents="none"
                colors={[cardBg, cardBgTransparent]}
                style={styles.topGradient}
              />
              <LinearGradient
                pointerEvents="none"
                colors={[cardBgTransparent, cardBg]}
                style={styles.bottomGradient}
              />
            </View>

            {/* Hairline Divider */}
            <View style={[styles.divider, { backgroundColor: theme.border }]} />

            {/* Confirm Action */}
            <Pressable
              onPress={() => onConfirm(draft)}
              android_ripple={{ color: theme.primaryLight }}
              style={({ pressed }) => [
                styles.actionButton,
                pressed && { opacity: 0.7 },
              ]}
              accessibilityRole="button"
              accessibilityLabel={resolvedConfirm}
            >
              <Text
                className="font-sans text-[17px] font-semibold"
                style={{ color: theme.primary }}
              >
                {resolvedConfirm}
              </Text>
            </Pressable>
          </View>

          {/* Separated Cancel Card */}
          <View
            style={[
              styles.cancelCard,
              {
                backgroundColor: cardBg,
                borderColor: theme.border,
              },
            ]}
          >
            <Pressable
              onPress={onCancel}
              android_ripple={{ color: theme.muted }}
              style={({ pressed }) => [
                styles.actionButton,
                pressed && { opacity: 0.7 },
              ]}
              accessibilityRole="button"
              accessibilityLabel={resolvedCancel}
            >
              <Text
                className="font-sans text-[17px] font-semibold"
                style={{ color: theme.primary }}
              >
                {resolvedCancel}
              </Text>
            </Pressable>
          </View>
        </Animated.View>
      </View>
    </Modal>
  );
}

// ── Reusable Form Field Trigger ───────────────────────────────────────────────

export interface DateTimePickerFieldProps {
  label?: string;
  placeholder?: string;
  error?: string | null;
  hint?: string;
  value?: Date | string | null;
  mode?: DateTimePickerMode;
  title?: string;
  minimumDate?: Date;
  maximumDate?: Date;
  minuteInterval?: number;
  use24Hour?: boolean;
  disabled?: boolean;
  containerStyle?: ViewStyle;
  onChange: (date: Date) => void;
}

function parseValueToDate(value?: Date | string | null): Date {
  if (value instanceof Date && !Number.isNaN(value.getTime())) {
    return value;
  }
  if (typeof value === "string" && value.trim()) {
    const parsed = new Date(
      /^\d{4}-\d{2}-\d{2}$/.test(value.trim())
        ? `${value.trim()}T00:00:00`
        : value.trim(),
    );
    if (!Number.isNaN(parsed.getTime())) {
      return parsed;
    }
  }
  return new Date();
}

export function DateTimePickerField({
  label,
  placeholder,
  error,
  hint,
  value,
  mode = "date",
  title,
  minimumDate,
  maximumDate,
  minuteInterval = 1,
  use24Hour = false,
  disabled = false,
  containerStyle,
  onChange,
}: DateTimePickerFieldProps) {
  const [open, setOpen] = useState(false);
  const theme = useTheme();
  const colorScheme = useColorScheme();
  const isDark = colorScheme === "dark";
  const { locale, isArabic } = useI18n();

  const hasValue = Boolean(
    value instanceof Date
      ? !Number.isNaN(value.getTime())
      : typeof value === "string" && value.trim().length > 0,
  );
  const resolvedDate = useMemo(() => parseValueToDate(value), [value]);

  const formattedDisplay = useMemo(() => {
    if (!hasValue) return "";
    if (mode === "time") {
      return new Intl.DateTimeFormat(locale, {
        hour: "numeric",
        minute: "2-digit",
        hour12: !use24Hour,
      }).format(resolvedDate);
    }
    if (mode === "datetime") {
      return new Intl.DateTimeFormat(locale, {
        year: "numeric",
        month: "short",
        day: "numeric",
        hour: "numeric",
        minute: "2-digit",
        hour12: !use24Hour,
      }).format(resolvedDate);
    }
    return new Intl.DateTimeFormat(locale, {
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
    }).format(resolvedDate);
  }, [hasValue, mode, locale, use24Hour, resolvedDate]);

  const IconComponent = mode === "time" ? Clock : Calendar;

  return (
    <View className="w-full gap-1" style={containerStyle}>
      {label ? (
        <Text className="mb-0.5 text-start text-sm leading-5 font-semibold text-foreground">
          {label}
        </Text>
      ) : null}

      <Pressable
        disabled={disabled}
        onPress={() => setOpen(true)}
        accessibilityRole="button"
        accessibilityLabel={label ?? placeholder ?? title}
        className={`min-h-12 flex-row items-center justify-between rounded-md border px-3.5 ${
          error ? "border-error" : "border-border"
        } ${isDark ? "bg-background-element" : "bg-background"} ${
          disabled ? "opacity-50" : ""
        }`}
      >
        <Text
          numberOfLines={1}
          className="flex-1 py-2.5 font-sans text-[16px] leading-5"
          style={{
            color: hasValue ? theme.foreground : theme.textMuted,
            textAlign: isArabic ? "right" : "left",
          }}
        >
          {hasValue
            ? formattedDisplay
            : (placeholder ??
              (mode === "time"
                ? "--:--"
                : mode === "datetime"
                  ? "YYYY-MM-DD --:--"
                  : "MM/DD/YYYY"))}
        </Text>
        <View className="ms-2 items-center justify-center">
          <IconComponent size={18} color={theme.mutedForeground} />
        </View>
      </Pressable>

      {error ? (
        <Text className="text-start text-xs font-medium text-error">
          {error}
        </Text>
      ) : hint ? (
        <Text className="text-start text-xs text-muted-foreground">{hint}</Text>
      ) : null}

      <DateTimePickerDrawer
        visible={open}
        value={resolvedDate}
        mode={mode}
        title={title ?? label}
        minimumDate={minimumDate}
        maximumDate={maximumDate}
        minuteInterval={minuteInterval}
        use24Hour={use24Hour}
        onCancel={() => setOpen(false)}
        onConfirm={(selected) => {
          setOpen(false);
          onChange(selected);
        }}
      />
    </View>
  );
}

const styles = StyleSheet.create({
  modalRoot: {
    flex: 1,
    justifyContent: "flex-end",
  },
  backdrop: {
    position: "absolute",
    top: 0,
    right: 0,
    bottom: 0,
    left: 0,
    backgroundColor: "rgba(0, 0, 0, 0.45)",
  },
  sheetWrapper: {
    paddingHorizontal: 12,
  },
  mainCard: {
    borderRadius: 20,
    borderWidth: StyleSheet.hairlineWidth,
    overflow: "hidden",
  },
  header: {
    paddingTop: 14,
    paddingBottom: 6,
    paddingHorizontal: 16,
    alignItems: "center",
  },
  wheelContainer: {
    height: WHEEL_HEIGHT,
    position: "relative",
    justifyContent: "center",
  },
  selectionPill: {
    position: "absolute",
    top: ITEM_HEIGHT * PADDING_ITEMS,
    left: 12,
    right: 12,
    height: ITEM_HEIGHT,
    borderRadius: 10,
  },
  columnsRow: {
    flexDirection: "row",
    alignItems: "center",
    paddingHorizontal: 16,
    height: WHEEL_HEIGHT,
  },
  wheelItemPressable: {
    height: ITEM_HEIGHT,
    justifyContent: "center",
    paddingHorizontal: 4,
  },
  wheelItemInner: {
    justifyContent: "center",
  },
  wheelItemText: {
    fontFamily: "Rubik",
    fontSize: 20,
    lineHeight: 26,
    fontWeight: "500",
  },
  topGradient: {
    position: "absolute",
    top: 0,
    left: 0,
    right: 0,
    height: ITEM_HEIGHT * 2.2,
  },
  bottomGradient: {
    position: "absolute",
    bottom: 0,
    left: 0,
    right: 0,
    height: ITEM_HEIGHT * 2.2,
  },
  divider: {
    height: StyleSheet.hairlineWidth,
    width: "100%",
  },
  actionButton: {
    height: 54,
    alignItems: "center",
    justifyContent: "center",
  },
  cancelCard: {
    marginTop: 8,
    borderRadius: 20,
    borderWidth: StyleSheet.hairlineWidth,
    overflow: "hidden",
  },
});
