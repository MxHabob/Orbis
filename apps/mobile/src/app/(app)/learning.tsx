import { useRouter } from "expo-router";
import { useQuery } from "@tanstack/react-query";
import { AcademicCap, ChevronLeft, ChevronRight } from "@orbis/icons/native";
import { Pressable, Text, View } from "react-native";
import { ScreenScrollView } from "@/components/layout/screen-scroll-view";
import { Badge } from "@/components/ui/badge";
import { Card } from "@/components/ui/card";
import { EmptyState } from "@/components/ui/empty-state";
import { LoadingState } from "@/components/ui/loading-state";
import { useEntitlements } from "@/hooks/use-entitlements";
import { useTheme } from "@/hooks/use-theme";
import { api } from "@/lib/api/client";
import { useI18n } from "@/lib/i18n";

interface MobileCourse {
  id: string;
  title: string;
  title_ar?: string | null;
  status: string;
}

export default function LearningCoursesScreen() {
  const router = useRouter();
  const theme = useTheme();
  const { t, isArabic } = useI18n();
  const { isModuleEnabled, isLoading: entitlementsLoading } = useEntitlements();

  const learningEnabled = isModuleEnabled("learning");
  const BackIcon = isArabic ? ChevronRight : ChevronLeft;

  const coursesQuery = useQuery<MobileCourse[]>({
    queryKey: ["learning", "courses"],
    enabled: learningEnabled,
    queryFn: async () => {
      const res = await api.client.get<{ data?: MobileCourse[] }>({
        url: "/api/v1/learning/courses",
      });
      if (res.error) {
        throw new Error("Failed to load courses");
      }
      const payload = res.data as
        | { data?: MobileCourse[] }
        | MobileCourse[]
        | undefined;
      if (Array.isArray(payload)) {
        return payload;
      }
      return payload?.data ?? [];
    },
  });

  return (
    <ScreenScrollView
      edges={["top", "bottom", "left", "right"]}
      onRefresh={() => coursesQuery.refetch()}
      refreshing={coursesQuery.isRefetching}
    >
      <View className="flex-row items-center justify-between mb-4">
        <Pressable
          onPress={() => router.back()}
          accessibilityRole="button"
          accessibilityLabel={t("learning_back")}
          hitSlop={8}
          className="h-11 w-11 items-center justify-center rounded-md border border-border bg-card"
        >
          <BackIcon size={20} color={theme.foreground} />
        </Pressable>
        <Text className="text-lg font-semibold text-foreground">
          {t("learning_title")}
        </Text>
        <View className="w-11" />
      </View>

      {entitlementsLoading ? (
        <LoadingState />
      ) : !learningEnabled ? (
        <EmptyState
          icon={<AcademicCap size={32} color={theme.mutedForeground} />}
          title={t("learning_title")}
          description={t("learning_disabled_desc")}
        />
      ) : coursesQuery.isLoading ? (
        <LoadingState />
      ) : (coursesQuery.data?.length ?? 0) === 0 ? (
        <EmptyState
          icon={<AcademicCap size={32} color={theme.mutedForeground} />}
          title={t("learning_courses_title")}
          description={t("learning_no_courses")}
        />
      ) : (
        <View className="gap-3">
          {coursesQuery.data?.map((course) => (
            <Card key={course.id} className="p-4">
              <View className="flex-row items-center justify-between gap-3">
                <View className="flex-1 gap-1">
                  <Text
                    className="text-base font-medium text-foreground"
                    style={{ textAlign: isArabic ? "right" : "left" }}
                  >
                    {isArabic && course.title_ar
                      ? course.title_ar
                      : course.title}
                  </Text>
                </View>
                <Badge variant="secondary">{course.status}</Badge>
              </View>
            </Card>
          ))}
        </View>
      )}
    </ScreenScrollView>
  );
}
