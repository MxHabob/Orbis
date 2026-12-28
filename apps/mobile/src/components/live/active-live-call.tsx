import { configureLiveAudio, routeAudio } from "@/lib/live/audio-routing";
import {
  moderateLiveParticipant,
  muteAllLiveParticipants,
  updateLiveRoomModeration,
} from "@/lib/api/live";
import {
  AudioSession,
  LiveKitRoom,
  VideoTrack,
  registerGlobals,
  useConnectionState,
  useDataChannel,
  useRoomContext,
  useLocalParticipant,
  useParticipants,
  useTracks,
} from "@livekit/react-native";
import { Camera, Users } from "@orbis/icons/native";
import { usePathname, useRouter } from "expo-router";
import {
  DisconnectReason,
  RoomEvent,
  ConnectionQuality,
  ConnectionState,
  type LocalVideoTrack,
  Track,
} from "livekit-client";
import React, {
  useCallback,
  useEffect,
  useEffectEvent,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  Alert,
  BackHandler,
  FlatList,
  Platform,
  Pressable,
  View,
  useWindowDimensions,
} from "react-native";
import { Gesture, GestureDetector } from "react-native-gesture-handler";
import { ensureMediaPermission } from "@/lib/live/media-permission";
import { selectStageTracks } from "@/lib/live/stage-tracks";
import { useLiveBackground } from "@/lib/live/use-live-background";
import type { ActiveLiveCall } from "./live-call-provider";
import { LiveSharingStatus } from "./live-sharing-status";
import { LiveMiniCall } from "./live-mini-call";
import { useAuth } from "@/lib/api";
import { participantLabel } from "@/lib/live/participant-label";
import {
  FlipCameraIcon,
  MinimizeCallIcon,
} from "@/components/live/live-action-icons";
import { Screen } from "@/components/layout/screen";
import { LiveChatDrawer } from "@/components/live/live-chat-drawer";
import { LiveControlsBar } from "@/components/live/live-controls-bar";
import { LiveParticipantsDrawer } from "@/components/live/live-participants-drawer";
import { Badge } from "@/components/ui/badge";
import { LoadingIndicator } from "@/components/ui/loading-indicator";
import { Button } from "@/components/ui/button";
import { Text } from "@/components/ui/text";
import { useToast } from "@/components/ui/toast";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";
import {
  saveMobileLivePreferences,
  type MobileLivePreferences,
} from "@/lib/live/preferences";

const STAGE_SOURCES = [Track.Source.Camera, Track.Source.ScreenShare];
const LIVE_ROOM_OPTIONS = { adaptiveStream: true, dynacast: true };
const IOS_PIP_OPTIONS = {
  enabled: true,
  startAutomatically: true,
  preferredSize: { width: 180, height: 320 },
};

let globalsRegistered = false;
function ensureWebRtcGlobals() {
  if (!globalsRegistered) {
    registerGlobals();
    globalsRegistered = true;
  }
}

