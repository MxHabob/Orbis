import { XMark } from "@orbis/icons/native";
import { LinearGradient } from "expo-linear-gradient";
import type { Participant } from "livekit-client";
import React, { memo, useCallback, useMemo, useState } from "react";
import {
  FlatList,
  type NativeScrollEvent,
  type NativeSyntheticEvent,
  Pressable,
  StyleSheet,
  useWindowDimensions,
  View,
} from "react-native";
import { Gesture, GestureDetector } from "react-native-gesture-handler";
import {
  Easing,
  runOnJS,
  useSharedValue,
  withSpring,
  withTiming,
} from "react-native-reanimated";
import { Avatar } from "@/components/ui/avatar";
import { Badge } from "@/components/ui/badge";
import { Drawer, DrawerContent, useDrawer } from "@/components/ui/drawer";
import { SearchInput } from "@/components/ui/search-input";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";
import { participantLabel } from "@/lib/live/participant-label";

export interface LiveParticipantsDrawerProps {
  visible: boolean;
  localName?: string;
  participants: Participant[];
  raisedHands: Record<string, number>;
  isHost?: boolean;
  chatLocked?: boolean;
  onMuteAll?: () => void;
  onLowerAllHands?: () => void;
  onToggleChatLock?: () => void;
  onToggleParticipantMic?: (identity: string, allow: boolean) => void;
  onRemoveParticipant?: (identity: string) => void;
  onClose: () => void;
}

interface ParticipantEntry {
  participant: Participant;
  displayName: string;
  raisedAt: number | null;
}

const HEADER_OFFSET = 76;
const HEADER_LOCATIONS = [0.0, 0.25, 0.55, 0.8, 0.94, 1.0] as const;

function buildCardOverlayColors(hex: string): [string, string, ...string[]] {
  const clean = hex.startsWith("#") ? hex.slice(1) : "ffffff";
  const full =
    clean.length === 3
      ? clean
          .split("")
          .map((c) => c + c)
          .join("")
      : clean.length === 6
        ? clean
        : "ffffff";
  return [
    `#${full}ff`,
    `#${full}f2`,
    `#${full}d9`,
    `#${full}99`,
    `#${full}33`,
    `#${full}00`,
  ];
}

const ParticipantsHeader = memo(function ParticipantsHeader({
  title,
  closeLabel,
  onClose,
}: {
  title: string;
  closeLabel: string;
  onClose: () => void;
}) {
  const theme = useTheme();
  const { createPanGesture } = useDrawer();
  const pan = useMemo(() => createPanGesture(), [createPanGesture]);
  const overlayColors = useMemo(
    () => buildCardOverlayColors(theme.card),
    [theme.card],
  );

  return (
    <GestureDetector gesture={pan}>
      <View
        collapsable={false}
        pointerEvents="box-none"
        style={styles.floatingHeader}
        className="px-four pb-3 pt-2"
      >
        <LinearGradient
          pointerEvents="none"
          colors={overlayColors}
          locations={[...HEADER_LOCATIONS]}
          style={StyleSheet.absoluteFill}
        />

        <View className="items-center pb-1.5">
          <View className="h-1 w-9 rounded-full bg-border" />
        </View>

        <View
          pointerEvents="box-none"
          className="flex-row items-center justify-between"
        >
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={closeLabel}
            onPress={onClose}
            className="h-10 w-10 items-center justify-center rounded-full border border-border bg-card active:scale-95"
          >
            <XMark size={18} color={theme.foreground} />
          </Pressable>

          <View
            pointerEvents="none"
            className="max-w-[70%] rounded-full border border-border bg-card px-4 py-1.5"
          >
            <Text
              numberOfLines={1}
              className="text-[13px] font-bold tracking-tight text-foreground"
            >
              {title}
            </Text>
          </View>

          <View className="h-10 w-10" />
        </View>
      </View>
    </GestureDetector>
  );
});

