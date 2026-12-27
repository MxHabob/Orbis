/**
 * @module @orbis/mobile/app/(app)/_layout
 *
 * Protected Route Layout for Authenticated Orbis Mobile.
 * Enforces session requirement and mounts primary App Stack.
 */

import { useEffect, useState } from "react";
import { LiveCallProvider } from "@/components/live/live-call-provider";
import { MfaEnrollment } from "@/components/auth/mfa-enrollment";
import { SupportDrawer } from "@/components/support-drawer";
import { useCurrentOrgQuery } from "@/hooks/use-api-queries";
import { useShakeToReport } from "@/hooks/use-shake-to-report";
import { setFormattingConfig, useI18n } from "@/lib/i18n";
import { Redirect, Stack } from "expo-router";
import { View } from "react-native";
import { LoadingIndicator } from "@/components/ui/loading-indicator";
import { useAuth } from "@/lib/api";
import { useEffectiveContext } from "@/providers/effective-context";
import { useNotificationsStream } from "@/hooks/use-notifications-stream";
import { MobileReauthModal } from "@/components/auth/reauth-modal";
import { FloatingTabBar } from "@/components/floating-tab-bar";

export default function AppProtectedLayout() {
  const { isArabic } = useI18n();
  const {
    orgId,
    userId,
    selectedInstitution,
    isAuthenticated,
    isInitializing,
    requiresMfaEnrollment,
  } = useAuth();
  const { isReady: isContextReady } = useEffectiveContext();
  const orgQuery = useCurrentOrgQuery(isAuthenticated);
  const [shakeSupportVisible, setShakeSupportVisible] = useState(false);

  useShakeToReport(
    () => setShakeSupportVisible(true),
    isAuthenticated && isContextReady && !requiresMfaEnrollment,
  );

  useEffect(() => {
    setFormattingConfig(orgQuery.data ?? null);
  }, [orgQuery.data]);

  useNotificationsStream();

  if (isInitializing) {
    return (
      <View className="flex-1 items-center justify-center bg-background">
        <LoadingIndicator size="lg" />
      </View>
    );
  }

  if (!isAuthenticated) {
    return <Redirect href="/(auth)/sign-in" />;
  }

  if (requiresMfaEnrollment) return <MfaEnrollment />;

  if (!isContextReady) {
    return (
      <View className="flex-1 items-center justify-center bg-background">
        <LoadingIndicator size="lg" />
      </View>
    );
  }

  return (
    <LiveCallProvider
      key={[selectedInstitution?.deployment_id, orgId, userId].join(":")}
    >
      <Stack
        screenOptions={{
          headerShown: false,
          animation: isArabic ? "slide_from_left" : "slide_from_right",
        }}
      >
        <Stack.Screen name="(tabs)" options={{ headerShown: false }} />
        <Stack.Screen name="(modal)" options={{ headerShown: false }} />
        <Stack.Screen name="student/[id]" options={{ headerShown: false }} />
        <Stack.Screen name="class/[id]" options={{ headerShown: false }} />
        <Stack.Screen name="profile" options={{ headerShown: false }} />
        <Stack.Screen
          name="ai-chat"
          options={{
            headerShown: false,
            presentation: "transparentModal",
            animation: "fade",
          }}
        />
        <Stack.Screen name="learning" options={{ headerShown: false }} />
        <Stack.Screen name="live" options={{ headerShown: false }} />
        <Stack.Screen name="webviewer" options={{ headerShown: false }} />
      </Stack>
      <MobileReauthModal />
      <FloatingTabBar scope="stack" />
      <SupportDrawer
        visible={shakeSupportVisible}
        onClose={() => setShakeSupportVisible(false)}
        triggeredByShake
      />
    </LiveCallProvider>
  );
}