function LiveClassroomStage({
  sessionId,
  title,
  role,
  canPublishAudio: initialCanPublishAudio,
  canPublishVideo: initialCanPublishVideo,
  canPublishScreen,
  initialPreferences,
  onLeave,
  minimized,
  onMinimize,
  onRestore,
}: {
  sessionId: string;
  title: string;
  role: string;
  canPublishAudio: boolean;
  canPublishVideo: boolean;
  canPublishScreen: boolean;
  initialPreferences?: MobileLivePreferences;
  onLeave: () => void;
  minimized: boolean;
  onMinimize: () => void;
  onRestore: () => void;
}) {
  const { t, formatNumber, isArabic } = useI18n();
  const { user } = useAuth();
  const myName =
    (isArabic
      ? user?.full_name_ar || user?.full_name
      : user?.full_name || user?.full_name_ar) ?? undefined;
  const nameFor = (participant: { name?: string; isLocal: boolean }) =>
    participantLabel(participant, t("live_you"), t("live_participant"), myName);
  const theme = useTheme();
  const toast = useToast();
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
  const liveRoom = useRoomContext();
  const reportTransfer = useEffectEvent(() =>
    toast.info(t("live_transferred")),
  );
  useEffect(() => {
    function disconnected(reason?: DisconnectReason) {
      if (reason === DisconnectReason.DUPLICATE_IDENTITY) reportTransfer();
    }
    liveRoom.on(RoomEvent.Disconnected, disconnected);
    return () => {
      liveRoom.off(RoomEvent.Disconnected, disconnected);
    };
  }, [liveRoom]);
  const connectionState = useConnectionState();

  const tracks = useTracks(STAGE_SOURCES);

  const isHost = role === "host";
  const [liveCanPublishAudio, setLiveCanPublishAudio] = useState(
    initialCanPublishAudio,
  );
  const [liveCanPublishVideo, setLiveCanPublishVideo] = useState(
    initialCanPublishVideo,
  );
  const canPublishAudio =
    isHost ||
    (connectionState === ConnectionState.Connected
      ? (localParticipant.permissions?.canPublish ?? liveCanPublishAudio)
      : liveCanPublishAudio);
  const canPublishVideo =
    isHost ||
    (connectionState === ConnectionState.Connected
      ? (localParticipant.permissions?.canPublish ?? liveCanPublishVideo)
      : liveCanPublishVideo);

  const [facingMode, setFacingMode] = useState<"user" | "environment">(
    initialPreferences?.facingMode ?? "user",
  );
  const [micWanted, setMicWanted] = useState(
    initialCanPublishAudio ? (initialPreferences?.joinMicOn ?? false) : false,
  );
  const [camWanted, setCamWanted] = useState(
    initialCanPublishVideo ? (initialPreferences?.joinCamOn ?? false) : false,
  );
  const [speakerOn, setSpeakerOn] = useState(
    initialPreferences?.speakerOn ?? true,
  );
  const [audioOnlyMode, setAudioOnlyMode] = useState(false);
  const [chatLocked, setChatLocked] = useState(false);
  const [slowModeSeconds, setSlowModeSeconds] = useState(0);
  const [handRaised, setHandRaised] = useState(false);
  const handRaisedAt = useRef<number>(0);
  const [raisedHands, setRaisedHands] = useState<Record<string, number>>({});
  const [pinnedKey, setPinnedKey] = useState<string | null>(null);
  const [chatOpen, setChatOpen] = useState(false);
  const [participantsOpen, setParticipantsOpen] = useState(false);
  const [unreadCount, setUnreadCount] = useState(0);
  const [sharingBusy, setSharingBusy] = useState(false);
  const sharePending = useRef(false);
  const [controlsVisible, setControlsVisible] = useState(true);
  const [togglingCam, setTogglingCam] = useState(false);
  const [togglingMic, setTogglingMic] = useState(false);

  useEffect(() => {
    function syncMetadata(raw?: string) {
      if (!raw) return;
      try {
        const parsed = JSON.parse(raw) as {
          chatLocked?: boolean;
          slowModeSeconds?: number;
        };
        if (typeof parsed.chatLocked === "boolean") {
          setChatLocked(parsed.chatLocked);
        }
        if (typeof parsed.slowModeSeconds === "number") {
          setSlowModeSeconds(parsed.slowModeSeconds);
        }
      } catch {
        // Ignore non-JSON metadata
      }
    }
    syncMetadata(liveRoom.metadata);
    const onMetadataChanged = (metadata: string) => syncMetadata(metadata);
    const onPermissionsChanged = (
      _prev: unknown,
      participant: {
        isLocal?: boolean;
        permissions?: { canPublish?: boolean };
      },
    ) => {
      if (!participant?.isLocal) return;
      const allowed = Boolean(participant.permissions?.canPublish);
      setLiveCanPublishAudio(allowed);
      if (!allowed) {
        setLiveCanPublishVideo(false);
        setMicWanted(false);
        setCamWanted(false);
      }
      toast({
        message: allowed ? t("live_allow_speak") : t("live_revoke_speak"),
        variant: "info",
        duration: 2000,
      });
    };
    const onParticipantConnected = () => {
      if (!handRaisedAt.current) return;
      const bytes = new TextEncoder().encode(
        JSON.stringify({
          type: "hand",
          raised: true,
          ts: handRaisedAt.current,
        }),
      );
      void localParticipant
        .publishData(bytes, { reliable: true })
        .catch(() => {});
    };

    liveRoom.on(RoomEvent.RoomMetadataChanged, onMetadataChanged);
    liveRoom.on(RoomEvent.ParticipantPermissionsChanged, onPermissionsChanged);
    liveRoom.on(RoomEvent.ParticipantConnected, onParticipantConnected);
    return () => {
      liveRoom.off(RoomEvent.RoomMetadataChanged, onMetadataChanged);
      liveRoom.off(
        RoomEvent.ParticipantPermissionsChanged,
        onPermissionsChanged,
      );
      liveRoom.off(RoomEvent.ParticipantConnected, onParticipantConnected);
    };
  }, [liveRoom, localParticipant, t, toast]);

  useDataChannel((msg) => {
    try {
      const parsed = JSON.parse(new TextDecoder().decode(msg.payload)) as {
        type?: string;
        raised?: boolean;
        ts?: number;
      };
      if (parsed.type === "lower_all_hands") {
        handRaisedAt.current = 0;
        setHandRaised(false);
        setRaisedHands({});
        return;
      }
      if (parsed.type === "hand" && msg.from?.identity) {
        const senderId = msg.from.identity;
        const ts = parsed.raised === true ? (parsed.ts ?? Date.now()) : 0;
        setRaisedHands((prev) => ({
          ...prev,
          [senderId]: ts,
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
      if (connectionState === ConnectionState.Disconnected) return;
      await localParticipant.setMicrophoneEnabled(next);
      toast({
        message: next ? t("prejoin_mic_on") : t("prejoin_mic_off"),
        variant: "info",
        duration: 1500,
      });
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
      if (connectionState === ConnectionState.Disconnected) return;
      if (next) {
        await localParticipant.setCameraEnabled(true, { facingMode });
      } else {
        await localParticipant.setCameraEnabled(false);
      }
      toast({
        message: next ? t("prejoin_cam_on") : t("prejoin_cam_off"),
        variant: "info",
        duration: 1500,
      });
    } catch (err) {
      setCamWanted(!next);
      toast.error(err instanceof Error ? err.message : t("common_error"));
    } finally {
      setTogglingCam(false);
    }
  }

  async function flipCamera() {
    const nextFacing = facingMode === "user" ? "environment" : "user";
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
      setFacingMode(nextFacing);
      toast({
        message: t("live_flip_camera"),
        variant: "info",
        duration: 1500,
      });
      void saveMobileLivePreferences({
        facingMode: nextFacing,
        speakerOn,
      });
    } catch (err) {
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
      toast({
        message: enabled ? t("live_screen_share") : t("live_stop_screen_share"),
        variant: "info",
        duration: 1500,
      });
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

  const routingAudio = useRef(false);
  async function selectSpeaker(next: boolean) {
    if (routingAudio.current) return;
    routingAudio.current = true;
    try {
      await routeAudio(next);
      setSpeakerOn(next);
      toast({
        message: next ? t("live_speaker") : t("live_earpiece"),
        variant: "info",
        duration: 1500,
      });
      await saveMobileLivePreferences({
        facingMode,
        speakerOn: next,
      });
    } catch {
      toast.error(t("live_audio_failed"));
    } finally {
      routingAudio.current = false;
    }
  }

  async function toggleHand() {
    const next = !handRaised;
    const ts = next ? Date.now() : 0;
    handRaisedAt.current = ts;
    setHandRaised(next);
    setRaisedHands((prev) => ({
      ...prev,
      [localParticipant.identity]: ts,
    }));
    const bytes = new TextEncoder().encode(
      JSON.stringify({ type: "hand", raised: next, ts }),
    );
    await localParticipant.publishData(bytes, { reliable: true });
    toast({
      message: next ? t("live_raise_hand") : t("live_lower_hand"),
      variant: "info",
      duration: 1500,
    });
  }

  async function handleMuteAll() {
    try {
      await muteAllLiveParticipants(sessionId);
      toast.info(t("live_mute_all"));
    } catch {
      toast.error(t("common_error"));
    }
  }

  async function handleLowerAllHands() {
    handRaisedAt.current = 0;
    setHandRaised(false);
    setRaisedHands({});
    const bytes = new TextEncoder().encode(
      JSON.stringify({ type: "lower_all_hands" }),
    );
    await localParticipant.publishData(bytes, { reliable: true });
    toast.info(t("live_lower_all_hands"));
  }

  async function handleToggleChatLock() {
    const next = !chatLocked;
    try {
      const updated = await updateLiveRoomModeration(sessionId, {
        chat_locked: next,
        slow_mode_seconds: slowModeSeconds,
      });
      setChatLocked(updated.chat_locked);
      setSlowModeSeconds(updated.slow_mode_seconds);
      toast.info(
        updated.chat_locked ? t("live_lock_chat") : t("live_unlock_chat"),
      );
    } catch {
      toast.error(t("common_error"));
    }
  }

  async function handleToggleParticipantMic(identity: string, allow: boolean) {
    try {
      await moderateLiveParticipant(sessionId, {
        identity,
        can_publish_audio: allow,
        can_publish_video: false,
      });
      toast.info(allow ? t("live_allow_speak") : t("live_revoke_speak"));
    } catch {
      toast.error(t("common_error"));
    }
  }

  async function handleRemoveParticipant(identity: string) {
    try {
      await moderateLiveParticipant(sessionId, { identity, remove: true });
      toast.info(t("live_remove_participant"));
    } catch {
      toast.error(t("common_error"));
    }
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
  const raisedCount = Object.values(raisedHands).filter((ts) => ts > 0).length;
  const isReconnecting = connectionState === ConnectionState.Reconnecting;
  const isDisconnected = connectionState === ConnectionState.Disconnected;

  const { orderedTracks, pipTrack } = useMemo(() => {
    const base = selectStageTracks(tracks, pinnedKey, camActive);
    if (!pinnedKey && base.orderedTracks.length > 1) {
      const hasShare =
        base.orderedTracks[0]?.source === Track.Source.ScreenShare;
      if (!hasShare) {
        const speakerIdx = base.orderedTracks.findIndex(
          (tr) => !tr.participant.isLocal && tr.participant.isSpeaking,
        );
        if (speakerIdx > 0) {
          const next = [...base.orderedTracks];
          const [speaker] = next.splice(speakerIdx, 1);
          next.unshift(speaker);
          return { orderedTracks: next, pipTrack: base.pipTrack };
        }
      }
    }
    return base;
  }, [tracks, pinnedKey, camActive]);

  const hasVideo = !audioOnlyMode && orderedTracks.length > 0;
  const waitingForVideo = !hasVideo && !isScreenShareEnabled;
  const allowPip =
    !sharingBusy && (minimized || (!chatOpen && !participantsOpen));
  const pipTarget = minimized ? pipTrack : orderedTracks[0];
  const iosPip =
    Platform.OS === "ios" &&
    allowPip &&
    pipTarget &&
    !pipTarget.participant.isLocal
      ? IOS_PIP_OPTIONS
      : undefined;
  const { inPip } = useLiveBackground({
    connected: connectionState === ConnectionState.Connected || isReconnecting,
    speaker: speakerOn,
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

  const showControls = controlsVisible || !hasVideo;
  const edgeSwipeGesture = useMemo(
    () =>
      Gesture.Pan()
        .activeOffsetX([-24, 24])
        .failOffsetY([-20, 20])
        .runOnJS(true)
        .onEnd((event) => {
          if (Math.abs(event.translationX) < 28) return;
          const swipeFromBarSide = isArabic
            ? event.translationX < 0
            : event.translationX > 0;
          setControlsVisible(swipeFromBarSide);
        }),
    [isArabic],
  );

  function collapseCall() {
    setChatOpen(false);
    setParticipantsOpen(false);
    setControlsVisible(true);
    onMinimize();
  }

  const chatDrawer = (
    <LiveChatDrawer
      key="live-chat"
      visible={chatOpen && !inPip && !minimized}
      isHost={isHost}
      chatLocked={chatLocked}
      slowModeSeconds={slowModeSeconds}
      onUnreadChange={setUnreadCount}
      onClose={closeChat}
    />
  );

  if (minimized || inPip) {
    const preview = (
      <View className="flex-1 items-center justify-center bg-black">
        {pipTrack ? (
          <VideoTrack
            trackRef={pipTrack}
            iosPIP={iosPip}
            objectFit={
              pipTrack.source === Track.Source.ScreenShare ? "contain" : "cover"
            }
            mirror={
              pipTrack.participant.isLocal &&
              pipTrack.source === Track.Source.Camera &&
              facingMode === "user"
            }
            style={{ width: "100%", height: "100%" }}
          />
        ) : (
          <View className="h-14 w-14 items-center justify-center rounded-full bg-white/15">
            <Users size={26} color="white" />
          </View>
        )}
      </View>
    );
    return (
      <>
        {chatDrawer}
        {inPip ? (
          <View className="absolute inset-0 bg-black" accessibilityViewIsModal>
            {preview}
          </View>
        ) : (
          <LiveMiniCall
            title={title}
            onRestore={onRestore}
            onLeave={onLeave}
            muted={!micActive}
            onToggleMic={canPublishAudio ? () => void toggleMic() : undefined}
            onStopSharing={
              isScreenShareEnabled ? () => void changeSharing(false) : undefined
            }
          >
            {preview}
          </LiveMiniCall>
        )}
      </>
    );
  }

  return (
    <>
      {chatDrawer}
      <View className="absolute inset-0 bg-black" accessibilityViewIsModal>
        <Screen>
          <View className="flex-row items-center justify-between gap-2 px-four py-2">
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
                className="flex-1 text-base font-semibold text-foreground"
              >
                {isDisconnected
                  ? t("live_disconnected")
                  : isReconnecting
                    ? t("live_reconnecting")
                    : title}
              </Text>
            </View>

            <View className="flex-row items-center gap-1.5">
              {!isHost && (
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel={
                    audioOnlyMode
                      ? t("live_video_enabled")
                      : t("live_audio_only")
                  }
                  onPress={() => {
                    const next = !audioOnlyMode;
                    setAudioOnlyMode(next);
                    toast({
                      message: next
                        ? t("live_audio_only")
                        : t("live_video_enabled"),
                      variant: "info",
                      duration: 1500,
                    });
                  }}
                  className="h-[44px] w-[44px] items-center justify-center rounded-full active:opacity-70"
                  style={{
                    backgroundColor: audioOnlyMode
                      ? theme.primary
                      : theme.muted,
                  }}
                >
                  <Camera
                    size={20}
                    color={
                      audioOnlyMode ? theme.primaryForeground : theme.foreground
                    }
                  />
                  {audioOnlyMode ? (
                    <View
                      className="absolute h-0.5 w-5 -rotate-45"
                      style={{ backgroundColor: theme.primaryForeground }}
                    />
                  ) : null}
                </Pressable>
              )}
              {canPublishVideo && isCameraEnabled && (
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel={t("live_flip_camera")}
                  disabled={
                    togglingCam || connectionState !== ConnectionState.Connected
                  }
                  onPress={() => void flipCamera()}
                  className="h-[44px] w-[44px] items-center justify-center rounded-full bg-muted active:opacity-70"
                >
                  <FlipCameraIcon color={theme.foreground} />
                </Pressable>
              )}
              <Pressable
                accessibilityRole="button"
                accessibilityLabel={t("live_minimize")}
                className="h-[44px] w-[44px] items-center justify-center rounded-full bg-muted active:opacity-70"
                onPress={collapseCall}
              >
                <MinimizeCallIcon color={theme.foreground} />
              </Pressable>
              <Pressable
                accessibilityRole="button"
                accessibilityLabel={t("live_participants")}
                onPress={() => setParticipantsOpen(true)}
                className="min-h-[44px] min-w-[44px] flex-row items-center justify-center gap-1.5 rounded-full bg-muted px-3 py-1 active:opacity-70"
              >
                {isHost && raisedCount > 0 ? (
                  <Badge size="sm" variant="warning">
                    {formatNumber(raisedCount)}
                  </Badge>
                ) : null}
                <Users size={19} color={theme.foreground} />
                <Text className="text-sm font-semibold text-foreground">
                  {formatNumber(participants.length)}
                </Text>
              </Pressable>
            </View>
          </View>

          <GestureDetector gesture={edgeSwipeGesture}>
            <View className="relative flex-1 overflow-hidden bg-background">
              {hasVideo && (
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel={title}
                  onPress={() => setControlsVisible((visible) => !visible)}
                  className="flex-1 px-four py-2"
                >
                  {orderedTracks.length === 1 ? (
                    (() => {
                      const trackRef = orderedTracks[0];
                      const key = `${trackRef.participant.identity}-${trackRef.source}`;
                      const isSpeaking = trackRef.participant.isSpeaking;
                      const label = nameFor(trackRef.participant);
                      return (
                        <View
                          key={key}
                          className="flex-1 overflow-hidden rounded-xl bg-black"
                          style={{
                            borderWidth: isSpeaking ? 2 : 0,
                            borderColor: theme.success,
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
                          <View className="absolute bottom-2.5 start-2.5 max-w-[90%] rounded-md bg-black/60 px-2 py-0.5">
                            <Text
                              numberOfLines={1}
                              className="text-xs font-medium text-white"
                            >
                              {label}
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
                        const label = nameFor(primary.participant);
                        return (
                          <Pressable
                            key={key}
                            onPress={() =>
                              setPinnedKey((prev) =>
                                prev === key ? null : key,
                              )
                            }
                            className="flex-1 overflow-hidden rounded-xl bg-black"
                            style={{
                              borderWidth: isSpeaking ? 2 : 0,
                              borderColor: theme.success,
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
                            <View className="absolute bottom-2.5 start-2.5 max-w-[90%] rounded-md bg-black/60 px-2 py-0.5">
                              <Text
                                numberOfLines={1}
                                className="text-xs font-medium text-white"
                              >
                                {label}
                              </Text>
                            </View>
                          </Pressable>
                        );
                      })()}

                      {/* Secondary Track Strip (virtualized for large 250+ rooms) */}
                      <FlatList
                        horizontal={!(isLandscape || isTablet)}
                        data={orderedTracks.slice(1)}
                        keyExtractor={(trackRef) =>
                          `${trackRef.participant.identity}-${trackRef.source}`
                        }
                        showsHorizontalScrollIndicator={false}
                        showsVerticalScrollIndicator={false}
                        initialNumToRender={4}
                        maxToRenderPerBatch={4}
                        windowSize={3}
                        removeClippedSubviews
                        style={
                          isLandscape || isTablet
                            ? { width: isTablet ? 200 : 156, flexGrow: 0 }
                            : { height: isCompact ? 104 : 124, flexGrow: 0 }
                        }
                        contentContainerStyle={{ gap: 8 }}
                        renderItem={({ item: trackRef }) => {
                          const key = `${trackRef.participant.identity}-${trackRef.source}`;
                          const isSpeaking = trackRef.participant.isSpeaking;
                          const label = nameFor(trackRef.participant);
                          return (
                            <Pressable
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
                                borderWidth: isSpeaking ? 2 : 0,
                                borderColor: theme.success,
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
                              <View className="absolute bottom-1.5 start-1.5 max-w-[90%] rounded bg-black/60 px-1.5 py-0.5">
                                <Text
                                  numberOfLines={1}
                                  className="text-[11px] font-medium text-white"
                                >
                                  {label}
                                </Text>
                              </View>
                            </Pressable>
                          );
                        }}
                      />
                    </View>
                  )}
                </Pressable>
              )}

              {waitingForVideo && (
                <View className="flex-1 items-center justify-center gap-4 px-four">
                  {sharingBusy || isReconnecting ? (
                    <LoadingIndicator size="md" />
                  ) : (
                    <>
                      <Users size={40} color={theme.mutedForeground} />
                      <Text className="text-center text-base text-muted-foreground">
                        {isHost ? t("live_no_video") : t("live_waiting_stream")}
                      </Text>
                    </>
                  )}
                </View>
              )}

              {isScreenShareEnabled && (
                <LiveSharingStatus
                  hasVideo={hasVideo}
                  busy={sharingBusy}
                  onStop={() => void changeSharing(false)}
                />
              )}
              <LiveControlsBar
                visible={showControls}
                initialDock={initialPreferences?.controlsDock}
                initialRatioY={initialPreferences?.controlsRatioY}
                onDockChange={(controlsDock, controlsRatioY) =>
                  void saveMobileLivePreferences({
                    facingMode,
                    speakerOn,
                    controlsDock,
                    controlsRatioY,
                  })
                }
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
                onToggleSpeaker={() => void selectSpeaker(!speakerOn)}
                onOpenChat={() => setChatOpen(true)}
                onLeave={onLeave}
              />
            </View>
          </GestureDetector>

          <LiveParticipantsDrawer
            visible={participantsOpen}
            localName={myName}
            participants={participants}
            raisedHands={raisedHands}
            isHost={isHost}
            chatLocked={chatLocked}
            onMuteAll={() => void handleMuteAll()}
            onLowerAllHands={() => void handleLowerAllHands()}
            onToggleChatLock={() => void handleToggleChatLock()}
            onToggleParticipantMic={(identity, allow) =>
              void handleToggleParticipantMic(identity, allow)
            }
            onRemoveParticipant={(identity) =>
              void handleRemoveParticipant(identity)
            }
            onClose={() => setParticipantsOpen(false)}
          />
        </Screen>
      </View>
    </>
  );
}

export default function ActiveCall({
  call,
  end,
}: {
  call: ActiveLiveCall;
  end: () => void;
}) {
  const { room, prefs, sessionId, title } = call;
  const { t } = useI18n();
  const toast = useToast();
  const router = useRouter();
  const path = usePathname();
  // Only the presentation changes while the router navigates. The room stays mounted.
  const minimized = path !== "/live/" + sessionId;
  const [ready, setReady] = useState(false);
  const connectedOnce = useRef(false);
  const reportJoinFailure = useCallback(() => {
    if (!connectedOnce.current) end();
  }, [end]);
  const reportAudioFailure = useEffectEvent(() =>
    toast.error(t("live_audio_failed")),
  );
  const markConnected = useCallback(() => {
    connectedOnce.current = true;
  }, []);
  const video = useMemo(
    () => (prefs.joinCamOn ? { facingMode: prefs.facingMode } : false),
    [prefs],
  );
  const minimize = useCallback(() => {
    if (router.canGoBack()) router.back();
    else router.replace("/(app)/live");
  }, [router]);

  useEffect(() => {
    if (minimized) return;
    const back = BackHandler.addEventListener("hardwareBackPress", () => {
      minimize();
      return true;
    });
    return () => back.remove();
  }, [minimize, minimized]);

  useEffect(() => {
    let current = true;
    async function prepare() {
      await configureLiveAudio(prefs.speakerOn);
      if (!current) return;
      await AudioSession.startAudioSession();
      if (current) setReady(true);
    }
    void prepare().catch(() => {
      if (!current) return;
      reportAudioFailure();
      end();
    });
    return () => {
      current = false;
      void AudioSession.stopAudioSession().catch((error: unknown) =>
        console.warn("Could not release live audio", error),
      );
    };
  }, [prefs, end]);

  if (!ready) {
    if (minimized) return null;
    return (
      <View className="absolute inset-0 items-center justify-center gap-4 bg-background">
        <LoadingIndicator size="lg" />
        <Button variant="outline" onPress={end}>
          {t("common_cancel")}
        </Button>
      </View>
    );
  }
  ensureWebRtcGlobals();
  return (
    <LiveKitRoom
      serverUrl={room.server_url}
      token={room.token}
      connect
      audio={prefs.joinMicOn}
      video={video}
      options={LIVE_ROOM_OPTIONS}
      onConnected={markConnected}
      onDisconnected={end}
      onError={reportJoinFailure}
    >
      <LiveClassroomStage
        sessionId={sessionId}
        title={title}
        role={room.role}
        canPublishAudio={room.can_publish_audio ?? room.role === "host"}
        canPublishVideo={room.can_publish_video ?? room.role === "host"}
        canPublishScreen={room.can_publish_screen ?? room.role === "host"}
        initialPreferences={prefs}
        minimized={minimized}
        onMinimize={minimize}
        onRestore={() =>
          router.push({
            pathname: "/(app)/live/[sessionId]",
            params: { sessionId, title },
          })
        }
        onLeave={() => {
          end();
          if (!minimized) minimize();
        }}
      />
    </LiveKitRoom>
  );
}
