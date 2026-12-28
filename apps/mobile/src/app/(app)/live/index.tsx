import { Camera, Plus } from "@orbis/icons/native";
import { useRouter } from "expo-router";
import React, { useCallback, useMemo, useState } from "react";
import {
  FlatList,
  RefreshControl,
  View,
  useWindowDimensions,
} from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { Divider } from "@/components/layout/divider";
import { Header } from "@/components/header";
import { LiveDeleteDialog } from "@/components/live/live-delete-dialog";
import { LiveSessionCard } from "@/components/live/live-session-card";
import { LiveSessionDrawer } from "@/components/live/live-session-drawer";
import type { LiveSessionFormValues } from "@/components/live/live-session-form";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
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

const STATUS_PRIORITY: Record<string, number> = {
  live: 0,
  scheduled: 1,
  ended: 2,
  cancelled: 3,
};

export default function LiveSessionsScreen() {
  const router = useRouter();
  const theme = useTheme();
  const toast = useToast();
  const insets = useSafeAreaInsets();
  const { width } = useWindowDimensions();
  const { t, isArabic } = useI18n();
  const { isModuleEnabled, isLoading: entitlementsLoading } = useEntitlements();
  const { hasAnyPermission } = useEffectiveContext();

  const liveEnabled = isModuleEnabled("live");
  const canManageSessions =
    liveEnabled &&
    hasAnyPermission(["live:session:manage", "live:session:host"]);

  const isWidePhone = width >= 480;
  const columns = width >= 1024 ? 3 : width >= 768 ? 2 : 1;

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
    const list = (sessionsQuery.data ?? []).filter((s) => {
      if (!q) return true;
      const title = s.title.toLowerCase();
      const titleAr = (s.title_ar ?? "").toLowerCase();
      return title.includes(q) || titleAr.includes(q);
    });
    return [...list].sort((a, b) => {
      const pa = STATUS_PRIORITY[a.status] ?? 9;
      const pb = STATUS_PRIORITY[b.status] ?? 9;
      if (pa !== pb) return pa - pb;
      const ta = a.scheduled_start_at
        ? new Date(a.scheduled_start_at).getTime()
        : 0;
      const tb = b.scheduled_start_at
        ? new Date(b.scheduled_start_at).getTime()
        : 0;
      return a.status === "scheduled" ? ta - tb : tb - ta;
    });
  }, [sessionsQuery.data, searchQuery]);

  const openSession = useCallback(
    (session: MobileLiveSession) => {
      const title =
        isArabic && session.title_ar ? session.title_ar : session.title;
      router.push({
        pathname: "/(app)/live/[sessionId]",
        params: { sessionId: session.id, title },
      } as never);
    },
    [isArabic, router],
  );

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
        if (created?.id) openSession(created);
      },
      onError: () => toast.error(t("common_error")),
    });
  }

  const renderSession = useCallback(
    ({ item }: { item: MobileLiveSession }) => (
      <View className={columns > 1 ? "flex-1 p-2" : "pb-3"}>
        <LiveSessionCard
          session={item}
          canManage={canManageSessions}
          isBusy={isMutatingLifecycle}
          onJoin={openSession}
          onEdit={(session) => {
            setEditingSession(session);
            setDrawerOpen(true);
          }}
          onDelete={(session) => setDeletingSession(session)}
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
    ),
    [
      canManageSessions,
      cancelSessionMutation,
      columns,
      endSessionMutation,
      isMutatingLifecycle,
      openSession,
      startSessionMutation,
      t,
      toast,
    ],
  );

  const listHeader = liveEnabled ? (
    <View className="pb-3">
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
            onClear={() => setSearchQuery("")}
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
    </View>
  ) : null;

  return (
    <View className="flex-1 bg-background">
      <Header title={t("live_title")} showBack onBack={() => router.back()} />

      {entitlementsLoading || sessionsQuery.isLoading ? (
        <View className="w-full max-w-[1080px] self-center gap-3 px-four pt-3">
          {listHeader}
          {[0, 1, 2].map((idx) => (
            <Card key={idx} padding="none" className="overflow-hidden">
              <View className="gap-2 px-four pb-3 pt-3">
                <View className="flex-row items-center justify-between gap-2">
                  <Skeleton width="62%" height={18} borderRadius={6} />
                  <Skeleton width={56} height={22} borderRadius={6} />
                </View>
                <Skeleton width="42%" height={14} borderRadius={4} />
              </View>
              <Divider />
              <View className="flex-row items-center justify-between px-four py-2.5">
                <Skeleton width={92} height={32} borderRadius={6} />
                <Skeleton width={36} height={36} borderRadius={18} />
              </View>
            </Card>
          ))}
        </View>
      ) : !liveEnabled ? (
        <View className="flex-1 items-center justify-center px-six">
          <EmptyState
            icon={<Camera size={28} color={theme.mutedForeground} />}
            title={t("live_disabled_title")}
            description={t("live_disabled_desc")}
          />
        </View>
      ) : sessionsQuery.isError ? (
        <View className="flex-1 items-center justify-center px-six">
          <EmptyState
            icon={<Camera size={28} color={theme.mutedForeground} />}
            title={t("common_error")}
            description={t("common_retry_hint")}
            actionTitle={t("common_retry")}
            onAction={() => void sessionsQuery.refetch()}
          />
        </View>
      ) : (
        <FlatList
          key={columns}
          numColumns={columns}
          data={filteredSessions}
          keyExtractor={(item) => item.id}
          renderItem={renderSession}
          ListHeaderComponent={listHeader ?? undefined}
          ListEmptyComponent={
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
          }
          refreshControl={
            <RefreshControl
              refreshing={sessionsQuery.isRefetching}
              onRefresh={() => void sessionsQuery.refetch()}
              tintColor={theme.primary}
            />
          }
          keyboardShouldPersistTaps="handled"
          keyboardDismissMode="on-drag"
          initialNumToRender={10}
          maxToRenderPerBatch={8}
          windowSize={5}
          contentContainerStyle={{
            width: "100%",
            maxWidth: 1080,
            alignSelf: "center",
            paddingHorizontal: columns > 1 ? 16 : 16,
            paddingTop: 12,
            paddingBottom: Math.max(insets.bottom, 16) + 24,
          }}
        />
      )}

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
