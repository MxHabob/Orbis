/**
 * @module @orbis/mobile/app/(app)/class/[id]/index
 *
 * Desktop-aligned Class Hub (`section-details.svelte` + `academics-overview.svelte`):
 * - Uses true server-side infinite scroll (`useClassRosterInfiniteQuery`, 25/page)
 *   plus lightweight metadata (`useTeacherClassMetaQuery`)
 * - Interactive Class Hero with animated status ticker & section color
 * - Direct Action Buttons (Attendance, Record Grades, Class Schedule)
 * - Teacher-scoped Subjects with backend colors
 * - Direct Student DataTable with server-side search
 */

import { FLOATING_HEADER_OFFSET, Header } from "@/components/header";
import { ScreenScrollView } from "@/components/layout/screen-scroll-view";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { DataTable, type DataTableColumn } from "@/components/ui/data-table";
import { EmptyState } from "@/components/ui/empty-state";
import { ErrorState } from "@/components/ui/error-state";
import { LoadingIndicator } from "@/components/ui/loading-indicator";
import { SearchInput } from "@/components/ui/search-input";
import { SkeletonClassOverview } from "@/components/ui/skeleton";
import { Text } from "@/components/ui/text";
import {
  useClassRosterInfiniteQuery,
  useClassScheduleQuery,
  useTeacherClassMetaQuery,
} from "@/hooks/use-api-queries";
import { useTheme } from "@/hooks/use-theme";
import { useEntitlements } from "@/hooks/use-entitlements";
import {
  useLearningCoursesDashboardQuery,
  useLiveSessionsDashboardQuery,
} from "@/hooks/use-learning-queries";
import { LiveSessionsSection } from "@/components/learning/live-sessions-section";
import { LearningCoursesSection } from "@/components/learning/learning-courses-section";
import { useI18n } from "@/lib/i18n";
import { useEffectiveContext } from "@/providers/effective-context";
import {
  AcademicCap,
  Calendar,
  ClipboardDocumentCheck,
  Pencil,
} from "@orbis/icons/native";
import type { StudentDto } from "@orbis/sdk";
import { useLocalSearchParams, useRouter } from "expo-router";
import { useCallback, useEffect, useMemo, useState } from "react";
import {
  type NativeScrollEvent,
  type NativeSyntheticEvent,
  View,
} from "react-native";
import Animated, {
  FadeInDown,
  FadeOutUp,
  useReducedMotion,
} from "react-native-reanimated";
import { useSafeAreaInsets } from "react-native-safe-area-context";

const TICK_INTERVAL_MS = 4500;

