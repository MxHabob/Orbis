/**
 * @module @orbis/mobile/app/(app)/(tabs)/behavior
 *
 * Behavior & Academic Intelligence Hub for Orbis Mobile:
 * - Mirrors Desktop's `AcademicIntelligenceCard` & `AcademicsOverview` design:
 *   `StatsRadarChart`, segmented conduct bar, `StatsBarChart` grade distribution,
 *   and zero decorative icons.
 * - Staff / Teachers (`section:read`): powered by `GET /api/v1/academics/intelligence`.
 * - Guardians / Students: conduct ring chart, merits vs violations, and timeline.
 */

import React, { useMemo, useState } from "react";
import { Pressable, View } from "react-native";
import { ScrollView } from "react-native-gesture-handler";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { ScreenScrollView } from "@/components/layout/screen-scroll-view";
import { StudentRecordLayout } from "@/components/student-record-layout";
import { Badge } from "@/components/ui/badge";
import { Card } from "@/components/ui/card";
import { Chip } from "@/components/ui/chip";
import { EmptyState } from "@/components/ui/empty-state";
import { ErrorState } from "@/components/ui/error-state";
import { Skeleton } from "@/components/ui/skeleton";
import {
  StatsBarChart,
  StatsRadarChart,
  StatsRingChart,
} from "@/components/ui/stats-charts";
import { Text } from "@/components/ui/text";
import {
  useAcademicIntelligenceQuery,
  useLinkedStudentId,
  useStudentBehaviorQuery,
} from "@/hooks/use-api-queries";
import { useTheme } from "@/hooks/use-theme";
import { useAuth } from "@/lib/api";
import { formatNumber, useI18n } from "@/lib/i18n";
import type { TranslationKey } from "@/lib/i18n/types";
import { useEffectiveContext } from "@/providers/effective-context";

const behaviorTypeKeys: Record<string, TranslationKey> = {
  merit: "behavior_record_merit",
  violation: "behavior_record_violation",
};

function IntelligenceSkeleton() {
  return (
    <View className="gap-3.5">
      <View className="flex-row gap-3">
        <Skeleton height={74} borderRadius={6} style={{ flex: 1 }} />
        <Skeleton height={74} borderRadius={6} style={{ flex: 1 }} />
        <Skeleton height={74} borderRadius={6} style={{ flex: 1 }} />
      </View>
      <View className="items-center gap-4 rounded-md border border-border bg-card p-4">
        <Skeleton width={170} height={170} borderRadius={85} />
        <View className="w-full flex-row flex-wrap gap-2">
          <Skeleton
            height={34}
            borderRadius={6}
            style={{ minWidth: "46%", flex: 1 }}
          />
          <Skeleton
            height={34}
            borderRadius={6}
            style={{ minWidth: "46%", flex: 1 }}
          />
          <Skeleton
            height={34}
            borderRadius={6}
            style={{ minWidth: "46%", flex: 1 }}
          />
          <Skeleton
            height={34}
            borderRadius={6}
            style={{ minWidth: "46%", flex: 1 }}
          />
        </View>
      </View>
      <Skeleton width="100%" height={150} borderRadius={6} />
    </View>
  );
}

