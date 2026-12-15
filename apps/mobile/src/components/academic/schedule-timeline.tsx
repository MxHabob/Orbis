/**
 * @module @orbis/mobile/components/academic/schedule-timeline
 *
 * Reusable Subject-Colored Schedule Timeline component for Student & Class screens.
 * Collapsed state: clean day-strip + compact pastel subject pills with start time.
 * Expanded state (on tap): smoothly reveals time range, period/slot, room/floor,
 * weekly hours, subject code, and optional role-specific action.
 */

import { Calendar, Clock } from "@orbis/icons/native";
import React, { useMemo, useState } from "react";
import {
  LayoutAnimation,
  Platform,
  Pressable,
  UIManager,
  View,
} from "react-native";
import { EmptyState } from "@/components/ui/empty-state";
import { Text } from "@/components/ui/text";
import { useColorScheme } from "@/hooks/use-color-scheme";
import type { StudentScheduleItem } from "@/hooks/use-api-queries";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";
import type { TranslationKey } from "@/lib/i18n/types";

if (
  Platform.OS === "android" &&
  UIManager.setLayoutAnimationEnabledExperimental
) {
  UIManager.setLayoutAnimationEnabledExperimental(true);
}

const DAY_KEYS: Record<number, TranslationKey> = {
  1: "student_schedule_day_1",
  2: "student_schedule_day_2",
  3: "student_schedule_day_3",
  4: "student_schedule_day_4",
  5: "student_schedule_day_5",
  6: "student_schedule_day_6",
  7: "student_schedule_day_7",
};

const WEEK_ORDER = [7, 1, 2, 3, 4, 5, 6];

const SUBJECT_FALLBACK_COLORS = [
  "#0EA5E9", // sky
  "#F59E0B", // amber
  "#8B5CF6", // violet
  "#10B981", // emerald
  "#EC4899", // pink
  "#6366F1", // indigo
];