const ParticipantRow = memo(function ParticipantRow({
  item,
  isHost,
  speakingLabel,
  micLabel,
  muteLabel,
  raisedLabel,
  allowSpeakLabel,
  revokeSpeakLabel,
  removeLabel,
  successColor,
  onToggleMic,
  onRemove,
}: {
  item: ParticipantEntry;
  isHost: boolean;
  speakingLabel: string;
  micLabel: string;
  muteLabel: string;
  raisedLabel: string;
  allowSpeakLabel: string;
  revokeSpeakLabel: string;
  removeLabel: string;
  successColor: string;
  onToggleMic?: (identity: string, allow: boolean) => void;
  onRemove?: (identity: string) => void;
}) {
  const { participant, displayName, raisedAt } = item;
  const canSpeak = participant.permissions?.canPublish ?? false;

  return (
    <View className="flex-row flex-wrap items-center justify-between gap-2 rounded-2xl px-2 py-2.5">
      <View className="min-w-0 flex-1 flex-row items-center gap-2.5">
        <Avatar name={displayName} size={38} />
        <View className="min-w-0 flex-1">
          <Text
            numberOfLines={1}
            className="text-sm font-semibold text-foreground"
          >
            {displayName}
          </Text>
          <Text className="text-xs text-muted-foreground">
            {participant.isSpeaking
              ? speakingLabel
              : participant.isMicrophoneEnabled
                ? micLabel
                : muteLabel}
          </Text>
        </View>
      </View>

      <View className="flex-row items-center gap-1.5">
        {raisedAt !== null ? (
          <Badge size="sm" variant="warning">
            {raisedLabel}
          </Badge>
        ) : null}
        {participant.isSpeaking ? (
          <View
            className="h-2.5 w-2.5 rounded-full"
            style={{ backgroundColor: successColor }}
          />
        ) : null}
        {isHost && !participant.isLocal ? (
          <View className="flex-row items-center gap-1">
            {onToggleMic ? (
              <Pressable
                accessibilityRole="button"
                onPress={() => onToggleMic(participant.identity, !canSpeak)}
                className="min-h-8 justify-center rounded-full border border-border bg-secondary px-2.5 py-1 active:opacity-70"
              >
                <Text className="text-[11px] font-medium text-foreground">
                  {canSpeak ? revokeSpeakLabel : allowSpeakLabel}
                </Text>
              </Pressable>
            ) : null}
            {onRemove ? (
              <Pressable
                accessibilityRole="button"
                onPress={() => onRemove(participant.identity)}
                className="min-h-8 justify-center rounded-full border border-destructive/30 bg-destructive/10 px-2.5 py-1 active:opacity-70"
              >
                <Text className="text-[11px] font-medium text-destructive">
                  {removeLabel}
                </Text>
              </Pressable>
            ) : null}
          </View>
        ) : null}
      </View>
    </View>
  );
});

function ParticipantsFlatList({
  entries,
  listHeader,
  isHost,
  onToggleParticipantMic,
  onRemoveParticipant,
  onClose,
}: {
  entries: ParticipantEntry[];
  listHeader: React.ReactElement;
  isHost: boolean;
  onToggleParticipantMic?: (identity: string, allow: boolean) => void;
  onRemoveParticipant?: (identity: string) => void;
  onClose: () => void;
}) {
  const { t } = useI18n();
  const theme = useTheme();
  const { translateY, onClose: closeDrawer } = useDrawer();
  const { height } = useWindowDimensions();
  const scrollY = useSharedValue(0);
  const draggingSheet = useSharedValue(false);

  const handleScroll = useCallback(
    (event: NativeSyntheticEvent<NativeScrollEvent>) => {
      scrollY.set(event.nativeEvent.contentOffset.y);
    },
    [scrollY],
  );

  const composedGesture = useMemo(() => {
    const nativeScroll = Gesture.Native();
    const pullDownToClose = Gesture.Pan()
      .activeOffsetY(10)
      .failOffsetX([-20, 20])
      .onStart(() => {
        draggingSheet.set(scrollY.value <= 2);
      })
      .onUpdate((event) => {
        if (
          !draggingSheet.value &&
          scrollY.value <= 2 &&
          event.translationY > 0
        ) {
          draggingSheet.set(true);
        }
        if (draggingSheet.value && event.translationY > 0) {
          translateY.set(event.translationY);
        }
      })
      .onEnd((event) => {
        if (!draggingSheet.value) return;
        draggingSheet.set(false);
        if (event.translationY > height * 0.18 || event.velocityY > 650) {
          translateY.set(
            withTiming(
              height,
              { duration: 160, easing: Easing.in(Easing.cubic) },
              (finished) => {
                if (finished) runOnJS(closeDrawer)();
              },
            ),
          );
        } else {
          translateY.set(
            withSpring(0, {
              damping: 32,
              stiffness: 380,
              mass: 0.5,
              overshootClamping: true,
            }),
          );
        }
      });

    return Gesture.Simultaneous(nativeScroll, pullDownToClose);
  }, [closeDrawer, draggingSheet, height, scrollY, translateY]);

  const speakingLabel = t("live_speaking");
  const micLabel = t("live_mic");
  const muteLabel = t("live_mute");
  const raisedLabel = t("live_hand_raised");
  const allowSpeakLabel = t("live_allow_speak");
  const revokeSpeakLabel = t("live_revoke_speak");
  const removeLabel = t("live_remove_participant");

  const renderItem = useCallback(
    ({ item }: { item: ParticipantEntry }) => (
      <ParticipantRow
        item={item}
        isHost={isHost}
        speakingLabel={speakingLabel}
        micLabel={micLabel}
        muteLabel={muteLabel}
        raisedLabel={raisedLabel}
        allowSpeakLabel={allowSpeakLabel}
        revokeSpeakLabel={revokeSpeakLabel}
        removeLabel={removeLabel}
        successColor={theme.success}
        onToggleMic={onToggleParticipantMic}
        onRemove={onRemoveParticipant}
      />
    ),
    [
      allowSpeakLabel,
      isHost,
      micLabel,
      muteLabel,
      onRemoveParticipant,
      onToggleParticipantMic,
      raisedLabel,
      removeLabel,
      revokeSpeakLabel,
      speakingLabel,
      theme.success,
    ],
  );

  return (
    <GestureDetector gesture={composedGesture}>
      <FlatList
        data={entries}
        keyExtractor={(item) => item.participant.identity}
        renderItem={renderItem}
        ListHeaderComponent={listHeader}
        onScroll={handleScroll}
        scrollEventThrottle={16}
        keyboardDismissMode="on-drag"
        keyboardShouldPersistTaps="handled"
        initialNumToRender={16}
        maxToRenderPerBatch={12}
        windowSize={7}
        removeClippedSubviews
        contentContainerStyle={{
          paddingTop: HEADER_OFFSET,
          paddingHorizontal: 16,
          paddingBottom: 24,
        }}
        onAccessibilityEscape={onClose}
      />
    </GestureDetector>
  );
}

