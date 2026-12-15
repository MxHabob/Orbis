import { XMark } from "@orbis/icons/native";
import Constants from "expo-constants";
import { usePathname } from "expo-router";
import { useEffect, useMemo, useState } from "react";
import {
  Keyboard,
  Linking,
  PixelRatio,
  Platform,
  Pressable,
  useWindowDimensions,
  View,
} from "react-native";

import { Button } from "@/components/ui/button";
import { Chip } from "@/components/ui/chip";
import {
  Drawer,
  DrawerContent,
  DrawerFooter,
  DrawerHeader,
  DrawerScrollView,
} from "@/components/ui/drawer";
import { DrawerFormField } from "@/components/ui/drawer-form-primitives";
import { Switch } from "@/components/ui/switch";
import { Text } from "@/components/ui/text";
import { useFormValidation } from "@/hooks/use-form-validation";
import { useTheme } from "@/hooks/use-theme";
import { useAuth } from "@/lib/api";
import { useI18n } from "@/lib/i18n";
import { useEffectiveContext } from "@/providers/effective-context";

type SupportCategory =
  | "technical_support"
  | "academics_grading"
  | "finance_accounting"
  | "onboarding_setup"
  | "feature_request"
  | "other";

const SUPPORT_EMAIL = "support@mulverse.com";
const EMAIL_REGEX = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

const SUPPORT_CATEGORIES: {
  value: SupportCategory;
  labelKey:
    | "support_category_technical"
    | "support_category_academics"
    | "support_category_finance"
    | "support_category_onboarding"
    | "support_category_feature_request"
    | "support_category_other";
}[] = [
  { value: "technical_support", labelKey: "support_category_technical" },
  { value: "academics_grading", labelKey: "support_category_academics" },
  { value: "finance_accounting", labelKey: "support_category_finance" },
  { value: "onboarding_setup", labelKey: "support_category_onboarding" },
  { value: "feature_request", labelKey: "support_category_feature_request" },
  { value: "other", labelKey: "support_category_other" },
];

export interface SupportDrawerProps {
  visible: boolean;
  onClose: () => void;
  triggeredByShake?: boolean;
}

