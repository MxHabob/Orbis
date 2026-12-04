import React, { useState } from "react";
import { View } from "react-native";
import { useRouter } from "expo-router";
import { Screen } from "@/components/layout/screen";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { KeyboardAwareView } from "@/components/ui/keyboard-aware-view";
import { Text } from "@/components/ui/text";
import { useToast } from "@/components/ui/toast";
import { useAuth } from "@/lib/api";
import { requestPasswordRecovery } from "@/lib/api/client";
import { useI18n } from "@/lib/i18n";

export default function ForgotPasswordScreen() {
  const router = useRouter();
  const { t } = useI18n();
  const toast = useToast();
  const { selectedInstitution } = useAuth();

  const [identifier, setIdentifier] = useState("");
  const [error, setError] = useState("");
  const [pending, setPending] = useState(false);

  async function submit() {
    if (pending) return;
    const orgId = selectedInstitution?.organization_id;
    if (!identifier.trim() || !orgId) {
      setError(t("auth_error_required"));
      return;
    }
    setPending(true);
    setError("");
    try {
      await requestPasswordRecovery({
        identifier: identifier.trim(),
        org_id: orgId,
      });
      toast.success(t("auth_recovery_requested"));
      router.back();
    } catch {
      setError(t("auth_error_failed"));
    } finally {
      setPending(false);
    }
  }

  return (
    <Screen edges={["top", "bottom", "left", "right"]}>
      <KeyboardAwareView
        style={{ flex: 1 }}
        contentContainerStyle={{ flexGrow: 1 }}
      >
        <View className="flex-1 justify-center gap-four px-five py-four">
          <Text className="text-2xl font-semibold text-foreground">
            {t("auth_forgot_title")}
          </Text>
          <Card padding="four" className="gap-three">
            <Input
              label={t("auth_recovery_identifier")}
              value={identifier}
              onChangeText={setIdentifier}
              autoCapitalize="none"
              autoCorrect={false}
              onSubmitEditing={() => void submit()}
            />
            {error ? (
              <Text
                accessibilityRole="alert"
                className="text-sm text-destructive"
              >
                {error}
              </Text>
            ) : null}
            <Button
              title={t("auth_recovery_send")}
              onPress={() => void submit()}
              disabled={pending}
              loading={pending}
              fullWidth
            />
          </Card>
          <Button
            title={t("auth_back_to_sign_in")}
            variant="ghost"
            onPress={() => router.back()}
            fullWidth
          />
        </View>
      </KeyboardAwareView>
    </Screen>
  );
}
