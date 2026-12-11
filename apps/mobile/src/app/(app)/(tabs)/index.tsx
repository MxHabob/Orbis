import { useState } from "react";
import { BookOpen, ChatBubbles, CreditCard, User } from "@orbis/icons/native";
import {
  AssignmentChecklist,
  Attendance,
  Grades,
  Schedule,
} from "@orbis/icons/native/Illustrations";
import { useRouter } from "expo-router";
import { Pressable, View } from "react-native";
import { HomeHero } from "@/components/home/home-hero";
import {
  HomeSection,
  HomeTileGrid,
  HomeTileSkeletonGrid,
} from "@/components/home/home-sections";
import type { HomeTileData } from "@/components/home/types";
import { ScreenScrollView } from "@/components/layout/screen-scroll-view";
import { Card } from "@/components/ui/card";
import { EmptyState } from "@/components/ui/empty-state";
import { Text } from "@/components/ui/text";
import { useToast } from "@/components/ui/toast";
import {
  isApiNotFoundError,
  useDashboardQuery,
  useMyStudentQuery,
} from "@/hooks/use-api-queries";
import { useTheme } from "@/hooks/use-theme";
import { useAuth } from "@/lib/api";
import { getRoleOptions, getRoleWorkspace } from "@/lib/api/roles";
import { useI18n } from "@/lib/i18n";
import { useEffectiveContext } from "@/providers/effective-context";

