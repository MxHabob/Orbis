import { MenuLines } from "@orbis/icons/native";
import { Drawer } from "expo-router/drawer";
import type {
  LegacyPanGesture,
  PanGesture,
} from "react-native-gesture-handler";
import {
  I18nManager,
  Pressable,
  useWindowDimensions,
  View,
} from "react-native";
import { CustomDrawerContent } from "@/components/custom-drawer-content";
import { FloatingTabBar } from "@/components/floating-tab-bar";
import { Header, type HeaderTabRoute } from "@/components/header";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";

// Expo Router types the new pan API, while its drawer still builds Gesture.Pan().
function configureDrawerSwipe<T extends LegacyPanGesture | PanGesture>(
  pan: T,
): T {
  if ("activeOffsetX" in pan) {
    pan.activeOffsetX([-16, 16]).failOffsetY([-10, 10]).maxPointers(1);
  }
  return pan;
}

export default function AppDrawerLayout() {
  const { width } = useWindowDimensions();
  // Drawer translation is calculated in navigation coordinates, even when the app locale differs.
  const direction = I18nManager.getConstants().isRTL ? "rtl" : "ltr";
  const theme = useTheme();
  const { t, isArabic } = useI18n();

  return (
    <View style={{ flex: 1, direction }}>
      <Drawer
        drawerContent={CustomDrawerContent}
        screenOptions={{
          headerShown: true,
          headerShadowVisible: false,
          header: ({ route, navigation }) => (
            <View style={{ direction: isArabic ? "rtl" : "ltr" }}>
              <Header
                leftAction={
                  <Pressable
                    accessibilityRole="button"
                    accessibilityLabel={t("header_open_menu")}
                    className="h-11 w-11 items-center justify-center rounded-full bg-secondary active:opacity-70"
                    onPress={() => navigation.openDrawer()}
                  >
                    <MenuLines size={24} color={theme.foreground} />
                  </Pressable>
                }
                activeTabRoute={route.name as HeaderTabRoute}
                onSelectTab={(nextRoute) => navigation.navigate(nextRoute)}
              />
            </View>
          ),
          drawerType: "front",
          drawerPosition: isArabic ? "right" : "left",
          swipeEdgeWidth: width,
          configureGestureHandler: configureDrawerSwipe,
          swipeMinDistance: 36,
          overlayColor: "rgba(0, 0, 0, 0.72)",
          drawerStyle: {
            width: Math.min(width * 0.86, 360),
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
