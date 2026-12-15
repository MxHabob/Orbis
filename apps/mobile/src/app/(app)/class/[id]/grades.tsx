import {
  GRADE_STATUS_ABSENT,
  GRADE_STATUS_EXCUSED,
  GRADE_STATUS_EXEMPT,
  GradeEntrySheet,
  isStatusToken,
  isValidDraftValue,
  normalizeNumericInput,
  savedGradeToDraft,
  type GradeComponentColumn,
} from "@/components/class/grade-entry-sheet";
import { FLOATING_HEADER_OFFSET, Header } from "@/components/header";
import { Screen } from "@/components/layout/screen";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { ErrorState } from "@/components/ui/error-state";
import { SearchInput } from "@/components/ui/search-input";
import { SkeletonGradesScreen } from "@/components/ui/skeleton";
import { Text } from "@/components/ui/text";
import { useToast } from "@/components/ui/toast";
import {
  useAcademicContextQuery,
  useBatchRecordGradesMutation,
  useClassGradesQuery,
  useClassRosterInfiniteQuery,
  useTeacherClassMetaQuery,
} from "@/hooks/use-api-queries";
import { useAuth } from "@/lib/api/auth-context";
import { api } from "@/lib/api/client";
import { queryKeys } from "@/lib/api/query-keys";
import type { GradeDto, SectionSubjectDto, SubjectDto } from "@/lib/api/types";
import { useI18n } from "@/lib/i18n";
import { useEffectiveContext } from "@/providers/effective-context";
import { createGradeScoreSchema } from "@orbis/schemas";
import type { AssessmentSchemeDto } from "@orbis/sdk";
import { useQuery } from "@tanstack/react-query";
import { useLocalSearchParams, useRouter } from "expo-router";
import { useCallback, useEffect, useMemo, useState } from "react";
import { Pressable, ScrollView, View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

export default function ClassGradesScreen() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const classId = typeof id === "string" ? id : undefined;
  const router = useRouter();
  const insets = useSafeAreaInsets();
  const { orgId } = useAuth();
  const { hasPermission } = useEffectiveContext();
  const { t, isArabic } = useI18n();
  const toast = useToast();

  const [selectedSubjectId, setSelectedSubjectId] = useState("");
  const [selectedPeriodId, setSelectedPeriodId] = useState("");
  const [selectedComponentCode, setSelectedComponentCode] = useState("");
  const [searchInput, setSearchInput] = useState("");
  const [debouncedSearch, setDebouncedSearch] = useState("");
  const [drafts, setDrafts] = useState<Record<string, string>>({});
  const [saveError, setSaveError] = useState<string | null>(null);

  useEffect(() => {
    const timer = setTimeout(() => setDebouncedSearch(searchInput), 250);
    return () => clearTimeout(timer);
  }, [searchInput]);

  const metaQuery = useTeacherClassMetaQuery(classId);
  const rosterQuery = useClassRosterInfiniteQuery(classId, debouncedSearch);
  const academicContext = useAcademicContextQuery();
  const mutation = useBatchRecordGradesMutation();
  const canRecord = hasPermission("grade:write");

  const classSubjects = useMemo(
    () => metaQuery.data?.classSubjects ?? [],
    [metaQuery.data?.classSubjects],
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
    metaQuery.isInScope && Boolean(gradePeriod),
  );

  const schemesQuery = useQuery({
    queryKey: queryKeys.assessment.schemes(orgId),
    queryFn: async ({ signal }): Promise<AssessmentSchemeDto[]> => {
      const response = await api.listSchemes({ throwOnError: true, signal });
      const data: unknown = response.data;
      const schemes =
        typeof data === "object" && data !== null && "data" in data
          ? data.data
          : data;
      if (!Array.isArray(schemes)) {
        throw new Error("Invalid assessment schemes.");
      }
      return schemes;
    },
    enabled: metaQuery.isInScope && Boolean(selectedClassSubject),
    staleTime: 5 * 60 * 1000,
  });

  const matrixComponents = useMemo<GradeComponentColumn[]>(() => {
    const schemes = schemesQuery.data ?? [];
    const scheme = selectedClassSubject?.scheme_id
      ? schemes.find(({ id }) => id === selectedClassSubject.scheme_id)
      : schemes.find(({ is_default }) => is_default);
    return (scheme?.components ?? [])
      .map((item) => ({
        code: item.code,
        name: item.name,
        name_ar: item.nameAr,
        component_type: item.componentType,
        max_score: Number(item.maxScore),
        sort_order: item.sortOrder,
      }))
      .filter(
        (item) =>
          item.code && Number.isFinite(item.max_score) && item.max_score > 0,
      )
      .sort((left, right) => left.sort_order - right.sort_order);
  }, [schemesQuery.data, selectedClassSubject]);

  const activeComponent = useMemo(
    () =>
      matrixComponents.find((c) => c.code === selectedComponentCode) ??
      matrixComponents[0],
    [matrixComponents, selectedComponentCode],
  );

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

  const roster = useMemo(
    () => rosterQuery.data?.pages.flatMap((page) => page.items) ?? [],
    [rosterQuery.data?.pages],
  );

  const handleChangeCell = useCallback((cellKey: string, value: string) => {
    setSaveError(null);
    setDrafts((current) => ({
      ...current,
      [cellKey]: value,
    }));
  }, []);

  const hasDirtyChanges = useMemo(() => {
    if (!gradePeriod || !selectedClassSubject) return false;
    return Object.keys(drafts).length > 0;
  }, [drafts, gradePeriod, selectedClassSubject]);

  const saveGrades = async () => {
    if (!selectedClassSubject || !gradePeriod || !canRecord) return;
    setSaveError(null);
    let hasInvalid = false;

    const compByCode = new Map(matrixComponents.map((c) => [c.code, c]));
    const items: Record<string, unknown>[] = [];

    for (const [key, raw] of Object.entries(drafts)) {
      const [pId, ssId, sid, compCode] = key.split("::");
      if (pId !== gradePeriod.id || ssId !== selectedClassSubject.id) continue;
      const comp = compByCode.get(compCode);
      if (!comp) continue;

      const existing = existingGradesByStudent.get(sid)?.get(compCode);
      if (raw === savedGradeToDraft(existing) || !raw.trim()) continue;

      if (!isValidDraftValue(raw, comp.max_score)) {
        hasInvalid = true;
        continue;
      }

      const isAbsent = raw === GRADE_STATUS_ABSENT;
      const isExcused = raw === GRADE_STATUS_EXCUSED;
      const isExempt = raw === GRADE_STATUS_EXEMPT;
      const numericScore = isStatusToken(raw)
        ? 0
        : createGradeScoreSchema(comp.max_score).safeParse(
            normalizeNumericInput(raw),
          );

      if (
        !isStatusToken(raw) &&
        typeof numericScore === "object" &&
        !numericScore.success
      ) {
        hasInvalid = true;
        continue;
      }

      const finalScore =
        typeof numericScore === "number"
          ? String(numericScore)
          : String(numericScore.data);

      items.push({
        period_id: gradePeriod.id,
        student_id: sid,
        enrollment_id: existing?.enrollment_id ?? undefined,
        section_subject_id: selectedClassSubject.id,
        component_code: comp.code,
        score: finalScore,
        max_score: String(comp.max_score),
        is_absent: isAbsent,
        is_excused: isExcused,
        is_exempt: isExempt,
        is_final: comp.component_type === "final_exam",
        notes: existing?.notes ?? null,
      });
    }

    if (hasInvalid) {
      setSaveError(t("teacher_invalid_scores"));
      return;
    }
    if (items.length === 0) {
      setSaveError(t("teacher_no_records_to_save"));
      return;
    }

    try {
      await mutation.mutateAsync({ items: items as never });
      setDrafts({});
      toast.success(t("teacher_save_success"));
    } catch (error) {
      setSaveError(error instanceof Error ? error.message : t("common_error"));
    }
  };

  const isPending =
    metaQuery.isInScope &&
    (metaQuery.isPending ||
      rosterQuery.isPending ||
      (Boolean(selectedClassSubject) &&
        (academicContext.isPending || schemesQuery.isPending)) ||
      (Boolean(gradePeriod) && gradesQuery.isPending));

  const isError =
    !metaQuery.isInScope ||
    metaQuery.isError ||
    rosterQuery.isError ||
    (Boolean(selectedClassSubject) &&
      (academicContext.isError || schemesQuery.isError || gradesQuery.isError));

  const listHeader = (
    <View className="mb-3 gap-2.5">
      {/* Period Selector */}
      {gradePeriods.length > 0 ? (
        <ScrollView
          horizontal
          showsHorizontalScrollIndicator={false}
          contentContainerClassName="gap-2"
        >
          {gradePeriods.map((period) => {
            const active = gradePeriod?.id === period.id;
            return (
              <Pressable
                key={period.id}
                accessibilityRole="button"
                accessibilityState={{ selected: active }}
                onPress={() => {
                  setSelectedPeriodId(period.id);
                  setDrafts({});
                  setSaveError(null);
                }}
                className={`min-h-10 justify-center rounded-md border px-3 ${
                  active ? "border-primary bg-primary" : "border-border bg-card"
                }`}
              >
                <Text
                  className={`text-xs font-semibold ${
                    active ? "text-primary-foreground" : "text-foreground"
                  }`}
                >
                  {isArabic ? period.name_ar || period.name : period.name}
                </Text>
              </Pressable>
            );
          })}
        </ScrollView>
      ) : (
        <EmptyState title={t("teacher_no_grade_period")} />
      )}

      {/* Subject Selector */}
      <ScrollView
        horizontal
        showsHorizontalScrollIndicator={false}
        contentContainerClassName="gap-2"
      >
        {classSubjects.map((classSubject: SectionSubjectDto) => {
          const subject = metaQuery.data?.subjects.find(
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
                setDrafts({});
                setSaveError(null);
              }}
              className={`min-h-10 items-center justify-center rounded-md border px-3 py-2 ${
                isSelected
                  ? "border-primary bg-primary/10"
                  : "border-border bg-card"
              }`}
            >
              <Text
                className={`text-xs font-semibold ${
                  isSelected ? "text-primary" : "text-foreground"
                }`}
              >
                {label}
              </Text>
            </Pressable>
          );
        })}
      </ScrollView>

      {/* Assessment Component Selector (1 active component at a time for fast mobile UX) */}
      {gradePeriod && matrixComponents.length > 0 ? (
        <ScrollView
          horizontal
          showsHorizontalScrollIndicator={false}
          contentContainerClassName="gap-2"
        >
          {matrixComponents.map((comp) => {
            const active = activeComponent?.code === comp.code;
            const compName =
              (isArabic ? comp.name_ar || comp.name : comp.name) || comp.code;
            return (
              <Pressable
                key={comp.code}
                accessibilityRole="button"
                accessibilityState={{ selected: active }}
                onPress={() => setSelectedComponentCode(comp.code)}
                className={`min-h-9 flex-row items-center gap-1.5 rounded-sm border px-3 ${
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
                  {compName}
                </Text>
                <Text className="font-mono text-xs text-muted-foreground">
                  ({comp.max_score})
                </Text>
              </Pressable>
            );
          })}
        </ScrollView>
      ) : gradePeriod ? (
        <EmptyState title={t("teacher_no_grade_scheme")} />
      ) : null}

      {gradePeriod && activeComponent ? (
        <SearchInput
          value={searchInput}
          onChangeText={setSearchInput}
          loading={rosterQuery.isFetching && Boolean(debouncedSearch)}
          placeholder={t("grades_search_placeholder")}
        />
      ) : null}
    </View>
  );

  return (
    <Screen keyboardAvoiding edges={["bottom", "left", "right"]}>
      <Header
        floating
        title={t("teacher_record_grades")}
        showBack
        onBack={() => router.back()}
      />

      <View
        className="flex-1 px-four"
        style={{ paddingTop: insets.top + FLOATING_HEADER_OFFSET }}
      >
        {isPending ? (
          <SkeletonGradesScreen rows={6} />
        ) : !classId || isError ? (
          <ErrorState
            title={t("common_error")}
            description={
              metaQuery.isInScope ? undefined : t("class_access_denied")
            }
            onRetry={
              metaQuery.isInScope
                ? () => {
                    void metaQuery.refetch();
                    void rosterQuery.refetch();
                    if (gradePeriod) void gradesQuery.refetch();
                    void academicContext.refetch();
                    void schemesQuery.refetch();
                  }
                : undefined
            }
          />
        ) : !canRecord ? (
          <EmptyState title={t("teacher_no_permission")} />
        ) : classSubjects.length === 0 ? (
          <EmptyState title={t("teacher_no_subjects")} />
        ) : !gradePeriod || !activeComponent ? (
          listHeader
        ) : (
          <>
            <GradeEntrySheet
              roster={roster}
              activeComponent={activeComponent}
              existingGradesByStudent={existingGradesByStudent}
              drafts={drafts}
              periodId={gradePeriod.id}
              subjectId={selectedClassSubject?.id ?? ""}
              isArabic={isArabic}
              onChangeCell={handleChangeCell}
              onLoadMore={() => {
                if (
                  rosterQuery.hasNextPage &&
                  !rosterQuery.isFetchingNextPage
                ) {
                  void rosterQuery.fetchNextPage();
                }
              }}
              isFetchingMore={rosterQuery.isFetchingNextPage}
              ListHeaderComponent={listHeader}
              ListEmptyComponent={
                <EmptyState title={t("teacher_no_students")} />
              }
            />

            {/* Sticky Bottom Save Bar */}
            <View className="border-t border-border bg-background py-three">
              {saveError ? (
                <Text
                  accessibilityRole="alert"
                  className="mb-two text-start text-xs font-medium text-destructive"
                >
                  {saveError}
                </Text>
              ) : null}
              <Button
                title={t("teacher_save_grades")}
                onPress={() => void saveGrades()}
                loading={mutation.isPending}
                disabled={mutation.isPending || !hasDirtyChanges}
                fullWidth
              />
            </View>
          </>
        )}
      </View>
    </Screen>
  );
}
