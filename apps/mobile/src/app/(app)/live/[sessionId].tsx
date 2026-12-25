import {
  AndroidAudioTypePresets,
  AudioSession,
  LiveKitRoom,
  VideoTrack,
  isTrackReference,
  registerGlobals,
  useChat,
  useConnectionState,
  useDataChannel,
  useLocalParticipant,
  useParticipants,
  useTracks,
} from "@livekit/react-native";
import { Users } from "@orbis/icons/native";
import { useLocalSearchParams, useRouter } from "expo-router";
import {
  ConnectionQuality,
  ConnectionState,
  type LocalVideoTrack,
  Track,
} from "livekit-client";
import React, { useCallback, useRef, useState } from "react";
import {
  Linking,
  PermissionsAndroid,
  Platform,
  Pressable,
  ScrollView,
  View,
  useWindowDimensions,
} from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { Screen } from "@/components/layout/screen";
import { LiveChatDrawer } from "@/components/live/live-chat-drawer";
import { LiveControlsBar } from "@/components/live/live-controls-bar";
import { LiveDeviceDialog } from "@/components/live/live-device-dialog";
import { LiveParticipantsDrawer } from "@/components/live/live-participants-drawer";
import { LivePrejoinStage } from "@/components/live/live-prejoin-stage";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { ErrorState } from "@/components/ui/error-state";
import { Skeleton } from "@/components/ui/skeleton";
import { Text } from "@/components/ui/text";
import { useToast } from "@/components/ui/toast";
import {
  useLiveJoinTokenQuery,
  useLivePreferencesQuery,
} from "@/hooks/use-learning-queries";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";
import {
  saveMobileLivePreferences,
  type MobileLivePreferences,
} from "@/lib/live/preferences";

let globalsRegistered = false;
function ensureWebRtcGlobals() {
  if (!globalsRegistered) {
    registerGlobals();
    globalsRegistered = true;
  }
}

