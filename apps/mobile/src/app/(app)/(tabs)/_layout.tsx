/**
 * @module @orbis/mobile/app/(app)/(tabs)/_layout
 *
 * Exact counterpart to Authen's AppDrawerLayout using expo-router/drawer
 * with CustomDrawerContent, drawerType="back", full-width edge swipe,
 * and Orbis FloatingTabBar.
 */

import { Drawer } from "expo-router/drawer";
import { useWindowDimensions, View } from "react-native";
import { CustomDrawerContent } from "@/components/custom-drawer-content";
import { FloatingTabBar } from "@/components/floating-tab-bar";
import { Header, type HeaderTabRoute } from "@/components/header";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";

export default function AppDrawerLayout() {
  const dimensions = useWindowDimensions();
  const theme = useTheme();
  const { t, isArabic } = useI18n();

  return (
    <View style={{ flex: 1, direction: "ltr" }}>
      <Drawer
        drawerContent={CustomDrawerContent}
        screenOptions={{
          headerShown: true,
          headerShadowVisible: false,
          header: ({ route, navigation }) => (
            <View style={{ direction: isArabic ? "rtl" : "ltr" }}>
              <Header
                activeTabRoute={route.name as HeaderTabRoute}
                onSelectTab={(nextRoute) => navigation.navigate(nextRoute)}
              />
            </View>
          ),
          drawerType: "front",
          drawerPosition: isArabic ? "right" : "left",
          swipeEdgeWidth: dimensions.width,
          overlayColor: "rgba(0, 0, 0, 0.72)",
          drawerStyle: {
            width: dimensions.width * 0.86,
            backgroundColor: theme.background,
          },
          drawerActiveBackgroundColor: theme.backgroundSelected,
          drawerActiveTintColor: theme.text,
          drawerInactiveTintColor: theme.textSecondary,
          drawerLabelStyle: {
            marginLeft: -8,
            fontSize: 15,
            fontWeight: "500" as const,
          },
        }}
        screenLayout={({ children }) => (
          <View style={{ flex: 1, direction: isArabic ? "rtl" : "ltr" }}>
            {children}
            <FloatingTabBar scope="tabs" />
          </View>
        )}
      >
        <Drawer.Screen name="index" options={{ title: t("tab_home") }} />
        <Drawer.Screen
          name="behavior"
          options={{ title: t("tab_behavior_ai") }}
        />
      </Drawer>
    </View>
  );
}
