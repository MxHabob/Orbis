import { createGradeScoreSchema } from "@orbis/schemas";
import type { AssessmentSchemeDto } from "@orbis/sdk";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { Input } from "@/components/ui/input";
import { StudentRecordLayout } from "@/components/student-record-layout";
import {
  useAcademicContextQuery,
  useBatchRecordGradesMutation,
  useClassGradesQuery,
  useTeacherClassDataQuery,
} from "@/hooks/use-api-queries";
import { api } from "@/lib/api/client";
import { queryKeys } from "@/lib/api/query-keys";
import { useEffectiveContext } from "@/providers/effective-context";
import { useI18n } from "@/lib/i18n";
import { useToast } from "@/components/ui/toast";
import type { GradeDto, SectionSubjectDto, SubjectDto } from "@/lib/api/types";
import type { TeacherRosterEntry } from "@/hooks/use-api-queries";
import { useLocalSearchParams } from "expo-router";
import { useQuery } from "@tanstack/react-query";
import { useMemo, useState } from "react";
import { Pressable, ScrollView, View } from "react-native";
import { Text } from "@/components/ui/text";

type MatrixComponent = {
  code: string;
  name: string;
  name_ar?: string | null;
  max_score: number;
  sort_order: number;
};

export default function ClassGradesScreen() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const classId = typeof id === "string" ? id : undefined;
  const [selectedSubjectId, setSelectedSubjectId] = useState("");
  const [selectedPeriodId, setSelectedPeriodId] = useState("");
  const [scores, setScores] = useState<Record<string, string>>({});
  const [saveError, setSaveError] = useState<string | null>(null);
  const classQuery = useTeacherClassDataQuery(classId);
  const classSubjects = useMemo(
    () => classQuery.data?.classSubjects ?? [],
    [classQuery.data?.classSubjects],
  );

  const resolvedSelectedSubjectId = useMemo(() => {
    if (classSubjects.length === 0) return "";
    return classSubjects.some(
      (item: SectionSubjectDto) => item.id === selectedSubjectId,
    )
      ? selectedSubjectId
      : classSubjects[0].id;
  }, [classSubjects, selectedSubjectId]);

  const selectedClassSubject =
    classSubjects.find(
      (item: SectionSubjectDto) => item.id === resolvedSelectedSubjectId,
    ) ?? classSubjects[0];
  const academicContext = useAcademicContextQuery();
  const gradePeriods = useMemo(() => {
    if (!selectedClassSubject) return [];
    const periods = academicContext.data?.periods ?? [];
    const byId = new Map(periods.map((period) => [period.id, period]));
    return periods.filter((period) => {
      if (!period.can_enter_grades) return false;
      let current = period;
      const visited = new Set<string>();
      while (
        !visited.has(current.id) &&
        !current.is_locked &&
        current.status !== "archived"
      ) {
        if (current.id === selectedClassSubject.period_id) return true;
        visited.add(current.id);
        const parent = current.parent_id
          ? byId.get(current.parent_id)
          : undefined;
        if (!parent || parent.year_id !== period.year_id) return false;
        current = parent;
      }
      return false;
    });
  }, [academicContext.data, selectedClassSubject]);
  const gradePeriod =
    gradePeriods.find((period) => period.id === selectedPeriodId) ??
    gradePeriods[0];
  const gradesQuery = useClassGradesQuery(
    selectedClassSubject?.id,
    classQuery.isInScope && Boolean(gradePeriod),
  );
  const schemesQuery = useQuery({
    queryKey: queryKeys.assessment.schemes(),
    queryFn: async ({ signal }): Promise<AssessmentSchemeDto[]> => {
      const response = await api.listSchemes({ throwOnError: true, signal });
      const data: unknown = response.data;
      const schemes =
        typeof data === "object" && data !== null && "data" in data
          ? data.data
          : data;
      if (!Array.isArray(schemes))
        throw new Error("Invalid assessment schemes.");
      return schemes;
    },
    enabled: classQuery.isInScope && Boolean(selectedClassSubject),
  });
  const mutation = useBatchRecordGradesMutation();
  const { hasPermission } = useEffectiveContext();
  const { t, isArabic } = useI18n();
  const toast = useToast();
  const canRecord = hasPermission("grade:write");
  const matrixComponents = useMemo<MatrixComponent[]>(() => {
    const schemes = schemesQuery.data ?? [];
    const scheme = selectedClassSubject?.scheme_id
      ? schemes.find(({ id }) => id === selectedClassSubject.scheme_id)
      : schemes.find(({ is_default }) => is_default);
    return (scheme?.components ?? [])
      .map((item) => ({
        code: item.code,
        name: item.name,
        name_ar: item.nameAr,
        max_score: Number(item.maxScore),
        sort_order: item.sortOrder,
      }))
      .filter(
        (item) =>
          item.code && Number.isFinite(item.max_score) && item.max_score > 0,
      )
      .sort((left, right) => left.sort_order - right.sort_order);
  }, [schemesQuery.data, selectedClassSubject]);

  const existingGradesByStudent = useMemo(() => {
    const map = new Map<string, Map<string, GradeDto>>();
    for (const grade of gradesQuery.data ?? []) {
      if (grade.period_id !== gradePeriod?.id) continue;
      const studentId = String(grade.student_id);
      const compKey = grade.component_code ?? grade.component_id ?? "";
      if (!map.has(studentId)) map.set(studentId, new Map());
      const byComp = map.get(studentId)!;
      if (!byComp.has(compKey)) byComp.set(compKey, grade);
    }
    return map;
  }, [gradesQuery.data, gradePeriod?.id]);

  const getCellKey = (studentId: string, componentCode: string) =>
    `${gradePeriod?.id}::${selectedClassSubject?.id}::${studentId}::${componentCode}`;
  const getInputValue = (studentId: string, componentCode: string) =>
    scores[getCellKey(studentId, componentCode)] ?? "";

  const isPending =
    classQuery.isInScope &&
    (classQuery.isPending ||
      (Boolean(selectedClassSubject) &&
        (academicContext.isPending || schemesQuery.isPending)) ||
      (Boolean(gradePeriod) && gradesQuery.isPending));
  const isError =
    !classQuery.isInScope ||
    classQuery.isError ||
    (Boolean(selectedClassSubject) &&
      (academicContext.isError || schemesQuery.isError || gradesQuery.isError));

  const saveGrades = async () => {
    if (!selectedClassSubject || !gradePeriod || !canRecord) return;
    setSaveError(null);
    const invalidStudentIds: string[] = [];
    const items = (classQuery.data?.roster ?? []).flatMap(
      ({ student, enrollment }: TeacherRosterEntry) => {
        const existingByComp =
          existingGradesByStudent.get(String(student.id)) ??
          new Map<string, GradeDto>();
        return matrixComponents.flatMap((comp) => {
          const raw = getInputValue(String(student.id), comp.code).trim();
          if (!raw) return [];
          if (existingByComp.has(comp.code)) return [];
          const score = createGradeScoreSchema(comp.max_score).safeParse(raw);
          if (!score.success) {
            invalidStudentIds.push(student.id);
            return [];
          }
          return [
            {
              period_id: gradePeriod.id,
              student_id: String(student.id),
              enrollment_id: enrollment.id,
              section_subject_id: selectedClassSubject.id,
              component_code: comp.code,
              score: String(score.data),
              max_score: String(comp.max_score),
            },
          ];
        });
      },
    );
    if (invalidStudentIds.length > 0) {
      setSaveError(t("teacher_invalid_scores"));
      return;
    }
    if (items.length === 0) {
      setSaveError(t("teacher_no_records_to_save"));
      return;
    }
    try {
      await mutation.mutateAsync({ items: items as any });
      setScores({});
      toast.success(t("teacher_save_success"));
    } catch (error) {
      setSaveError(error instanceof Error ? error.message : t("common_error"));
    }
  };

  const studentColWidth = 180;
  const scoreColWidth = 112;

  return (
    <StudentRecordLayout
      title={t("teacher_record_grades")}
      isPending={isPending}
      isError={!classId || isError}
      canRetry={classQuery.isInScope}
      errorDescription={
        classQuery.isInScope ? undefined : t("class_access_denied")
      }
      onRetry={() => {
        void classQuery.refetch();
        if (gradePeriod) void gradesQuery.refetch();
        void academicContext.refetch();
        void schemesQuery.refetch();
      }}
    >
      {!canRecord ? (
        <EmptyState title={t("teacher_no_permission")} />
      ) : classSubjects.length === 0 ? (
        <EmptyState title={t("teacher_no_subjects")} />
      ) : (
        <View className="gap-three">
          {gradePeriods.length ? (
            <View className="flex-row flex-wrap gap-two">
              {gradePeriods.map((period) => (
                <Pressable
                  key={period.id}
                  accessibilityRole="button"
                  accessibilityState={{
                    selected: gradePeriod?.id === period.id,
                  }}
                  onPress={() => {
                    setSelectedPeriodId(period.id);
                    setSaveError(null);
                  }}
                  className={`min-h-11 justify-center rounded-md border px-three ${gradePeriod?.id === period.id ? "border-ring bg-primary" : "border-border bg-card"}`}
                >
                  <Text
                    className={
                      gradePeriod?.id === period.id
                        ? "text-primary-foreground"
                        : "text-foreground"
                    }
                  >
                    {isArabic ? period.name_ar || period.name : period.name}
                  </Text>
                </Pressable>
              ))}
            </View>
          ) : (
            <EmptyState title={t("teacher_no_grade_period")} />
          )}
          {gradePeriod && !matrixComponents.length ? (
            <EmptyState title={t("teacher_no_grade_scheme")} />
          ) : null}
          <Text className="text-sm font-semibold text-foreground">
            {t("teacher_select_subject")}
          </Text>
          <ScrollView
            horizontal
            showsHorizontalScrollIndicator={false}
            contentContainerClassName="gap-two pe-three"
          >
            {classSubjects.map((classSubject: SectionSubjectDto) => {
              const subject = classQuery.data?.subjects.find(
                (item: SubjectDto) => item.id === classSubject.subject_id,
              );
              const label = subject
                ? isArabic
                  ? subject.name_ar || subject.name
                  : subject.name
                : t("teacher_select_subject");
              const isSelected = classSubject.id === selectedClassSubject?.id;
              return (
                <Pressable
                  key={classSubject.id}
                  accessibilityRole="button"
                  accessibilityState={{ selected: isSelected }}
                  onPress={() => {
                    setSelectedSubjectId(classSubject.id);
                    setScores({});
                    setSaveError(null);
                  }}
                  className={`min-h-10 items-center justify-center rounded-md border px-three py-two ${
                    isSelected
                      ? "border-primary bg-primary/10"
                      : "border-border bg-card"
                  }`}
                >
                  <Text
                    className={`text-sm font-semibold ${
                      isSelected ? "text-primary" : "text-foreground"
                    }`}
                  >
                    {label}
                  </Text>
                </Pressable>
              );
            })}
          </ScrollView>
          {!gradePeriod || !matrixComponents.length ? null : classQuery.data
              ?.roster.length === 0 ? (
            <EmptyState title={t("teacher_no_students")} />
          ) : (
            <>
              <ScrollView horizontal showsHorizontalScrollIndicator>
                <View className="overflow-hidden rounded-xl border border-border bg-card">
                  <View className="flex-row items-center border-b border-border bg-muted/40 px-three py-two">
                    <Text className="w-8 text-xs font-semibold text-muted-foreground">
                      #
                    </Text>
                    <View style={{ width: studentColWidth }}>
                      <Text className="text-xs font-semibold text-muted-foreground">
                        {isArabic ? "الطالب" : "Student"}
                      </Text>
                    </View>
                    {matrixComponents.map((comp) => (
                      <View
                        key={comp.code}
                        style={{ width: scoreColWidth }}
                        className="items-end"
                      >
                        <Text
                          className="text-xs font-semibold text-muted-foreground"
                          numberOfLines={1}
                        >
                          {(isArabic ? comp.name_ar || comp.name : comp.name) ||
                            comp.code}
                        </Text>
                        <Text className="text-[11px] text-muted-foreground">
                          {comp.max_score}
                        </Text>
                      </View>
                    ))}
                  </View>
                  {classQuery.data?.roster.map(
                    (
                      { student, enrollment }: TeacherRosterEntry,
                      index: number,
                    ) => {
                      const studentId = String(student.id);
                      const existingByComp =
                        existingGradesByStudent.get(studentId) ??
                        new Map<string, GradeDto>();
                      const studentName = isArabic
                        ? student.name_ar || student.full_name
                        : student.display_name || student.full_name;
                      const isLastRow =
                        index === (classQuery.data?.roster.length ?? 0) - 1;
                      return (
                        <View
                          key={student.id}
                          className={`flex-row items-center gap-two px-three py-two ${
                            isLastRow ? "" : "border-b border-border"
                          }`}
                        >
                          <Text className="w-8 text-xs text-muted-foreground">
                            {index + 1}
                          </Text>
                          <View style={{ width: studentColWidth }}>
                            <Text
                              className="text-sm font-medium text-foreground"
                              numberOfLines={1}
                            >
                              {studentName}
                            </Text>
                            <Text
                              className="text-xs text-muted-foreground"
                              numberOfLines={1}
                            >
                              {enrollment.student_number}
                            </Text>
                          </View>
                          {matrixComponents.map((comp) => {
                            const existing = existingByComp.get(comp.code);
                            return (
                              <View
                                key={comp.code}
                                style={{ width: scoreColWidth }}
                                className="items-end"
                              >
                                {existing ? (
                                  <View className="items-end">
                                    <Text className="text-sm font-semibold text-primary">
                                      {existing.score} / {existing.max_score}
                                    </Text>
                                  </View>
                                ) : (
                                  <Input
                                    value={getInputValue(studentId, comp.code)}
                                    onChangeText={(value) => {
                                      setSaveError(null);
                                      setScores((current) => ({
                                        ...current,
                                        [getCellKey(studentId, comp.code)]:
                                          value,
                                      }));
                                    }}
                                    keyboardType="decimal-pad"
                                    inputMode="decimal"
                                    maxLength={6}
                                    placeholder={`0-${comp.max_score}`}
                                    containerStyle={{
                                      width: scoreColWidth - 8,
                                    }}
                                    accessibilityLabel={`${studentName}, ${isArabic ? comp.name_ar || comp.name : comp.name || t("teacher_score")}`}
                                  />
                                )}
                              </View>
                            );
                          })}
                        </View>
                      );
                    },
                  )}
                </View>
              </ScrollView>
              {classQuery.data?.roster.every(
                ({ student }: TeacherRosterEntry) => {
                  const byComp = existingGradesByStudent.get(
                    String(student.id),
                  );
                  if (!byComp || byComp.size === 0) return false;
                  return matrixComponents.every((c) => byComp.has(c.code));
                },
              ) ? (
                <Text className="text-sm text-muted-foreground">
                  {t("teacher_no_grade_entries")}
                </Text>
              ) : null}
              {saveError ? (
                <Text
                  accessibilityRole="alert"
                  className="text-start text-xs leading-4 font-medium text-destructive"
                >
                  {saveError}
                </Text>
              ) : null}
              <Button
                title={t("teacher_save_grades")}
                onPress={() => void saveGrades()}
                loading={mutation.isPending}
                disabled={
                  mutation.isPending ||
                  !Object.values(scores).some((score) => score.trim() !== "")
                }
                fullWidth
              />
            </>
          )}
        </View>
      )}
    </StudentRecordLayout>
  );
}
