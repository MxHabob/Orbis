import { Check, GlobeAlt } from "@orbis/icons/native";
import { useState } from "react";
import { Pressable, View } from "react-native";
import {
  Drawer,
  DrawerContent,
  DrawerHeader,
  DrawerTitle,
} from "@/components/ui/drawer";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";

const LANGUAGES = [
  { id: "ar", label: "العربية" },
  { id: "en", label: "English" },
] as const;

export function LanguageToggle() {
  const { t, locale, setLocale, isArabic } = useI18n();
  const theme = useTheme();
  const [open, setOpen] = useState(false);
  const [saving, setSaving] = useState(false);
  const [failed, setFailed] = useState(false);

  async function selectLanguage(language: (typeof LANGUAGES)[number]["id"]) {
    if (saving) return;
    setFailed(false);
    setSaving(true);
    try {
      await setLocale(language);
      setOpen(false);
    } catch {
      setFailed(true);
    } finally {
      setSaving(false);
    }
  }

  return (
    <>
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={t("mobile_app_language")}
        accessibilityState={{ expanded: open }}
        onPress={() => {
          setFailed(false);
          setOpen(true);
        }}
        className="min-h-11 flex-row items-center gap-two rounded-full border border-border px-three active:bg-muted"
      >
        <GlobeAlt size={17} color={theme.mutedForeground} />
        <Text className="text-sm font-medium">
          {locale === "ar" ? "العربية" : "English"}
        </Text>
      </Pressable>
      <Drawer visible={open} onClose={() => setOpen(false)}>
        <DrawerContent>
          <DrawerHeader>
            <DrawerTitle>{t("mobile_app_language")}</DrawerTitle>
          </DrawerHeader>
          <View
            className="px-four pb-four"
            style={{ direction: isArabic ? "rtl" : "ltr" }}
          >
            {LANGUAGES.map(({ id, label }) => (
              <Pressable
                key={id}
                accessibilityRole="radio"
                accessibilityState={{
                  checked: locale === id,
                  disabled: saving,
                }}
                disabled={saving}
                onPress={() => void selectLanguage(id)}
                className="min-h-12 flex-row items-center justify-between rounded-xl px-three active:bg-muted"
              >
                <Text className="text-base font-medium">{label}</Text>
                {locale === id ? (
                  <Check size={19} color={theme.primary} />
                ) : null}
              </Pressable>
            ))}
            {failed ? (
              <Text
                accessibilityRole="alert"
                className="px-three pt-two text-sm text-destructive"
              >
                {t("mobile_language_error")}
              </Text>
            ) : null}
          </View>
        </DrawerContent>
      </Drawer>
    </>
  );
}
