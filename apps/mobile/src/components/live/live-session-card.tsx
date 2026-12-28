import {
  EllipsisHorizontal,
  Pencil,
  Play,
  Trash,
  XMark,
} from "@orbis/icons/native";
import React, { memo } from "react";
import { Pressable, View } from "react-native";
import { Divider } from "@/components/layout/divider";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/drop-down-menu";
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

export const LiveSessionCard = memo(function LiveSessionCard({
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
  const isLive = session.status === "live";
  const isScheduled = session.status === "scheduled";
  const isJoinable = isLive || isScheduled;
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

  function externalProviderLabel(provider: string): string | null {
    switch (provider) {
      case "livekit":
        return null;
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

  const externalProvider = externalProviderLabel(session.provider);
  const subtitleParts = [
    session.scheduled_start_at ? formatDate(session.scheduled_start_at) : null,
    externalProvider,
  ].filter(Boolean);

  return (
    <Card padding="none" className="overflow-hidden">
      <View className="gap-1.5 px-four pb-three pt-three">
        <View className="flex-row items-start justify-between gap-2">
          <View className="min-w-0 flex-1 flex-row items-center gap-2">
            {isLive ? (
              <View
                className="h-2 w-2 shrink-0 rounded-full"
                style={{ backgroundColor: theme.success }}
              />
            ) : null}
            <Text
              numberOfLines={2}
              className="flex-1 text-[15px] font-bold leading-snug text-foreground"
            >
              {title}
            </Text>
          </View>
          <Badge size="sm" variant={statusBadgeVariant(session.status)}>
            {statusLabel(session.status)}
          </Badge>
        </View>

        {subtitleParts.length > 0 ? (
          <Text numberOfLines={1} className="text-xs text-muted-foreground">
            {subtitleParts.join(" · ")}
          </Text>
        ) : null}
      </View>

      {showFooter ? (
        <>
          <Divider />
          <View className="flex-row items-center justify-between gap-2 px-four py-2.5">
            <View className="flex-1 flex-row items-center gap-2">
              {isJoinable ? (
                <Button
                  size="sm"
                  variant={isLive ? "primary" : "secondary"}
                  disabled={isBusy}
                  onPress={() => onJoin(session)}
                >
                  {t("live_join")}
                </Button>
              ) : null}
              {canManage && isScheduled ? (
                <Button
                  size="sm"
                  variant="outline"
                  disabled={isBusy}
                  onPress={() => onStart(session.id)}
                >
                  {t("live_start")}
                </Button>
              ) : null}
            </View>

            {canManage ? (
              <DropdownMenu>
                <DropdownMenuTrigger>
                  <Pressable
                    accessibilityRole="button"
                    accessibilityLabel={t("live_edit_session")}
                    disabled={isBusy}
                    hitSlop={6}
                    className="h-10 w-10 items-center justify-center rounded-full border border-border bg-card active:opacity-75"
                  >
                    <EllipsisHorizontal size={18} color={theme.foreground} />
                  </Pressable>
                </DropdownMenuTrigger>
                <DropdownMenuContent menuWidth={190}>
                  {isScheduled ? (
                    <DropdownMenuItem
                      icon={<Play size={16} color={theme.foreground} />}
                      onSelect={() => onStart(session.id)}
                    >
                      {t("live_start")}
                    </DropdownMenuItem>
                  ) : null}
                  {isLive ? (
                    <DropdownMenuItem
                      icon={<XMark size={16} color={theme.destructive} />}
                      onSelect={() => onEnd(session.id)}
                    >
                      {t("live_end")}
                    </DropdownMenuItem>
                  ) : null}
                  {isScheduled ? (
                    <DropdownMenuItem onSelect={() => onCancel(session.id)}>
                      {t("common_cancel")}
                    </DropdownMenuItem>
                  ) : null}
                  <DropdownMenuItem
                    icon={<Pencil size={16} color={theme.foreground} />}
                    onSelect={() => onEdit(session)}
                  >
                    {t("live_edit_session")}
                  </DropdownMenuItem>
                  <DropdownMenuSeparator />
                  <DropdownMenuItem
                    icon={<Trash size={16} color={theme.destructive} />}
                    onSelect={() => onDelete(session)}
                  >
                    {t("common_delete")}
                  </DropdownMenuItem>
                </DropdownMenuContent>
              </DropdownMenu>
            ) : null}
          </View>
        </>
      ) : null}
    </Card>
  );
});
