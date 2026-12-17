import React, { useState } from "react";
import { View } from "react-native";
import { Button } from "@/components/ui/button";
import { DrawerFooter, DrawerScrollView } from "@/components/ui/drawer";
import { Input } from "@/components/ui/input";
import { Text } from "@/components/ui/text";
import { useI18n } from "@/lib/i18n";
import {
  createDiscussionSchema,
  extractZodErrors,
  replyDiscussionSchema,
  submitAssignmentSchema,
} from "@/lib/validation/learning-schemas";

export interface AssignmentSubmissionFormProps {
  initialText?: string;
  isSubmitting?: boolean;
  onSubmit: (textBody: string) => void;
  onCancel: () => void;
}

export function AssignmentSubmissionForm({
  initialText = "",
  isSubmitting = false,
  onSubmit,
  onCancel,
}: AssignmentSubmissionFormProps) {
  const { t } = useI18n();
  const [textBody, setTextBody] = useState(initialText);
  const [errors, setErrors] = useState<Record<string, string>>({});

  function handleSubmit() {
    const parsed = submitAssignmentSchema.safeParse({ textBody });
    if (!parsed.success) {
      setErrors(extractZodErrors(parsed.error, t("validation_required")));
      return;
    }
    setErrors({});
    onSubmit(parsed.data.textBody);
  }

  return (
    <>
      <DrawerScrollView>
        <View className="px-five py-four">
          <Input
            value={textBody}
            onChangeText={(val) => {
              setTextBody(val);
              if (errors.textBody) setErrors({});
            }}
            error={errors.textBody}
            placeholder={t("learning_submission_placeholder")}
            multiline
          />
        </View>
      </DrawerScrollView>
      <DrawerFooter>
        <View className="flex-row justify-end gap-two">
          <Button size="sm" variant="outline" onPress={onCancel}>
            {t("common_cancel")}
          </Button>
          <Button size="sm" loading={isSubmitting} onPress={handleSubmit}>
            {t("learning_submit")}
          </Button>
        </View>
      </DrawerFooter>
    </>
  );
}

export interface DiscussionThreadFormValues {
  title: string;
  body: string;
}

export interface DiscussionThreadFormProps {
  initialValues?: Partial<DiscussionThreadFormValues>;
  isSubmitting?: boolean;
  submitLabel?: string;
  onSubmit: (values: DiscussionThreadFormValues) => void;
  onCancel: () => void;
}

export function DiscussionThreadForm({
  initialValues,
  isSubmitting = false,
  submitLabel,
  onSubmit,
  onCancel,
}: DiscussionThreadFormProps) {
  const { t } = useI18n();
  const [title, setTitle] = useState(initialValues?.title ?? "");
  const [body, setBody] = useState(initialValues?.body ?? "");
  const [errors, setErrors] = useState<Record<string, string>>({});

  function handleSubmit() {
    const parsed = createDiscussionSchema.safeParse({ title, body });
    if (!parsed.success) {
      setErrors(extractZodErrors(parsed.error, t("validation_required")));
      return;
    }
    setErrors({});
    onSubmit(parsed.data);
  }

  return (
    <>
      <DrawerScrollView>
        <View className="gap-three px-five py-four">
          <Input
            value={title}
            onChangeText={(val) => {
              setTitle(val);
              if (errors.title) setErrors({});
            }}
            error={errors.title}
            placeholder={t("learning_discussion_title_placeholder")}
          />
          <Input
            value={body}
            onChangeText={(val) => {
              setBody(val);
              if (errors.body) setErrors({});
            }}
            error={errors.body}
            placeholder={t("learning_discussion_body_placeholder")}
            multiline
          />
        </View>
      </DrawerScrollView>
      <DrawerFooter>
        <View className="flex-row justify-end gap-two">
          <Button size="sm" variant="outline" onPress={onCancel}>
            {t("common_cancel")}
          </Button>
          <Button size="sm" loading={isSubmitting} onPress={handleSubmit}>
            {submitLabel ?? t("learning_create")}
          </Button>
        </View>
      </DrawerFooter>
    </>
  );
}

export interface DiscussionReplyFormProps {
  threadBody?: string;
  initialReply?: string;
  isSubmitting?: boolean;
  onSubmit: (body: string) => void;
  onCancel: () => void;
}

export function DiscussionReplyForm({
  threadBody,
  initialReply = "",
  isSubmitting = false,
  onSubmit,
  onCancel,
}: DiscussionReplyFormProps) {
  const { t } = useI18n();
  const [body, setBody] = useState(initialReply);
  const [errors, setErrors] = useState<Record<string, string>>({});

  function handleSubmit() {
    const parsed = replyDiscussionSchema.safeParse({ body });
    if (!parsed.success) {
      setErrors(extractZodErrors(parsed.error, t("validation_required")));
      return;
    }
    setErrors({});
    onSubmit(parsed.data.body);
  }

  return (
    <>
      <DrawerScrollView>
        <View className="gap-three px-five py-four">
          {threadBody ? (
            <Text className="text-sm leading-5 text-muted-foreground">
              {threadBody}
            </Text>
          ) : null}
          <Input
            value={body}
            onChangeText={(val) => {
              setBody(val);
              if (errors.body) setErrors({});
            }}
            error={errors.body}
            placeholder={t("learning_reply_placeholder")}
            multiline
          />
        </View>
      </DrawerScrollView>
      <DrawerFooter>
        <View className="flex-row justify-end gap-two">
          <Button size="sm" variant="outline" onPress={onCancel}>
            {t("common_cancel")}
          </Button>
          <Button size="sm" loading={isSubmitting} onPress={handleSubmit}>
            {t("learning_reply")}
          </Button>
        </View>
      </DrawerFooter>
    </>
  );
}
