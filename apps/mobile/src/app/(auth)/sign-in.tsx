/**
 * @module @orbis/mobile/app/(auth)/sign-in
 *
 * Sign in with email/password, optional MFA, and supported account links.
 */

import { createLoginInputSchema } from "@orbis/schemas";
import React, { useState } from "react";
import { Pressable, View } from "react-native";
import { Redirect, useRouter } from "expo-router";
import { Screen } from "@/components/layout/screen";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { KeyboardAwareView } from "@/components/ui/keyboard-aware-view";
import { LanguageToggle } from "@/components/ui/language-toggle";
import { useFormValidation } from "@/hooks/use-form-validation";
import { useAuth } from "@/lib/api";
import { requestPasswordRecovery } from "@/lib/api/client";
import { useToast } from "@/components/ui/toast";
import { useI18n } from "@/lib/i18n";
import { Text } from "@/components/ui/text";

export default function SignInScreen() {
  const router = useRouter();
  const { t, locale, setLocale, isArabic } = useI18n();
  const { login, selectedInstitution } = useAuth();
  const toast = useToast();

  const [isSubmitting, setIsSubmitting] = useState(false);

  const loginSchema = createLoginInputSchema({
    identifierRequired: t("auth_error_required"),
    passwordRequired: t("auth_error_required"),
  });
  const {
    values,
    errors,
    formError,
    setFormError,
    setValue,
    markTouched,
    validateAll,
  } = useFormValidation({
    initialValues: { identifier: "", password: "" },
    validators: {
      identifier: (value) =>
        loginSchema.shape.identifier.safeParse(value).error?.issues[0]
          ?.message ?? null,
      password: (value) =>
        loginSchema.shape.password.safeParse(value).error?.issues[0]?.message ??
        null,
    },
  });

  if (!selectedInstitution) {
    return <Redirect href="/institution-select" />;
  }

  const handleSignIn = async () => {
    if (!validateAll()) {
      return;
    }

    const credentials = loginSchema.safeParse(values);
    if (!credentials.success) return;
    setIsSubmitting(true);
    setFormError(null);
    try {
      const response = await login(
        credentials.data.identifier,
        credentials.data.password,
      );
      if (response.mfa_required) {
        if (response.mfa_token) router.push("/(auth)/mfa-challenge");
        else setFormError(t("auth_error_failed"));
      }
    } catch (err: unknown) {
      const message =
        err instanceof Error
          ? err.message
          : t("auth_error_invalid_credentials");
      setFormError(message);
    } finally {
      setIsSubmitting(false);
    }
  };

  function showRecoveryToast() {
    const identifier = values.identifier.trim();
    const orgId = selectedInstitution?.organization_id;
    toast({
      message: t("auth_recovery_toast"),
      variant: "info",
      duration: 10000,
      action: {
        label: t("auth_recovery_send"),
        onPress: () => {
          if (!identifier || !orgId) {
            router.push("/(auth)/forgot-password");
            return;
          }
          void requestPasswordRecovery({ identifier, org_id: orgId })
            .then(() => toast.success(t("auth_recovery_requested")))
            .catch(() => toast.error(t("auth_error_failed")));
        },
      },
    });
  }

  const toggleLanguage = () => {
    void setLocale(locale === "ar" ? "en" : "ar");
  };

  return (
    <Screen edges={["top", "bottom", "left", "right"]}>
      <KeyboardAwareView
        style={{ flex: 1 }}
        contentContainerStyle={{ flexGrow: 1 }}
      >
        <View className="w-full max-w-[480px] flex-1 gap-six self-center px-five pb-five pt-three">
          <View className="min-h-11 flex-row items-center justify-end">
            <LanguageToggle
              accessibilityLabel={
                locale === "ar" ? "Switch to English" : "التبديل إلى العربية"
              }
              onPress={toggleLanguage}
              label={locale === "ar" ? "English" : "العربية"}
            />
          </View>

          <View className="gap-two">
            <Text
              accessibilityRole="header"
              className="text-start text-[30px] leading-[38px] font-bold text-foreground"
            >
              {t("auth_sign_in")}
            </Text>
          </View>

          <Card padding="four" className="gap-four">
            <Pressable
              accessibilityRole="button"
              accessibilityHint={t("auth_institution_switch")}
              onPress={() => router.push("/institution-select")}
              hitSlop={8}
              className="min-h-11 justify-center border-b border-border-subtle pb-two"
            >
              <Text className="text-start text-sm font-semibold text-primary">
                {isArabic && selectedInstitution.name_ar
                  ? selectedInstitution.name_ar
                  : selectedInstitution.name}
              </Text>
            </Pressable>

            <Input
              inputDirection="ltr"
              label={t("auth_username_or_email")}
              placeholder={t("auth_username_or_email")}
              value={values.identifier}
              onChangeText={(value) => setValue("identifier", value)}
              onBlur={() => markTouched("identifier")}
              error={errors.identifier}
              keyboardType="email-address"
              autoCapitalize="none"
              autoComplete="username"
              textContentType="username"
              returnKeyType="next"
            />

            <View>
              <Input
                label={t("auth_password")}
                placeholder="••••••••"
                value={values.password}
                onChangeText={(value) => setValue("password", value)}
                onBlur={() => markTouched("password")}
                error={errors.password}
                secureTextEntry
                autoComplete="current-password"
                textContentType="password"
                returnKeyType="go"
                onSubmitEditing={() => void handleSignIn()}
              />
              <Pressable
                accessibilityRole="button"
                onPress={showRecoveryToast}
                className="min-h-11 self-end justify-center"
              >
                <Text className="text-sm font-semibold text-primary">
                  {t("auth_forgot_password")}
                </Text>
              </Pressable>
            </View>

            {formError ? (
              <Text
                accessibilityRole="alert"
                className="text-start text-xs leading-4 font-medium text-destructive"
              >
                {formError}
              </Text>
            ) : null}

            <Button
              title={t("auth_sign_in")}
              onPress={() => void handleSignIn()}
              disabled={isSubmitting}
              loading={isSubmitting}
              fullWidth
              size="lg"
            />

            <View className="items-center pt-one">
              <Pressable
                accessibilityRole="button"
                onPress={() => router.push("/(auth)/explore")}
                hitSlop={8}
                className="min-h-11 justify-center"
              >
                <Text className="text-sm text-muted-foreground">
                  {t("visitor_explore")}
                </Text>
              </Pressable>
            </View>
          </Card>
        </View>
      </KeyboardAwareView>
    </Screen>
  );
}
