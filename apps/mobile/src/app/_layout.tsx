/**
 * @module @orbis/mobile/app/_layout
 *
 * Root Layout for Orbis Mobile.
 * Configures Theme, Query Provider, Auth Provider, Effective Context Provider,
 * and declares root Stack navigation with synchronized StatusBar background and SystemUI window color.
 */

import {
  IBMPlexSansArabic_400Regular,
  IBMPlexSansArabic_500Medium,
  IBMPlexSansArabic_600SemiBold,
  IBMPlexSansArabic_700Bold,
} from "@expo-google-fonts/ibm-plex-sans-arabic";
import {
  JetBrainsMono_400Regular,
  JetBrainsMono_500Medium,
  JetBrainsMono_600SemiBold,
  JetBrainsMono_700Bold,
} from "@expo-google-fonts/jetbrains-mono";
import { useFonts } from "expo-font";
import React, { useEffect, useMemo, useState } from "react";
import "../global.css";
import { Stack, DarkTheme, DefaultTheme, ThemeProvider } from "expo-router";
import * as SplashScreen from "expo-splash-screen";
import * as SystemUI from "expo-system-ui";
import { Platform, Pressable, View } from "react-native";
import { Text } from "@/components/ui/text";

import { useColorScheme } from "@/hooks/use-color-scheme";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";
import { AppProviders } from "@/providers/app-providers";
import { ThemedStatusBar } from "@/components/ui/themed-status-bar";
import {
  getNetworkStatus,
  subscribeToNetworkStatus,
} from "@/lib/network/online-manager";
import {
  applyThemePreference,
  loadThemePreference,
} from "@/lib/theme-preference";
import { ToastProvider } from "@/components/ui/toast";
import {
  AppErrorBoundary,
  type ErrorFallbackProps,
} from "@/components/ui/error-boundary";
import { OfflineStatusBanner } from "@/components/ui/offline-status-banner";

void SplashScreen.preventAutoHideAsync().catch((error: unknown) => {
  console.error(
    "[Orbis Mobile Startup] Failed to retain the native splash screen.",
    error,
  );
});

export default function RootLayout() {
  return (
    <AppErrorBoundary fallback={StartupErrorFallback}>
      <AppProviders>
        <RootLayoutContent />
      </AppProviders>
    </AppErrorBoundary>
  );
}

function StartupErrorFallback({
  error,
  resetErrorBoundary,
}: ErrorFallbackProps) {
  const { t } = useI18n();
  return (
    <View className="flex-1 items-center justify-center bg-background px-six">
      <Text className="text-center text-xl font-semibold text-foreground">
        {t("common_startup_error")}
      </Text>
      <Text className="mt-three text-center text-muted-foreground">
        {t("common_unexpected_error_hint")}
      </Text>
      {__DEV__ && (
        <Text className="mt-three text-center text-muted-foreground">
          {error.message}
        </Text>
      )}
      <Pressable
        accessibilityRole="button"
        onPress={resetErrorBoundary}
        className="mt-six rounded-md bg-primary px-five py-three"
      >
        <Text className="font-semibold text-primary-foreground">
          {t("common_retry")}
        </Text>
      </Pressable>
    </View>
  );
}

function RootLayoutContent() {
  const [fontsLoaded, fontError] = useFonts({
    IBMPlexSansArabic_400Regular,
    IBMPlexSansArabic_500Medium,
    IBMPlexSansArabic_600SemiBold,
    IBMPlexSansArabic_700Bold,
    JetBrainsMono_400Regular,
    JetBrainsMono_500Medium,
    JetBrainsMono_600SemiBold,
    JetBrainsMono_700Bold,
  });
  const [isThemeReady, setIsThemeReady] = useState(false);
  const [isOffline, setIsOffline] = useState(() => {
    const status = getNetworkStatus();
    return status.isKnown && !status.isOnline;
  });
  const colorScheme = useColorScheme();
  const isDark = colorScheme === "dark";
  const currentColors = useTheme();
  const systemBackgroundColor = currentColors.background;
  const { isArabic, isReady: isLocaleReady, locale, t } = useI18n();
  const direction = isArabic ? "rtl" : "ltr";
  const isReady =
    isThemeReady && isLocaleReady && (fontsLoaded || Boolean(fontError));

  const navigationTheme = useMemo(() => {
    const base = isDark ? DarkTheme : DefaultTheme;
    return {
      ...base,
      colors: {
        ...base.colors,
        background: currentColors.background,
        card: currentColors.card,
        text: currentColors.text,
        border: currentColors.border,
        primary: currentColors.primary,
      },
    };
  }, [
    isDark,
    currentColors.background,
    currentColors.border,
    currentColors.card,
    currentColors.primary,
    currentColors.text,
  ]);

  useEffect(() => {
    return subscribeToNetworkStatus((status) => {
      setIsOffline(status.isKnown && !status.isOnline);
    });
  }, []);

  useEffect(() => {
    loadThemePreference()
      .then(applyThemePreference)
      .catch((error: unknown) => {
        console.error(
          "[Orbis Mobile Theme] Failed to load saved theme.",
          error,
        );
      })
      .finally(() => {
        setIsThemeReady(true);
      });
  }, []);

  useEffect(() => {
    if (!isReady) return;
    if (Platform.OS === "web" && typeof document !== "undefined") {
      document.documentElement.lang = locale;
      document.documentElement.dir = direction;
      document.documentElement.classList.toggle("dark", isDark);
      document.documentElement.style.colorScheme = isDark ? "dark" : "light";
    }
  }, [direction, isDark, isReady, locale]);

  useEffect(() => {
    if (!isReady || Platform.OS === "web") return;
    void SystemUI.setBackgroundColorAsync(systemBackgroundColor).catch(
      (error: unknown) => {
        console.error(
          "[Orbis Mobile Theme] Failed to synchronize the system background.",
          error,
        );
      },
    );
  }, [isReady, systemBackgroundColor]);

  useEffect(() => {
    if (isReady) void SplashScreen.hideAsync().catch(console.error);
  }, [isReady]);

  if (!isReady) return null;

  return (
    <ThemeProvider value={navigationTheme}>
      <ThemedStatusBar />
      <View
        key={locale}
        className={isDark ? "flex-1 dark" : "flex-1"}
        style={{ direction, backgroundColor: currentColors.background }}
      >
        <ToastProvider>
          <Stack
            screenOptions={{
              headerShown: false,
              animation: isArabic ? "slide_from_left" : "slide_from_right",
              contentStyle: {
                backgroundColor: currentColors.background,
                direction,
              },
            }}
          >
            <Stack.Screen name="(auth)" options={{ headerShown: false }} />
            <Stack.Screen name="(app)" options={{ headerShown: false }} />
            <Stack.Screen
              name="institution-select"
              options={{ headerShown: false }}
            />
            <Stack.Screen
              name="institution-scan"
              options={{
                presentation: "fullScreenModal",
                animation: "slide_from_bottom",
                headerShown: false,
                contentStyle: {
                  backgroundColor: currentColors.background,
                },
              }}
            />
            <Stack.Screen
              name="+not-found"
              options={{ title: t("common_error"), headerShown: true }}
            />
          </Stack>
          <OfflineStatusBanner visible={isOffline} />
        </ToastProvider>
      </View>
    </ThemeProvider>
  );
}
