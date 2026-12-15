import { getRoleWorkspace } from "@/lib/api/roles";
import { getPages, type TemplateDocument } from "@docforge/core";
import { XMark } from "@orbis/icons/native";
import { useRouter } from "expo-router";
import { useCallback, useMemo, useState } from "react";
import { Pressable, View } from "react-native";
import {
  DigitalIdTemplate,
  type DigitalIdEmployeeProfile,
} from "@/components/digital-id/digital-id-template";
import { Screen } from "@/components/layout/screen";
import { ScreenScrollView } from "@/components/layout/screen-scroll-view";
import { EmptyState } from "@/components/ui/empty-state";
import { Skeleton } from "@/components/ui/skeleton";
import { Text } from "@/components/ui/text";
import {
  useCurrentOrgQuery,
  useDigitalIdTemplateQuery,
  useLinkedStudentId,
  useStudentQuery,
} from "@/hooks/use-api-queries";
import { useTheme } from "@/hooks/use-theme";
import { useAuth } from "@/lib/api";
import { useI18n } from "@/lib/i18n";
import { useEffectiveContext } from "@/providers/effective-context";

export default function DigitalIdModalScreen() {
  const router = useRouter();
  const theme = useTheme();
  const { user } = useAuth();
  const { activeRole, dependents, selectedDependent, setSelectedDependentId } =
    useEffectiveContext();
  const { t, isArabic } = useI18n();
  const workspace = getRoleWorkspace(activeRole);
  const isStudent = workspace === "student";
  const isGuardian = workspace === "guardian";
  const isStaffWorkspace = workspace === "teacher" || workspace === "staff";

  const requestedStudentId = isStudent
    ? "me"
    : isGuardian
      ? selectedDependent?.student_id
      : undefined;
  const { studentId, isLinked, isResolving, identityMissing } =
    useLinkedStudentId(requestedStudentId);
  const studentQuery = useStudentQuery(studentId);
  const student = studentQuery.data;
  const organizationQuery = useCurrentOrgQuery();

  const employeeProfile = useMemo<DigitalIdEmployeeProfile | undefined>(() => {
    if (!isStaffWorkspace || !user) return undefined;
    return {
      id: user.id,
      name: user.full_name,
      name_ar: user.full_name_ar,
      code: user.id.slice(0, 8).toUpperCase(),
      email: user.email,
      job_title: activeRole ? activeRole.replace(/[_-]/g, " ") : undefined,
      avatar_url: user.avatar_url,
      photo_url: user.avatar_url,
    };
  }, [activeRole, isStaffWorkspace, user]);

  const templateEntityType = isStaffWorkspace ? "employee" : "student";
  const templateOrgId = isStaffWorkspace
    ? (organizationQuery.data?.id ?? user?.org_id ?? undefined)
    : student?.org_id;

  const templateQuery = useDigitalIdTemplateQuery(
    templateOrgId,
    templateEntityType,
  );
  const template = useMemo(
    () =>
      [...(templateQuery.data ?? [])].sort(
        (left, right) =>
          Number(right.is_default) - Number(left.is_default) ||
          right.updated_at.localeCompare(left.updated_at),
      )[0],
    [templateQuery.data],
  );
  const documentResult = useMemo(() => {
    if (!template) return { document: null, error: false };
    try {
      const document = JSON.parse(template.document_json) as TemplateDocument;
      const pages = getPages(document);
      if (
        !pages.length ||
        pages.some((page) => !Array.isArray(page.children))
      ) {
        throw new Error("The ID template has no pages.");
      }
      return { document, error: false };
    } catch {
      return { document: null, error: true };
    }
  }, [template]);

  const [isRefreshing, setIsRefreshing] = useState(false);

  const handleRefresh = useCallback(async () => {
    if (isRefreshing) return;
    setIsRefreshing(true);
    try {
      await Promise.all([
        organizationQuery.refetch(),
        templateQuery.refetch(),
        !isStaffWorkspace && studentId
          ? studentQuery.refetch()
          : Promise.resolve(),
      ]);
    } finally {
      setIsRefreshing(false);
    }
  }, [
    isRefreshing,
    isStaffWorkspace,
    organizationQuery,
    studentId,
    studentQuery,
    templateQuery,
  ]);

  const isLoadingEntity = isStaffWorkspace
    ? organizationQuery.isPending && !templateOrgId
    : isResolving || (isLinked && studentQuery.isPending);

  const hasValidEntity = isStaffWorkspace
    ? Boolean(employeeProfile)
    : Boolean(studentId && student);

  return (
    <Screen edges={["top", "bottom", "left", "right"]}>
      <View className="flex-row items-center justify-between px-five pb-two pt-three">
        <Text className="text-lg font-bold text-foreground">
          {t("tab_digital_id")}
        </Text>
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={t("digital_id_close")}
          onPress={() => router.back()}
          hitSlop={8}
          className="h-11 w-11 items-center justify-center rounded-full bg-secondary active:opacity-70"
        >
          <XMark size={20} color={theme.foreground} />
        </Pressable>
      </View>

      <ScreenScrollView
        edges={["left", "right"]}
        refreshing={isRefreshing}
        onRefresh={() => void handleRefresh()}
        refreshControlProps={{
          tintColor: theme.primary,
          colors: [theme.primary],
        }}
        scrollViewProps={{
          contentContainerClassName:
            "flex-grow justify-center items-center gap-five px-five pb-ten pt-two",
        }}
      >
        {isGuardian && dependents.length > 1 ? (
          <View className="w-full flex-row flex-wrap gap-two">
            {dependents.map((dependent) => {
              const selected =
                dependent.student_id === selectedDependent?.student_id;
              const name = isArabic
                ? dependent.full_name_ar || dependent.full_name
                : dependent.full_name;
              return (
                <Pressable
                  key={dependent.student_id}
                  accessibilityRole="button"
                  accessibilityState={{ selected }}
                  onPress={() => setSelectedDependentId(dependent.student_id)}
                  className={`min-h-11 justify-center rounded-full px-four ${
                    selected ? "bg-primary" : "border border-border bg-card"
                  }`}
                >
                  <Text
                    className={`text-sm font-semibold ${
                      selected ? "text-primary-foreground" : "text-foreground"
                    }`}
                  >
                    {name}
                  </Text>
                </Pressable>
              );
            })}
          </View>
        ) : null}

        {isLoadingEntity ? (
          <Skeleton
            className="w-full max-w-[420px] rounded-xl"
            style={{ aspectRatio: 85.6 / 53.98 }}
          />
        ) : !isStaffWorkspace && identityMissing ? (
          <EmptyState title={t("student_profile_missing")} fullScreen />
        ) : !isStaffWorkspace && isLinked && studentQuery.isError ? (
          <EmptyState
            title={t("digital_id_student_error")}
            actionTitle={t("home_retry")}
            onAction={() => void studentQuery.refetch()}
            fullScreen
          />
        ) : !hasValidEntity ? (
          <EmptyState title={t("digital_id_context_required")} fullScreen />
        ) : templateQuery.isPending ? (
          <Skeleton
            className="w-full max-w-[420px] rounded-xl"
            style={{ aspectRatio: 85.6 / 53.98 }}
          />
        ) : templateQuery.isError ? (
          <EmptyState
            title={t("digital_id_template_error")}
            actionTitle={t("home_retry")}
            onAction={() => void templateQuery.refetch()}
            fullScreen
          />
        ) : !template ? (
          <EmptyState title={t("digital_id_template_missing")} fullScreen />
        ) : documentResult.error || !documentResult.document ? (
          <EmptyState title={t("digital_id_template_invalid")} fullScreen />
        ) : (
          <DigitalIdTemplate
            template={template}
            document={documentResult.document}
            student={student}
            employee={employeeProfile}
            organization={organizationQuery.data}
            isArabic={isArabic}
          />
        )}
      </ScreenScrollView>
    </Screen>
  );
}
