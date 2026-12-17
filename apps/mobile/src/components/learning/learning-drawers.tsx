import React from "react";
import { View } from "react-native";
import { Button } from "@/components/ui/button";
import {
  Drawer,
  DrawerContent,
  DrawerFooter,
  DrawerHeader,
  DrawerScrollView,
  DrawerTitle,
} from "@/components/ui/drawer";
import { Text } from "@/components/ui/text";
import {
  AssignmentSubmissionForm,
  DiscussionReplyForm,
  DiscussionThreadForm,
  type DiscussionThreadFormValues,
} from "@/components/learning/learning-forms";
import type { MobileDiscussionThread, MobileLesson } from "@/lib/api/learning";
import { useI18n } from "@/lib/i18n";

function extractLessonText(contentJson?: string | null): string | null {
  if (!contentJson) return null;
  try {
    const parsed = JSON.parse(contentJson) as Record<string, unknown>;
    if (typeof parsed.markdown === "string") return parsed.markdown;
    if (typeof parsed.text === "string") return parsed.text;
    if (typeof parsed.body === "string") return parsed.body;
  } catch {
    return contentJson;
  }
  return null;
}

export function LessonReaderDrawer({
  lesson,
  isCompleted,
  isSubmitting,
  onClose,
  onComplete,
}: {
  lesson: MobileLesson | null;
  isCompleted: boolean;
  isSubmitting?: boolean;
  onClose: () => void;
  onComplete: (lessonId: string) => void;
}) {
  const { t, isArabic } = useI18n();
  const title = lesson
    ? isArabic && lesson.title_ar
      ? lesson.title_ar
      : lesson.title
    : "";
  const content = extractLessonText(lesson?.content_json);

  return (
    <Drawer visible={Boolean(lesson)} onClose={onClose}>
      <DrawerContent>
        <DrawerHeader>
          <DrawerTitle>{title}</DrawerTitle>
        </DrawerHeader>
        <DrawerScrollView>
          <View className="px-five py-four">
            <Text className="text-sm leading-6 text-foreground">
              {content || title}
            </Text>
          </View>
        </DrawerScrollView>
        <DrawerFooter>
          <View className="flex-row justify-end gap-two">
            <Button size="sm" variant="outline" onPress={onClose}>
              {t("common_cancel")}
            </Button>
            {lesson && !isCompleted ? (
              <Button
                size="sm"
                loading={isSubmitting}
                onPress={() => onComplete(lesson.id)}
              >
                {t("learning_mark_complete")}
              </Button>
            ) : null}
          </View>
        </DrawerFooter>
      </DrawerContent>
    </Drawer>
  );
}

export function AssignmentSubmissionDrawer({
  visible,
  isSubmitting,
  onClose,
  onSubmit,
}: {
  visible: boolean;
  isSubmitting?: boolean;
  onClose: () => void;
  onSubmit: (textBody: string) => void;
}) {
  const { t } = useI18n();
  return (
    <Drawer visible={visible} onClose={onClose}>
      <DrawerContent>
        <DrawerHeader>
          <DrawerTitle>{t("learning_submit")}</DrawerTitle>
        </DrawerHeader>
        <AssignmentSubmissionForm
          isSubmitting={isSubmitting}
          onSubmit={onSubmit}
          onCancel={onClose}
        />
      </DrawerContent>
    </Drawer>
  );
}

export function DiscussionReplyDrawer({
  thread,
  isSubmitting,
  onClose,
  onSubmit,
}: {
  thread: MobileDiscussionThread | null;
  isSubmitting?: boolean;
  onClose: () => void;
  onSubmit: (body: string) => void;
}) {
  return (
    <Drawer visible={Boolean(thread)} onClose={onClose}>
      <DrawerContent>
        <DrawerHeader>
          <DrawerTitle>{thread?.title ?? ""}</DrawerTitle>
        </DrawerHeader>
        <DiscussionReplyForm
          key={thread?.id ?? "none"}
          threadBody={thread?.body}
          isSubmitting={isSubmitting}
          onSubmit={onSubmit}
          onCancel={onClose}
        />
      </DrawerContent>
    </Drawer>
  );
}

export function DiscussionThreadDrawer({
  visible,
  thread,
  isSubmitting,
  onClose,
  onSubmit,
}: {
  visible: boolean;
  thread?: MobileDiscussionThread | null;
  isSubmitting?: boolean;
  onClose: () => void;
  onSubmit: (values: DiscussionThreadFormValues) => void;
}) {
  const { t } = useI18n();
  return (
    <Drawer visible={visible} onClose={onClose}>
      <DrawerContent>
        <DrawerHeader>
          <DrawerTitle>{t("learning_new_discussion")}</DrawerTitle>
        </DrawerHeader>
        <DiscussionThreadForm
          key={thread?.id ?? "new"}
          initialValues={
            thread
              ? { title: thread.title, body: thread.body ?? "" }
              : undefined
          }
          isSubmitting={isSubmitting}
          onSubmit={onSubmit}
          onCancel={onClose}
        />
      </DrawerContent>
    </Drawer>
  );
}
