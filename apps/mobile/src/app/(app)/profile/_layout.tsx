/**
 * @module @orbis/mobile/app/(app)/settings/_layout
 *
 * Nested Stack Navigator for Settings and Security Workflows.
 */

import { useI18n } from "@/lib/i18n";
import { Stack } from "expo-router";

export default function SettingsLayout() {
  const { isArabic } = useI18n();
  return (
    <Stack
      screenOptions={{
        headerShown: false,
        animation: isArabic ? "slide_from_left" : "slide_from_right",
      }}
    >
      <Stack.Screen name="index" options={{ headerShown: false }} />
      <Stack.Screen name="account" options={{ headerShown: false }} />
      <Stack.Screen name="security" options={{ headerShown: false }} />
      <Stack.Screen name="preferences" options={{ headerShown: false }} />
      <Stack.Screen name="institutions" options={{ headerShown: false }} />
      <Stack.Screen
        name="notification-preferences"
        options={{ headerShown: false }}
      />
    </Stack>
  );
}