function StaffIntelligenceView() {
  const insets = useSafeAreaInsets();
  const theme = useTheme();
  const { t, l } = useI18n();
  const { effectiveContext } = useAuth();
  const { activePeriodId } = useEffectiveContext();
  const [selectedSectionId, setSelectedSectionId] = useState<string>("all");

  const teachingClasses = useMemo(
    () => effectiveContext?.teaching_classes ?? [],
    [effectiveContext?.teaching_classes],
  );

  const intelligenceQuery = useAcademicIntelligenceQuery(
    true,
    activePeriodId,
    selectedSectionId,
  );
  const data = intelligenceQuery.data;

  const radarData = useMemo(() => {
    if (!data) return [];
    const fmt = (v: number | null | undefined) =>
      v != null ? `${formatNumber(Math.round(v))}%` : "—";
    return [
      {
        label: t("intelligence_pass_rate"),
        value: data.pass_rate ?? 0,
        displayValue: fmt(data.pass_rate),
      },
      {
        label: t("intelligence_average_score"),
        value: data.average_score ?? 0,
        displayValue: fmt(data.average_score),
      },
      {
        label: t("intelligence_excellence_rate"),
        value: data.excellence_rate ?? 0,
        displayValue: fmt(data.excellence_rate),
      },
      {
        label: t("intelligence_attendance_rate"),
        value: data.attendance_rate ?? 0,
        displayValue: fmt(data.attendance_rate),
      },
      {
        label: t("intelligence_behavior_health"),
        value: data.behavior_health_rate ?? 0,
        displayValue: fmt(data.behavior_health_rate),
      },
    ];
  }, [data, t]);

  const gradeBars = useMemo(() => {
    if (!data?.grade_distribution) return [];
    const gd = data.grade_distribution as Partial<
      Record<
        "a_plus" | "a" | "b_plus" | "b" | "c_plus" | "c" | "d_plus" | "d" | "f",
        number
      >
    >;
    return [
      { label: "A+", value: gd.a_plus ?? 0, color: theme.success },
      { label: "A", value: gd.a ?? 0, color: theme.success },
      { label: "B+", value: gd.b_plus ?? 0, color: theme.primary },
      { label: "B", value: gd.b ?? 0, color: theme.primary },
      { label: "C+", value: gd.c_plus ?? 0, color: theme.info },
      { label: "C", value: gd.c ?? 0, color: theme.info },
      {
        label: "D",
        value: (gd.d_plus ?? 0) + (gd.d ?? 0),
        color: theme.warning,
      },
      { label: "F", value: gd.f ?? 0, color: theme.destructive },
    ];
  }, [
    data,
    theme.destructive,
    theme.info,
    theme.primary,
    theme.success,
    theme.warning,
  ]);

  const totalBehavior =
    (data?.behavior_positive_count ?? 0) + (data?.behavior_negative_count ?? 0);
  const positiveRatio =
    totalBehavior > 0
      ? Math.round(((data?.behavior_positive_count ?? 0) / totalBehavior) * 100)
      : 100;

  return (
    <ScreenScrollView
      edges={["bottom", "left", "right"]}
      onRefresh={async () => {
        await intelligenceQuery.refetch();
      }}
      refreshing={intelligenceQuery.isRefetching}
      contentContainerStyle={{
        paddingTop: 12,
        paddingBottom: Math.max(insets.bottom, 16) + 110,
        paddingHorizontal: 16,
        gap: 14,
      }}
    >
      {teachingClasses.length > 0 ? (
        <ScrollView
          horizontal
          directionalLockEnabled
          disallowInterruption
          showsHorizontalScrollIndicator={false}
          contentContainerStyle={{ alignItems: "center", gap: 8 }}
        >
          <Chip
            label={t("intelligence_all_sections")}
            selected={selectedSectionId === "all"}
            onPress={() => setSelectedSectionId("all")}
          />
          {teachingClasses.map((cls) => {
            const label = l(cls.name_ar, cls.name) || cls.name;
            return (
              <Chip
                key={cls.section_id}
                label={label}
                selected={selectedSectionId === cls.section_id}
                onPress={() => setSelectedSectionId(cls.section_id)}
              />
            );
          })}
        </ScrollView>
      ) : null}

      {intelligenceQuery.isPending ? (
        <IntelligenceSkeleton />
      ) : intelligenceQuery.isError || !data ? (
        <ErrorState
          title={t("common_error")}
          onRetry={() => void intelligenceQuery.refetch()}
        />
      ) : (
        <>
          {/* Top KPI Row (Desktop Overview style) */}
          <View className="flex-row gap-3">
            <Card variant="outline" padding="three" className="flex-1 gap-1">
              <Text className="text-start text-xs text-muted-foreground">
                {t("intelligence_graded_students")}
              </Text>
              <Text className="text-start font-mono text-2xl font-bold text-foreground">
                {formatNumber(data.graded_students_count)}
              </Text>
            </Card>

            <Card variant="outline" padding="three" className="flex-1 gap-1">
              <Text className="text-start text-xs text-muted-foreground">
                {t("intelligence_at_risk")}
              </Text>
              <Text className="text-start font-mono text-2xl font-bold text-destructive">
                {formatNumber(data.at_risk_students_count)}
              </Text>
            </Card>

            <Card variant="outline" padding="three" className="flex-1 gap-1">
              <Text className="text-start text-xs text-muted-foreground">
                {t("behavior_score_net")}
              </Text>
              <Text
                className={`text-start font-mono text-2xl font-bold ${
                  data.behavior_net_points >= 0
                    ? "text-primary"
                    : "text-destructive"
                }`}
              >
                {data.behavior_net_points > 0
                  ? `+${formatNumber(data.behavior_net_points)}`
                  : formatNumber(data.behavior_net_points)}
              </Text>
            </Card>
          </View>

          {/* 5-Axis Radar Chart (matching Desktop AcademicIntelligenceCard) */}
          <Card variant="outline" padding="four" className="gap-3">
            <Text className="text-start text-sm font-semibold text-foreground">
              {t("behavior_title")}
            </Text>
            <StatsRadarChart
              data={radarData}
              size={210}
              color={theme.primary}
            />
          </Card>

          {/* Conduct Segmented Ratio Bar */}
          <Card variant="outline" padding="four" className="gap-3">
            <View className="flex-row items-center justify-between">
              <Text className="text-xs font-semibold text-success">
                {t("behavior_record_merit")}:{" "}
                <Text className="font-mono">
                  {formatNumber(data.behavior_positive_count)}
                </Text>
              </Text>
              <Text className="text-xs font-semibold text-destructive">
                {t("behavior_record_violation")}:{" "}
                <Text className="font-mono">
                  {formatNumber(data.behavior_negative_count)}
                </Text>
              </Text>
            </View>
            <View className="h-2.5 w-full flex-row overflow-hidden rounded-full bg-muted">
              <View
                style={{
                  width: `${positiveRatio}%`,
                  backgroundColor: theme.success,
                  height: "100%",
                }}
              />
              {totalBehavior > 0 && positiveRatio < 100 ? (
                <View
                  style={{
                    width: `${100 - positiveRatio}%`,
                    backgroundColor: theme.destructive,
                    height: "100%",
                  }}
                />
              ) : null}
            </View>
          </Card>

          {/* Grade Distribution Bar Chart */}
          {data.graded_records_count > 0 ? (
            <Card variant="outline" padding="four" className="gap-3">
              <Text className="text-start text-sm font-semibold text-foreground">
                {t("intelligence_grade_distribution")}
              </Text>
              <StatsBarChart items={gradeBars} height={120} />
            </Card>
          ) : null}
        </>
      )}
    </ScreenScrollView>
  );
}

