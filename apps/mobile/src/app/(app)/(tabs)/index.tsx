import { BubbleGrid } from "@/components/home/bubble-grid";
import { HomeHero } from "@/components/home/home-hero";
import { HomeTileSkeletonGrid } from "@/components/home/home-sections";
import type { BubbleItem } from "@/components/home/types";
import { ScreenScrollView } from "@/components/layout/screen-scroll-view";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { EmptyState } from "@/components/ui/empty-state";
import { ErrorState } from "@/components/ui/error-state";
import { Text } from "@/components/ui/text";
import {
  useDashboardQuery,
  useSystemSettingsQuery,
} from "@/hooks/use-api-queries";
import {
  useLearningCoursesDashboardQuery,
  useLiveSessionsDashboardQuery,
} from "@/hooks/use-learning-queries";
import { LiveSessionsSection } from "@/components/learning/live-sessions-section";
import { LearningCoursesSection } from "@/components/learning/learning-courses-section";
import { useEntitlements } from "@/hooks/use-entitlements";
import { useTheme } from "@/hooks/use-theme";
import { useAuth } from "@/lib/api/auth-context";
import { useI18n } from "@/lib/i18n";
import { useEffectiveContext } from "@/providers/effective-context";
import {
  AcademicCap,
  Calendar,
  ChartBar,
  ClipboardDocumentCheck,
  CreditCard,
  Pencil,
  ShieldCheck,
} from "@orbis/icons/native";
import { useRouter } from "expo-router";
import { type ReactNode, useCallback, useMemo, useState } from "react";
import { View, useWindowDimensions } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

const ACCENT_PALETTE = [
  "#6366F1",
  "#0EA5E9",
  "#10B981",
  "#F59E0B",
  "#EC4899",
  "#8B5CF6",
];

type DirectActionItem = {
  id: string;
  label: string;
  icon: ReactNode;
  onPress: () => void;
};

type StatCardItem = {
  id: string;
  label: string;
  value: string;
  detail?: string;
};

