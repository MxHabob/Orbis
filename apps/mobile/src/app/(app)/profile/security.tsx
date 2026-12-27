/**
 * @module @orbis/mobile/app/(app)/profile/security
 *
 * Device sessions and account protection in the shared settings-panel style.
 */

import React, { useState } from "react";
import { Pressable, View } from "react-native";
import { useRouter } from "expo-router";

import { Header } from "@/components/header";
import { ScreenScrollView } from "@/components/layout/screen-scroll-view";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Skeleton } from "@/components/ui/skeleton";
import {
  SettingsPanelDivider,
  SettingsPanelTitle,
} from "@/components/ui/settings-panel";
import { useToast } from "@/components/ui/toast";
import type { ActiveSessionDto } from "@/lib/api/types";
import {
  useActiveSessionsQuery,
  useRevokeSessionMutation,
} from "@/hooks/use-api-queries";
import { useAuth } from "@/lib/api";
import { useI18n } from "@/lib/i18n";
import { Text } from "@/components/ui/text";

export default function SecurityScreen() {
  const router = useRouter();
  const { user } = useAuth();
  const { t, formatDate } = useI18n();
  const toast = useToast();
  const sessionsQuery = useActiveSessionsQuery(user?.id);
  const revokeMutation = useRevokeSessionMutation();
  const [revokingId, setRevokingId] = useState<string>();
  const [sessionPendingRevocation, setSessionPendingRevocation] = useState<
    string | null
  >(null);
  const sessions = sessionsQuery.data ?? [];

  const revokeSession = async (sessionId: string) => {
    setRevokingId(sessionId);
    try {
      await revokeMutation.mutateAsync(sessionId);
      toast.success(t("security_device_revoked"));
    } catch (error) {
      console.error("[Orbis Mobile Security] Failed to revoke session.", error);
      toast.error(t("security_device_revoke_error"));
    } finally {
      setRevokingId(undefined);
      setSessionPendingRevocation(null);
    }
  };

  const confirmRevoke = (sessionId: string) => {
    setSessionPendingRevocation(sessionId);
  };

  return (
    <View className="flex-1 bg-background">
      <Header
        title={t("profile_menu_security")}
        showBack
        onBack={() => router.back()}
      />
      <ScreenScrollView
        edges={["bottom", "left", "right"]}
        contentContainerStyle={{
          paddingTop: 8,
        }}
        scrollViewProps={{
          contentContainerClassName: "gap-six px-four pb-eight",
        }}
        refreshing={sessionsQuery.isRefetching}
        onRefresh={() => void sessionsQuery.refetch()}
      >
        <Card variant="default" padding="none">
          <SettingsPanelTitle title={t("security_account_status")} />
          <SecurityRow
            label={t("security_description")}
            value={
              user?.is_active
                ? t("security_protected_active")
                : t("profile_account_inactive")
            }
          />
        </Card>

        <Card variant="default" padding="none">
          <SettingsPanelTitle
            title={t("security_devices_title")}
            trailing={
              sessions.length > 0
                ? `${sessions.length} ${t("security_active_sessions")}`
                : undefined
            }
          />
          {sessionsQuery.isPending ? (
            <View className="gap-three px-four py-three">
              <Skeleton className="h-9 w-full rounded-sm" />
              <SettingsPanelDivider />
              <Skeleton className="h-9 w-full rounded-sm" />
            </View>
          ) : sessionsQuery.isError && sessions.length === 0 ? (
            <View className="min-h-16 flex-row items-center justify-between gap-four px-four py-three">
              <Text className="flex-1 text-start text-xs text-muted-foreground">
                {t("security_devices_error")}
              </Text>
              <Pressable
                accessibilityRole="button"
                onPress={() => void sessionsQuery.refetch()}
                className="min-h-11 justify-center rounded-sm border border-border px-three active:bg-secondary/50"
              >
                <Text className="text-xs font-medium text-foreground">
                  {t("common_retry")}
                </Text>
              </Pressable>
            </View>
          ) : sessions.length === 0 ? (
            <View className="min-h-16 justify-center px-four py-three">
              <Text className="text-end text-xs text-muted-foreground">
                {t("security_no_devices")}
              </Text>
            </View>
          ) : (
            sessions.map((session: ActiveSessionDto, index: number) => {
              const isRevoking = revokingId === session.id;
              const sessionDescription = [
                session.device_os || session.device_browser || session.platform,
                t("security_last_active"),
                formatDate(session.last_active_at ?? session.created_at),
                session.is_current ? t("security_current_device") : undefined,
              ]
                .filter(Boolean)
                .join(" · ");

              return (
                <React.Fragment key={session.id}>
                  {index > 0 ? <SettingsPanelDivider /> : null}
                  <View className="min-h-16 flex-row items-center justify-between gap-four px-four py-three">
                    <View className="min-w-0 flex-1 items-start gap-half">
                      <Text
                        numberOfLines={1}
                        className="text-start text-sm font-medium text-foreground"
                      >
                        {session.device_name || session.platform}
                      </Text>
                      <Text
                        numberOfLines={2}
                        className="text-start text-xs leading-4 text-muted-foreground"
                      >
                        {sessionDescription}
                      </Text>
                    </View>
                    {!session.is_current && (
                      <Pressable
                        accessibilityRole="button"
                        accessibilityLabel={`${t("security_revoke_device")}: ${session.device_name || session.platform}`}
                        disabled={isRevoking}
                        onPress={() => confirmRevoke(session.id)}
                        className={`min-h-11 justify-center rounded-sm border border-destructive px-three ${
                          isRevoking ? "opacity-50" : "active:bg-destructive/10"
                        }`}
                      >
                        <Text className="text-xs font-medium text-destructive">
                          {isRevoking
                            ? t("common_loading")
                            : t("security_revoke_device")}
                        </Text>
                      </Pressable>
                    )}
                  </View>
                </React.Fragment>
              );
            })
          )}
        </Card>
      </ScreenScrollView>
      <Dialog
        visible={sessionPendingRevocation !== null}
        onClose={() => setSessionPendingRevocation(null)}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("security_revoke_device")}</DialogTitle>
            <DialogDescription>
              {t("security_revoke_confirm")}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button
              title={t("common_cancel")}
              variant="outline"
              onPress={() => setSessionPendingRevocation(null)}
            />
            <Button
              title={t("security_revoke_device")}
              variant="destructive"
              loading={
                sessionPendingRevocation !== null &&
                revokingId === sessionPendingRevocation
              }
              onPress={() => {
                const sessionId = sessionPendingRevocation;
                if (sessionId) void revokeSession(sessionId);
              }}
            />
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </View>
  );
}

function SecurityRow({ label, value }: { label: string; value: string }) {
  return (
    <View className="min-h-16 flex-row items-center justify-between gap-four px-four py-three">
      <Text className="min-w-0 flex-1 text-start text-xs text-muted-foreground">
        {label}
      </Text>
      <Text className="min-w-0 flex-1 text-sm text-foreground">{value}</Text>
    </View>
  );
}
