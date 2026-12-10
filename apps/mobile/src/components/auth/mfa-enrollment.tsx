import { useState } from "react";
import { View } from "react-native";
import type { MfaEnrollResponse } from "@orbis/sdk";
import { ScreenScrollView } from "@/components/layout/screen-scroll-view";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Text } from "@/components/ui/text";
import { api, useAuth } from "@/lib/api";
import { useI18n } from "@/lib/i18n";

export function MfaEnrollment() {
  const { t } = useI18n();
  const { logout, mfaVerifyEnrollment } = useAuth();
  const [factor, setFactor] = useState<MfaEnrollResponse>();
  const [code, setCode] = useState("");
  const [recoveryCodes, setRecoveryCodes] = useState<string[]>();
  const [error, setError] = useState(false);
  const [busy, setBusy] = useState(false);

  async function advance() {
    if (busy) return;
    setBusy(true);
    setError(false);
    try {
      if (recoveryCodes) {
        await logout();
      } else if (factor) {
        const codes = await mfaVerifyEnrollment({
          factor_id: factor.factor_id,
          code,
        });
        if (!Array.isArray(codes)) throw new Error("Invalid recovery codes.");
        setRecoveryCodes(codes);
      } else {
        const { data } = await api.mfaEnroll({ body: {}, throwOnError: true });
        const enrollment = (
          typeof data === "object" && data !== null && "data" in data
            ? data.data
            : data
        ) as MfaEnrollResponse;
        if (!enrollment?.factor_id || !enrollment.secret)
          throw new Error("Invalid enrollment.");
        setFactor(enrollment);
      }
    } catch {
      setError(true);
    } finally {
      setBusy(false);
    }
  }

  return (
    <ScreenScrollView
      contentContainerStyle={{
        width: "100%",
        maxWidth: 460,
        alignSelf: "center",
        padding: 24,
        gap: 20,
      }}
    >
      <Text
        accessibilityRole="header"
        className="text-start text-2xl font-bold"
      >
        {t("security_mfa_title")}
      </Text>
      {recoveryCodes ? (
        <View className="gap-two rounded-lg border border-border bg-card p-four">
          <Text className="text-start font-semibold">
            {t("auth_mfa_save_recovery")}
          </Text>
          <Text
            selectable
            className="font-mono text-foreground"
            style={{ writingDirection: "ltr" }}
          >
            {recoveryCodes.join("\n")}
          </Text>
        </View>
      ) : factor ? (
        <View className="gap-four">
          <Text className="text-start text-sm">
            {t("auth_mfa_enter_setup_key")}
          </Text>
          <Text
            selectable
            className="rounded-lg border border-border bg-card p-three font-mono"
            style={{ writingDirection: "ltr" }}
          >
            {factor.secret}
          </Text>
          <Input
            label={t("auth_mfa_digit_prompt")}
            keyboardType="number-pad"
            maxLength={6}
            value={code}
            onChangeText={(value) =>
              setCode(
                value
                  .replace(/[٠-٩۰-۹]/g, (digit) =>
                    String(digit.charCodeAt(0) & 15),
                  )
                  .replace(/\D/g, ""),
              )
            }
          />
        </View>
      ) : (
        <Text className="text-start text-sm">
          {t("auth_mfa_required_by_institution")}
        </Text>
      )}
      {error ? (
        <Text accessibilityRole="alert" className="text-start text-destructive">
          {t("auth_error_failed")}
        </Text>
      ) : null}
      <Button
        title={t(recoveryCodes ? "auth_sign_in" : "onboarding_continue")}
        fullWidth
        loading={busy}
        disabled={
          busy || Boolean(factor && !recoveryCodes && code.length !== 6)
        }
        onPress={() => void advance()}
      />
      {!recoveryCodes ? (
        <Button
          title={t("profile_sign_out")}
          variant="ghost"
          disabled={busy}
          onPress={() => void logout()}
        />
      ) : null}
    </ScreenScrollView>
  );
}
