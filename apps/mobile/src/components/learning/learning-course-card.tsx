import React from "react";
import { Pressable, View } from "react-native";
import { NavigationChevron } from "@/components/ui/navigation-chevron";
import { Text } from "@/components/ui/text";
import { useColorScheme } from "@/hooks/use-color-scheme";
import { useTheme } from "@/hooks/use-theme";
import type { MobileCourse } from "@/lib/api/learning";
import { useI18n } from "@/lib/i18n";

const SUBJECT_FALLBACK_COLORS = [
  "#0EA5E9",
  "#F59E0B",
  "#8B5CF6",
  "#10B981",
  "#EC4899",
  "#6366F1",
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

export interface LearningCourseCardProps {
  course: MobileCourse;
  index: number;
  fallbackColor?: string;
  onPress: (course: MobileCourse) => void;
}

export function LearningCourseCard({
  course,
  index,
  fallbackColor,
  onPress,
}: LearningCourseCardProps) {
  const theme = useTheme();
  const isDark = useColorScheme() === "dark";
  const { t, isArabic, formatNumber } = useI18n();

  const title = isArabic && course.title_ar ? course.title_ar : course.title;
  const subjectLabel =
    isArabic && course.subject_name_ar
      ? course.subject_name_ar
      : course.subject_name;
  const rawColor = course.subject_color || fallbackColor;
  const accentColor =
    rawColor && rawColor.startsWith("#")
      ? rawColor
      : SUBJECT_FALLBACK_COLORS[index % SUBJECT_FALLBACK_COLORS.length];
  const tintedBg =
    colorWithAlpha(accentColor, isDark ? 0.2 : 0.16) ?? theme.card;
  const trackBg =
    colorWithAlpha(accentColor, isDark ? 0.28 : 0.22) ?? theme.muted;

  const lessonCount = course.lesson_count ?? 0;
  const completedCount = course.completed_lesson_count ?? 0;
  const progressPct = Math.min(100, Math.max(0, course.progress_pct ?? 0));

  const metaParts = [
    subjectLabel,
    typeof course.module_count === "number" && course.module_count > 0
      ? `${formatNumber(course.module_count)} ${t("learning_modules_count")}`
      : null,
    lessonCount > 0
      ? completedCount > 0
        ? `${formatNumber(completedCount)}/${formatNumber(lessonCount)} ${t("learning_tab_lessons")}`
        : `${formatNumber(lessonCount)} ${t("learning_tab_lessons")}`
      : null,
    typeof course.assignment_count === "number" && course.assignment_count > 0
      ? `${formatNumber(course.assignment_count)} ${t("learning_tab_assignments")}`
      : null,
    typeof course.quiz_count === "number" && course.quiz_count > 0
      ? `${formatNumber(course.quiz_count)} ${t("learning_tab_quizzes")}`
      : null,
  ].filter(Boolean);

  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={title}
      onPress={() => onPress(course)}
      className="overflow-hidden rounded-2xl px-4 py-3.5 active:opacity-90"
      style={{ backgroundColor: tintedBg }}
    >
      <View className="flex-row items-center justify-between gap-3">
        <View className="min-w-0 flex-1 gap-1">
          <View className="flex-row items-center gap-2.5">
            <View
              className="h-2.5 w-2.5 shrink-0 rounded-full"
              style={{ backgroundColor: accentColor }}
            />
            <Text
              numberOfLines={1}
              className="min-w-0 flex-1 text-start text-[15px] font-bold text-foreground"
            >
              {title}
            </Text>
          </View>

          {course.description ? (
            <Text
              numberOfLines={2}
              className="ps-5 text-start text-xs text-muted-foreground"
            >
              {course.description}
            </Text>
          ) : null}

          {metaParts.length > 0 ? (
            <Text
              numberOfLines={1}
              className="ps-5 text-start text-xs font-medium text-muted-foreground"
            >
              {metaParts.join(" · ")}
            </Text>
          ) : null}
        </View>

        <NavigationChevron size={16} color={theme.mutedForeground} />
      </View>

      {lessonCount > 0 ? (
        <View className="mt-2.5 flex-row items-center gap-2.5 ps-5">
          <View
            className="h-1.5 flex-1 overflow-hidden rounded-full"
            style={{ backgroundColor: trackBg }}
          >
            <View
              className="h-full rounded-full"
              style={{
                width: `${progressPct}%`,
                backgroundColor: accentColor,
              }}
            />
          </View>
          <Text className="font-mono text-[11px] font-semibold text-foreground/80">
            {formatNumber(progressPct)}%
          </Text>
        </View>
      ) : null}
    </Pressable>
  );
}
