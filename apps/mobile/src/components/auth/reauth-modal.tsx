import type { AuthRecoveryContext } from "@orbis/sdk";
import React, { useEffect, useState } from "react";
import { Modal, Pressable, View } from "react-native";
import { Lock } from "@orbis/icons/native";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { KeyboardAwareView } from "@/components/ui/keyboard-aware-view";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useAuth } from "@/lib/api";
import { subscribeToReauthRequired } from "@/lib/api/session-events";
import { authStorage } from "@/lib/api/storage";
import { useI18n } from "@/lib/i18n";

interface PendingReauthRequest {
  context: AuthRecoveryContext;
  resolve: (token: string | null) => void;
}

export function MobileReauthModal() {
  const theme = useTheme();
  const { isArabic } = useI18n();
  const { user, login, mfaChallenge, logout } = useAuth();

  const [pending, setPending] = useState<PendingReauthRequest | null>(null);
  const [identifierInput, setIdentifierInput] = useState("");
  const [storedIdentifier, setStoredIdentifier] = useState<string | null>(null);
  const [password, setPassword] = useState("");
  const [mfaToken, setMfaToken] = useState<string | null>(null);
  const [mfaCode, setMfaCode] = useState("");
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  useEffect(() => {
    return subscribeToReauthRequired((req) => {
      setPassword("");
      setMfaToken(null);
      setMfaCode("");
      setErrorMessage(null);
      void authStorage.getLoginIdentifier().then((saved) => {
        setStoredIdentifier(saved);
      });
      setPending(req);
    });
  }, []);

  if (!pending) return null;

  const accountIdentifier =
    user?.email || storedIdentifier || identifierInput.trim();
  const title = isArabic
    ? "أعد تأكيد دخولك للمتابعة"
    : "Verify your identity to continue";
  const subtitle = isArabic
    ? "تعديلاتك الحالية محفوظة. أعد إدخال كلمة المرور لاستئناف الحفظ دون فقدان بياناتك."
    : "Your unsaved changes are still on screen. Re-enter your password to resume saving without losing work.";

  const handleVerify = async () => {
    if (!accountIdentifier) {
      setErrorMessage(
        isArabic
          ? "يرجى إدخال اسم المستخدم أو البريد الإلكتروني"
          : "Please enter your username or email",
      );
      return;
    }
    setIsSubmitting(true);
    setErrorMessage(null);
    try {
      if (mfaToken) {
        const res = await mfaChallenge({
          mfa_token: mfaToken,
          code: mfaCode.trim(),
          remember_device: true,
        });
        if (!res.token) {
          throw new Error(
            isArabic ? "رمز التحقق غير صحيح" : "Invalid verification code",
          );
        }
        const resolver = pending.resolve;
        setPending(null);
        resolver(res.token);
      } else {
        const res = await login(accountIdentifier, password);
        if (res.mfa_required && res.mfa_token) {
          setMfaToken(res.mfa_token);
          setMfaCode("");
          return;
        }
        if (!res.token) {
          throw new Error(
            isArabic ? "تعذر تجديد الجلسة" : "Could not renew session",
          );
        }
        const resolver = pending.resolve;
        setPending(null);
        resolver(res.token);
      }
    } catch (err) {
      setErrorMessage(
        err instanceof Error
          ? err.message
          : isArabic
            ? "فشل التحقق، يرجى المحاولة مجدداً"
            : "Verification failed. Please try again.",
      );
    } finally {
      setIsSubmitting(false);
    }
  };

  const handleSignOut = async () => {
    const resolver = pending.resolve;
    setPending(null);
    resolver(null);
    await logout();
  };

  return (
    <Modal
      visible={Boolean(pending)}
      transparent
      animationType="fade"
      onRequestClose={() => {}}
    >
      <View className="flex-1 justify-center bg-black/60 px-five">
        <KeyboardAwareView
          style={{ flex: 0 }}
          contentContainerStyle={{ justifyContent: "center" }}
        >
          <Card padding="five" className="gap-four">
            <View className="flex-row items-center gap-three">
              <View className="h-10 w-10 items-center justify-center rounded-md bg-primary/15">
                <Lock size={18} color={theme.primary} />
              </View>
              <View className="flex-1">
                <Text className="text-base font-semibold text-foreground">
                  {title}
                </Text>
                {accountIdentifier ? (
                  <Text
                    className="text-xs text-muted-foreground"
                    numberOfLines={1}
                  >
                    {accountIdentifier}
                  </Text>
                ) : null}
              </View>
            </View>

            <Text className="text-xs leading-5 text-muted-foreground">
              {subtitle}
            </Text>

            {!mfaToken && !user?.email && !storedIdentifier ? (
              <Input
                label={
                  isArabic
                    ? "اسم المستخدم أو البريد الإلكتروني"
                    : "Username or Email"
                }
                value={identifierInput}
                onChangeText={setIdentifierInput}
                autoCapitalize="none"
                returnKeyType="next"
              />
            ) : null}

            {!mfaToken ? (
              <Input
                label={isArabic ? "كلمة المرور" : "Password"}
                secureTextEntry
                value={password}
                onChangeText={setPassword}
                autoFocus
                returnKeyType="go"
                onSubmitEditing={handleVerify}
              />
            ) : (
              <Input
                label={isArabic ? "رمز التحقق الثنائي" : "Two-Factor Code"}
                value={mfaCode}
                onChangeText={setMfaCode}
                keyboardType="number-pad"
                autoFocus
                returnKeyType="go"
                onSubmitEditing={handleVerify}
              />
            )}

            {errorMessage ? (
              <Text
                accessibilityRole="alert"
                className="text-xs font-medium text-destructive"
              >
                {errorMessage}
              </Text>
            ) : null}

            <Button
              title={isArabic ? "تأكيد واستئناف العمل" : "Continue & Resume"}
              onPress={handleVerify}
              loading={isSubmitting}
              disabled={
                isSubmitting || (!mfaToken ? !password : !mfaCode.trim())
              }
              fullWidth
            />

            <Pressable
              accessibilityRole="button"
              onPress={handleSignOut}
              disabled={isSubmitting}
              className="min-h-11 items-center justify-center"
            >
              <Text className="text-xs font-medium text-muted-foreground">
                {isArabic ? "تسجيل الخروج" : "Sign out"}
              </Text>
            </Pressable>
          </Card>
        </KeyboardAwareView>
      </View>
    </Modal>
  );
}
