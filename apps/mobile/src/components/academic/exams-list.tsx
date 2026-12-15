/**
 * @module @orbis/mobile/components/academic/exams-list
 *
 * Reusable Exams List component with subject colors, hall/room metadata, and status badges.
 */

import { Clock } from "@orbis/icons/native";
import React from "react";
import { View } from "react-native";
import { Badge } from "@/components/ui/badge";
import { EmptyState } from "@/components/ui/empty-state";
import { Text } from "@/components/ui/text";
import type { StudentExamItem } from "@/hooks/use-api-queries";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";

export interface ExamsListProps {
  items: readonly StudentExamItem[];
  emptyTitle: string;
}

export function ExamsList({ items, emptyTitle }: ExamsListProps) {
  const theme = useTheme();
  const { t, isArabic, formatDate } = useI18n();

  if (items.length === 0) {
    return (
      <EmptyState
        title={emptyTitle}
        icon={<Clock size={28} color={theme.mutedForeground} />}
      />
    );
  }

  return (
    <View className="gap-2.5">
      {items.map(({ schedule, session, subject }) => {
        const subjectTitle =
          (isArabic ? subject?.name_ar : subject?.name) ||
          subject?.name ||
          (isArabic ? session?.name_ar : session?.name) ||
          session?.name ||
          t("student_exams");

        const subjectColor = subject?.color || theme.primary;
        const sessionStatus = session?.status ?? "scheduled";

        return (
          <View
            key={schedule.id}
            className="flex-row items-center justify-between gap-3 rounded-md border border-border bg-card px-four py-3"
          >
            <View className="min-w-0 flex-1 gap-1">
              <View className="flex-row items-center gap-2">
                <View
                  className="h-2.5 w-2.5 shrink-0 rounded-full"
                  style={{ backgroundColor: subjectColor }}
                />
                <Text
                  numberOfLines={1}
                  className="flex-1 text-sm font-semibold text-foreground"
                >
                  {subjectTitle}
                </Text>
              </View>

              <Text className="text-xs text-muted-foreground">
                {formatDate(schedule.exam_date)} · {schedule.start_time} –{" "}
                {schedule.end_time}
              </Text>
            </View>

            <Badge
              variant={
                sessionStatus === "completed"
                  ? "success"
                  : sessionStatus === "active"
                    ? "info"
                    : "secondary"
              }
              size="sm"
            >
              {sessionStatus}
            </Badge>
          </View>
        );
      })}
    </View>
  );
}
