import { Camera, Plus } from "@orbis/icons/native";
import { useRouter } from "expo-router";
import React, { useMemo, useState } from "react";
import { View, useWindowDimensions } from "react-native";
import { Header } from "@/components/header";
import { ScreenScrollView } from "@/components/layout/screen-scroll-view";
import { LiveDeleteDialog } from "@/components/live/live-delete-dialog";
import { LiveSessionCard } from "@/components/live/live-session-card";
import { LiveSessionDrawer } from "@/components/live/live-session-drawer";
import type { LiveSessionFormValues } from "@/components/live/live-session-form";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { SearchInput } from "@/components/ui/search-input";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { useEntitlements } from "@/hooks/use-entitlements";
import {
  useCancelLiveSessionMutation,
  useCreateLiveSessionMutation,
  useDeleteLiveSessionMutation,
  useEndLiveSessionMutation,
  useLiveSessionsListQuery,
  useStartLiveSessionMutation,
  useUpdateLiveSessionMutation,
} from "@/hooks/use-learning-queries";
import { useTheme } from "@/hooks/use-theme";
import type { MobileLiveSession } from "@/lib/api/live";
import { useI18n } from "@/lib/i18n";
import { useEffectiveContext } from "@/providers/effective-context";

export default function LiveSessionsScreen() {
  const router = useRouter();
  const theme = useTheme();
  const toast = useToast();
  const { width } = useWindowDimensions();
  const { t, isArabic } = useI18n();
  const { isModuleEnabled, isLoading: entitlementsLoading } = useEntitlements();
  const { hasAnyPermission } = useEffectiveContext();

  const liveEnabled = isModuleEnabled("live");
  const canManageSessions =
    liveEnabled &&
    hasAnyPermission(["live:session:manage", "live:session:host"]);

  const isWidePhone = width >= 480;
  const isTablet = width >= 768;
  const isLargeTablet = width >= 1024;

  const sessionsQuery = useLiveSessionsListQuery(liveEnabled);
  const createSessionMutation = useCreateLiveSessionMutation();
  const updateSessionMutation = useUpdateLiveSessionMutation();
  const startSessionMutation = useStartLiveSessionMutation();
  const endSessionMutation = useEndLiveSessionMutation();
  const cancelSessionMutation = useCancelLiveSessionMutation();
  const deleteSessionMutation = useDeleteLiveSessionMutation();

  const [searchQuery, setSearchQuery] = useState("");
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [editingSession, setEditingSession] =
    useState<MobileLiveSession | null>(null);
  const [deletingSession, setDeletingSession] =
    useState<MobileLiveSession | null>(null);

  const isMutatingLifecycle =
    startSessionMutation.isPending ||
    endSessionMutation.isPending ||
    cancelSessionMutation.isPending ||
    deleteSessionMutation.isPending;

  const filteredSessions = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return sessionsQuery.data ?? [];
    return (sessionsQuery.data ?? []).filter((s) => {
      const title = s.title.toLowerCase();
      const titleAr = (s.title_ar ?? "").toLowerCase();
      return title.includes(q) || titleAr.includes(q);
    });
  }, [sessionsQuery.data, searchQuery]);

  function openSession(session: MobileLiveSession) {
    const title =
      isArabic && session.title_ar ? session.title_ar : session.title;
    router.push({
      pathname: "/(app)/live/[sessionId]",
      params: { sessionId: session.id, title },
    } as never);
  }

  function handleSubmitSession(values: LiveSessionFormValues) {
    if (editingSession) {
      updateSessionMutation.mutate(
        { sessionId: editingSession.id, ...values },
        {
          onSuccess: () => {
            setDrawerOpen(false);
            setEditingSession(null);
            toast.success(t("learning_saved"));
          },
          onError: () => toast.error(t("common_error")),
        },
      );
      return;
    }

    createSessionMutation.mutate(values, {
      onSuccess: (created) => {
        setDrawerOpen(false);
        toast.success(t("live_session_created"));
        if (created?.id) {
          openSession(created);
        }
      },
      onError: () => toast.error(t("common_error")),
    });
  }

  const cardWidthStyle = isLargeTablet
    ? { width: "31.8%" as const }
    : isTablet
      ? { width: "48.8%" as const }
      : undefined;

  return (
    <View className="flex-1 bg-background">
      <Header title={t("live_title")} showBack onBack={() => router.back()} />

      <ScreenScrollView
        edges={["bottom", "left", "right"]}
        onRefresh={() => sessionsQuery.refetch()}
        refreshing={sessionsQuery.isRefetching}
        contentContainerStyle={{
          width: "100%",
          maxWidth: 1080,
          alignSelf: "center",
          paddingHorizontal: isTablet ? 24 : 16,
          paddingTop: 12,
          paddingBottom: 100,
          gap: 14,
        }}
      >
        {/* Responsive Toolbar: Search + Create Action */}
        {liveEnabled ? (
          <View
            className={
              isWidePhone
                ? "flex-row items-center justify-between gap-3"
                : "flex-col gap-2.5"
            }
          >
            <View className={isWidePhone ? "flex-1" : "w-full"}>
              <SearchInput
                value={searchQuery}
                onChangeText={setSearchQuery}
                placeholder={t("common_search")}
              />
            </View>
            {canManageSessions ? (
              <Button
                size="sm"
                fullWidth={!isWidePhone}
                icon={<Plus size={15} color={theme.primaryForeground} />}
                onPress={() => {
                  setEditingSession(null);
                  setDrawerOpen(true);
                }}
              >
                {t("live_create_session")}
              </Button>
            ) : null}
          </View>
        ) : null}

        {entitlementsLoading || sessionsQuery.isLoading ? (
          <View
            className={isTablet ? "flex-row flex-wrap gap-4" : "flex-col gap-3"}
          >
            {[0, 1, 2].map((idx) => (
              <View key={idx} style={cardWidthStyle}>
                <Skeleton width="100%" height={120} borderRadius={8} />
              </View>
            ))}
          </View>
        ) : !liveEnabled ? (
          <EmptyState
            icon={<Camera size={28} color={theme.mutedForeground} />}
            title={t("live_disabled_title")}
            description={t("live_disabled_desc")}
          />
        ) : filteredSessions.length === 0 ? (
          <EmptyState
            icon={<Camera size={28} color={theme.mutedForeground} />}
            title={t("live_empty_title")}
            description={t("live_empty_desc")}
            actionTitle={
              canManageSessions ? t("live_create_session") : undefined
            }
            onAction={
              canManageSessions
                ? () => {
                    setEditingSession(null);
                    setDrawerOpen(true);
                  }
                : undefined
            }
          />
        ) : (
          <View
            className={isTablet ? "flex-row flex-wrap gap-4" : "flex-col gap-3"}
          >
            {filteredSessions.map((session) => (
              <View key={session.id} style={cardWidthStyle}>
                <LiveSessionCard
                  session={session}
                  canManage={canManageSessions}
                  isBusy={isMutatingLifecycle}
                  onJoin={openSession}
                  onEdit={(item) => {
                    setEditingSession(item);
                    setDrawerOpen(true);
                  }}
                  onDelete={(item) => setDeletingSession(item)}
                  onStart={(id) =>
                    startSessionMutation.mutate(id, {
                      onError: () => toast.error(t("common_error")),
                    })
                  }
                  onEnd={(id) =>
                    endSessionMutation.mutate(id, {
                      onError: () => toast.error(t("common_error")),
                    })
                  }
                  onCancel={(id) =>
                    cancelSessionMutation.mutate(id, {
                      onError: () => toast.error(t("common_error")),
                    })
                  }
                />
              </View>
            ))}
          </View>
        )}
      </ScreenScrollView>

      <LiveSessionDrawer
        visible={drawerOpen}
        session={editingSession}
        isSubmitting={
          createSessionMutation.isPending || updateSessionMutation.isPending
        }
        onClose={() => {
          setDrawerOpen(false);
          setEditingSession(null);
        }}
        onSubmit={handleSubmitSession}
      />

      <LiveDeleteDialog
        session={deletingSession}
        isDeleting={deleteSessionMutation.isPending}
        onClose={() => setDeletingSession(null)}
        onConfirm={(id) =>
          deleteSessionMutation.mutate(id, {
            onSuccess: () => setDeletingSession(null),
            onError: () => toast.error(t("common_error")),
          })
        }
      />
    </View>
  );
}
