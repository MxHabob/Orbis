/**
 * @module @orbis/mobile/app/(app)/student/[id]/grades
 *
 * Full Student Grades screen with Academic Year & Period/Month filters,
 * displaying subject-grouped ERP grade breakdowns.
 */

import React, { useMemo, useState } from "react";
import { Pressable, ScrollView, View } from "react-native";
import { useLocalSearchParams } from "expo-router";
import { StudentRecordLayout } from "@/components/student-record-layout";
import { StudentGradesSection } from "@/components/student/student-sections";
import { Text } from "@/components/ui/text";
import {
  useAcademicContextQuery,
  useLinkedStudentId,
  useStudentGradesMatrixQuery,
} from "@/hooks/use-api-queries";
import { useI18n } from "@/lib/i18n";

export default function StudentGradesScreen() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const { t, isArabic } = useI18n();

  const requestedStudentId = typeof id === "string" ? id : undefined;
  const { studentId, isLinked, isResolving, identityMissing, retryIdentity } =
    useLinkedStudentId(requestedStudentId);

  const academicContext = useAcademicContextQuery();
  const gradesMatrixQuery = useStudentGradesMatrixQuery(studentId);

  const [selectedYearId, setSelectedYearId] = useState<string>("all");
  const [selectedPeriodId, setSelectedPeriodId] = useState<string>("all");

  const years = useMemo(
    () => academicContext.data?.all_years ?? [],
    [academicContext.data?.all_years],
  );
  const allPeriods = useMemo(
    () => academicContext.data?.periods ?? [],
    [academicContext.data?.periods],
  );

  const filteredPeriods = useMemo(() => {
    if (selectedYearId === "all") return allPeriods;
    return allPeriods.filter((p) => p.year_id === selectedYearId);
  }, [allPeriods, selectedYearId]);

  const filteredMatrixData = useMemo(() => {
    const raw = gradesMatrixQuery.data;
    if (!raw) return undefined;

    let grades = raw.grades;
    if (selectedPeriodId !== "all") {
      grades = grades.filter((g) => g.period_id === selectedPeriodId);
    } else if (selectedYearId !== "all") {
      const yearPeriodIds = new Set(
        allPeriods.filter((p) => p.year_id === selectedYearId).map((p) => p.id),
      );
      grades = grades.filter((g) => yearPeriodIds.has(g.period_id));
    }

    return {
      ...raw,
      grades,
    };
  }, [allPeriods, gradesMatrixQuery.data, selectedPeriodId, selectedYearId]);

  const isPending =
    isResolving ||
    (isLinked && (gradesMatrixQuery.isPending || academicContext.isPending));
  const isError = !isResolving && (!isLinked || gradesMatrixQuery.isError);

  const refreshAll = () => {
    void gradesMatrixQuery.refetch();
    void academicContext.refetch();
  };

  return (
    <StudentRecordLayout
      title={t("student_grades")}
      showBack
      isPending={isPending}
      isError={isError}
      canRetry={isLinked}
      errorTitle={identityMissing ? t("student_profile_missing") : undefined}
      errorDescription={
        isLinked || isResolving || identityMissing
          ? undefined
          : t("student_access_denied")
      }
      refreshing={gradesMatrixQuery.isRefetching}
      onRefresh={isLinked ? refreshAll : undefined}
      onRetry={() => void (isLinked ? refreshAll() : retryIdentity())}
    >
      <View className="gap-4">
        {/* Academic Year Filter */}
        {years.length > 0 ? (
          <View className="gap-1.5">
            <Text className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
              {t("student_grades_year_filter")}
            </Text>
            <ScrollView
              horizontal
              showsHorizontalScrollIndicator={false}
              contentContainerClassName="gap-2"
            >
              <Pressable
                accessibilityRole="button"
                accessibilityState={{ selected: selectedYearId === "all" }}
                onPress={() => {
                  setSelectedYearId("all");
                  setSelectedPeriodId("all");
                }}
                className={`min-h-9 justify-center rounded-md border px-3 ${
                  selectedYearId === "all"
                    ? "border-primary bg-primary"
                    : "border-border bg-card"
                }`}
              >
                <Text
                  className={`text-xs font-semibold ${
                    selectedYearId === "all"
                      ? "text-primary-foreground"
                      : "text-foreground"
                  }`}
                >
                  {t("student_grades_all_years")}
                </Text>
              </Pressable>
              {years.map((year) => {
                const active = selectedYearId === year.id;
                return (
                  <Pressable
                    key={year.id}
                    accessibilityRole="button"
                    accessibilityState={{ selected: active }}
                    onPress={() => {
                      setSelectedYearId(year.id);
                      setSelectedPeriodId("all");
                    }}
                    className={`min-h-9 justify-center rounded-md border px-3 ${
                      active
                        ? "border-primary bg-primary"
                        : "border-border bg-card"
                    }`}
                  >
                    <Text
                      className={`text-xs font-semibold ${
                        active ? "text-primary-foreground" : "text-foreground"
                      }`}
                    >
                      {isArabic ? year.name_ar || year.name : year.name}
                    </Text>
                  </Pressable>
                );
              })}
            </ScrollView>
          </View>
        ) : null}

        {/* Period / Month Filter */}
        {filteredPeriods.length > 0 ? (
          <View className="gap-1.5">
            <Text className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
              {t("student_grades_period_filter")}
            </Text>
            <ScrollView
              horizontal
              showsHorizontalScrollIndicator={false}
              contentContainerClassName="gap-2"
            >
              <Pressable
                accessibilityRole="button"
                accessibilityState={{ selected: selectedPeriodId === "all" }}
                onPress={() => setSelectedPeriodId("all")}
                className={`min-h-9 justify-center rounded-md border px-3 ${
                  selectedPeriodId === "all"
                    ? "border-primary bg-primary/15"
                    : "border-border bg-card"
                }`}
              >
                <Text
                  className={`text-xs font-semibold ${
                    selectedPeriodId === "all"
                      ? "text-primary"
                      : "text-foreground"
                  }`}
                >
                  {t("student_grades_all_periods")}
                </Text>
              </Pressable>
              {filteredPeriods.map((period) => {
                const active = selectedPeriodId === period.id;
                return (
                  <Pressable
                    key={period.id}
                    accessibilityRole="button"
                    accessibilityState={{ selected: active }}
                    onPress={() => setSelectedPeriodId(period.id)}
                    className={`min-h-9 justify-center rounded-md border px-3 ${
                      active
                        ? "border-primary bg-primary/15"
                        : "border-border bg-card"
                    }`}
                  >
                    <Text
                      className={`text-xs font-semibold ${
                        active ? "text-primary" : "text-foreground"
                      }`}
                    >
                      {isArabic ? period.name_ar || period.name : period.name}
                    </Text>
                  </Pressable>
                );
              })}
            </ScrollView>
          </View>
        ) : null}

        {/* Subject-grouped ERP Grades */}
        <StudentGradesSection data={filteredMatrixData} showAllSubjects />
      </View>
    </StudentRecordLayout>
  );
}