export default function HomeScreen() {
  const router = useRouter();
  const theme = useTheme();
  const {
    user,
    effectiveContext,
    selectedInstitution,
    isLoading: authLoading,
    error: authError,
  } = useAuth();
  const { t, l, isArabic, formatNumber } = useI18n();
  const insets = useSafeAreaInsets();
  const { width } = useWindowDimensions();
  const isTablet = width >= 600;
  const isCompactPhone = width < 380;
  const { isModuleEnabled } = useEntitlements();
  const { data: systemSettings } = useSystemSettingsQuery();
  const {
    isReady,
    activePeriodId,
    setSelectedDependentId,
    selectedClassId,
    hasPermission,
    hasAnyPermission,
    targetStudentId,
    refreshContext,
  } = useEffectiveContext();

  const [refreshing, setRefreshing] = useState(false);

  const canReadDashboard = hasPermission("dashboard:read");
  const dashboardQuery = useDashboardQuery(canReadDashboard, activePeriodId);
  const isAiChatEnabled = Boolean(systemSettings?.ai?.mobile_chat_enabled);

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

  const dependents = useMemo(
    () => effectiveContext?.dependents ?? [],
    [effectiveContext?.dependents],
  );
  const teachingClasses = useMemo(
    () => effectiveContext?.teaching_classes ?? [],
    [effectiveContext?.teaching_classes],
  );

  const primaryClass = useMemo(
    () =>
      teachingClasses.find((cls) => cls.section_id === selectedClassId) ??
      teachingClasses[0] ??
      null,
    [selectedClassId, teachingClasses],
  );

  const feeDependent = useMemo(
    () => dependents.find((dep) => dep.is_fee_payer) ?? dependents[0] ?? null,
    [dependents],
  );

  const handleRefresh = useCallback(async () => {
    setRefreshing(true);
    try {
      await Promise.all([
        refreshContext(),
        canReadDashboard ? dashboardQuery.refetch() : Promise.resolve(),
      ]);
    } finally {
      setRefreshing(false);
    }
  }, [canReadDashboard, dashboardQuery, refreshContext]);

  const fullName =
    l(user?.full_name_ar, user?.full_name) ||
    user?.full_name ||
    user?.email ||
    "";
  const firstName = fullName ? fullName.trim().split(" ")[0] : "";
  const institutionName =
    l(selectedInstitution?.name_ar, selectedInstitution?.name) ||
    selectedInstitution?.name;

  const dashboardData = dashboardQuery.data as
    | {
        total_students?: number;
        enrolled_students?: number;
        enrollment_rate?: number;
        total_employees?: number;
        total_staff?: number;
        total_classes?: number;
        active_sections?: number;
        total_subjects?: number;
      }
    | undefined;

  // Unified circular bubbles (dependents + classes + student academics) in one clean place without section headers
  const unifiedBubbles = useMemo<BubbleItem[]>(() => {
    const items: BubbleItem[] = [];

    dependents.forEach((dep, index) => {
      const displayName = isArabic
        ? dep.full_name_ar || dep.full_name
        : dep.full_name;
      const depFirstName = displayName.split(" ")[0] || displayName;
      items.push({
        id: `dep-${dep.student_id}`,
        label: depFirstName,
        sublabel:
          dep.current_section_name ?? dep.current_grade_level ?? undefined,
        showAvatar: true,
        accentColor: ACCENT_PALETTE[index % ACCENT_PALETTE.length],
        badgeText: dep.is_fee_payer ? t("home_badge_statement") : undefined,
        onPress: () => {
          setSelectedDependentId(dep.student_id);
          router.push(`/(app)/student/${dep.student_id}`);
        },
      });
    });

    teachingClasses.forEach((cls, index) => {
      const color =
        ACCENT_PALETTE[(index + dependents.length) % ACCENT_PALETTE.length];
      items.push({
        id: `cls-${cls.section_id}`,
        label: isArabic ? cls.name_ar || cls.name : cls.name,
        sublabel: cls.level ?? undefined,
        accentColor: color,
        icon: <AcademicCap size={32} color={color} />,
        onPress: () => {
          router.push(`/(app)/class/${cls.section_id}`);
        },
      });
    });

    if (targetStudentId) {
      items.push(
        {
          id: "stu-attendance",
          label: t("student_attendance"),
          accentColor: "#10B981",
          icon: <ClipboardDocumentCheck size={28} color="#10B981" />,
          onPress: () =>
            router.push(`/(app)/student/${targetStudentId}/attendance`),
        },
        {
          id: "stu-grades",
          label: t("student_grades"),
          accentColor: "#6366F1",
          icon: <ChartBar size={28} color="#6366F1" />,
          onPress: () =>
            router.push(`/(app)/student/${targetStudentId}/grades`),
        },
        {
          id: "stu-schedule",
          label: t("student_schedule"),
          accentColor: "#0EA5E9",
          icon: <Calendar size={28} color="#0EA5E9" />,
          onPress: () =>
            router.push(`/(app)/student/${targetStudentId}/schedule`),
        },
        {
          id: "stu-fees",
          label: t("student_statement_title"),
          accentColor: "#F59E0B",
          icon: <CreditCard size={28} color="#F59E0B" />,
          onPress: () => router.push(`/(app)/student/${targetStudentId}/fees`),
        },
      );
    }

    return items;
  }, [
    dependents,
    isArabic,
    router,
    setSelectedDependentId,
    t,
    targetStudentId,
    teachingClasses,
  ]);

  // Desktop WidgetCards parity
  const statCards = useMemo<StatCardItem[]>(() => {
    if (!canReadDashboard || !dashboardData) return [];
    const staffCount =
      dashboardData.total_employees ?? dashboardData.total_staff ?? 0;
    const enrollmentRate = Math.round(dashboardData.enrollment_rate ?? 0);
    const enrolledCount = dashboardData.enrolled_students ?? 0;

    return [
      {
        id: "stat-students",
        label: t("home_stat_students"),
        value: formatNumber(dashboardData.total_students ?? 0),
      },
      {
        id: "stat-classes",
        label: t("home_stat_classes"),
        value: formatNumber(
          dashboardData.active_sections ?? dashboardData.total_classes ?? 0,
        ),
      },
      {
        id: "stat-staff",
        label: t("home_stat_staff"),
        value: formatNumber(staffCount),
      },
      {
        id: "stat-enrollment",
        label: t("home_stat_enrollment"),
        value: `${formatNumber(enrollmentRate)}%`,
        detail: t("home_stat_enrolled_detail", {
          count: formatNumber(enrolledCount),
        }),
      },
      {
        id: "stat-subjects",
        label: t("home_stat_subjects"),
        value: formatNumber(dashboardData.total_subjects ?? 0),
      },
    ];
  }, [canReadDashboard, dashboardData, formatNumber, t]);

  // Desktop QuickActions parity: rendered as Buttons at the bottom (not cards)
  const actionButtons = useMemo<DirectActionItem[]>(() => {
    const items: DirectActionItem[] = [];

    if (primaryClass && hasPermission("attendance:write")) {
      items.push({
        id: "action-attendance",
        label: t("home_action_attendance"),
        icon: <ClipboardDocumentCheck size={15} color={theme.foreground} />,
        onPress: () =>
          router.push(`/(app)/class/${primaryClass.section_id}/attendance`),
      });
    }

    if (primaryClass && hasPermission("grade:write")) {
      items.push({
        id: "action-grades",
        label: t("teacher_record_grades"),
        icon: <Pencil size={15} color={theme.foreground} />,
        onPress: () =>
          router.push(`/(app)/class/${primaryClass.section_id}/grades`),
      });
    }

    const feeTargetId = feeDependent?.student_id ?? targetStudentId;
    if (
      feeTargetId &&
      (feeDependent?.is_fee_payer ||
        hasAnyPermission(["fee:read", "fee:write"]))
    ) {
      items.push({
        id: "action-fees",
        label: t("student_statement_title"),
        icon: <CreditCard size={15} color={theme.foreground} />,
        onPress: () => router.push(`/(app)/student/${feeTargetId}/fees`),
      });
    }

    if (primaryClass) {
      items.push({
        id: "action-class-schedule",
        label: t("home_action_schedule"),
        icon: <Calendar size={15} color={theme.foreground} />,
        onPress: () =>
          router.push(`/(app)/class/${primaryClass.section_id}/schedule`),
      });
    }

    if (hasAnyPermission(["approval:read", "approval:write"])) {
      items.push({
        id: "action-approvals",
        label: t("home_action_approvals"),
        icon: <ShieldCheck size={15} color={theme.foreground} />,
        onPress: () => router.push("/(app)/notifications"),
      });
    }

    if (isModuleEnabled("learning")) {
      items.push({
        id: "action-learning",
        label: t("home_action_learning"),
        icon: <AcademicCap size={15} color={theme.foreground} />,
        onPress: () => router.push("/(app)/learning"),
      });
    }

    return items;
  }, [
    feeDependent,
    hasAnyPermission,
    hasPermission,
    isModuleEnabled,
    primaryClass,
    router,
    t,
    targetStudentId,
    theme.foreground,
  ]);

  const hasAnyContent =
    unifiedBubbles.length > 0 ||
    statCards.length > 0 ||
    actionButtons.length > 0 ||
    liveDashboard.sessions.length > 0 ||
    learningDashboard.courses.length > 0;

  return (
    <ScreenScrollView
      edges={["bottom", "left", "right"]}
      horizontalPadding={isTablet ? 24 : isCompactPhone ? 12 : 16}
      refreshing={refreshing}
      onRefresh={() => void handleRefresh()}
      contentContainerStyle={{
        paddingBottom: Math.max(insets.bottom, 16) + 96,
        gap: isCompactPhone ? 16 : 20,
      }}
    >
      <HomeHero
        firstName={firstName}
        institutionName={institutionName}
        totalStudents={dashboardData?.total_students}
        totalClasses={
          dashboardData?.active_sections ?? dashboardData?.total_classes
        }
        isAiChatEnabled={isAiChatEnabled}
      />

      {(!isReady || authLoading) && !effectiveContext ? (
        <HomeTileSkeletonGrid />
      ) : authError && !effectiveContext ? (
        <ErrorState
          title={t("common_error")}
          description={authError}
          onRetry={() => void refreshContext()}
        />
      ) : !hasAnyContent ? (
        <EmptyState
          title={t("home_empty_title")}
          description={t("home_empty_desc")}
        />
      ) : (
        <>
          {/* Unified clean bubbles without section titles */}
          {unifiedBubbles.length > 0 ? (
            <BubbleGrid
              items={unifiedBubbles}
              bubbleSize={isCompactPhone ? 68 : 74}
            />
          ) : null}

          {/* Compact & Responsive Stat Cards (Desktop Academics Overview / WidgetCards parity) */}
          {statCards.length > 0 ? (
            <View className="flex-row flex-wrap gap-2.5">
              {statCards.map((stat) => (
                <Card
                  key={stat.id}
                  className="justify-between p-three"
                  style={{
                    flexBasis: isTablet ? "31%" : "47%",
                    flexGrow: 1,
                  }}
                >
                  <Text
                    numberOfLines={1}
                    className="text-xs font-medium text-muted-foreground"
                  >
                    {stat.label}
                  </Text>
                  <View className="mt-1.5">
                    <Text className="font-mono text-lg font-bold tracking-tight text-foreground">
                      {stat.value}
                    </Text>
                    {stat.detail ? (
                      <Text
                        numberOfLines={1}
                        className="mt-0.5 text-xs text-muted-foreground"
                      >
                        {stat.detail}
                      </Text>
                    ) : null}
                  </View>
                </Card>
              ))}
            </View>
          ) : null}

          {/* Desktop QuickActions parity: Buttons at the bottom (not cards) */}
          {actionButtons.length > 0 ? (
            <View className="flex-row flex-wrap items-center justify-center gap-2.5">
              {actionButtons.map((action) => (
                <Button
                  key={action.id}
                  title={action.label}
                  icon={action.icon}
                  variant="outline"
                  size="sm"
                  onPress={action.onPress}
                />
              ))}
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
          />
        </>
      )}
    </ScreenScrollView>
  );
}
