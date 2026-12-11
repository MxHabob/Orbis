import { useState } from "react";
import { Image } from "expo-image";
import { View, useWindowDimensions } from "react-native";
import { ScreenScrollView } from "@/components/layout/screen-scroll-view";
import { Button } from "@/components/ui/button";
import { LanguageToggle } from "@/components/ui/language-toggle";
import { useI18n } from "@/lib/i18n";
import { Text } from "@/components/ui/text";

export function WelcomeOnboarding({
  onContinue,
}: {
  onContinue: () => Promise<void>;
}) {
  const { t, locale, setLocale } = useI18n();
  const { height } = useWindowDimensions();
  const compact = height < 680;
  const [isContinuing, setIsContinuing] = useState(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  async function handleContinue() {
    setIsContinuing(true);
    setErrorMessage(null);
    try {
      await onContinue();
    } catch (error) {
      console.error(
        "[Mobile Onboarding] Failed to save completion state.",
        error,
      );
      setErrorMessage(t("onboarding_continue_error"));
    } finally {
      setIsContinuing(false);
    }
  }

  return (
    <ScreenScrollView
      edges={["top", "bottom", "left", "right"]}
      contentContainerStyle={{
        flexGrow: 1,
        width: "100%",
        maxWidth: 480,
        alignSelf: "center",
        justifyContent: "space-between",
        gap: compact ? 20 : 32,
        paddingHorizontal: 24,
        paddingTop: 16,
        paddingBottom: 24,
      }}
    >
      <View className="flex-row items-center justify-end">
        <LanguageToggle
          accessibilityLabel={
            locale === "ar" ? "Switch to English" : "التبديل إلى العربية"
          }
          label={locale === "ar" ? "English" : "العربية"}
          onPress={() =>
            void setLocale(locale === "ar" ? "en" : "ar").catch(
              (error: unknown) => {
                console.error(
                  "[Mobile Onboarding] Failed to save the selected language.",
                  error,
                );
              },
            )
          }
        />
      </View>

      <View className="items-center gap-five">
        <Image
          source={require("../../../assets/images/icon.png")}
          accessibilityIgnoresInvertColors
          contentFit="contain"
          style={{
            width: compact ? 72 : 96,
            height: compact ? 72 : 96,
            borderRadius: 22,
          }}
        />
        <Text
          accessibilityRole="header"
          className="text-center text-3xl font-bold text-foreground"
        >
          Orbis
        </Text>
      </View>

      <View className="gap-three">
        {errorMessage ? (
          <Text
            accessibilityRole="alert"
            className="text-center text-sm text-destructive"
          >
            {errorMessage}
          </Text>
        ) : null}
        <Button
          title={t("auth_institution_search_title")}
          onPress={() => void handleContinue()}
          loading={isContinuing}
          disabled={isContinuing}
          fullWidth
          size="lg"
        />
      </View>
    </ScreenScrollView>
  );
}