function LiveClassroomStage({
  title,
  role,
  canPublishAudio,
  canPublishVideo,
  canPublishScreen,
  initialPreferences,
  onLeave,
  onReconnect,
}: {
  title: string;
  role: string;
  canPublishAudio: boolean;
  canPublishVideo: boolean;
  canPublishScreen: boolean;
  initialPreferences?: MobileLivePreferences;
  onLeave: () => void;
  onReconnect: () => void;
}) {
  const { t, formatNumber } = useI18n();
  const theme = useTheme();
  const toast = useToast();
  const insets = useSafeAreaInsets();
  const { width, height } = useWindowDimensions();
  const isLandscape = width > height;
  const isTablet = width >= 600;
  const isCompact = width < 380;
  const {
    localParticipant,
    isCameraEnabled,
    isMicrophoneEnabled,
    isScreenShareEnabled,
  } = useLocalParticipant();
  const participants = useParticipants();
  const connectionState = useConnectionState();
  const { chatMessages, send, isSending } = useChat();

  const tracks = useTracks(
    [
      { source: Track.Source.Camera, withPlaceholder: false },
      { source: Track.Source.ScreenShare, withPlaceholder: false },
    ],
    { onlySubscribed: false },
  );

  const isHost = role === "host";
  const [facingMode, setFacingMode] = useState<"user" | "environment">(
    initialPreferences?.facingMode ?? "user",
  );
  const [micWanted, setMicWanted] = useState(
    canPublishAudio ? (initialPreferences?.joinMicOn ?? true) : false,
  );
  const [camWanted, setCamWanted] = useState(
    canPublishVideo ? (initialPreferences?.joinCamOn ?? true) : false,
  );
  const [speakerOn, setSpeakerOn] = useState(
    initialPreferences?.speakerOn ?? true,
  );
  const [handRaised, setHandRaised] = useState(false);
  const [raisedHands, setRaisedHands] = useState<Record<string, boolean>>({});
  const [pinnedKey, setPinnedKey] = useState<string | null>(null);
  const [chatOpen, setChatOpen] = useState(false);
  const [participantsOpen, setParticipantsOpen] = useState(false);
  const [deviceDialogOpen, setDeviceDialogOpen] = useState(false);
  const [seenMessages, setSeenMessages] = useState(0);
  const [controlsVisible, setControlsVisible] = useState(true);
  const [togglingCam, setTogglingCam] = useState(false);
  const [togglingMic, setTogglingMic] = useState(false);
  const idleTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  useDataChannel((msg) => {
    try {
      const parsed = JSON.parse(new TextDecoder().decode(msg.payload)) as {
        type?: string;
        raised?: boolean;
      };
      if (parsed.type === "hand" && msg.from?.identity) {
        const senderId = msg.from.identity;
        setRaisedHands((prev) => ({
          ...prev,
          [senderId]: Boolean(parsed.raised),
        }));
      }
    } catch {
      // Ignore non-JSON data messages
    }
  });

  const scheduleAutoHide = useCallback(() => {
    if (idleTimerRef.current) {
      clearTimeout(idleTimerRef.current);
    }
    idleTimerRef.current = setTimeout(() => {
      setControlsVisible(false);
    }, 5000);
  }, []);

  const wakeControls = useCallback(() => {
    setControlsVisible(true);
    scheduleAutoHide();
  }, [scheduleAutoHide]);

  async function ensureMediaPermissions(): Promise<boolean> {
    if (Platform.OS !== "android") return true;
    const result = await PermissionsAndroid.requestMultiple([
      PermissionsAndroid.PERMISSIONS.CAMERA,
      PermissionsAndroid.PERMISSIONS.RECORD_AUDIO,
    ]);
    return (
      result[PermissionsAndroid.PERMISSIONS.CAMERA] ===
        PermissionsAndroid.RESULTS.GRANTED &&
      result[PermissionsAndroid.PERMISSIONS.RECORD_AUDIO] ===
        PermissionsAndroid.RESULTS.GRANTED
    );
  }

  async function toggleMic() {
    wakeControls();
    if (togglingMic) return;
    const next = !micWanted;
    setMicWanted(next);
    setTogglingMic(true);
    try {
      if (next) {
        const granted = await ensureMediaPermissions();
        if (!granted) {
          setMicWanted(false);
          toast.error(t("common_error"));
          return;
        }
      }
      if (connectionState === ConnectionState.Disconnected) {
        onReconnect();
        return;
      }
      await localParticipant.setMicrophoneEnabled(next);
    } catch (err) {
      setMicWanted(!next);
      toast.error(err instanceof Error ? err.message : t("common_error"));
    } finally {
      setTogglingMic(false);
    }
  }

  async function toggleCam() {
    wakeControls();
    if (togglingCam) return;
    const next = !camWanted;
    setCamWanted(next);
    setTogglingCam(true);
    try {
      if (next) {
        const granted = await ensureMediaPermissions();
        if (!granted) {
          setCamWanted(false);
          toast.error(t("common_error"));
          return;
        }
      }
      if (connectionState === ConnectionState.Disconnected) {
        onReconnect();
        return;
      }
      if (next) {
        await localParticipant.setCameraEnabled(true, { facingMode });
      } else {
        await localParticipant.setCameraEnabled(false);
      }
    } catch (err) {
      setCamWanted(!next);
      toast.error(err instanceof Error ? err.message : t("common_error"));
    } finally {
      setTogglingCam(false);
    }
  }

  async function flipCamera() {
    wakeControls();
    const nextFacing = facingMode === "user" ? "environment" : "user";
    setFacingMode(nextFacing);
    void saveMobileLivePreferences({
      facingMode: nextFacing,
      speakerOn,
      joinMicOn: micWanted,
      joinCamOn: camWanted,
    });
    if (
      !camWanted ||
      togglingCam ||
      connectionState !== ConnectionState.Connected
    ) {
      return;
    }
    setTogglingCam(true);
    try {
      const cameraPub = localParticipant.getTrackPublication(
        Track.Source.Camera,
      );
      const videoTrack = cameraPub?.track as LocalVideoTrack | undefined;
      if (videoTrack && typeof videoTrack.restartTrack === "function") {
        await videoTrack.restartTrack({ facingMode: nextFacing });
      } else {
        await localParticipant.setCameraEnabled(true, {
          facingMode: nextFacing,
        });
      }
    } catch (err) {
      setFacingMode(facingMode);
      toast.error(err instanceof Error ? err.message : t("common_error"));
    } finally {
      setTogglingCam(false);
    }
  }

  async function toggleScreenShare() {
    if (connectionState !== ConnectionState.Connected) return;
    wakeControls();
    try {
      await localParticipant.setScreenShareEnabled(!isScreenShareEnabled);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : t("common_error"));
    }
  }

  async function selectSpeaker(next: boolean) {
    wakeControls();
    setSpeakerOn(next);
    void saveMobileLivePreferences({
      facingMode,
      speakerOn: next,
      joinMicOn: micWanted,
      joinCamOn: camWanted,
    });
    await AudioSession.selectAudioOutput(next ? "speaker" : "earpiece");
  }

  async function toggleHand() {
    wakeControls();
    const next = !handRaised;
    setHandRaised(next);
    setRaisedHands((prev) => ({
      ...prev,
      [localParticipant.identity]: next,
    }));
    const bytes = new TextEncoder().encode(
      JSON.stringify({ type: "hand", raised: next }),
    );
    await localParticipant.publishData(bytes, { reliable: true });
  }

  function openChat() {
    if (idleTimerRef.current) clearTimeout(idleTimerRef.current);
    setSeenMessages(chatMessages.length);
    setChatOpen(true);
  }

  const micActive = togglingMic
    ? micWanted
    : connectionState === ConnectionState.Connected
      ? isMicrophoneEnabled
      : micWanted;
  const camActive = togglingCam
    ? camWanted
    : connectionState === ConnectionState.Connected
      ? isCameraEnabled
      : camWanted;
  const unreadCount = Math.max(0, chatMessages.length - seenMessages);
  const raisedCount = Object.values(raisedHands).filter(Boolean).length;
  const isReconnecting = connectionState === ConnectionState.Reconnecting;
  const isDisconnected = connectionState === ConnectionState.Disconnected;

  const validTracks = tracks
    .filter(isTrackReference)
    .filter(
      (tr) =>
        !(
          tr.participant.isLocal &&
          tr.source === Track.Source.Camera &&
          !camWanted
        ),
    );
  const orderedTracks = pinnedKey
    ? [
        ...validTracks.filter(
          (tr) => `${tr.participant.identity}-${tr.source}` === pinnedKey,
        ),
        ...validTracks.filter(
          (tr) => `${tr.participant.identity}-${tr.source}` !== pinnedKey,
        ),
      ]
    : validTracks;

  return (
    <View className="flex-1 bg-background">
      {/* Minimal Seamless Top Classroom Bar (no distracting border) */}
      <View className="flex-row items-center justify-between gap-2 px-four pb-1.5 pt-2">
        <View className="flex-1 flex-row items-center gap-2">
          <View
            className="h-2 w-2 rounded-full"
            style={{
              backgroundColor: isDisconnected
                ? theme.destructive
                : isReconnecting ||
                    localParticipant.connectionQuality ===
                      ConnectionQuality.Poor
                  ? theme.warning
                  : theme.success,
            }}
          />
          <Text
            numberOfLines={1}
            className="flex-1 text-sm font-medium text-foreground/90"
          >
            {isDisconnected
              ? t("live_disconnected")
              : isReconnecting
                ? t("live_reconnecting")
                : title}
          </Text>
        </View>

        <View className="flex-row items-center gap-2">
          {isDisconnected ? (
            <Button size="xs" variant="outline" onPress={onReconnect}>
              {t("common_retry")}
            </Button>
          ) : null}
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={t("live_participants")}
            onPress={() => setParticipantsOpen(true)}
            className="flex-row items-center gap-1.5 rounded-full bg-muted/60 px-2.5 py-1"
          >
            {isHost && raisedCount > 0 ? (
              <Badge size="sm" variant="warning">
                {formatNumber(raisedCount)}
              </Badge>
            ) : null}
            <Users size={13} color={theme.mutedForeground} />
            <Text className="text-xs font-medium text-foreground">
              {formatNumber(participants.length)}
            </Text>
          </Pressable>
        </View>
      </View>

      {/* Responsive Video Stage */}
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={title}
        onPress={() => {
          if (controlsVisible) {
            if (idleTimerRef.current) clearTimeout(idleTimerRef.current);
            setControlsVisible(false);
          } else {
            wakeControls();
          }
        }}
        className="flex-1 p-2.5 sm:p-3"
      >
        {orderedTracks.length === 0 ? (
          <View className="flex-1 items-center justify-center rounded-xl bg-muted/30 p-six">
            <Text className="text-center text-sm text-muted-foreground">
              {t("live_waiting_stream")}
            </Text>
          </View>
        ) : orderedTracks.length === 1 ? (
          (() => {
            const trackRef = orderedTracks[0];
            const key = `${trackRef.participant.identity}-${trackRef.source}`;
            const isSpeaking = trackRef.participant.isSpeaking;
            const label =
              trackRef.participant.name || trackRef.participant.identity;
            return (
              <View
                key={key}
                className="flex-1 overflow-hidden rounded-xl bg-black"
                style={{
                  minHeight: isCompact ? 180 : 220,
                  borderWidth: isSpeaking ? 2 : 1,
                  borderColor: isSpeaking ? theme.success : theme.border,
                }}
              >
                <VideoTrack
                  trackRef={trackRef}
                  objectFit="cover"
                  mirror={
                    trackRef.participant.isLocal &&
                    trackRef.source === Track.Source.Camera &&
                    facingMode === "user"
                  }
                  style={{ width: "100%", height: "100%" }}
                />
                <View className="absolute bottom-2.5 start-2.5 rounded-md bg-black/60 px-2 py-0.5">
                  <Text className="text-xs font-medium text-white">
                    {trackRef.participant.isLocal
                      ? `${label} (${t("live_you")})`
                      : label}
                  </Text>
                </View>
              </View>
            );
          })()
        ) : (
          <View
            className={`flex-1 gap-2.5 ${isLandscape || isTablet ? "flex-row" : "flex-col"}`}
          >
            {/* Primary / Pinned Track */}
            {(() => {
              const primary = orderedTracks[0];
              const key = `${primary.participant.identity}-${primary.source}`;
              const isSpeaking = primary.participant.isSpeaking;
              const label =
                primary.participant.name || primary.participant.identity;
              return (
                <Pressable
                  key={key}
                  onPress={() =>
                    setPinnedKey((prev) => (prev === key ? null : key))
                  }
                  className="flex-1 overflow-hidden rounded-xl bg-black"
                  style={{
                    minHeight: isCompact ? 180 : 220,
                    borderWidth: isSpeaking ? 2 : 1,
                    borderColor: isSpeaking ? theme.success : theme.border,
                  }}
                >
                  <VideoTrack
                    trackRef={primary}
                    objectFit="cover"
                    mirror={
                      primary.participant.isLocal &&
                      primary.source === Track.Source.Camera &&
                      facingMode === "user"
                    }
                    style={{ width: "100%", height: "100%" }}
                  />
                  <View className="absolute bottom-2.5 start-2.5 rounded-md bg-black/60 px-2 py-0.5">
                    <Text className="text-xs font-medium text-white">
                      {primary.participant.isLocal
                        ? `${label} (${t("live_you")})`
                        : label}
                    </Text>
                  </View>
                </Pressable>
              );
            })()}

            {/* Secondary Track Strip */}
            <ScrollView
              horizontal={!(isLandscape || isTablet)}
              showsHorizontalScrollIndicator={false}
              showsVerticalScrollIndicator={false}
              style={
                isLandscape || isTablet
                  ? { width: isTablet ? 200 : 156, flexGrow: 0 }
                  : { height: isCompact ? 104 : 124, flexGrow: 0 }
              }
              contentContainerStyle={{ gap: 8 }}
            >
              {orderedTracks.slice(1).map((trackRef) => {
                const key = `${trackRef.participant.identity}-${trackRef.source}`;
                const isSpeaking = trackRef.participant.isSpeaking;
                const label =
                  trackRef.participant.name || trackRef.participant.identity;
                return (
                  <Pressable
                    key={key}
                    onPress={() => setPinnedKey(key)}
                    className="overflow-hidden rounded-xl bg-black"
                    style={{
                      width:
                        isLandscape || isTablet
                          ? "100%"
                          : isCompact
                            ? 136
                            : 160,
                      height:
                        isLandscape || isTablet
                          ? isTablet
                            ? 132
                            : 104
                          : "100%",
                      borderWidth: isSpeaking ? 2 : 1,
                      borderColor: isSpeaking ? theme.success : theme.border,
                    }}
                  >
                    <VideoTrack
                      trackRef={trackRef}
                      objectFit="cover"
                      mirror={
                        trackRef.participant.isLocal &&
                        trackRef.source === Track.Source.Camera &&
                        facingMode === "user"
                      }
                      style={{ width: "100%", height: "100%" }}
                    />
                    <View className="absolute bottom-1.5 start-1.5 rounded bg-black/60 px-1.5 py-0.5">
                      <Text
                        numberOfLines={1}
                        className="text-[11px] font-medium text-white"
                      >
                        {trackRef.participant.isLocal
                          ? `${label} (${t("live_you")})`
                          : label}
                      </Text>
                    </View>
                  </Pressable>
                );
              })}
            </ScrollView>
          </View>
        )}
      </Pressable>

      {/* Google Meet Style Floating Icon-Only Control Bar */}
      {controlsVisible && (
        <LiveControlsBar
          isHost={isHost}
          isObserver={role === "observer"}
          canPublishAudio={canPublishAudio}
          canPublishVideo={canPublishVideo}
          canPublishScreen={canPublishScreen}
          micActive={micActive}
          camActive={camActive}
          facingMode={facingMode}
          isScreenShareEnabled={isScreenShareEnabled}
          handRaised={handRaised}
          speakerOn={speakerOn}
          unreadCount={unreadCount}
          bottomInset={insets.bottom}
          onToggleMic={() => void toggleMic()}
          onToggleCam={() => void toggleCam()}
          onFlipCamera={() => void flipCamera()}
          onToggleScreenShare={() => void toggleScreenShare()}
          onToggleHand={() => void toggleHand()}
          onOpenDevices={() => {
            wakeControls();
            setDeviceDialogOpen(true);
          }}
          onOpenChat={openChat}
          onLeave={onLeave}
        />
      )}

      <LiveDeviceDialog
        visible={deviceDialogOpen}
        onClose={() => {
          setDeviceDialogOpen(false);
          wakeControls();
        }}
        speakerOn={speakerOn}
        onSelectSpeaker={(next) => void selectSpeaker(next)}
        isHost={isHost}
        facingMode={facingMode}
        onFlipCamera={() => void flipCamera()}
      />

      <LiveChatDrawer
        visible={chatOpen}
        messages={chatMessages}
        isSending={isSending}
        onClose={() => {
          setSeenMessages(chatMessages.length);
          setChatOpen(false);
          wakeControls();
        }}
        onSend={send}
      />

      <LiveParticipantsDrawer
        visible={participantsOpen}
        participants={participants}
        raisedHands={raisedHands}
        onClose={() => {
          setParticipantsOpen(false);
          wakeControls();
        }}
      />
    </View>
  );
}

