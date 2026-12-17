import { Stack } from "expo-router";
import React from "react";
import { useI18n } from "@/lib/i18n";

export default function LiveLayout() {
  const { isArabic } = useI18n();
  return (
    <Stack
      screenOptions={{
        headerShown: false,
        animation: isArabic ? "slide_from_left" : "slide_from_right",
      }}
    />
  );
}
