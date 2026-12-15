/**
 * @module @orbis/mobile/app/(app)/student/[id]/schedule
 *
 * Student Weekly Schedule screen powered by reusable <ScheduleTimeline />.
 */

import { useLocalSearchParams } from "expo-router";
import React from "react";
import { ScheduleTimeline } from "@/components/academic/schedule-timeline";
import { StudentRecordLayout } from "@/components/student-record-layout";
import {
  useLinkedStudentId,
  useStudentScheduleQuery,
} from "@/hooks/use-api-queries";
import { useI18n } from "@/lib/i18n";

export default function StudentScheduleScreen() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const { t } = useI18n();

  const requestedStudentId = typeof id === "string" ? id : undefined;
  const { studentId, isLinked, isResolving, identityMissing, retryIdentity } =
    useLinkedStudentId(requestedStudentId);

  const scheduleQuery = useStudentScheduleQuery(studentId);
  const schedule = scheduleQuery.data ?? [];

  return (
    <StudentRecordLayout
      title={t("student_schedule") || "Schedule"}
      showBack
      isPending={isResolving || (isLinked && scheduleQuery.isPending)}
      isError={!isResolving && (!isLinked || scheduleQuery.isError)}
      canRetry={isLinked}
      errorTitle={identityMissing ? t("student_profile_missing") : undefined}
      errorDescription={
        isLinked || isResolving || identityMissing
          ? undefined
          : t("student_access_denied")
      }
      refreshing={scheduleQuery.isRefetching}
      onRefresh={isLinked ? () => void scheduleQuery.refetch() : undefined}
      onRetry={() =>
        void (isLinked ? scheduleQuery.refetch() : retryIdentity())
      }
    >
      <ScheduleTimeline
        items={schedule}
        emptyTitle={t("teacher_no_lesson_today")}
      />
    </StudentRecordLayout>
  );
}
