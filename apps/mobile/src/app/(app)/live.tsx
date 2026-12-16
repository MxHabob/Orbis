import {
  AudioSession,
  LiveKitRoom,
  VideoTrack,
  isTrackReference,
  registerGlobals,
  useTracks,
} from "@livekit/react-native";
import { Camera } from "@orbis/icons/native";
import { useQuery } from "@tanstack/react-query";
import { useRouter } from "expo-router";
import { Track } from "livekit-client";
import React, { useEffect, useState } from "react";
import { Alert, Linking, Text, View } from "react-native";
import { Header } from "@/components/header";
import { Divider } from "@/components/layout/divider";
import { Screen } from "@/components/layout/screen";
import { ScreenScrollView } from "@/components/layout/screen-scroll-view";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { ListItem } from "@/components/ui/list-item";
import { Skeleton } from "@/components/ui/skeleton";
import { useEntitlements } from "@/hooks/use-entitlements";
import { useTheme } from "@/hooks/use-theme";
import {
  fetchLiveSessions,
  requestLiveJoinToken,
  type MobileJoinTokenResponse,
  type MobileLiveSession,
} from "@/lib/api/live";
import { useI18n } from "@/lib/i18n";

let globalsRegistered = false;
function ensureWebRtcGlobals() {
  if (!globalsRegistered) {
    registerGlobals();
    globalsRegistered = true;
  }
}

function LiveRoomView({ onLeave }: { onLeave: () => void }) {
  const { t } = useI18n();
  const tracks = useTracks(
    [
      { source: Track.Source.Camera, withPlaceholder: false },
      { source: Track.Source.ScreenShare, withPlaceholder: false },
    ],
    { onlySubscribed: false },
  );

  return (
    <View className="flex-1 bg-background p-four justify-between">
      <View className="flex-1 gap-three">
        {tracks.length === 0 ? (
          <View className="flex-1 items-center justify-center rounded-md border border-border bg-card p-six">
            <Text className="text-sm text-muted-foreground">
              {t("live_waiting_stream")}
            </Text>
          </View>
        ) : (
          tracks.map((trackRef) =>
            isTrackReference(trackRef) ? (
              <View
                key={`${trackRef.participant.identity}-${trackRef.source}`}
                className="flex-1 min-h-[220px] overflow-hidden rounded-md border border-border bg-black"
              >
                <VideoTrack
                  trackRef={trackRef}
                  style={{ width: "100%", height: "100%" }}
                />
              </View>
            ) : null,
          )
        )}
      </View>

      <View className="pt-four pb-six">
        <Button variant="destructive" onPress={onLeave}>
          {t("live_leave")}
        </Button>
      </View>
    </View>
  );
}

export default function LiveSessionsScreen() {
  const router = useRouter();
  const theme = useTheme();
  const { t, isArabic } = useI18n();
  const { isModuleEnabled, isLoading: entitlementsLoading } = useEntitlements();

  const liveEnabled = isModuleEnabled("live");
  const [activeRoom, setActiveRoom] = useState<MobileJoinTokenResponse | null>(
    null,
  );
  const [joiningId, setJoiningId] = useState<string | null>(null);

  useEffect(() => {
    if (!activeRoom) return;
    ensureWebRtcGlobals();
    void AudioSession.startAudioSession();
    return () => {
      void AudioSession.stopAudioSession();
    };
  }, [activeRoom]);

  const sessionsQuery = useQuery<MobileLiveSession[]>({
    queryKey: ["live", "sessions"],
    enabled: liveEnabled,
    queryFn: fetchLiveSessions,
  });

  async function handleJoin(session: MobileLiveSession) {
    setJoiningId(session.id);
    try {
      const res = await requestLiveJoinToken(session.id);
      if (res.provider === "livekit" && res.server_url && res.token) {
        ensureWebRtcGlobals();
        setActiveRoom(res);
      } else if (res.external_join_url) {
        await Linking.openURL(res.external_join_url);
      }
    } catch {
      Alert.alert(t("live_join_error_title"), t("live_join_error_desc"));
    } finally {
      setJoiningId(null);
    }
  }

  if (activeRoom && activeRoom.server_url && activeRoom.token) {
    return (
      <Screen edges={["top", "bottom", "left", "right"]}>
        <LiveKitRoom
          serverUrl={activeRoom.server_url}
          token={activeRoom.token}
          connect
          options={{ adaptiveStream: true }}
          audio={activeRoom.role === "host"}
          video={false}
        >
          <LiveRoomView onLeave={() => setActiveRoom(null)} />
        </LiveKitRoom>
      </Screen>
    );
  }

  return (
    <View className="flex-1 bg-background">
      <Header title={t("live_title")} showBack onBack={() => router.back()} />

      <ScreenScrollView
        edges={["bottom", "left", "right"]}
        contentContainerStyle={{
          width: "100%",
          maxWidth: 680,
          alignSelf: "center",
          paddingHorizontal: 16,
          paddingTop: 12,
          paddingBottom: 100,
        }}
        onRefresh={() => sessionsQuery.refetch()}
        refreshing={sessionsQuery.isRefetching}
      >
        {entitlementsLoading || sessionsQuery.isLoading ? (
          <View className="gap-three rounded-md border border-border bg-card p-three">
            <Skeleton width="100%" height={44} borderRadius={6} />
            <Skeleton width="100%" height={44} borderRadius={6} />
            <Skeleton width="100%" height={44} borderRadius={6} />
          </View>
        ) : !liveEnabled ? (
          <EmptyState
            icon={<Camera size={28} color={theme.mutedForeground} />}
            title={t("live_disabled_title")}
            description={t("live_disabled_desc")}
          />
        ) : (sessionsQuery.data ?? []).length === 0 ? (
          <EmptyState
            icon={<Camera size={28} color={theme.mutedForeground} />}
            title={t("live_empty_title")}
            description={t("live_empty_desc")}
          />
        ) : (
          <View className="overflow-hidden rounded-md border border-border bg-card">
            {(sessionsQuery.data ?? []).map((session, idx) => (
              <React.Fragment key={session.id}>
                {idx > 0 && <Divider />}
                <ListItem
                  title={
                    isArabic && session.title_ar
                      ? session.title_ar
                      : session.title
                  }
                  subtitle={`${session.provider} · ${session.room_name}`}
                  left={<Camera size={19} color={theme.mutedForeground} />}
                  right={
                    <View className="flex-row items-center gap-two">
                      <Badge
                        size="sm"
                        variant={
                          session.status === "live" ? "success" : "secondary"
                        }
                      >
                        {session.status}
                      </Badge>
                      {session.status !== "ended" &&
                        session.status !== "cancelled" && (
                          <Button
                            size="sm"
                            loading={joiningId === session.id}
                            onPress={() => void handleJoin(session)}
                          >
                            {t("live_join")}
                          </Button>
                        )}
                    </View>
                  }
                />
              </React.Fragment>
            ))}
          </View>
        )}
      </ScreenScrollView>
    </View>
  );
}