export const LiveParticipantsDrawer = memo(function LiveParticipantsDrawer({
  visible,
  participants,
  localName,
  raisedHands,
  isHost = false,
  chatLocked = false,
  onMuteAll,
  onLowerAllHands,
  onToggleChatLock,
  onToggleParticipantMic,
  onRemoveParticipant,
  onClose,
}: LiveParticipantsDrawerProps) {
  const { t, formatNumber } = useI18n();
  const [query, setQuery] = useState("");

  const raisedCount = useMemo(
    () => Object.values(raisedHands).filter((ts) => ts > 0).length,
    [raisedHands],
  );

  const entries = useMemo(() => {
    if (!visible) return [];
    const normalizedQuery = query.trim().toLowerCase();
    const mapped: ParticipantEntry[] = [];
    for (const p of participants) {
      const displayName = participantLabel(
        p,
        t("live_you"),
        t("live_participant"),
        localName,
      );
      if (
        normalizedQuery &&
        !displayName.toLowerCase().includes(normalizedQuery)
      ) {
        continue;
      }
      const ts = raisedHands[p.identity];
      mapped.push({
        participant: p,
        displayName,
        raisedAt: ts && ts > 0 ? ts : null,
      });
    }
    mapped.sort((a, b) => {
      if (a.raisedAt !== null && b.raisedAt !== null) {
        return a.raisedAt - b.raisedAt;
      }
      if (a.raisedAt !== null) return -1;
      if (b.raisedAt !== null) return 1;
      if (a.participant.isSpeaking !== b.participant.isSpeaking) {
        return a.participant.isSpeaking ? -1 : 1;
      }
      if (a.participant.isLocal !== b.participant.isLocal) {
        return a.participant.isLocal ? -1 : 1;
      }
      return a.displayName.localeCompare(b.displayName);
    });
    return mapped;
  }, [localName, participants, query, raisedHands, t, visible]);

  const listHeader = (
    <View className="gap-2.5 pb-2">
      {isHost ? (
        <View className="flex-row flex-wrap items-center gap-2">
          {onMuteAll ? (
            <Pressable
              accessibilityRole="button"
              onPress={onMuteAll}
              className="rounded-full border border-border bg-secondary px-3 py-1.5 active:opacity-75"
            >
              <Text className="text-xs font-semibold text-foreground">
                {t("live_mute_all")}
              </Text>
            </Pressable>
          ) : null}
          {onLowerAllHands && raisedCount > 0 ? (
            <Pressable
              accessibilityRole="button"
              onPress={onLowerAllHands}
              className="rounded-full border border-border bg-secondary px-3 py-1.5 active:opacity-75"
            >
              <Text className="text-xs font-semibold text-foreground">
                {t("live_lower_all_hands")}
              </Text>
            </Pressable>
          ) : null}
          {onToggleChatLock ? (
            <Pressable
              accessibilityRole="button"
              onPress={onToggleChatLock}
              className="rounded-full border border-border bg-secondary px-3 py-1.5 active:opacity-75"
            >
              <Text className="text-xs font-semibold text-foreground">
                {chatLocked ? t("live_unlock_chat") : t("live_lock_chat")}
              </Text>
            </Pressable>
          ) : null}
        </View>
      ) : null}

      <SearchInput
        value={query}
        onChangeText={setQuery}
        onClear={() => setQuery("")}
        placeholder={t("common_search")}
      />
    </View>
  );

  return (
    <Drawer visible={visible} onClose={onClose} snapPoints={[0.75]}>
      <DrawerContent showDragHandle={false} borderless>
        <View className="flex-1 bg-card">
          <ParticipantsHeader
            title={`${t("live_participants")} (${formatNumber(participants.length)})`}
            closeLabel={t("digital_id_close")}
            onClose={onClose}
          />

          {visible ? (
            <ParticipantsFlatList
              entries={entries}
              listHeader={listHeader}
              isHost={isHost}
              onToggleParticipantMic={onToggleParticipantMic}
              onRemoveParticipant={onRemoveParticipant}
              onClose={onClose}
            />
          ) : null}
        </View>
      </DrawerContent>
    </Drawer>
  );
});

const styles = StyleSheet.create({
  floatingHeader: {
    position: "absolute",
    top: 0,
    left: 0,
    right: 0,
    zIndex: 20,
    elevation: 20,
  },
});
