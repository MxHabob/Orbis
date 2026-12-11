/**
 * @module @orbis/mobile/app/(app)/student/[id]/_layout
 *
 * Nested Stack Navigator for Student & Child Context Workflows.
 */

import { useI18n } from "@/lib/i18n";
import { Stack } from "expo-router";

export default function StudentContextLayout() {
  const { isArabic } = useI18n();
  return (
    <Stack
      screenOptions={{
        headerShown: false,
        animation: isArabic ? "slide_from_left" : "slide_from_right",
      }}
    >
      <Stack.Screen name="index" options={{ headerShown: false }} />
      <Stack.Screen name="grades" options={{ headerShown: false }} />
      <Stack.Screen name="attendance" options={{ headerShown: false }} />
      <Stack.Screen name="schedule" options={{ headerShown: false }} />
      <Stack.Screen name="exams" options={{ headerShown: false }} />
      <Stack.Screen name="fees" options={{ headerShown: false }} />
    </Stack>
  );
}
