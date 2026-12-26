import {
  AndroidAudioTypePresets,
  AudioSession,
  LiveKitRoom,
  VideoTrack,
  registerGlobals,
  useConnectionState,
  useDataChannel,
  useLocalParticipant,
  useParticipants,
  useTracks,
} from "@livekit/react-native";
import { Collapse, Users } from "@orbis/icons/native";
import { useIsFocused, useLocalSearchParams, useRouter } from "expo-router";
import {
  ConnectionQuality,
  ConnectionState,
  type LocalVideoTrack,
  Track,
} from "livekit-client";
import React, {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  Alert,
  Linking,
  PermissionsAndroid,
  Platform,
  Pressable,
  ScrollView,
  View,
  useWindowDimensions,
} from "react-native";
import { selectStageTracks } from "@/lib/live/stage-tracks";
import { useLiveBackground } from "@/lib/live/use-live-background";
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

const STAGE_SOURCES = [Track.Source.Camera, Track.Source.ScreenShare];
const LIVE_ROOM_OPTIONS = { adaptiveStream: true };
const IOS_PIP_OPTIONS = {
  enabled: true,
  startAutomatically: true,
  preferredSize: { width: 320, height: 180 },
};

let globalsRegistered = false;
function ensureWebRtcGlobals() {
  if (!globalsRegistered) {
    registerGlobals();
    globalsRegistered = true;
  }
}

async function ensureMediaPermission(kind: "mic" | "camera"): Promise<boolean> {
  if (Platform.OS !== "android") return true;
  const permission =
    kind === "camera"
      ? PermissionsAndroid.PERMISSIONS.CAMERA
      : PermissionsAndroid.PERMISSIONS.RECORD_AUDIO;
  return (
    (await PermissionsAndroid.request(permission)) ===
    PermissionsAndroid.RESULTS.GRANTED
  );
}