export default function HomeTabScreen() {
  const router = useRouter();
  const theme = useTheme();
  const toast = useToast();
  const { t, l, formatNumber } = useI18n();
  const { user, effectiveContext } = useAuth();
  const {
    activeRole,
    setActiveRole,
    activePeriodId,
    selectedDependent,
    setSelectedDependentId,
    selectedClassId,
    setSelectedClassId,
    hasPermission,
    hasAnyPermission,
    targetStudentId,
    refreshContext,
  } = useEffectiveContext();

  const [isRefreshing, setIsRefreshing] = useState(false);
  const roles = getRoleOptions(effectiveContext);
  const workspace = getRoleWorkspace(activeRole);
  const sections = effectiveContext?.teaching_classes ?? [];
  const section =
    sections.find(({ section_id }) => section_id === selectedClassId) ??
    sections[0];
  const dashboardEnabled =
    workspace === "staff" && hasPermission("dashboard:read");
  const student = useMyStudentQuery(
    workspace === "student" && Boolean(targetStudentId),
    targetStudentId,
  );
  const dashboard = useDashboardQuery(dashboardEnabled, activePeriodId);
  const studentTarget =
    workspace === "guardian" ? selectedDependent?.student_id : targetStudentId;
  const studentRouteId = workspace === "student" ? "me" : studentTarget;

  function roleLabel(role: string) {
    switch (role) {
      case "student":
        return t("auth_role_student");
      case "guardian":
      case "parent":
      case "family":
        return t("auth_role_parent");
      case "teacher":
        return t("auth_role_teacher");
      case "super_admin":
      case "org_admin":
        return t("auth_role_admin");
      case "principal":
        return t("home_role_principal");
      default:
        return role.replace(/[_-]/g, " ");
    }
  }

  const shortcuts: HomeTileData[] = [];
  if (studentRouteId && studentTarget && !isApiNotFoundError(student.error)) {
    const id = studentRouteId;
    shortcuts.push(
      {
        id: "attendance",
        title: t("student_attendance"),
        icon: <Attendance size={24} />,
        onPress: () =>
          router.push({
            pathname: "/(app)/student/[id]/attendance",
            params: { id },
          }),
      },
      {
        id: "grades",
        title: t("student_grades"),
        icon: <Grades size={24} />,
        onPress: () =>
          router.push({
            pathname: "/(app)/student/[id]/grades",
            params: { id },
          }),
      },
      {
        id: "schedule",
        title: t("student_schedule"),
        icon: <Schedule size={24} />,
        onPress: () =>
          router.push({
            pathname: "/(app)/student/[id]/schedule",
            params: { id },
          }),
      },
      {
        id: "exams",
        title: t("student_exams"),
        icon: <AssignmentChecklist size={24} />,
        onPress: () =>
          router.push({
            pathname: "/(app)/student/[id]/exams",
            params: { id },
          }),
      },
    );
  }

  if (
    studentRouteId &&
    studentTarget &&
    (workspace === "student" ||
      (workspace === "guardian" && selectedDependent?.is_fee_payer))
  ) {
    const id = studentRouteId;
    shortcuts.unshift({
      id: "fees",
      title: t("student_fees"),
      icon: <CreditCard size={24} color={theme.primary} />,
      onPress: () =>
        router.push({
          pathname: "/(app)/student/[id]/fees",
          params: { id },
        }),
    });
  }

  if (workspace === "teacher" && section) {
    const id = section.section_id;
    if (hasPermission("attendance:write"))
      shortcuts.push({
        id: "mark-attendance",
        title: t("teacher_mark_attendance"),
        icon: <Attendance size={24} />,
        onPress: () =>
          router.push({
            pathname: "/(app)/class/[id]/attendance",
            params: { id },
          }),
      });
    if (hasPermission("grade:write"))
      shortcuts.push({
        id: "record-grades",
        title: t("teacher_record_grades"),
        icon: <Grades size={24} />,
        onPress: () =>
          router.push({ pathname: "/(app)/class/[id]/grades", params: { id } }),
      });
  }

  if (hasAnyPermission(["workflow:read", "workflow:write", "workflow:approve"]))
    shortcuts.push({
      id: "approvals",
      title: t("approvals_title"),
      icon: <AssignmentChecklist size={24} />,
      onPress: () => router.push("/(app)/approvals"),
    });
  shortcuts.push(
    {
      id: "notifications",
      title: t("home_notifications"),
      icon: <ChatBubbles size={24} color={theme.brandPurple} />,
      onPress: () => router.push("/(app)/notifications"),
    },
    {
      id: "account",
      title: t("profile_title"),
      icon: <User size={24} color={theme.brandPurple} />,
      onPress: () => router.push("/(app)/profile"),
    },
  );

  const records: HomeTileData[] =
    workspace === "guardian"
      ? (effectiveContext?.dependents ?? []).map((dependent) => ({
          id: dependent.student_id,
          title:
            l(dependent.full_name_ar, dependent.full_name) ??
            dependent.full_name,
          subtitle:
            dependent.current_section_name ??
            dependent.current_grade_level ??
            undefined,
          selected: dependent.student_id === selectedDependent?.student_id,
          icon: <User size={24} color={theme.brandPurple} />,
          onPress: () => {
            setSelectedDependentId(dependent.student_id);
            router.push({
              pathname: "/(app)/student/[id]",
              params: { id: dependent.student_id },
            });
          },
        }))
      : workspace === "teacher"
        ? sections.map((item) => ({
            id: item.section_id,
            title: l(item.name_ar, item.name) ?? item.name,
            subtitle: item.level ?? undefined,
            selected: item.section_id === section?.section_id,
            icon: <BookOpen size={24} color={theme.brandPurple} />,
            onPress: () => {
              setSelectedClassId(item.section_id);
              router.push({
                pathname: "/(app)/class/[id]",
                params: { id: item.section_id },
              });
            },
          }))
        : workspace === "student" && student.data
          ? [
              {
                id: student.data.id,
                title:
                  l(student.data.name_ar, student.data.full_name) ??
                  student.data.full_name,
                subtitle: student.data.student_number,
                icon: <User size={24} color={theme.brandPurple} />,
                onPress: () =>
                  router.push({
                    pathname: "/(app)/student/[id]",
                    params: { id: "me" },
                  }),
              },
            ]
          : [];

  async function refreshHome() {
    if (isRefreshing) return;
    setIsRefreshing(true);
    try {
      await refreshContext();
      if (dashboardEnabled) await dashboard.refetch({ throwOnError: true });
      if (workspace === "student" && targetStudentId)
        await student.refetch({ throwOnError: true });
    } catch {
      toast.error(t("home_refresh_error"));
    } finally {
      setIsRefreshing(false);
    }
  }

  const dashboardData = dashboard.data;
  const summary = dashboardData && [
    { label: t("home_total_students"), value: dashboardData.total_students },
    { label: t("home_total_sections"), value: dashboardData.active_sections },
    { label: t("home_total_teachers"), value: dashboardData.total_teachers },
  ];

  return (
    <ScreenScrollView
      edges={["bottom", "left", "right"]}
      refreshing={isRefreshing}
      onRefresh={refreshHome}
      refreshControlProps={{
        tintColor: theme.brandPurple,
        colors: [theme.primary],
      }}
      contentContainerStyle={{
        width: "100%",
        maxWidth: 680,
        alignSelf: "center",
        gap: 24,
        paddingHorizontal: 16,
        paddingTop: 12,
        paddingBottom: 128,
      }}
    >
      <HomeHero
        firstName={
          (l(user?.full_name_ar, user?.full_name) ?? "").trim().split(/\s+/)[0]
        }
      />

      {roles.length > 1 ? (
        <HomeSection title={t("auth_role_label")}>
          <View className="flex-row flex-wrap gap-two">
            {roles.map((role) => (
              <Pressable
                key={role}
                accessibilityRole="button"
                accessibilityState={{ selected: activeRole === role }}
                onPress={() => setActiveRole(role)}
                className={`min-h-11 justify-center rounded-lg border px-three ${role === activeRole ? "border-ring bg-primary" : "border-border bg-card"}`}
              >
                <Text
                  className={`text-sm font-semibold ${role === activeRole ? "text-primary-foreground" : "text-foreground"}`}
                >
                  {roleLabel(role)}
                </Text>
              </Pressable>
            ))}
          </View>
        </HomeSection>
      ) : roles.length === 1 ? (
        <Text className="text-start text-sm text-muted-foreground">
          {roleLabel(roles[0])}
        </Text>
      ) : null}

      <HomeSection title={t("dashboard_quick_actions")}>
        <HomeTileGrid items={shortcuts} />
      </HomeSection>

      {workspace !== "staff" ? (
        <HomeSection
          title={t(
            workspace === "teacher"
              ? "home_classes"
              : workspace === "guardian"
                ? "home_dependents"
                : "student_profile",
          )}
        >
          {records.length ? (
            <HomeTileGrid items={records} />
          ) : workspace === "student" &&
            targetStudentId &&
            student.isLoading ? (
            <HomeTileSkeletonGrid />
          ) : workspace === "student" &&
            student.isError &&
            !isApiNotFoundError(student.error) ? (
            <EmptyState
              title={t("home_student_load_error")}
              actionTitle={t("home_retry")}
              onAction={() => void student.refetch()}
            />
          ) : (
            <EmptyState
              title={t(
                workspace === "teacher"
                  ? "home_no_classes"
                  : workspace === "guardian"
                    ? "home_no_dependents"
                    : "home_no_student_profile",
              )}
            />
          )}
        </HomeSection>
      ) : null}

      {dashboardEnabled ? (
        <HomeSection title={t("home_institution_summary")}>
          {summary ? (
            <Card padding="four" className="gap-three">
              {summary.map(({ label, value }) => (
                <View
                  key={label}
                  className="min-h-10 flex-row items-center justify-between gap-three"
                >
                  <Text className="flex-1 text-start text-sm text-muted-foreground">
                    {label}
                  </Text>
                  <Text className="text-lg font-semibold text-foreground">
                    {formatNumber(value)}
                  </Text>
                </View>
              ))}
            </Card>
          ) : dashboard.isLoading ? (
            <HomeTileSkeletonGrid />
          ) : (
            <EmptyState
              title={t("home_summary_error")}
              actionTitle={t("home_retry")}
              onAction={() => void dashboard.refetch()}
            />
          )}
        </HomeSection>
      ) : null}
    </ScreenScrollView>
  );
}