export default function ClassIndexScreen() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const classId = typeof id === "string" ? id : undefined;
  const router = useRouter();
  const insets = useSafeAreaInsets();
  const theme = useTheme();
  const reduceMotion = useReducedMotion();
  const { t, isArabic, formatNumber } = useI18n();
  const { hasAnyPermission } = useEffectiveContext();
  const { isModuleEnabled } = useEntitlements();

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

  const [searchInput, setSearchInput] = useState("");
  const [debouncedSearch, setDebouncedSearch] = useState("");
  const [tickerIdx, setTickerIdx] = useState(0);

  useEffect(() => {
    const timer = setTimeout(() => setDebouncedSearch(searchInput), 250);
    return () => clearTimeout(timer);
  }, [searchInput]);

  const metaQuery = useTeacherClassMetaQuery(classId);
  const rosterQuery = useClassRosterInfiniteQuery(classId, debouncedSearch);
  const scheduleQuery = useClassScheduleQuery(classId);

  const classItem = metaQuery.data?.classItem;
  const className = classItem
    ? isArabic
      ? classItem.name_ar || classItem.name
      : classItem.name
    : t("teacher_class_roster");

  const accentColor =
    classItem?.color && classItem.color.startsWith("#")
      ? classItem.color
      : theme.primary;

  const roster = useMemo(
    () => rosterQuery.data?.pages.flatMap((page) => page.items) ?? [],
    [rosterQuery.data?.pages],
  );
  const totalStudentsCount =
    rosterQuery.data?.pages[0]?.totalCount ?? roster.length;
  const subjects = useMemo(
    () => metaQuery.data?.subjects ?? [],
    [metaQuery.data?.subjects],
  );
  const subjectColorMap = useMemo(() => {
    const map: Record<string, string> = {};
    for (const sub of subjects) {
      if (sub.id && sub.color) {
        map[sub.id] = sub.color;
      }
    }
    return map;
  }, [subjects]);
  const scheduleCount = scheduleQuery.data?.length ?? 0;

  const tickerItems = useMemo(() => {
    const items: string[] = [
      t("class_students_count", { count: formatNumber(totalStudentsCount) }),
    ];
    if (scheduleCount > 0) {
      items.push(`${formatNumber(scheduleCount)} ${t("home_action_schedule")}`);
    }
    if (subjects.length > 0) {
      items.push(
        `${formatNumber(subjects.length)} ${t("class_subjects_title")}`,
      );
    }
    return items;
  }, [formatNumber, scheduleCount, subjects.length, t, totalStudentsCount]);

  useEffect(() => {
    if (tickerItems.length <= 1) return;
    const timer = setInterval(() => {
      setTickerIdx((prev) => (prev + 1) % tickerItems.length);
    }, TICK_INTERVAL_MS);
    return () => clearInterval(timer);
  }, [tickerItems.length]);

  const handleScrollNearBottom = useCallback(
    (event: NativeSyntheticEvent<NativeScrollEvent>) => {
      if (!rosterQuery.hasNextPage || rosterQuery.isFetchingNextPage) return;
      const { layoutMeasurement, contentOffset, contentSize } =
        event.nativeEvent;
      if (
        layoutMeasurement.height + contentOffset.y >=
        contentSize.height - 200
      ) {
        void rosterQuery.fetchNextPage();
      }
    },
    [rosterQuery],
  );

  const canMarkAttendance = hasAnyPermission([
    "attendance:write",
    "academics:attendance:write",
    "*",
  ]);
  const canRecordGrades = hasAnyPermission([
    "grade:write",
    "grades:write",
    "academics:grade:write",
    "*",
  ]);

  const columns = useMemo<DataTableColumn<StudentDto>[]>(
    () => [
      {
        key: "index",
        title: "#",
        width: 36,
        align: "center",
        render: (_item, idx) => (
          <Text className="font-mono text-xs text-muted-foreground">
            {formatNumber(idx + 1)}
          </Text>
        ),
      },
      {
        key: "name",
        title: t("student_profile"),
        flex: 2,
        render: (student) => (
          <Text
            numberOfLines={1}
            className="text-start text-sm font-medium text-foreground"
          >
            {isArabic
              ? student.name_ar || student.full_name
              : student.display_name || student.full_name}
          </Text>
        ),
      },
      {
        key: "number",
        title: "#",
        flex: 1,
        align: isArabic ? "left" : "right",
        render: (student) => (
          <Text
            numberOfLines={1}
            className="font-mono text-xs text-muted-foreground"
          >
            {student.student_number || "—"}
          </Text>
        ),
      },
    ],
    [formatNumber, isArabic, t],
  );

  const activeTickerText =
    tickerItems[tickerIdx % Math.max(1, tickerItems.length)] ?? "";

  const isPending =
    metaQuery.isInScope && (metaQuery.isPending || rosterQuery.isPending);
  const isError =
    !metaQuery.isInScope || metaQuery.isError || rosterQuery.isError;

  return (
    <View className="flex-1 bg-background">
      <Header
        floating
        title={t("teacher_class_roster")}
        showBack
        onBack={() => router.back()}
      />

      <ScreenScrollView
        edges={["bottom", "left", "right"]}
        horizontalPadding="four"
        refreshing={metaQuery.isRefetching || rosterQuery.isRefetching}
        onRefresh={
          metaQuery.isInScope
            ? () => {
                void metaQuery.refetch();
                void rosterQuery.refetch();
                void scheduleQuery.refetch();
              }
            : undefined
        }
        scrollViewProps={{
          onScroll: handleScrollNearBottom,
        }}
        contentContainerStyle={{
          width: "100%",
          maxWidth: 680,
          alignSelf: "center",
          paddingTop: insets.top + FLOATING_HEADER_OFFSET,
          paddingBottom: Math.max(insets.bottom, 16) + 96,
          gap: 16,
        }}
      >
        {isPending ? (
          <SkeletonClassOverview rows={6} />
        ) : isError ? (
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
                  }
                : undefined
            }
          />
        ) : (
          <>
            {/* Desktop SectionDetails / AcademicsOverview Side-by-Side Hero */}
            <View className="flex-row items-center gap-3.5 pt-1">
              <View
                className="h-14 w-14 shrink-0 items-center justify-center rounded-md border"
                style={{
                  borderColor: accentColor,
                  backgroundColor: `${accentColor}16`,
                }}
              >
                <AcademicCap size={28} color={accentColor} />
              </View>

              <View className="min-w-0 flex-1 items-start gap-1">
                <View className="flex-row flex-wrap items-center gap-2">
                  <Text
                    numberOfLines={1}
                    className="text-start text-xl font-bold tracking-tight text-foreground"
                  >
                    {className}
                  </Text>
                  {classItem?.level ? (
                    <Badge variant="outline" size="sm">
                      {classItem.level}
                    </Badge>
                  ) : null}
                </View>

                <View className="min-h-5 justify-center overflow-hidden">
                  <Animated.View
                    key={`${tickerIdx}-${activeTickerText}`}
                    entering={
                      reduceMotion ? undefined : FadeInDown.duration(160)
                    }
                    exiting={reduceMotion ? undefined : FadeOutUp.duration(140)}
                    className="flex-row items-center gap-1.5"
                  >
                    <View
                      className="h-1.5 w-1.5 rounded-sm"
                      style={{ backgroundColor: accentColor }}
                    />
                    <Text className="text-start text-xs font-medium text-muted-foreground">
                      {activeTickerText}
                    </Text>
                  </Animated.View>
                </View>
              </View>
            </View>

            {/* Direct Action Buttons */}
            {classId ? (
              <View className="flex-row flex-wrap items-center gap-2">
                {canMarkAttendance ? (
                  <Button
                    title={t("home_action_attendance")}
                    icon={
                      <ClipboardDocumentCheck
                        size={15}
                        color={theme.primaryForeground}
                      />
                    }
                    onPress={() =>
                      router.push(`/(app)/class/${classId}/attendance`)
                    }
                    size="sm"
                  />
                ) : null}
                {canRecordGrades ? (
                  <Button
                    title={t("teacher_record_grades")}
                    icon={<Pencil size={15} color={theme.foreground} />}
                    variant="outline"
                    onPress={() =>
                      router.push(`/(app)/class/${classId}/grades`)
                    }
                    size="sm"
                  />
                ) : null}
                <Button
                  title={t("home_action_schedule")}
                  icon={<Calendar size={15} color={theme.foreground} />}
                  variant="outline"
                  onPress={() =>
                    router.push(`/(app)/class/${classId}/schedule`)
                  }
                  size="sm"
                />
              </View>
            ) : null}

            {/* Teacher-scoped Subjects */}
            {subjects.length > 0 ? (
              <View className="gap-1.5">
                <Text className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                  {t("class_subjects_title")}
                </Text>
                <View className="flex-row flex-wrap gap-1.5">
                  {subjects.map((sub) => {
                    const subColor =
                      sub.color && sub.color.startsWith("#")
                        ? sub.color
                        : accentColor;
                    return (
                      <View
                        key={sub.id}
                        className="flex-row items-center gap-1.5 rounded-sm border border-border bg-card px-2.5 py-1"
                      >
                        <View
                          className="h-2 w-2 rounded-xs"
                          style={{ backgroundColor: subColor }}
                        />
                        <Text className="text-xs font-medium text-foreground">
                          {isArabic ? sub.name_ar || sub.name : sub.name}
                        </Text>
                      </View>
                    );
                  })}
                </View>
              </View>
            ) : null}

            {/* Server-side Roster Search */}
            <SearchInput
              value={searchInput}
              onChangeText={setSearchInput}
              loading={rosterQuery.isFetching && Boolean(debouncedSearch)}
              placeholder={t("class_search_students")}
            />

            {/* Direct Student DataTable */}
            <DataTable
              data={roster}
              columns={columns}
              keyExtractor={(item) => String(item.id)}
              onRowPress={(item) => router.push(`/(app)/student/${item.id}`)}
              emptyComponent={<EmptyState title={t("teacher_no_students")} />}
            />

            {rosterQuery.isFetchingNextPage ? (
              <View className="items-center py-2">
                <LoadingIndicator size="sm" />
              </View>
            ) : null}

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
          </>
        )}
      </ScreenScrollView>
    </View>
  );
}
