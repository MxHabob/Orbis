/**
 * @module @orbis/mobile/app/(app)/(modal)/about-orbis
 *
 * Orbis Vision screen: Mulverse stepped geometric corner accents (light & dark),
 * centered large Orbis logo (theme foreground ring + default dot),
 * and high-contrast Mulverse Vision narrative.
 */

import { Logo } from "@orbis/icons/native";
import { useRouter } from "expo-router";
import { useColorScheme } from "nativewind";
import React from "react";
import { Pressable, ScrollView, View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import Svg, { Polygon } from "react-native-svg";
import { FLOATING_HEADER_OFFSET, Header } from "@/components/header";
import { Button } from "@/components/ui/button";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";

const ORBIS_URL = "https://mulverse.com";

export default function AboutOrbisScreen() {
  const router = useRouter();
  const insets = useSafeAreaInsets();
  const theme = useTheme();
  const { colorScheme } = useColorScheme();
  const isDark = colorScheme === "dark";
  const { t, isArabic } = useI18n();

  const accentFill = isDark ? "rgb(217, 209, 232)" : theme.primary;
  const accentOpacity = isDark ? 0.14 : 0.13;

  const openVisionDocument = () => {
    router.push({
      pathname: "/(app)/webviewer",
      params: {
        url: ORBIS_URL,
        title: t("sidebar_vision_title"),
      },
    });
  };

  return (
    <View className="flex-1 bg-background">
      {/* Top-End Stepped Geometric Corner Accent (matches Desktop Mulverse dialog) */}
      <View
        pointerEvents="none"
        style={{
          position: "absolute",
          top: 0,
          right: isArabic ? undefined : 0,
          left: isArabic ? 0 : undefined,
          width: 260,
          height: 88,
          transform: [{ scaleX: isArabic ? -1 : 1 }],
        }}
      >
        <Svg
          width="100%"
          height="100%"
          viewBox="0 0 100 100"
          preserveAspectRatio="none"
        >
          <Polygon
            points="0,0 100,0 100,100 76,100 76,70 57,70 57,42 8,42"
            fill={accentFill}
            fillOpacity={accentOpacity}
          />
        </Svg>
      </View>

      {/* Bottom-Start Stepped Geometric Corner Accent */}
      <View
        pointerEvents="none"
        style={{
          position: "absolute",
          bottom: 0,
          left: isArabic ? undefined : 0,
          right: isArabic ? 0 : undefined,
          width: 200,
          height: 96,
          transform: [{ scaleX: isArabic ? -1 : 1 }],
        }}
      >
        <Svg
          width="100%"
          height="100%"
          viewBox="0 0 100 100"
          preserveAspectRatio="none"
        >
          <Polygon
            points="0,0 24,0 24,28 45,28 45,56 66,56 66,82 100,82 100,100 0,100"
            fill={accentFill}
            fillOpacity={accentOpacity}
          />
        </Svg>
      </View>

      <Header floating showBack title={t("sidebar_vision_title")} />

      <ScrollView
        showsVerticalScrollIndicator={false}
        contentContainerStyle={{
          flexGrow: 1,
          justifyContent: "center",
          paddingHorizontal: 22,
          paddingTop: FLOATING_HEADER_OFFSET + insets.top + 16,
          paddingBottom: Math.max(insets.bottom, 16) + 24,
        }}
      >
        <View className="my-auto py-4">
          {/* Centered Large Orbis Icon & Name */}
          <View className="items-center pb-6">
            <Logo size={88} color={theme.foreground} />
            <Text className="mt-3.5 text-center text-3xl font-extrabold tracking-tight text-foreground">
              Orbis
            </Text>
            <Text className="mt-1 text-center text-xs font-bold uppercase tracking-widest text-primary">
              {t("sidebar_vision_badge")}
            </Text>
          </View>

          {/* Side-Aligned High-Contrast Vision Copy */}
          <View className="gap-3.5">
            <Text className="text-start text-xl font-extrabold leading-tight text-foreground">
              {t("sidebar_vision_heading")}
            </Text>

            <Text className="text-start text-[15px] leading-6 text-foreground/85">
              {t("sidebar_vision_desc_1")}
            </Text>
            <Text className="text-start text-[15px] leading-6 text-foreground/85">
              {t("sidebar_vision_desc_2")}
            </Text>
            <Text className="text-start text-[15px] leading-6 text-foreground/85">
              {t("sidebar_vision_desc_3")}
            </Text>
            <Text className="text-start text-[15px] font-bold leading-6 text-foreground">
              {t("sidebar_vision_desc_4")}
            </Text>

            <Pressable
              accessibilityRole="link"
              onPress={openVisionDocument}
              className="self-start py-1 active:opacity-70"
            >
              <Text className="text-sm font-semibold text-primary">
                {t("sidebar_vision_doc_link")}
              </Text>
            </Pressable>
          </View>
        </View>

        {/* Action Buttons */}
        <View className="mt-6 flex-row items-center gap-2.5">
          <Button
            title={t("sidebar_vision_later")}
            variant="outline"
            size="lg"
            onPress={() => router.back()}
            style={{ flex: 1 }}
          />
          <Button
            title={t("sidebar_vision_cta")}
            size="lg"
            onPress={openVisionDocument}
            style={{ flex: 1.4 }}
          />
        </View>
      </ScrollView>
    </View>
  );
}