export function SupportDrawer({
  visible,
  onClose,
  triggeredByShake = false,
}: SupportDrawerProps) {
  const theme = useTheme();
  const pathname = usePathname();
  const { width, height } = useWindowDimensions();
  const { t, locale } = useI18n();
  const { user } = useAuth();
  const { activeRole } = useEffectiveContext();

  const [category, setCategory] =
    useState<SupportCategory>("technical_support");
  const [includeDiagnostics, setIncludeDiagnostics] = useState(true);

  const {
    values,
    errors,
    formError,
    setFormError,
    setValue,
    markTouched,
    validateAll,
    reset,
  } = useFormValidation({
    initialValues: {
      subject: "",
      contactEmail: user?.email ?? "",
      message: "",
    },
    validators: {
      subject: (value) => (!value.trim() ? t("support_required_fields") : null),
      contactEmail: (value) => {
        const trimmed = value.trim();
        if (trimmed && !EMAIL_REGEX.test(trimmed)) {
          return t("support_invalid_email");
        }
        return null;
      },
      message: (value) => (!value.trim() ? t("support_required_fields") : null),
    },
  });

  useEffect(() => {
    if (visible && user?.email && !values.contactEmail) {
      setValue("contactEmail", user.email);
    }
  }, [setValue, user?.email, values.contactEmail, visible]);

  const diagnosticsLines = useMemo(() => {
    const appVersion =
      Constants.nativeAppVersion ?? Constants.expoConfig?.version ?? "—";
    const buildVersion = Constants.nativeBuildVersion ?? "—";
    const sdkVersion = Constants.expoConfig?.sdkVersion ?? "—";
    const tz = Intl.DateTimeFormat().resolvedOptions().timeZone;
    return [
      `App: Orbis Mobile v${appVersion} (build ${buildVersion}, SDK ${sdkVersion})`,
      `OS: ${Platform.OS} ${String(Platform.Version)}`,
      `Screen: ${Math.round(width)}×${Math.round(height)} @${PixelRatio.get()}x`,
      `Locale / TZ: ${locale} · ${tz}`,
      `Route: ${pathname || "/"}`,
      `User / Org: ${user?.id ?? "—"} · ${user?.org_id ?? "—"} (${activeRole ?? "—"})`,
    ];
  }, [activeRole, height, locale, pathname, user?.id, user?.org_id, width]);

  const submitSupportRequest = () => {
    Keyboard.dismiss();
    if (!validateAll()) {
      return;
    }

    const trimmedSubject = values.subject.trim();
    const trimmedEmail = values.contactEmail.trim();
    const trimmedMessage = values.message.trim();

    setFormError(null);
    const selectedCategory = SUPPORT_CATEGORIES.find(
      (option) => option.value === category,
    );

    const bodySections = [
      `${t("support_category_label")}: ${selectedCategory ? t(selectedCategory.labelKey) : t("support_category_other")}`,
      `${t("support_contact_email")}: ${trimmedEmail || "—"}`,
      "",
      `${t("support_details_label")}:`,
      trimmedMessage,
    ];

    if (includeDiagnostics) {
      bodySections.push(
        "",
        `${t("support_diagnostics_label")}:`,
        diagnosticsLines.join("\n"),
      );
    }

    const mailto = `mailto:${SUPPORT_EMAIL}?subject=${encodeURIComponent(`[Orbis] ${trimmedSubject}`)}&body=${encodeURIComponent(bodySections.join("\n"))}`;
    void Linking.openURL(mailto)
      .then(() => {
        onClose();
        reset({
          subject: "",
          contactEmail: user?.email ?? "",
          message: "",
        });
        setCategory("technical_support");
      })
      .catch((error: unknown) => {
        console.error(
          "[Orbis Mobile Support] Failed to open support email.",
          error,
        );
        setFormError(t("profile_support_email_error"));
      });
  };

  return (
    <Drawer visible={visible} onClose={onClose} snapPoints={[0.92]}>
      <DrawerContent showDragHandle={false} borderless>
        <View className="flex-1 bg-card">
          <DrawerHeader>
            <View className="w-full gap-2">
              <View className="items-center">
                <View className="h-1 w-9 rounded-full bg-border" />
              </View>
              <View className="flex-row items-center justify-between">
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel={t("digital_id_close")}
                  onPress={onClose}
                  className="h-10 w-10 items-center justify-center rounded-full border border-border bg-card active:scale-95"
                >
                  <XMark size={17} color={theme.foreground} />
                </Pressable>
                <Text variant="subheading" className="text-foreground">
                  {t("profile_help_title")}
                </Text>
                <View className="h-10 w-10" />
              </View>
              {triggeredByShake ? (
                <Text className="text-center text-xs text-muted-foreground">
                  {t("support_shake_subtitle")}
                </Text>
              ) : null}
            </View>
          </DrawerHeader>

          <DrawerScrollView
            contentContainerStyle={{
              gap: 16,
              paddingTop: 16,
              paddingBottom: 24,
            }}
            style={{ flex: 1, minHeight: 0 }}
          >
            <Pressable accessible={false} onPress={Keyboard.dismiss}>
              <View className="gap-four">
                {/* 1-Tap Category Chips */}
                <View className="gap-2 px-five">
                  <Text variant="label" className="text-start text-foreground">
                    {t("support_category_label")}
                  </Text>
                  <View className="flex-row flex-wrap gap-2">
                    {SUPPORT_CATEGORIES.map((option) => (
                      <Chip
                        key={option.value}
                        label={t(option.labelKey)}
                        selected={category === option.value}
                        onPress={() => setCategory(option.value)}
                      />
                    ))}
                  </View>
                </View>

                <DrawerFormField
                  label={t("support_subject_label")}
                  value={values.subject}
                  onChangeText={(value) => setValue("subject", value)}
                  onBlur={() => markTouched("subject")}
                  error={errors.subject ?? undefined}
                  placeholder={t("support_subject_placeholder")}
                  returnKeyType="next"
                  autoCapitalize="sentences"
                />

                <DrawerFormField
                  label={t("support_details_label")}
                  value={values.message}
                  onChangeText={(value) => setValue("message", value)}
                  onBlur={() => markTouched("message")}
                  error={errors.message ?? undefined}
                  placeholder={t("support_details_placeholder")}
                  multiline
                  textAlignVertical="top"
                  style={{ minHeight: 112 }}
                  autoCapitalize="sentences"
                />

                <DrawerFormField
                  label={t("support_contact_email")}
                  value={values.contactEmail}
                  onChangeText={(value) => setValue("contactEmail", value)}
                  onBlur={() => markTouched("contactEmail")}
                  error={errors.contactEmail ?? undefined}
                  placeholder={t("profile_email")}
                  keyboardType="email-address"
                  autoCapitalize="none"
                  autoComplete="email"
                />

                {/* Diagnostics Toggle & Live Preview */}
                <View className="mx-five gap-3 rounded-md border border-border bg-background/60 p-3.5">
                  <View className="flex-row items-center justify-between gap-3">
                    <Text className="flex-1 text-start text-[13px] font-medium text-foreground">
                      {t("support_include_diagnostics")}
                    </Text>
                    <Switch
                      value={includeDiagnostics}
                      onValueChange={setIncludeDiagnostics}
                    />
                  </View>

                  {includeDiagnostics ? (
                    <View className="gap-1 border-t border-border/60 pt-2.5">
                      {diagnosticsLines.map((line) => (
                        <Text
                          key={line}
                          className="text-start font-mono text-xs leading-4 text-muted-foreground"
                        >
                          {line}
                        </Text>
                      ))}
                    </View>
                  ) : null}
                </View>

                {formError ? (
                  <Text
                    accessibilityRole="alert"
                    className="px-five text-start text-xs font-medium text-destructive"
                  >
                    {formError}
                  </Text>
                ) : null}

                <Text
                  variant="caption"
                  className="max-w-[360px] px-five text-start"
                >
                  {t("support_mail_review_note")}
                </Text>
              </View>
            </Pressable>
          </DrawerScrollView>

          <DrawerFooter>
            <Button
              title={t("support_send_report")}
              onPress={submitSupportRequest}
              size="lg"
              fullWidth
            />
          </DrawerFooter>
        </View>
      </DrawerContent>
    </Drawer>
  );
}