function colorWithAlpha(hex: string, alpha: number): string | null {
  if (!hex.startsWith("#")) return null;
  const raw = hex.slice(1);
  const full =
    raw.length === 3
      ? raw
          .split("")
          .map((c) => c + c)
          .join("")
      : raw;
  if (full.length !== 6) return null;
  const r = Number.parseInt(full.slice(0, 2), 16);
  const g = Number.parseInt(full.slice(2, 4), 16);
  const b = Number.parseInt(full.slice(4, 6), 16);
  if (Number.isNaN(r) || Number.isNaN(g) || Number.isNaN(b)) return null;
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

export interface ScheduleTimelineProps {
  items: readonly StudentScheduleItem[];
  emptyTitle: string;
  renderExpandedAction?: (item: StudentScheduleItem) => React.ReactNode;
}

export function ScheduleTimeline({
  items,
  emptyTitle,
  renderExpandedAction,
}: ScheduleTimelineProps) {
  const theme = useTheme();
  const isDark = useColorScheme() === "dark";
  const { t, l, formatNumber, formatTime } = useI18n();

  const availableDays = useMemo(() => {
    const daysSet = new Set<number>();
    for (const item of items) {
      const d = item.timeSlot.day_of_week;
      if (d >= 1 && d <= 7) daysSet.add(d);
    }
    const list = daysSet.size > 0 ? [...daysSet] : [1, 2, 3, 4, 5];
    return list.sort((a, b) => WEEK_ORDER.indexOf(a) - WEEK_ORDER.indexOf(b));
  }, [items]);

  const todayDayOfWeek = new Date().getDay() + 1;
  const [selectedDayOfWeek, setSelectedDayOfWeek] = useState<number>(() =>
    availableDays.includes(todayDayOfWeek)
      ? todayDayOfWeek
      : (availableDays[0] ?? 1),
  );
  const [expandedLessonId, setExpandedLessonId] = useState<string | null>(null);

  const activeDayOfWeek = availableDays.includes(selectedDayOfWeek)
    ? selectedDayOfWeek
    : (availableDays[0] ?? 1);
  const dayLessons = items.filter(
    (item) => item.timeSlot.day_of_week === activeDayOfWeek,
  );

  const toggleLesson = (lessonId: string) => {
    LayoutAnimation.configureNext(LayoutAnimation.Presets.easeInEaseOut);
    setExpandedLessonId((prev) => (prev === lessonId ? null : lessonId));
  };

  return (
    <View className="gap-3">
      {/* Clean Minimal Day Strip */}
      <View className="flex-row items-center justify-between px-1">
        {availableDays.map((day) => {
          const dayKey = DAY_KEYS[day] ?? "student_schedule_day_1";
          const selected = day === activeDayOfWeek;
          return (
            <Pressable
              key={day}
              accessibilityRole="tab"
              accessibilityState={{ selected }}
              onPress={() => {
                LayoutAnimation.configureNext(
                  LayoutAnimation.Presets.easeInEaseOut,
                );
                setSelectedDayOfWeek(day);
                setExpandedLessonId(null);
              }}
              className="min-h-11 flex-1 items-center justify-center gap-1.5"
            >
              <Text
                numberOfLines={1}
                className="text-center text-xs"
                style={{
                  color: selected ? theme.destructive : theme.mutedForeground,
                  fontWeight: selected ? "700" : "500",
                }}
              >
                {t(dayKey)}
              </Text>
              <View
                className="h-1.5 w-1.5 rounded-full"
                style={{
                  backgroundColor: selected ? theme.destructive : "transparent",
                }}
              />
            </Pressable>
          );
        })}
      </View>

      {/* Lesson Count */}
      {dayLessons.length > 0 ? (
        <Text className="px-1 text-xs font-medium text-muted-foreground">
          {t("schedule_lessons_count", {
            count: formatNumber(dayLessons.length),
          })}
        </Text>
      ) : null}

      {/* Subject-Colored Lesson Pills (Tap to Expand) */}
      {dayLessons.length === 0 ? (
        <EmptyState
          title={emptyTitle}
          icon={<Calendar size={28} color={theme.mutedForeground} />}
        />
      ) : (
        <View className="gap-2">
          {dayLessons.map((item, idx) => {
            const { lesson, timeSlot, sectionSubject, subject, room } = item;
            const subjectColor =
              subject?.color && subject.color.startsWith("#")
                ? subject.color
                : SUBJECT_FALLBACK_COLORS[idx % SUBJECT_FALLBACK_COLORS.length];

            const isExpanded = expandedLessonId === lesson.id;
            const tintedBg =
              colorWithAlpha(
                subjectColor,
                isExpanded ? (isDark ? 0.28 : 0.22) : isDark ? 0.2 : 0.16,
              ) ?? theme.card;

            const subjectTitle =
              l(subject?.name_ar, subject?.name) ||
              l(timeSlot.name_ar, timeSlot.name) ||
              "";
            const slotName = l(timeSlot.name_ar, timeSlot.name);
            const roomName = room ? l(room.name_ar, room.name) : "";
            const floorLabel =
              room?.floor != null
                ? t("schedule_floor", { floor: formatNumber(room.floor) })
                : "";
            const totalHours =
              (sectionSubject?.theory_hours ?? 0) +
              (sectionSubject?.practical_hours ?? 0);

            const startTime = formatTime(timeSlot.start_time);
            const endTime = formatTime(timeSlot.end_time);

            return (
              <Pressable
                key={lesson.id}
                accessibilityRole="button"
                accessibilityState={{ expanded: isExpanded }}
                onPress={() => toggleLesson(lesson.id)}
                className={`overflow-hidden rounded-2xl px-4 active:opacity-90 ${
                  isExpanded ? "py-4" : "min-h-[52px] justify-center py-3.5"
                }`}
                style={{ backgroundColor: tintedBg }}
              >
                {/* Main Row: Dot + Subject Name + Time */}
                <View className="flex-row items-center justify-between gap-3">
                  <View className="min-w-0 flex-1 flex-row items-center gap-2.5">
                    <View
                      className="h-2 w-2 shrink-0 rounded-full"
                      style={{ backgroundColor: subjectColor }}
                    />
                    <Text
                      numberOfLines={isExpanded ? 2 : 1}
                      className="min-w-0 flex-1 text-start text-[15px] font-bold text-foreground"
                    >
                      {subjectTitle}
                    </Text>
                  </View>

                  <Text className="font-mono text-xs font-medium text-muted-foreground">
                    {isExpanded ? `${startTime} – ${endTime}` : startTime}
                  </Text>
                </View>

                {/* Expanded Details (Only renders fields returned for this org/lesson) */}
                {isExpanded ? (
                  <View className="mt-3 gap-2.5">
                    <View className="flex-row flex-wrap items-center gap-x-4 gap-y-2">
                      {slotName ? (
                        <View className="gap-0.5">
                          <Text className="text-[11px] font-medium text-muted-foreground">
                            {t("schedule_period")}
                          </Text>
                          <Text className="text-xs font-semibold text-foreground">
                            {slotName}
                          </Text>
                        </View>
                      ) : null}

                      {roomName ? (
                        <View className="gap-0.5">
                          <Text className="text-[11px] font-medium text-muted-foreground">
                            {t("schedule_room")}
                          </Text>
                          <Text className="text-xs font-semibold text-foreground">
                            {floorLabel
                              ? `${roomName} · ${floorLabel}`
                              : roomName}
                          </Text>
                        </View>
                      ) : null}

                      {subject?.code ? (
                        <View className="gap-0.5">
                          <Text className="text-[11px] font-medium text-muted-foreground">
                            #
                          </Text>
                          <Text className="font-mono text-xs font-semibold text-foreground">
                            {subject.code}
                          </Text>
                        </View>
                      ) : null}

                      {totalHours > 0 ? (
                        <View className="flex-row items-center gap-1 self-end pb-0.5">
                          <Clock size={12} color={theme.mutedForeground} />
                          <Text className="text-xs font-medium text-muted-foreground">
                            {t("schedule_hours_summary", {
                              hours: formatNumber(totalHours),
                            })}
                          </Text>
                        </View>
                      ) : null}
                    </View>

                    {renderExpandedAction ? (
                      <View className="flex-row items-center justify-end pt-1">
                        {renderExpandedAction(item)}
                      </View>
                    ) : null}
                  </View>
                ) : null}
              </Pressable>
            );
          })}
        </View>
      )}
    </View>
  );
}