function StudentBehaviorView() {
  const {
    dependents,
    selectedDependent,
    setSelectedDependentId,
    targetStudentId,
  } = useEffectiveContext();
  const theme = useTheme();
  const { t, isArabic, formatDate } = useI18n();

  const [filterType, setFilterType] = useState<"all" | "merit" | "violation">(
    "all",
  );

  const isGuardian = dependents.length > 0;
  const requestedStudentId =
    selectedDependent?.student_id ?? targetStudentId ?? undefined;

  const { studentId, isLinked, isResolving, identityMissing, retryIdentity } =
    useLinkedStudentId(requestedStudentId);

  const behaviorQuery = useStudentBehaviorQuery(studentId);

  const rawRecords = behaviorQuery.data ?? [];
  const records = [...rawRecords].sort((a, b) =>
    b.created_at.localeCompare(a.created_at),
  );

  const filteredRecords = records.filter((rec) => {
    if (filterType === "all") return true;
    return rec.record_type.toLowerCase() === filterType;
  });

  const netPoints = records.reduce((total, rec) => total + rec.points, 0);
  const meritsCount = records.filter((r) => r.points > 0).length;
  const violationsCount = records.filter((r) => r.points < 0).length;
  const totalCount = meritsCount + violationsCount;
  const positivePct =
    totalCount > 0 ? Math.round((meritsCount / totalCount) * 100) : 100;

  const hasStudentContext = Boolean(requestedStudentId);
  const hasSelectedStudent = Boolean(requestedStudentId);
  const missingStudentProfile = identityMissing;

  return (
    <StudentRecordLayout
      title={t("behavior_title")}
      showBack={false}
      contentContainerClassName="gap-four px-four pb-[130px]"
      isPending={
        hasSelectedStudent &&
        (isResolving || (isLinked && behaviorQuery.isPending))
      }
      isError={
        !hasStudentContext ||
        missingStudentProfile ||
        (hasSelectedStudent && !isResolving && !isLinked) ||
        behaviorQuery.isError
      }
      canRetry={!missingStudentProfile && (isLinked || behaviorQuery.isError)}
      errorTitle={
        missingStudentProfile ? t("student_profile_missing") : undefined
      }
      errorDescription={
        missingStudentProfile
          ? undefined
          : hasStudentContext
            ? isLinked
              ? undefined
              : t("student_access_denied")
            : t("behavior_student_context_required")
      }
      onRetry={() =>
        void (isLinked ? behaviorQuery.refetch() : retryIdentity())
      }
    >
      {isGuardian && dependents.length > 1 ? (
        <View className="gap-two">
          <Text className="text-xs font-bold uppercase tracking-wider text-muted-foreground">
            {t("home_dependents")}
          </Text>
          <View className="flex-row gap-two">
            {dependents.map((dep) => {
              const selected = dep.student_id === selectedDependent?.student_id;
              const depName = isArabic
                ? dep.full_name_ar || dep.full_name
                : dep.full_name;
              return (
                <Pressable
                  key={dep.student_id}
                  accessibilityRole="button"
                  accessibilityState={{ selected }}
                  onPress={() => setSelectedDependentId(dep.student_id)}
                  className={`rounded-full px-four py-two ${
                    selected ? "bg-primary" : "border border-border bg-card"
                  }`}
                >
                  <Text
                    className={`text-xs font-bold ${
                      selected ? "text-primary-foreground" : "text-foreground"
                    }`}
                  >
                    {depName}
                  </Text>
                </Pressable>
              );
            })}
          </View>
        </View>
      ) : null}

      <Card variant="outline" padding="four">
        <StatsRingChart
          percentage={positivePct}
          size={100}
          strokeWidth={9}
          color={netPoints >= 0 ? theme.success : theme.destructive}
          centerLabel={
            netPoints > 0
              ? `+${formatNumber(netPoints)}`
              : formatNumber(netPoints)
          }
          centerSublabel={t("behavior_score_net")}
          legend={[
            {
              label: t("behavior_record_merit"),
              value: formatNumber(meritsCount),
              color: theme.success,
            },
            {
              label: t("behavior_record_violation"),
              value: formatNumber(violationsCount),
              color: theme.destructive,
            },
          ]}
        />
      </Card>

      <View className="flex-row items-center gap-two">
        <Chip
          label={t("filter_all") || "All"}
          selected={filterType === "all"}
          onPress={() => setFilterType("all")}
        />
        <Chip
          label={t("behavior_record_merit")}
          selected={filterType === "merit"}
          onPress={() => setFilterType("merit")}
        />
        <Chip
          label={t("behavior_record_violation")}
          selected={filterType === "violation"}
          onPress={() => setFilterType("violation")}
        />
      </View>

      {filteredRecords.length === 0 ? (
        <View className="py-ten">
          <EmptyState
            title={t("behavior_empty_title")}
            description={t("behavior_empty_desc")}
          />
        </View>
      ) : (
        <View className="gap-three">
          {filteredRecords.map((record) => {
            const isPositive = record.points >= 0;
            const recordType = record.record_type.toLowerCase();
            const typeKey = behaviorTypeKeys[recordType];
            return (
              <Card key={record.id} variant="outline" padding="four">
                <View className="flex-row items-center justify-between pb-two">
                  <Badge
                    variant={isPositive ? "default" : "destructive"}
                    className="px-two py-half"
                  >
                    <Text
                      className={`text-xs font-bold ${
                        isPositive
                          ? "text-primary-foreground"
                          : "text-destructive-foreground"
                      }`}
                    >
                      {typeKey ? t(typeKey) : t("behavior_record_other")}
                    </Text>
                  </Badge>

                  <Text
                    className={`font-mono text-sm font-extrabold ${
                      isPositive ? "text-primary" : "text-destructive"
                    }`}
                  >
                    {isPositive
                      ? `+${formatNumber(record.points)}`
                      : formatNumber(record.points)}
                  </Text>
                </View>

                {record.description ? (
                  <Text className="text-start text-sm font-medium leading-5 text-foreground">
                    {record.description}
                  </Text>
                ) : null}

                <View className="mt-two flex-row items-center justify-between border-t border-border/40 pt-two">
                  <Text className="text-xs text-muted-foreground">
                    {formatDate(record.created_at)}
                  </Text>
                </View>
              </Card>
            );
          })}
        </View>
      )}
    </StudentRecordLayout>
  );
}

export default function BehaviorTabScreen() {
  const { hasPermission, targetStudentId } = useEffectiveContext();
  const canReadIntelligence = hasPermission("section:read") && !targetStudentId;

  return canReadIntelligence ? (
    <StaffIntelligenceView />
  ) : (
    <StudentBehaviorView />
  );
}
