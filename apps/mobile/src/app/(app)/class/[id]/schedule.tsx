/**
 * @module @orbis/mobile/app/(app)/class/[id]/schedule
 *
 * Teacher Class Schedule powered by reusable <ScheduleTimeline />.
 */

import { useLocalSearchParams, useRouter } from "expo-router";
import { ScheduleTimeline } from "@/components/academic/schedule-timeline";
import { StudentRecordLayout } from "@/components/student-record-layout";
import { Button } from "@/components/ui/button";
import {
  useClassScheduleQuery,
  useTeacherClassDataQuery,
} from "@/hooks/use-api-queries";
import { useI18n } from "@/lib/i18n";
import { useEffectiveContext } from "@/providers/effective-context";

export default function ClassScheduleScreen() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const classId = typeof id === "string" ? id : undefined;
  const router = useRouter();
  const { t, isArabic } = useI18n();
  const { hasPermission } = useEffectiveContext();
  const classQuery = useTeacherClassDataQuery(classId);
  const scheduleQuery = useClassScheduleQuery(classId);
  const canMarkAttendance = hasPermission("attendance:write");

  const getNextLessonDate = (dayOfWeek: number) => {
    const date = new Date();
    const dayOffset = (dayOfWeek - 1 - date.getDay() + 7) % 7;
    date.setDate(date.getDate() + dayOffset);
    const year = date.getFullYear();
    const month = String(date.getMonth() + 1).padStart(2, "0");
    const day = String(date.getDate()).padStart(2, "0");
    return `${year}-${month}-${day}`;
  };

  const className = classQuery.data?.classItem
    ? isArabic
      ? classQuery.data.classItem.name_ar || classQuery.data.classItem.name
      : classQuery.data.classItem.name
    : t("student_schedule");

  return (
    <StudentRecordLayout
      title={className}
      isPending={
        classQuery.isInScope &&
        (classQuery.isPending || scheduleQuery.isPending)
      }
      isError={
        !classQuery.isInScope || classQuery.isError || scheduleQuery.isError
      }
      canRetry={classQuery.isInScope}
      errorDescription={
        classQuery.isInScope ? undefined : t("class_access_denied")
      }
      refreshing={scheduleQuery.isRefetching}
      onRefresh={
        classQuery.isInScope ? () => void scheduleQuery.refetch() : undefined
      }
      onRetry={() => {
        void classQuery.refetch();
        void scheduleQuery.refetch();
      }}
    >
      <ScheduleTimeline
        items={scheduleQuery.data ?? []}
        emptyTitle={t("teacher_no_lesson_today")}
        renderExpandedAction={
          canMarkAttendance && classId
            ? ({ lesson, timeSlot }) => (
                <Button
                  title={t("teacher_mark_attendance")}
                  size="sm"
                  onPress={() =>
                    router.push({
                      pathname: "/(app)/class/[id]/attendance",
                      params: {
                        id: classId,
                        lessonId: lesson.id,
                        date: getNextLessonDate(timeSlot.day_of_week),
                      },
                    })
                  }
                />
              )
            : undefined
        }
      />
    </StudentRecordLayout>
  );
}