export default function LiveSessionRoomScreen() {
  const router = useRouter();
  const { t } = useI18n();
  const { sessionId, title } = useLocalSearchParams<{
    sessionId: string;
    title?: string;
  }>();

  const tokenQuery = useLiveJoinTokenQuery(sessionId);
  const prefsQuery = useLivePreferencesQuery();
  const [joinedPrefs, setJoinedPrefs] = useState<MobileLivePreferences | null>(
    null,
  );
  const activeRoom = tokenQuery.data;

  if (tokenQuery.isLoading) {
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

  if (tokenQuery.isError || !activeRoom) {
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

  if (!joinedPrefs) {
    return (
      <Screen edges={["top", "bottom", "left", "right"]}>
        <LivePrejoinStage
          title={title || t("live_room_title")}
          isHost={activeRoom.role === "host"}
          canPublishAudio={
            activeRoom.can_publish_audio ?? activeRoom.role === "host"
          }
          canPublishVideo={
            activeRoom.can_publish_video ?? activeRoom.role === "host"
          }
          initialPreferences={prefsQuery.data}
          onCancel={() => router.back()}
          onJoin={(prefs) => setJoinedPrefs(prefs)}
        />
      </Screen>
    );
  }

  ensureWebRtcGlobals();

  return (
    <Screen edges={["top", "bottom", "left", "right"]}>
      <LiveKitRoom
        serverUrl={activeRoom.server_url}
        token={activeRoom.token}
        connect
        audio={joinedPrefs.joinMicOn}
        video={joinedPrefs.joinCamOn}
        options={{ adaptiveStream: true }}
        onConnected={() => {
          void AudioSession.configureAudio({
            android: {
              preferredOutputList: [
                "bluetooth",
                "headset",
                "speaker",
                "earpiece",
              ],
              audioTypeOptions: AndroidAudioTypePresets.communication,
            },
            ios: { defaultOutput: "speaker" },
          });
          void AudioSession.startAudioSession();
          void AudioSession.selectAudioOutput(
            joinedPrefs.speakerOn ? "speaker" : "earpiece",
          );
        }}
        onDisconnected={() => {
          void AudioSession.stopAudioSession();
        }}
      >
        <LiveClassroomStage
          title={title || t("live_room_title")}
          role={activeRoom.role}
          canPublishAudio={
            activeRoom.can_publish_audio ?? activeRoom.role === "host"
          }
          canPublishVideo={
            activeRoom.can_publish_video ?? activeRoom.role === "host"
          }
          canPublishScreen={
            activeRoom.can_publish_screen ?? activeRoom.role === "host"
          }
          initialPreferences={joinedPrefs}
          onReconnect={() => {
            void tokenQuery.refetch();
          }}
          onLeave={() => {
            void AudioSession.stopAudioSession();
            router.back();
          }}
        />
      </LiveKitRoom>
    </Screen>
  );
}
