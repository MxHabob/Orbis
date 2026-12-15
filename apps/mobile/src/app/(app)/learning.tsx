import { AcademicCap } from "@orbis/icons/native";
import { useQuery } from "@tanstack/react-query";
import { useRouter } from "expo-router";
import React from "react";
import { View } from "react-native";
import { Header } from "@/components/header";
import { Divider } from "@/components/layout/divider";
import { ScreenScrollView } from "@/components/layout/screen-scroll-view";
import { Badge } from "@/components/ui/badge";
import { EmptyState } from "@/components/ui/empty-state";
import { ListItem } from "@/components/ui/list-item";
import { Skeleton } from "@/components/ui/skeleton";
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
    <View className="flex-1 bg-background">
      <Header
        title={t("learning_title")}
        showBack
        onBack={() => router.back()}
      />
      <ScreenScrollView
        edges={["bottom", "left", "right"]}
        onRefresh={() => coursesQuery.refetch()}
        refreshing={coursesQuery.isRefetching}
        contentContainerStyle={{
          width: "100%",
          maxWidth: 680,
          alignSelf: "center",
          paddingHorizontal: 16,
          paddingTop: 12,
          paddingBottom: 32,
        }}
      >
        {entitlementsLoading || coursesQuery.isLoading ? (
          <View className="gap-three rounded-md border border-border bg-card p-three">
            <Skeleton width="100%" height={44} borderRadius={6} />
            <Skeleton width="100%" height={44} borderRadius={6} />
            <Skeleton width="100%" height={44} borderRadius={6} />
          </View>
        ) : !learningEnabled ? (
          <EmptyState
            icon={<AcademicCap size={28} color={theme.mutedForeground} />}
            title={t("learning_title")}
            description={t("learning_disabled_desc")}
          />
        ) : (coursesQuery.data?.length ?? 0) === 0 ? (
          <EmptyState
            icon={<AcademicCap size={28} color={theme.mutedForeground} />}
            title={t("learning_courses_title")}
            description={t("learning_no_courses")}
          />
        ) : (
          <View className="overflow-hidden rounded-md border border-border bg-card">
            {coursesQuery.data?.map((course, idx) => (
              <React.Fragment key={course.id}>
                {idx > 0 ? <Divider /> : null}
                <ListItem
                  title={
                    isArabic && course.title_ar ? course.title_ar : course.title
                  }
                  left={<AcademicCap size={19} color={theme.mutedForeground} />}
                  right={
                    <Badge
                      variant={
                        course.status.toLowerCase() === "active"
                          ? "success"
                          : "secondary"
                      }
                      size="sm"
                    >
                      {course.status}
                    </Badge>
                  }
                />
              </React.Fragment>
            ))}
          </View>
        )}
      </ScreenScrollView>
    </View>
  );
}
