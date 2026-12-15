import { Logo } from "@orbis/icons/native";
import { useState } from "react";
import { View, useWindowDimensions } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { Button } from "@/components/ui/button";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";

export function WelcomeOnboarding({
  onContinue,
}: {
  onContinue: () => Promise<void>;
}) {
  const { t, locale, setLocale } = useI18n();
  const theme = useTheme();
  const insets = useSafeAreaInsets();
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
    <View
      className="flex-1 bg-background"
      style={{
        paddingTop: insets.top + 16,
        paddingBottom: Math.max(insets.bottom, 20) + 12,
      }}
    >
      <View className="w-full max-w-[480px] flex-1 justify-between self-center px-six">
        {/* Top spacer for vertical balance */}
        <View className="h-4" />

        {/* Centered logo, wordmark & mission tagline */}
        <View className="items-center gap-five">
          <Logo
            size={compact ? 84 : 100}
            color={theme.foreground}
            dotColor={theme.primary}
          />
          <View className="items-center gap-two">
            <Text
              accessibilityRole="header"
              className="text-center text-4xl font-bold tracking-tight"
              style={{ color: theme.primary }}
            >
              Orbis
            </Text>
            <Text className="max-w-[300px] text-center text-base leading-6 text-muted-foreground">
              {t("onboarding_tagline")}
            </Text>
          </View>
        </View>

        {/* Bottom action stack */}
        <View className="w-full gap-three">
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
          <Button
            title={locale === "ar" ? "English" : "العربية"}
            variant="outline"
            onPress={() => void setLocale(locale === "ar" ? "en" : "ar")}
            disabled={isContinuing}
            fullWidth
            size="lg"
          />
        </View>
      </View>
    </View>
  );
}
