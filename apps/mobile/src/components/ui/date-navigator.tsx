/**
 * @module @orbis/mobile/components/ui/date-navigator
 *
 * Reusable, RTL-aware Date Navigator component with 44pt+ touch targets,
 * directional chevrons, Today badge/shortcut, and calendar picker trigger.
 */

import { Calendar, ChevronLeft, ChevronRight } from "@orbis/icons/native";
import React, { memo } from "react";
import { Pressable, View } from "react-native";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";

export interface DateNavigatorProps {
  dateLabel: string;
  isToday?: boolean;
  onPreviousDay: () => void;
  onNextDay: () => void;
  onOpenPicker: () => void;
  onJumpToToday?: () => void;
}

export const DateNavigator = memo(function DateNavigator({
  dateLabel,
  isToday = false,
  onPreviousDay,
  onNextDay,
  onOpenPicker,
  onJumpToToday,
}: DateNavigatorProps) {
  const theme = useTheme();
  const { t, isArabic } = useI18n();

  const PrevIcon = isArabic ? ChevronRight : ChevronLeft;
  const NextIcon = isArabic ? ChevronLeft : ChevronRight;

  return (
    <View className="flex-row items-center gap-2">
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={t("teacher_previous_day")}
        onPress={onPreviousDay}
        className="h-11 w-11 items-center justify-center rounded-md border border-border bg-card active:opacity-80"
      >
        <PrevIcon size={18} color={theme.foreground} />
      </Pressable>

      <Pressable
        accessibilityRole="button"
        accessibilityLabel={dateLabel}
        onPress={onOpenPicker}
        className="min-h-11 flex-1 flex-row items-center justify-center gap-2 rounded-md border border-border bg-card px-3 active:opacity-80"
      >
        <Calendar size={16} color={theme.primary} />
        <Text
          numberOfLines={1}
          className="text-sm font-semibold text-foreground"
        >
          {dateLabel}
        </Text>
        {isToday ? (
          <View className="rounded-sm bg-primary/15 px-1.5 py-0.5">
            <Text className="text-xs font-semibold text-primary">
              {t("teacher_today")}
            </Text>
          </View>
        ) : null}
      </Pressable>

      {!isToday && onJumpToToday ? (
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={t("teacher_today")}
          onPress={onJumpToToday}
          className="h-11 items-center justify-center rounded-md border border-border bg-card px-2.5 active:opacity-80"
        >
          <Text className="text-xs font-semibold text-primary">
            {t("teacher_today")}
          </Text>
        </Pressable>
      ) : null}

      <Pressable
        accessibilityRole="button"
        accessibilityLabel={t("teacher_next_day")}
        onPress={onNextDay}
        className="h-11 w-11 items-center justify-center rounded-md border border-border bg-card active:opacity-80"
      >
        <NextIcon size={18} color={theme.foreground} />
      </Pressable>
    </View>
  );
});
