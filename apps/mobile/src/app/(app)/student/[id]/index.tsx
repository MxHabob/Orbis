/**
 * @module @orbis/mobile/app/(app)/student/[id]/index
 *
 * Clean, flexible ERP Student Dashboard:
 * - Centered Profile Hero (Avatar + Name + Class/Status + Backend Student Details)
 *   matching SettingsProfileHeader without duplicating the name in the Header
 * - Important/Recent Events (upcoming exams & approaching payment due dates)
 * - Direct Weekly Schedule (`ScheduleTimeline`)
 * - Account Statement (`StudentStatementSection` - first 5 + Show More)
 * - Responsive ERP Grades Matrix (`StudentGradesSection` - first 5 + Show More)
 */

import React, { useMemo } from "react";
import { View } from "react-native";
import { useLocalSearchParams, useRouter } from "expo-router";
import { ScheduleTimeline } from "@/components/academic/schedule-timeline";
import { StudentRecordLayout } from "@/components/student-record-layout";
import {
  StudentGradesSection,
  StudentRecentEvents,
  StudentStatementSection,
} from "@/components/student/student-sections";
import { Avatar } from "@/components/ui/avatar";
import { Badge } from "@/components/ui/badge";
import { Text } from "@/components/ui/text";
import {
  useFeeTotalsQuery,
  useLinkedStudentId,
  useMobileStudentStatementQuery,
  useStudentExamsQuery,
  useStudentGradesMatrixQuery,
  useStudentQuery,
  useStudentScheduleQuery,
} from "@/hooks/use-api-queries";
import { useAuth } from "@/lib/api/auth-context";
import { useEntitlements } from "@/hooks/use-entitlements";
import {
  useLearningCoursesDashboardQuery,
  useLiveSessionsDashboardQuery,
} from "@/hooks/use-learning-queries";
import { LiveSessionsSection } from "@/components/learning/live-sessions-section";
import { LearningCoursesSection } from "@/components/learning/learning-courses-section";
import { useEffectiveContext } from "@/providers/effective-context";
import { useI18n } from "@/lib/i18n";
import type { TranslationKey } from "@/lib/i18n/types";

const studentValueKeys: Partial<Record<string, TranslationKey>> = {
  active: "student_status_active",
  inactive: "student_status_inactive",
  on_leave: "student_status_on_leave",
  suspended: "student_status_suspended",
  withdrawn: "student_status_withdrawn",
  transferred_out: "student_status_transferred_out",
  graduated: "student_status_graduated",
  expelled: "student_status_expelled",
  male: "student_gender_male",
  female: "student_gender_female",
};

