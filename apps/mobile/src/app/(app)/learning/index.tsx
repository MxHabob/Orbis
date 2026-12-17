import { BookOpen } from "@orbis/icons/native";
import { useRouter } from "expo-router";
import React from "react";
import { View } from "react-native";
import { Header } from "@/components/header";
import { ScreenScrollView } from "@/components/layout/screen-scroll-view";
import { LearningCourseCard } from "@/components/learning/learning-course-card";
import { EmptyState } from "@/components/ui/empty-state";
import { Skeleton } from "@/components/ui/skeleton";
import { useEntitlements } from "@/hooks/use-entitlements";
import { useLearningCoursesListQuery } from "@/hooks/use-learning-queries";
import { useTheme } from "@/hooks/use-theme";
import type { MobileCourse } from "@/lib/api/learning";
import { useI18n } from "@/lib/i18n";

export default function LearningCoursesScreen() {
  const router = useRouter();
  const theme = useTheme();
  const { t, isArabic } = useI18n();
  const { isModuleEnabled, isLoading: entitlementsLoading } = useEntitlements();

  const learningEnabled = isModuleEnabled("learning");

  const coursesQuery = useLearningCoursesListQuery(learningEnabled);

  function openCourse(course: MobileCourse) {
    const title = isArabic && course.title_ar ? course.title_ar : course.title;
    router.push({
      pathname: "/(app)/learning/[courseId]",
      params: { courseId: course.id, title },
    } as never);
  }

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
          paddingBottom: 100,
          gap: 10,
        }}
      >
        {entitlementsLoading || coursesQuery.isLoading ? (
          <View className="gap-2.5">
            <Skeleton width="100%" height={78} borderRadius={16} />
            <Skeleton width="100%" height={78} borderRadius={16} />
            <Skeleton width="100%" height={78} borderRadius={16} />
          </View>
        ) : !learningEnabled ? (
          <EmptyState
            icon={<BookOpen size={28} color={theme.mutedForeground} />}
            title={t("learning_title")}
            description={t("learning_disabled_desc")}
          />
        ) : (coursesQuery.data ?? []).length === 0 ? (
          <EmptyState
            icon={<BookOpen size={28} color={theme.mutedForeground} />}
            title={t("learning_courses_title")}
            description={t("learning_no_courses")}
          />
        ) : (
          <View className="gap-2.5">
            {(coursesQuery.data ?? []).map((course, idx) => (
              <LearningCourseCard
                key={course.id}
                course={course}
                index={idx}
                onPress={openCourse}
              />
            ))}
          </View>
        )}
      </ScreenScrollView>
    </View>
  );
}
