import React from "react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import type { MobileLiveSession } from "@/lib/api/live";
import { useI18n } from "@/lib/i18n";

export interface LiveDeleteDialogProps {
  session: MobileLiveSession | null;
  isDeleting?: boolean;
  onClose: () => void;
  onConfirm: (sessionId: string) => void;
}

export function LiveDeleteDialog({
  session,
  isDeleting = false,
  onClose,
  onConfirm,
}: LiveDeleteDialogProps) {
  const { t, isArabic } = useI18n();
  const title = session
    ? isArabic && session.title_ar
      ? session.title_ar
      : session.title
    : "";

  return (
    <Dialog visible={Boolean(session)} onClose={onClose}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("common_delete")}</DialogTitle>
          <DialogDescription>{title}</DialogDescription>
        </DialogHeader>

        <DialogFooter>
          <Button
            size="sm"
            variant="outline"
            disabled={isDeleting}
            onPress={onClose}
          >
            {t("common_cancel")}
          </Button>
          <Button
            size="sm"
            variant="destructive"
            loading={isDeleting}
            onPress={() => {
              if (session) onConfirm(session.id);
            }}
          >
            {t("common_delete")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
