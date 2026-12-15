import { XMark } from "@orbis/icons/native";
import { useRouter } from "expo-router";
import React, { useState } from "react";
import { Pressable, View } from "react-native";
import { Screen } from "@/components/layout/screen";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { KeyboardAwareView } from "@/components/ui/keyboard-aware-view";
import { OtpInput } from "@/components/ui/otp-input";
import { Text } from "@/components/ui/text";
import { useFormValidation } from "@/hooks/use-form-validation";
import { useTheme } from "@/hooks/use-theme";
import { useAuth } from "@/lib/api";
import { useI18n } from "@/lib/i18n";

export default function MFAChallengeScreen() {
  const router = useRouter();
  const theme = useTheme();
  const { t } = useI18n();
  const { mfaChallenge, pendingMfaToken } = useAuth();

  const [code, setCode] = useState("");
  const [isBackupMode, setIsBackupMode] = useState(false);
  const [isSubmitting, setIsSubmitting] = useState(false);

  const {
    values: backupValues,
    errors: backupErrors,
    formError,
    setFormError,
    setValue: setBackupValue,
    markTouched: markBackupTouched,
    validateAll: validateBackupAll,
    reset: resetBackup,
  } = useFormValidation({
    initialValues: { backupCode: "" },
    validators: {
      backupCode: (value) => (!value.trim() ? t("auth_error_required") : null),
    },
  });

  const submitCode = async (codeToSubmit: string) => {
    if (isSubmitting) return;
    if (!pendingMfaToken) {
      setFormError(t("auth_error_failed"));
      return;
    }

    setIsSubmitting(true);
    setFormError(null);
    try {
      await mfaChallenge({
        code: codeToSubmit,
        mfa_token: pendingMfaToken,
      });
    } catch (err: unknown) {
      const msg =
        err instanceof Error
          ? err.message
          : t("auth_error_invalid_credentials");
      setFormError(msg);
      setCode("");
    } finally {
      setIsSubmitting(false);
    }
  };

  const handleBackupSubmit = async () => {
    if (!validateBackupAll()) return;
    await submitCode(backupValues.backupCode.trim());
  };

  return (
    <Screen edges={["top", "bottom", "left", "right"]}>
      {/* Borderless Top Close Action */}
      <View className="min-h-14 flex-row items-center justify-end px-4 py-2">
        <Button
          variant="ghost"
          size="icon-lg"
          accessibilityLabel={t("common_cancel")}
          onPress={() => router.back()}
          icon={<XMark size={22} color={theme.foreground} />}
        />
      </View>

      <KeyboardAwareView
        style={{ flex: 1 }}
        contentContainerStyle={{
          flexGrow: 1,
          justifyContent: "center",
          paddingHorizontal: 24,
          paddingBottom: 32,
        }}
      >
        <View className="w-full max-w-[420px] flex-1 justify-center gap-8 self-center">
          <View className="items-center gap-2">
            <Text
              accessibilityRole="header"
              className="text-center text-2xl font-bold tracking-tight text-foreground"
            >
              {t("auth_mfa_title")}
            </Text>
            <Text className="max-w-[300px] text-center text-sm leading-5 text-muted-foreground">
              {isBackupMode ? t("auth_mfa_backup_ph") : t("auth_mfa_subtitle")}
            </Text>
          </View>

          {!isBackupMode ? (
            <View className="items-center gap-6">
              <OtpInput
                value={code}
                onChangeText={(next) => {
                  setFormError(null);
                  setCode(next);
                }}
                onComplete={(full) => void submitCode(full)}
                isLoading={isSubmitting}
                verifyingLabel={t("common_loading")}
                error={formError}
              />

              <Pressable
                accessibilityRole="button"
                disabled={isSubmitting}
                onPress={() => {
                  setIsBackupMode(true);
                  setFormError(null);
                  resetBackup();
                }}
                className="min-h-10 justify-center"
              >
                <Text className="text-sm font-semibold text-primary">
                  {t("auth_mfa_backup_code")}
                </Text>
              </Pressable>
            </View>
          ) : (
            <View className="w-full gap-4">
              <Input
                inputDirection="ltr"
                label={t("auth_mfa_backup_code")}
                placeholder="XXXX-XXXX"
                value={backupValues.backupCode}
                onChangeText={(value) => {
                  setFormError(null);
                  setBackupValue("backupCode", value);
                }}
                onBlur={() => markBackupTouched("backupCode")}
                error={backupErrors.backupCode ?? formError}
                autoCapitalize="characters"
                autoCorrect={false}
                returnKeyType="go"
                onSubmitEditing={() => void handleBackupSubmit()}
              />

              <Button
                title={t("common_confirm")}
                onPress={() => void handleBackupSubmit()}
                loading={isSubmitting}
                disabled={isSubmitting}
                fullWidth
                size="lg"
              />

              <Pressable
                accessibilityRole="button"
                disabled={isSubmitting}
                onPress={() => {
                  setIsBackupMode(false);
                  setFormError(null);
                  setCode("");
                }}
                className="min-h-10 items-center justify-center"
              >
                <Text className="text-sm font-semibold text-primary">
                  {t("auth_mfa_standard_code")}
                </Text>
              </Pressable>
            </View>
          )}
        </View>
      </KeyboardAwareView>
    </Screen>
  );
}
