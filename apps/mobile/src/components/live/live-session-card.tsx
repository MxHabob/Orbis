import { Pencil, Trash } from "@orbis/icons/native";
import React from "react";
import { View } from "react-native";
import { Divider } from "@/components/layout/divider";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import type { MobileLiveSession } from "@/lib/api/live";
import { useI18n } from "@/lib/i18n";

export interface LiveSessionCardProps {
  session: MobileLiveSession;
  canManage: boolean;
  isBusy?: boolean;
  onJoin: (session: MobileLiveSession) => void;
  onEdit: (session: MobileLiveSession) => void;
  onDelete: (session: MobileLiveSession) => void;
  onStart: (sessionId: string) => void;
  onEnd: (sessionId: string) => void;
  onCancel: (sessionId: string) => void;
}

export function LiveSessionCard({
  session,
  canManage,
  isBusy = false,
  onJoin,
  onEdit,
  onDelete,
  onStart,
  onEnd,
  onCancel,
}: LiveSessionCardProps) {
  const { t, isArabic, formatDate } = useI18n();
  const theme = useTheme();

  const title = isArabic && session.title_ar ? session.title_ar : session.title;
  const isJoinable =
    session.status !== "ended" && session.status !== "cancelled";
  const showFooter = canManage || isJoinable;

  function statusLabel(status: string): string {
    switch (status) {
      case "scheduled":
        return t("live_status_scheduled");
      case "live":
        return t("live_status_live");
      case "ended":
        return t("live_status_ended");
      case "cancelled":
        return t("live_status_cancelled");
      default:
        return status;
    }
  }

  function statusBadgeVariant(
    status: string,
  ): "success" | "secondary" | "outline" {
    if (status === "live") return "success";
    if (status === "scheduled") return "secondary";
    return "outline";
  }

  function providerLabel(provider: string): string {
    switch (provider) {
      case "livekit":
        return t("live_provider_livekit");
      case "external_zoom":
        return t("live_provider_zoom");
      case "external_meet":
        return t("live_provider_meet");
      case "external_jitsi":
        return t("live_provider_jitsi");
      default:
        return t("live_provider_url");
    }
  }

  return (
    <Card padding="none" className="overflow-hidden">
      {/* Header */}
      <View className="flex-row items-center justify-between gap-2 px-four pt-three pb-two">
        <Text
          numberOfLines={2}
          className="flex-1 text-sm font-bold leading-snug text-foreground"
        >
          {title}
        </Text>
        <Badge size="sm" variant={statusBadgeVariant(session.status)}>
          {statusLabel(session.status)}
        </Badge>
      </View>

      {/* Metadata */}
      <View className="flex-row flex-wrap items-center gap-2 px-four pb-three">
        <Badge size="sm" variant="secondary">
          {providerLabel(session.provider)}
        </Badge>
        {session.scheduled_start_at ? (
          <Text className="text-xs text-muted-foreground">
            {formatDate(session.scheduled_start_at)}
          </Text>
        ) : null}
      </View>

      {/* Actions Footer */}
      {showFooter ? (
        <>
          <Divider />
          <View className="flex-row flex-wrap items-center justify-between gap-2 px-four py-2.5">
            {canManage ? (
              <Button
                variant="destructive"
                size="icon-xs"
                disabled={isBusy}
                accessibilityLabel={t("common_delete")}
                icon={<Trash size={13} color={theme.destructiveForeground} />}
                onPress={() => onDelete(session)}
              />
            ) : (
              <View />
            )}

            <View className="flex-row flex-wrap items-center gap-1.5">
              {canManage ? (
                <Button
                  variant="outline"
                  size="icon-xs"
                  disabled={isBusy}
                  accessibilityLabel={t("live_edit_session")}
                  icon={<Pencil size={13} color={theme.foreground} />}
                  onPress={() => onEdit(session)}
                />
              ) : null}

              {canManage && session.status === "scheduled" ? (
                <>
                  <Button
                    variant="outline"
                    size="xs"
                    disabled={isBusy}
                    onPress={() => onCancel(session.id)}
                  >
                    {t("common_cancel")}
                  </Button>
                  <Button
                    variant="outline"
                    size="xs"
                    disabled={isBusy}
                    onPress={() => onStart(session.id)}
                  >
                    {t("live_start")}
                  </Button>
                </>
              ) : null}

              {canManage && session.status === "live" ? (
                <Button
                  variant="destructive"
                  size="xs"
                  disabled={isBusy}
                  onPress={() => onEnd(session.id)}
                >
                  {t("live_end")}
                </Button>
              ) : null}

              {isJoinable ? (
                <Button
                  size="xs"
                  disabled={isBusy}
                  onPress={() => onJoin(session)}
                >
                  {t("live_join")}
                </Button>
              ) : null}
            </View>
          </View>
        </>
      ) : null}
    </Card>
  );
}