async function routeAudio(speaker: boolean) {
  const route =
    Platform.OS === "ios"
      ? speaker
        ? "force_speaker"
        : "default"
      : speaker
        ? "speaker"
        : "earpiece";
  await AudioSession.selectAudioOutput(route);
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
  const focused = useIsFocused();
  const { width, height } = useWindowDimensions();
  const isLandscape = width > height;
  const isTablet = Math.min(width, height) >= 600;
  const isCompact = width < 380;
  const {
    localParticipant,
    isCameraEnabled,
    isMicrophoneEnabled,
    isScreenShareEnabled,
  } = useLocalParticipant();
  const participants = useParticipants();
  const connectionState = useConnectionState();

  const tracks = useTracks(STAGE_SOURCES);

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
  const [unreadCount, setUnreadCount] = useState(0);
  const [sharingBusy, setSharingBusy] = useState(false);
  const sharePending = useRef(false);
  const [controlsVisible, setControlsVisible] = useState(true);
  const [togglingCam, setTogglingCam] = useState(false);
  const [togglingMic, setTogglingMic] = useState(false);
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

  async function toggleMic() {
    if (togglingMic) return;
    const next = !micActive;
    setMicWanted(next);
    setTogglingMic(true);
    try {
      if (next) {
        const granted = await ensureMediaPermission("mic");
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
    if (togglingCam) return;
    const next = !camActive;
    setCamWanted(next);
    setTogglingCam(true);
    try {
      if (next) {
        const granted = await ensureMediaPermission("camera");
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

  async function changeSharing(enabled: boolean) {
    if (sharePending.current) return;
    if (
      enabled &&
      (!canPublishScreen || connectionState !== ConnectionState.Connected)
    )
      return;
    sharePending.current = true;
    setSharingBusy(true);
    try {
      await localParticipant.setScreenShareEnabled(enabled);
    } catch (err) {
      if (
        enabled &&
        err instanceof Error &&
        (err.name === "NotAllowedError" ||
          err.name === "AbortError" ||
          err.message === "NotAllowedError" ||
          err.message === "Permission denied")
      )
        return;
      toast.error(t("live_share_failed"));
    } finally {
      sharePending.current = false;
      setSharingBusy(false);
      setControlsVisible(true);
    }
  }

  function startSharing() {
    if (sharePending.current || isScreenShareEnabled || !canPublishScreen)
      return;
    Alert.alert(
      t("live_screen_share"),
      t("live_share_notice"),
      [
        { text: t("common_cancel"), style: "cancel" },
        {
          text: t("live_screen_share"),
          onPress: () => void changeSharing(true),
        },
      ],
      { cancelable: true },
    );
  }

  async function selectSpeaker(next: boolean) {
    try {
      await routeAudio(next);
      setSpeakerOn(next);
      await saveMobileLivePreferences({
        facingMode,
        speakerOn: next,
        joinMicOn: micWanted,
        joinCamOn: camWanted,
      });
    } catch {
      toast.error(t("live_audio_failed"));
    }
  }

  async function toggleHand() {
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

  const closeChat = useCallback(() => setChatOpen(false), []);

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
  const raisedCount = Object.values(raisedHands).filter(Boolean).length;
  const isReconnecting = connectionState === ConnectionState.Reconnecting;
  const isDisconnected = connectionState === ConnectionState.Disconnected;

  const { orderedTracks, pipTrack } = useMemo(
    () => selectStageTracks(tracks, pinnedKey, camActive),
    [tracks, pinnedKey, camActive],
  );

  const allowPip =
    focused &&
    !sharingBusy &&
    !chatOpen &&
    !participantsOpen &&
    !deviceDialogOpen;
  const iosPip =
    Platform.OS === "ios" &&
    allowPip &&
    orderedTracks[0] &&
    !orderedTracks[0].participant.isLocal
      ? IOS_PIP_OPTIONS
      : undefined;
  const { inPip, canMinimize, minimize } = useLiveBackground({
    connected: connectionState === ConnectionState.Connected || isReconnecting,
    allowPip,
    mic: isMicrophoneEnabled,
    camera: isCameraEnabled,
    title: t("live_room_title"),
    stopLabel: isScreenShareEnabled ? t("live_stop_screen_share") : "",
    stopSharing: () => {
      if (isScreenShareEnabled) void changeSharing(false);
    },
    onBackgroundError: () => toast.warning(t("live_background_failed")),
  });

  const chatDrawer = (
    <LiveChatDrawer
      key="live-chat"
      visible={chatOpen && !inPip}
      onUnreadChange={setUnreadCount}
      onClose={closeChat}
    />
  );

  if (inPip && !isDisconnected) {
    return (
      <View className="flex-1 items-center justify-center bg-black">
        {chatDrawer}
        {pipTrack ? (
          <VideoTrack
            trackRef={pipTrack}
            objectFit="contain"
            style={{ width: "100%", height: "100%" }}
          />
        ) : (
          <Text numberOfLines={1} className="text-sm text-white">
            {isScreenShareEnabled ? t("live_sharing_now") : title}
          </Text>
        )}
      </View>
    );
  }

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
          {canMinimize && (
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={t("live_minimize")}
              className="h-11 w-11 items-center justify-center rounded-full bg-muted"
              onPress={async () => {
                if (!(await minimize())) toast.error(t("live_pip_failed"));
              }}
            >
              <Collapse size={22} color={theme.foreground} />
            </Pressable>
          )}
          {isDisconnected ? (
            <Button size="xs" variant="outline" onPress={onReconnect}>
              {t("common_retry")}
            </Button>
          ) : null}
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={t("live_participants")}
            onPress={() => setParticipantsOpen(true)}
            className="min-h-11 min-w-11 flex-row items-center justify-center gap-1.5 rounded-full bg-muted/60 px-2.5 py-1"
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
        onPress={() => setControlsVisible((visible) => !visible)}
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
                  borderWidth: isSpeaking ? 2 : 1,
                  borderColor: isSpeaking ? theme.success : theme.border,
                }}
              >
                <VideoTrack
                  trackRef={trackRef}
                  iosPIP={iosPip}
                  objectFit={
                    trackRef.source === Track.Source.ScreenShare
                      ? "contain"
                      : "cover"
                  }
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
                    borderWidth: isSpeaking ? 2 : 1,
                    borderColor: isSpeaking ? theme.success : theme.border,
                  }}
                >
                  <VideoTrack
                    trackRef={primary}
                    iosPIP={iosPip}
                    objectFit={
                      primary.source === Track.Source.ScreenShare
                        ? "contain"
                        : "cover"
                    }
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
                      objectFit={
                        trackRef.source === Track.Source.ScreenShare
                          ? "contain"
                          : "cover"
                      }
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

      {isScreenShareEnabled && (
        <View className="flex-row items-center justify-between gap-2 bg-muted px-3 py-1">
          <Text
            numberOfLines={2}
            className="min-w-0 flex-1 text-sm font-medium text-foreground"
          >
            {t("live_sharing_now")}
          </Text>
          <Button
            variant="destructive"
            loading={sharingBusy}
            disabled={sharingBusy}
            onPress={() => void changeSharing(false)}
          >
            {t("live_stop_screen_share")}
          </Button>
        </View>
      )}
      {(controlsVisible || orderedTracks.length === 0) && (
        <LiveControlsBar
          isHost={isHost}
          isObserver={role === "observer"}
          canPublishAudio={canPublishAudio}
          canPublishVideo={canPublishVideo}
          canPublishScreen={canPublishScreen}
          micActive={micActive}
          camActive={camActive}
          isScreenShareEnabled={isScreenShareEnabled}
          handRaised={handRaised}
          speakerOn={speakerOn}
          unreadCount={unreadCount}
          sharingBusy={
            sharingBusy || connectionState !== ConnectionState.Connected
          }
          onToggleMic={() => void toggleMic()}
          onToggleCam={() => void toggleCam()}
          onToggleScreenShare={startSharing}
          onToggleHand={() => void toggleHand()}
          onOpenDevices={() => setDeviceDialogOpen(true)}
          onOpenChat={() => setChatOpen(true)}
          onLeave={onLeave}
        />
      )}

      <LiveDeviceDialog
        visible={deviceDialogOpen}
        onClose={() => setDeviceDialogOpen(false)}
        speakerOn={speakerOn}
        onSelectSpeaker={(next) => void selectSpeaker(next)}
        facingMode={facingMode}
        onFlipCamera={canPublishVideo ? () => void flipCamera() : undefined}
      />

      {chatDrawer}

      <LiveParticipantsDrawer
        visible={participantsOpen}
        participants={participants}
        raisedHands={raisedHands}
        onClose={() => setParticipantsOpen(false)}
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
  const toast = useToast();
  const [joining, setJoining] = useState(false);
  const joiningRef = useRef(false);
  const mounted = useRef(true);
  const audioStarted = useRef(false);

  const releaseAudio = useCallback(() => {
    if (!audioStarted.current) return;
    audioStarted.current = false;
    void AudioSession.stopAudioSession().catch((error: unknown) =>
      console.warn("Could not release live audio", error),
    );
  }, []);

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      releaseAudio();
    };
  }, [releaseAudio]);

  async function join(prefs: MobileLivePreferences) {
    if (joiningRef.current) return;
    joiningRef.current = true;
    setJoining(true);
    try {
      const joinMicOn = prefs.joinMicOn && (await ensureMediaPermission("mic"));
      if (!mounted.current) return;
      const joinCamOn =
        prefs.joinCamOn && (await ensureMediaPermission("camera"));
      if (!mounted.current) return;
      if (joinMicOn !== prefs.joinMicOn || joinCamOn !== prefs.joinCamOn) {
        toast.warning(t("live_media_denied"));
      }

      // LiveKit reads the audio policy when connecting to the room.
      await AudioSession.configureAudio({
        android: {
          preferredOutputList: prefs.speakerOn
            ? ["bluetooth", "headset", "speaker", "earpiece"]
            : ["bluetooth", "headset", "earpiece", "speaker"],
          audioTypeOptions: AndroidAudioTypePresets.communication,
        },
        ios: { defaultOutput: prefs.speakerOn ? "speaker" : "earpiece" },
      });
      if (!mounted.current) return;
      await AudioSession.startAudioSession();
      audioStarted.current = true;
      if (!mounted.current) {
        releaseAudio();
        return;
      }
      setJoinedPrefs({ ...prefs, joinMicOn, joinCamOn });
    } catch {
      releaseAudio();
      if (mounted.current) toast.error(t("live_audio_failed"));
    } finally {
      joiningRef.current = false;
      if (mounted.current) setJoining(false);
    }
  }

  const activeRoom = tokenQuery.data;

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

  if (!activeRoom || (tokenQuery.isError && !joinedPrefs)) {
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
          joining={joining}
          onJoin={(prefs) => void join(prefs)}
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
        video={
          joinedPrefs.joinCamOn ? { facingMode: joinedPrefs.facingMode } : false
        }
        options={LIVE_ROOM_OPTIONS}
        onDisconnected={() => {
          if (!mounted.current) return;
          setJoinedPrefs(null);
          releaseAudio();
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
            releaseAudio();
            router.back();
          }}
        />
      </LiveKitRoom>
    </Screen>
  );
}