export default function StudentIndexScreen() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const router = useRouter();
  const { t, isArabic, formatDate } = useI18n();
  const { effectiveContext } = useAuth();
  const { isModuleEnabled } = useEntitlements();
  const { hasAnyPermission } = useEffectiveContext();

  const liveEnabled =
    isModuleEnabled("live") &&
    hasAnyPermission([
      "live:session:read",
      "live:session:join",
      "live:session:host",
      "live:session:manage",
      "live:session:observe",
    ]);
  const learningEnabled =
    isModuleEnabled("learning") &&
    hasAnyPermission([
      "lms:course:read",
      "lms:course:write",
      "lms:course:observe",
    ]);

  const liveDashboard = useLiveSessionsDashboardQuery(liveEnabled);
  const learningDashboard = useLearningCoursesDashboardQuery({
    enabled: learningEnabled,
  });

  const requestedStudentId = typeof id === "string" ? id : undefined;
  const { studentId, isLinked, isResolving, identityMissing, retryIdentity } =
    useLinkedStudentId(requestedStudentId);

  const studentQuery = useStudentQuery(studentId);
  const scheduleQuery = useStudentScheduleQuery(studentId);
  const examsQuery = useStudentExamsQuery(studentId);
  const feesQuery = useMobileStudentStatementQuery(studentId);
  const feeTotalsQuery = useFeeTotalsQuery(studentId);
  const gradesMatrixQuery = useStudentGradesMatrixQuery(studentId);

  const student = studentQuery.data;
  const schedule = useMemo(
    () => scheduleQuery.data ?? [],
    [scheduleQuery.data],
  );
  const exams = examsQuery.data ?? [];
  const fees = feesQuery.data?.fees ?? [];
  const totals = feeTotalsQuery.data ?? [];
  const gradesData = gradesMatrixQuery.data;

  // On Dashboard, show only the latest period's grades
  const latestGradePeriodId = useMemo(() => {
    const grades = gradesData?.grades ?? [];
    if (grades.length === 0) return null;
    if (
      effectiveContext?.active_period_id &&
      grades.some((g) => g.period_id === effectiveContext.active_period_id)
    ) {
      return effectiveContext.active_period_id;
    }
    const sorted = [...grades].sort((a, b) =>
      b.created_at.localeCompare(a.created_at),
    );
    return sorted[0]?.period_id ?? null;
  }, [effectiveContext?.active_period_id, gradesData?.grades]);

  const dependentMeta = useMemo(
    () =>
      effectiveContext?.dependents.find(
        (dep) => dep.student_id === studentId,
      ) ?? null,
    [effectiveContext?.dependents, studentId],
  );

  const fullName = student
    ? isArabic
      ? student.name_ar || student.full_name
      : student.display_name || student.full_name
    : dependentMeta
      ? isArabic
        ? dependentMeta.full_name_ar || dependentMeta.full_name
        : dependentMeta.full_name
      : t("student_profile");

  const classLabel =
    dependentMeta?.current_section_name ||
    dependentMeta?.current_grade_level ||
    null;

  const translateValue = (val: string) => {
    const key = studentValueKeys[val.toLowerCase()];
    return key ? t(key) : val;
  };

  const statusLabel = student ? translateValue(student.status) : undefined;

  // Dynamic backend-provided student info rows (only renders fields present for this org)
  const infoRows = useMemo(() => {
    if (!student) return [];
    const rows: { label: string; value: string }[] = [];
    if (student.date_of_birth) {
      rows.push({
        label: t("student_birth_date"),
        value: formatDate(student.date_of_birth),
      });
    }
    if (student.gender) {
      rows.push({
        label: t("student_gender"),
        value: translateValue(student.gender),
      });
    }
    if (student.email) {
      rows.push({ label: t("student_email"), value: student.email });
    }
    if (student.phone) {
      rows.push({ label: t("student_phone"), value: student.phone });
    }
    return rows;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [student, t, formatDate]);

  const refreshAll = () => {
    void studentQuery.refetch();
    void scheduleQuery.refetch();
    void examsQuery.refetch();
    void feesQuery.refetch();
    void feeTotalsQuery.refetch();
    void gradesMatrixQuery.refetch();
  };

  const subjectColorMap = useMemo(() => {
    const map: Record<string, string> = {};
    for (const item of schedule) {
      if (item.subject?.id && item.subject?.color) {
        map[item.subject.id] = item.subject.color;
      }
    }
    return map;
  }, [schedule]);

  return (
    <StudentRecordLayout
      title={t("student_profile")}
      showBack
      isPending={isResolving || (isLinked && studentQuery.isPending)}
      isError={!isResolving && (!isLinked || studentQuery.isError)}
      canRetry={isLinked}
      errorTitle={identityMissing ? t("student_profile_missing") : undefined}
      errorDescription={
        isLinked || isResolving || identityMissing
          ? undefined
          : t("student_access_denied")
      }
      refreshing={
        studentQuery.isRefetching ||
        scheduleQuery.isRefetching ||
        feesQuery.isRefetching ||
        gradesMatrixQuery.isRefetching
      }
      onRefresh={isLinked ? refreshAll : undefined}
      onRetry={() => void (isLinked ? refreshAll() : retryIdentity())}
    >
      {student ? (
        <View className="gap-5">
          {/* 1. Centered Profile Hero (matching Profile Settings, no duplicate header name) */}
          <View className="items-center gap-2 pt-1">
            <Avatar name={fullName} size={74} />
            <Text className="px-4 text-center text-lg font-bold tracking-tight text-foreground">
              {fullName}
            </Text>
            <View className="flex-row flex-wrap items-center justify-center gap-2">
              {classLabel ? (
                <Text className="text-xs font-medium text-muted-foreground">
                  {classLabel}
                </Text>
              ) : null}
              {student.student_number ? (
                <Text className="font-mono text-xs text-muted-foreground">
                  #{student.student_number}
                </Text>
              ) : null}
              {statusLabel ? (
                <Badge variant="outline" size="sm">
                  {statusLabel}
                </Badge>
              ) : null}
            </View>
          </View>

          {/* Dynamic Backend Student Details */}
          {infoRows.length > 0 ? (
            <View className="overflow-hidden rounded-md border border-border bg-card">
              {infoRows.map((row, idx) => (
                <View
                  key={row.label}
                  className={`flex-row items-center justify-between gap-3 px-4 py-2.5 ${
                    idx > 0 ? "border-t border-border/50" : ""
                  }`}
                >
                  <Text className="text-xs font-medium text-muted-foreground">
                    {row.label}
                  </Text>
                  <Text className="text-xs font-semibold text-foreground">
                    {row.value}
                  </Text>
                </View>
              ))}
            </View>
          ) : null}

          {/* 2. Important / Recent Events */}
          <StudentRecentEvents exams={exams} fees={fees} />

          {/* 3. Direct Weekly Schedule */}
          <View className="gap-2">
            <Text className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
              {t("student_schedule")}
            </Text>
            <ScheduleTimeline
              items={schedule}
              emptyTitle={t("teacher_no_lesson_today")}
            />
          </View>

          {/* 4. Account Statement (First 5 + Show More + View Full Statement) */}
          <StudentStatementSection
            fees={fees}
            totals={totals}
            onViewAll={
              studentId
                ? () => router.push(`/(app)/student/${studentId}/fees`)
                : undefined
            }
          />

          {/* 5. Latest Period Grades Grouped by Subject (First 5 + View All Grades) */}
          <StudentGradesSection
            data={gradesData}
            filterPeriodId={latestGradePeriodId}
            onViewAll={
              studentId
                ? () => router.push(`/(app)/student/${studentId}/grades`)
                : undefined
            }
          />

          <LiveSessionsSection
            sessions={liveDashboard.sessions}
            isLoading={liveDashboard.isLoading}
            enabled={liveEnabled}
          />

          <LearningCoursesSection
            courses={learningDashboard.courses}
            isLoading={learningDashboard.isLoading}
            enabled={learningEnabled}
            subjectColorMap={subjectColorMap}
          />
        </View>
      ) : null}
    </StudentRecordLayout>
  );
}
