/**
 * @module @orbis/mobile/app/(auth)/sign-in
 *
 * Headerless, centered Sign-In screen with ChatGPT-style animated tagline
 * and dynamic institution branding.
 */

import { createLoginInputSchema } from "@orbis/schemas";
import { Image } from "expo-image";
import { Redirect, useRouter } from "expo-router";
import React, { useState } from "react";
import { Pressable, View } from "react-native";
import { Screen } from "@/components/layout/screen";
import { AnimatedBrandText } from "@/components/ui/animated-greeting";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { KeyboardAwareView } from "@/components/ui/keyboard-aware-view";
import { Text } from "@/components/ui/text";
import { useToast } from "@/components/ui/toast";
import { useFormValidation } from "@/hooks/use-form-validation";
import { useAuth } from "@/lib/api";
import { requestPasswordRecovery } from "@/lib/api/client";
import { useI18n } from "@/lib/i18n";

export default function SignInScreen() {
  const router = useRouter();
  const { t, isArabic } = useI18n();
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

  const institutionName =
    isArabic && selectedInstitution.name_ar
      ? selectedInstitution.name_ar
      : selectedInstitution.name;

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

  return (
    <Screen edges={["top", "bottom", "left", "right"]}>
      <KeyboardAwareView
        style={{ flex: 1 }}
        contentContainerStyle={{
          flexGrow: 1,
          justifyContent: "center",
          paddingHorizontal: 24,
          paddingVertical: 24,
        }}
      >
        <View className="w-full max-w-[420px] flex-1 justify-center gap-5 self-center">
          {/* Centered Institution Identity + ChatGPT-style Animated Text */}
          <View className="w-full items-center gap-3">
            {selectedInstitution.logo_url ? (
              <View className="h-14 w-14 items-center justify-center overflow-hidden rounded-xl border border-border bg-card">
                <Image
                  source={{ uri: selectedInstitution.logo_url }}
                  contentFit="contain"
                  style={{ width: 42, height: 42 }}
                />
              </View>
            ) : null}

            <AnimatedBrandText
              text={[
                institutionName,
                t("auth_signin_phrase_1"),
                t("auth_signin_phrase_2"),
              ]}
              className="text-center font-bold tracking-tight"
            />
          </View>

          {/* Centered Form */}
          <View className="w-full gap-4">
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
                className="min-h-10 self-end justify-center"
              >
                <Text className="text-xs font-semibold text-primary">
                  {t("auth_forgot_password")}
                </Text>
              </Pressable>
            </View>

            {formError ? (
              <Text
                accessibilityRole="alert"
                className="text-center text-xs font-medium leading-4 text-destructive"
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

            {/* Divider */}
            <View className="my-1 flex-row items-center gap-3">
              <View className="h-px flex-1 bg-border" />
              <Text
                numberOfLines={1}
                ellipsizeMode="middle"
                className="max-w-[70%] text-xs text-muted-foreground"
              >
                {selectedInstitution.slug}
              </Text>
              <View className="h-px flex-1 bg-border" />
            </View>

            <Button
              title={t("visitor_explore")}
              variant="outline"
              onPress={() => router.push("/(auth)/explore")}
              fullWidth
              size="lg"
            />

            <Pressable
              accessibilityRole="button"
              onPress={() => router.push("/institution-select")}
              className="min-h-10 items-center justify-center"
            >
              <Text className="text-xs font-semibold text-primary">
                {t("auth_institution_switch")}
              </Text>
            </Pressable>
          </View>
        </View>
      </KeyboardAwareView>
    </Screen>
  );
}
