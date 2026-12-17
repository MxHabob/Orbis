import React, { useState } from "react";
import { View } from "react-native";
import { Button } from "@/components/ui/button";
import { DrawerFooter, DrawerScrollView } from "@/components/ui/drawer";
import { Input } from "@/components/ui/input";
import { useI18n } from "@/lib/i18n";
import {
  createLiveSessionSchema,
  extractZodErrors,
} from "@/lib/validation/learning-schemas";

export interface LiveSessionFormValues {
  title: string;
  title_ar?: string;
}

export interface LiveSessionFormProps {
  initialValues?: Partial<LiveSessionFormValues>;
  isSubmitting?: boolean;
  submitLabel?: string;
  onSubmit: (values: LiveSessionFormValues) => void;
  onCancel: () => void;
}

export function LiveSessionForm({
  initialValues,
  isSubmitting = false,
  submitLabel,
  onSubmit,
  onCancel,
}: LiveSessionFormProps) {
  const { t } = useI18n();
  const [title, setTitle] = useState(initialValues?.title ?? "");
  const [titleAr, setTitleAr] = useState(initialValues?.title_ar ?? "");
  const [errors, setErrors] = useState<Record<string, string>>({});

  function handleSubmit() {
    const parsed = createLiveSessionSchema.safeParse({
      title,
      title_ar: titleAr || undefined,
    });
    if (!parsed.success) {
      setErrors(extractZodErrors(parsed.error, t("validation_required")));
      return;
    }
    setErrors({});
    onSubmit({
      title: parsed.data.title,
      title_ar: parsed.data.title_ar || undefined,
    });
  }

  return (
    <>
      <DrawerScrollView>
        <View className="gap-three px-five py-four">
          <Input
            label={t("live_session_title_label")}
            value={title}
            onChangeText={(val) => {
              setTitle(val);
              if (errors.title) setErrors({});
            }}
            error={errors.title}
          />
          <Input
            label={t("live_session_title_ar_label")}
            value={titleAr}
            onChangeText={setTitleAr}
          />
        </View>
      </DrawerScrollView>
      <DrawerFooter>
        <View className="flex-row justify-end gap-two">
          <Button size="sm" variant="outline" onPress={onCancel}>
            {t("common_cancel")}
          </Button>
          <Button size="sm" loading={isSubmitting} onPress={handleSubmit}>
            {submitLabel ?? t("common_save")}
          </Button>
        </View>
      </DrawerFooter>
    </>
  );
}
