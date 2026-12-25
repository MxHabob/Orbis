import React, { useMemo, useState } from "react";
import { View } from "react-native";
import { Button } from "@/components/ui/button";
import { DrawerFooter, DrawerScrollView } from "@/components/ui/drawer";
import { Input } from "@/components/ui/input";
import { Select, type SelectOption } from "@/components/ui/select";
import { useLiveSectionSubjectsQuery } from "@/hooks/use-api-queries";
import type {
  MobileLiveProvider,
  MobileStudentMediaMode,
} from "@/lib/api/live";
import { useI18n } from "@/lib/i18n";
import {
  createLiveSessionSchema,
  extractZodErrors,
} from "@/lib/validation/learning-schemas";

export interface LiveSessionFormValues {
  title: string;
  title_ar?: string;
  provider?: MobileLiveProvider;
  external_join_url?: string | null;
  section_subject_id?: string | null;
  settings_json?: string | null;
  student_media_mode?: MobileStudentMediaMode;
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
  const { t, isArabic } = useI18n();
  const [title, setTitle] = useState(initialValues?.title ?? "");
  const [titleAr, setTitleAr] = useState(initialValues?.title_ar ?? "");
  const [provider, setProvider] = useState<MobileLiveProvider>(
    initialValues?.provider ?? "livekit",
  );
  const [externalJoinUrl, setExternalJoinUrl] = useState(
    initialValues?.external_join_url ?? "",
  );
  const [sectionSubjectId, setSectionSubjectId] = useState(
    initialValues?.section_subject_id ?? "",
  );
  const [studentMediaMode, setStudentMediaMode] =
    useState<MobileStudentMediaMode>(
      initialValues?.student_media_mode ?? "listen_only",
    );
  const [errors, setErrors] = useState<Record<string, string>>({});

  const sectionSubjectsQuery = useLiveSectionSubjectsQuery(isArabic);

  const providerOptions: SelectOption<MobileLiveProvider>[] = useMemo(
    () => [
      { value: "livekit", label: t("live_provider_livekit") },
      { value: "external_zoom", label: t("live_provider_zoom") },
      { value: "external_meet", label: t("live_provider_meet") },
      { value: "external_jitsi", label: t("live_provider_jitsi") },
      { value: "external_url", label: t("live_provider_url") },
    ],
    [t],
  );

  const sectionSubjectOptions: SelectOption<string>[] = useMemo(
    () => [
      { value: "", label: t("live_section_subject_all") },
      ...(sectionSubjectsQuery.data ?? []),
    ],
    [sectionSubjectsQuery.data, t],
  );

  const studentMediaOptions: SelectOption<MobileStudentMediaMode>[] = useMemo(
    () => [
      { value: "listen_only", label: t("live_student_media_listen_only") },
      { value: "audio_only", label: t("live_student_media_audio_only") },
      { value: "audio_video", label: t("live_student_media_audio_video") },
    ],
    [t],
  );

  function handleSubmit() {
    const parsed = createLiveSessionSchema.safeParse({
      title,
      title_ar: titleAr || undefined,
      provider,
      external_join_url:
        provider === "livekit" ? undefined : externalJoinUrl || undefined,
      section_subject_id: sectionSubjectId || undefined,
      student_media_mode: studentMediaMode,
    });
    if (!parsed.success) {
      setErrors(extractZodErrors(parsed.error, t("validation_required")));
      return;
    }
    setErrors({});
    onSubmit({
      title: parsed.data.title,
      title_ar: parsed.data.title_ar || undefined,
      provider: parsed.data.provider,
      external_join_url:
        parsed.data.provider === "livekit"
          ? null
          : parsed.data.external_join_url || null,
      section_subject_id: parsed.data.section_subject_id || null,
      settings_json: JSON.stringify({
        student_media_mode: parsed.data.student_media_mode,
      }),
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
          <Select
            label={t("live_provider_label")}
            value={provider}
            options={providerOptions}
            onValueChange={(val) => setProvider(val)}
          />
          {provider !== "livekit" && (
            <Input
              label={t("live_provider_url")}
              placeholder={t("live_external_url_placeholder")}
              value={externalJoinUrl}
              onChangeText={(val) => {
                setExternalJoinUrl(val);
                if (errors.external_join_url) setErrors({});
              }}
              error={errors.external_join_url}
              autoCapitalize="none"
              keyboardType="url"
            />
          )}
          <Select
            label={t("live_section_subject_label")}
            value={sectionSubjectId}
            options={sectionSubjectOptions}
            onValueChange={(val) => setSectionSubjectId(val)}
          />
          {provider === "livekit" && (
            <Select
              label={t("live_student_media_label")}
              value={studentMediaMode}
              options={studentMediaOptions}
              onValueChange={(val) => setStudentMediaMode(val)}
            />
          )}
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
