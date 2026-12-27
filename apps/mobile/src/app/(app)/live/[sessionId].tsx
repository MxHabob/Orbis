import { useFocusEffect, useLocalSearchParams, useRouter } from "expo-router";
import React, { useCallback, useRef, useState } from "react";
import { Linking, View } from "react-native";
import { Screen } from "@/components/layout/screen";
import { useLiveCall } from "@/components/live/live-call-provider";
import { LivePrejoinStage } from "@/components/live/live-prejoin-stage";
import { Button } from "@/components/ui/button";
import { ErrorState } from "@/components/ui/error-state";
import { LoadingIndicator } from "@/components/ui/loading-indicator";
import { Skeleton } from "@/components/ui/skeleton";
import { Text } from "@/components/ui/text";
import { useToast } from "@/components/ui/toast";
import {
  useLiveJoinTokenQuery,
  useLivePreferencesQuery,
} from "@/hooks/use-learning-queries";
import { useI18n } from "@/lib/i18n";
import { mediaPermission } from "@/lib/live/media-permission";
import {
  saveMobileLivePreferences,
  type MobileLivePreferences,
} from "@/lib/live/preferences";

export default function LiveSessionRoomScreen() {
  const router = useRouter();
  const { t, isArabic } = useI18n();
  const { sessionId, title } = useLocalSearchParams<{
    sessionId: string;
    title?: string;
  }>();

  const { activeSessionId, start } = useLiveCall();
  const tokenQuery = useLiveJoinTokenQuery(
    activeSessionId ? undefined : sessionId,
  );
  const activeRoom = tokenQuery.data;
  const roomTitle =
    (isArabic
      ? activeRoom?.title_ar || activeRoom?.title
      : activeRoom?.title || activeRoom?.title_ar) ||
    title ||
    t("live_room_title");
  const section = isArabic
    ? activeRoom?.section_name_ar || activeRoom?.section_name
    : activeRoom?.section_name || activeRoom?.section_name_ar;
  const details = [
    section,
    activeRoom?.role !== "host" && activeRoom?.host_name,
  ]
    .filter(Boolean)
    .join(" · ");

  const prefsQuery = useLivePreferencesQuery();
  const toast = useToast();
  const [joining, setJoining] = useState(false);
  const joiningRef = useRef(false);
  const mounted = useRef(true);
  useFocusEffect(
    useCallback(() => {
      mounted.current = true;
      return () => {
        mounted.current = false;
      };
    }, []),
  );

  async function join(
    prefs: MobileLivePreferences,
    release: () => Promise<void>,
  ) {
    if (joiningRef.current) return;
    joiningRef.current = true;
    setJoining(true);
    try {
      await release();
      if (!mounted.current) return;
      const joinMicOn =
        prefs.joinMicOn && (await mediaPermission("mic", false)).granted;
      if (!mounted.current) return;
      const joinCamOn =
        prefs.joinCamOn && (await mediaPermission("camera", false)).granted;
      if (!mounted.current) return;
      if (joinMicOn !== prefs.joinMicOn || joinCamOn !== prefs.joinCamOn) {
        toast.warning(t("live_media_denied"));
      }

      if (activeRoom?.server_url && activeRoom.token) {
        void saveMobileLivePreferences(prefs);
        start({
          sessionId,
          title: roomTitle,
          room: {
            ...activeRoom,
            server_url: activeRoom.server_url,
            token: activeRoom.token,
          },
          prefs: { ...prefs, joinMicOn, joinCamOn },
        });
      }
    } catch {
      if (mounted.current) toast.error(t("live_audio_failed"));
    } finally {
      joiningRef.current = false;
      setJoining(false);
    }
  }

  if (activeSessionId) {
    if (activeSessionId === sessionId) {
      return (
        <View className="flex-1 items-center justify-center bg-background">
          <LoadingIndicator size="lg" />
        </View>
      );
    }
    return (
      <Screen>
        <View className="flex-1 items-center justify-center gap-4 p-four">
          <Text>{t("live_already_connected")}</Text>
          <Button onPress={() => router.back()}>{t("common_cancel")}</Button>
        </View>
      </Screen>
    );
  }

  if (tokenQuery.isLoading || prefsQuery.isLoading) {
    return (
      <Screen edges={["top", "bottom", "left", "right"]}>
        <View className="flex-1 justify-between p-four">
          <Skeleton width={180} height={24} borderRadius={6} />
          <Skeleton width="100%" height={260} borderRadius={8} />
          <Skeleton width="100%" height={48} borderRadius={999} />
        </View>
      </Screen>
    );
  }

  if (!activeRoom || tokenQuery.isError) {
    return (
      <Screen edges={["top", "bottom", "left", "right"]}>
        <View className="flex-1 items-center justify-center p-four">
          <ErrorState
            title={t("live_join_error_title")}
            description={t("live_join_error_desc")}
            onRetry={() => void tokenQuery.refetch()}
          />
        </View>
      </Screen>
    );
  }

  if (
    activeRoom.external_join_url &&
    (!activeRoom.server_url || !activeRoom.token)
  ) {
    return (
      <Screen edges={["top", "bottom", "left", "right"]}>
        <View className="flex-1 items-center justify-center gap-4 p-four">
          <Text className="text-base font-semibold text-foreground">
            {title || t("live_room_title")}
          </Text>
          <Button
            onPress={() => {
              void Linking.openURL(activeRoom.external_join_url!);
              router.back();
            }}
          >
            {t("live_join")}
          </Button>
        </View>
      </Screen>
    );
  }

  if (!activeRoom.server_url || !activeRoom.token) {
    return (
      <Screen edges={["top", "bottom", "left", "right"]}>
        <View className="flex-1 items-center justify-center p-four">
          <ErrorState
            title={t("live_join_error_title")}
            description={t("live_join_error_desc")}
            onRetry={() => void tokenQuery.refetch()}
          />
        </View>
      </Screen>
    );
  }

  return (
    <Screen edges={["top", "bottom", "left", "right"]}>
      <LivePrejoinStage
        key={[
          sessionId,
          activeRoom.role,
          activeRoom.can_publish_audio,
          activeRoom.can_publish_video,
        ].join(":")}
        title={roomTitle}
        details={details}
        role={activeRoom.role}
        participantName={activeRoom.participant_name}
        canPublishAudio={
          activeRoom.can_publish_audio ?? activeRoom.role === "host"
        }
        canPublishVideo={
          activeRoom.can_publish_video ?? activeRoom.role === "host"
        }
        initialPreferences={prefsQuery.data}
        onCancel={() => router.back()}
        joining={joining}
        onJoin={join}
      />
    </Screen>
  );
}
