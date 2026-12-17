import React from "react";
import {
  Drawer,
  DrawerContent,
  DrawerHeader,
  DrawerTitle,
} from "@/components/ui/drawer";
import {
  LiveSessionForm,
  type LiveSessionFormValues,
} from "@/components/live/live-session-form";
import type { MobileLiveSession } from "@/lib/api/live";
import { useI18n } from "@/lib/i18n";

export interface LiveSessionDrawerProps {
  visible: boolean;
  session?: MobileLiveSession | null;
  isSubmitting?: boolean;
  onClose: () => void;
  onSubmit: (values: LiveSessionFormValues) => void;
}

export function LiveSessionDrawer({
  visible,
  session,
  isSubmitting = false,
  onClose,
  onSubmit,
}: LiveSessionDrawerProps) {
  const { t } = useI18n();
  const isEdit = Boolean(session);

  return (
    <Drawer visible={visible} onClose={onClose}>
      <DrawerContent>
        <DrawerHeader>
          <DrawerTitle>
            {isEdit ? t("live_edit_session") : t("live_create_session")}
          </DrawerTitle>
        </DrawerHeader>
        <LiveSessionForm
          key={session?.id ?? "new"}
          initialValues={
            session
              ? {
                  title: session.title,
                  title_ar: session.title_ar ?? undefined,
                }
              : undefined
          }
          isSubmitting={isSubmitting}
          submitLabel={isEdit ? t("common_save") : t("learning_create")}
          onSubmit={onSubmit}
          onCancel={onClose}
        />
      </DrawerContent>
    </Drawer>
  );
}
