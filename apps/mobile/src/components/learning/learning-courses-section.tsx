import { useRouter } from "expo-router";
import React from "react";
import { TouchableOpacity, View } from "react-native";
import { LearningCourseCard } from "@/components/learning/learning-course-card";
import { Skeleton } from "@/components/ui/skeleton";
import { Text } from "@/components/ui/text";
import { type MobileCourse } from "@/lib/api/learning";
import { useI18n } from "@/lib/i18n";

export interface LearningCoursesSectionProps {
  courses: MobileCourse[];
  isLoading: boolean;
  enabled: boolean;
  subjectColorMap?: Record<string, string>;
}

export function LearningCoursesSection({
  courses,
  isLoading,
  enabled,
  subjectColorMap,
}: LearningCoursesSectionProps) {
  const router = useRouter();
  const { t, isArabic } = useI18n();

  if (!enabled) return null;

  if (isLoading) {
    return (
      <View className="gap-2">
        <Skeleton height={16} width={120} borderRadius={4} />
        <Skeleton height={78} borderRadius={16} />
      </View>
    );
  }

  if (courses.length === 0) return null;

  return (
    <View className="gap-2">
      <View className="flex-row items-center justify-between px-0.5">
        <Text className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
          {t("learning_active_courses")}
        </Text>
        <TouchableOpacity
          onPress={() => router.push("/(app)/learning")}
          hitSlop={{ top: 8, bottom: 8, left: 8, right: 8 }}
        >
          <Text className="text-xs font-semibold text-primary">
            {t("learning_view_all")}
          </Text>
        </TouchableOpacity>
      </View>

      <View className="gap-2.5">
        {courses.map((course, idx) => (
          <LearningCourseCard
            key={course.id}
            course={course}
            index={idx}
            fallbackColor={
              course.subject_id
                ? subjectColorMap?.[course.subject_id]
                : undefined
            }
            onPress={(item) => {
              const title =
                isArabic && item.title_ar ? item.title_ar : item.title;
              router.push({
                pathname: "/(app)/learning/[courseId]",
                params: { courseId: item.id, title },
              } as never);
            }}
          />
        ))}
      </View>
    </View>
  );
}
