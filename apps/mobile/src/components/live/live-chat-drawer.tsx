import { useChat } from "@livekit/react-native";
import { ArrowUpCircle, XMark } from "@orbis/icons/native";
import { LinearGradient } from "expo-linear-gradient";
import React, {
  memo,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  FlatList,
  Keyboard,
  type NativeScrollEvent,
  type NativeSyntheticEvent,
  Pressable,
  StyleSheet,
  TextInput,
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
import { Drawer, DrawerContent, useDrawer } from "@/components/ui/drawer";
import { EmptyState } from "@/components/ui/empty-state";
import { LoadingIndicator } from "@/components/ui/loading-indicator";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";
import { participantLabel } from "@/lib/live/participant-label";

type Messages = ReturnType<typeof useChat>["chatMessages"];
type Message = Messages[number];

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

function messageKey(message: Message) {
  return message.id;
}

const LiveChatHeader = memo(function LiveChatHeader({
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
            className="rounded-full border border-border bg-card px-4 py-1.5"
          >
            <Text className="text-[13px] font-bold tracking-tight text-foreground">
              {title}
            </Text>
          </View>

          <View className="h-10 w-10" />
        </View>
      </View>
    </GestureDetector>
  );
});

const MessageBubble = memo(function MessageBubble({ item }: { item: Message }) {
  const { t, formatDate } = useI18n();
  const mine = item.from?.isLocal;

  if (mine) {
    return (
      <View className="w-full items-end">
        <View className="max-w-[82%] rounded-[18px] bg-secondary px-4 py-2.5">
          <Text
            selectable
            className="text-[15px] leading-[22px] text-foreground"
          >
            {item.message}
          </Text>
          <Text className="mt-1 self-end text-[11px] text-muted-foreground">
            {formatDate(item.timestamp, "time")}
          </Text>
        </View>
      </View>
    );
  }

  return (
    <View className="w-full items-start">
      <View className="max-w-[88%] gap-1">
        <Text
          numberOfLines={1}
          className="text-xs font-semibold text-muted-foreground"
        >
          {participantLabel(item.from, t("live_you"), t("live_participant"))}
        </Text>
        <Text selectable className="text-[15px] leading-[22px] text-foreground">
          {item.message}
        </Text>
        <Text className="text-[11px] text-muted-foreground">
          {formatDate(item.timestamp, "time")}
        </Text>
      </View>
    </View>
  );
});

function renderMessage({ item }: { item: Message }) {
  return <MessageBubble item={item} />;
}

const MessageListWithTopDismiss = memo(function MessageListWithTopDismiss({
  messages,
}: {
  messages: Messages;
}) {
  const { translateY, onClose } = useDrawer();
  const { height } = useWindowDimensions();
  const listRef = useRef<FlatList<Message> | null>(null);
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
                if (finished) runOnJS(onClose)();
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
  }, [draggingSheet, height, onClose, scrollY, translateY]);

  return (
    <GestureDetector gesture={composedGesture}>
      <FlatList
        ref={listRef}
        style={{ flex: 1 }}
        data={messages}
        keyExtractor={messageKey}
        onScroll={handleScroll}
        scrollEventThrottle={16}
        contentContainerStyle={{
          paddingTop: HEADER_OFFSET,
          paddingHorizontal: 16,
          paddingBottom: 16,
          gap: 16,
        }}
        keyboardDismissMode="on-drag"
        keyboardShouldPersistTaps="handled"
        initialNumToRender={12}
        maxToRenderPerBatch={8}
        windowSize={7}
        onContentSizeChange={() =>
          listRef.current?.scrollToEnd({ animated: true })
        }
        renderItem={renderMessage}
      />
    </GestureDetector>
  );
});

interface LiveChatDrawerProps {
  visible: boolean;
  isHost?: boolean;
  chatLocked?: boolean;
  slowModeSeconds?: number;
  onClose: () => void;
  onUnreadChange: (count: number) => void;
}

export const LiveChatDrawer = memo(function LiveChatDrawer({
  visible,
  isHost = false,
  chatLocked = false,
  slowModeSeconds = 0,
  onClose,
  onUnreadChange,
}: LiveChatDrawerProps) {
  const { t, isArabic } = useI18n();
  const theme = useTheme();
  const { chatMessages: allMessages, send, isSending } = useChat();
  const messages = useMemo(
    () => (allMessages.length > 200 ? allMessages.slice(-200) : allMessages),
    [allMessages],
  );
  const sending = useRef(false);
  const lastSentAt = useRef(0);
  const [failed, setFailed] = useState(false);
  const [slowWait, setSlowWait] = useState(false);
  const [draft, setDraft] = useState("");

  const lockedForMe = chatLocked && !isHost;
  const canSend = draft.trim().length > 0 && !isSending && !lockedForMe;

  async function handleSend() {
    const trimmed = draft.trim();
    if (!trimmed || isSending || sending.current || lockedForMe) return;
    if (!isHost && slowModeSeconds > 0) {
      const elapsed = Date.now() - lastSentAt.current;
      if (elapsed < slowModeSeconds * 1000) {
        setSlowWait(true);
        return;
      }
    }
    sending.current = true;
    setFailed(false);
    setSlowWait(false);
    try {
      await send(trimmed);
      lastSentAt.current = Date.now();
      setDraft((current) => (current === draft ? "" : current));
    } catch {
      setFailed(true);
    } finally {
      sending.current = false;
    }
  }

  const seen = useRef(0);

  useEffect(() => {
    if (visible || allMessages.length < seen.current) {
      seen.current = allMessages.length;
    }
    onUnreadChange(allMessages.length - seen.current);
  }, [visible, allMessages.length, onUnreadChange]);

  return (
    <Drawer
      visible={visible}
      onClose={onClose}
      snapPoints={[1]}
      disableContentDrag={messages.length > 0}
    >
      <DrawerContent showDragHandle={false} borderless>
        <View className="flex-1 bg-card">
          <LiveChatHeader
            title={t("live_chat")}
            closeLabel={t("digital_id_close")}
            onClose={onClose}
          />

          <View className="flex-1 bg-card">
            {messages.length === 0 ? (
              <Pressable
                accessible={false}
                onPress={Keyboard.dismiss}
                className="flex-1 items-center justify-center bg-card p-six"
                style={{ paddingTop: HEADER_OFFSET }}
              >
                <EmptyState title={t("live_chat_empty")} />
              </Pressable>
            ) : (
              <MessageListWithTopDismiss messages={messages} />
            )}

            {failed && (
              <Text
                accessibilityRole="alert"
                className="px-four pb-1 text-xs text-destructive"
              >
                {t("live_send_failed")}
              </Text>
            )}

            {slowWait && !failed && (
              <Text
                accessibilityRole="alert"
                className="px-four pb-1 text-xs text-warning"
              >
                {t("live_slow_mode_wait")}
              </Text>
            )}

            {lockedForMe ? (
              <View className="bg-card px-four pb-3 pt-1">
                <View className="items-center justify-center rounded-[24px] border border-border bg-muted px-4 py-3">
                  <Text className="text-xs font-medium text-muted-foreground">
                    {t("live_chat_locked_notice")}
                  </Text>
                </View>
              </View>
            ) : (
              <View
                className="bg-card px-four pb-2.5 pt-1"
                onAccessibilityEscape={onClose}
              >
                <View className="flex-row items-end gap-2 rounded-[24px] border border-border bg-card px-3.5 py-1.5">
                  <TextInput
                    className="min-h-[40px] max-h-28 flex-1 py-2 text-[15px] leading-5 text-foreground"
                    style={{ textAlign: isArabic ? "right" : "left" }}
                    placeholder={t("live_chat_placeholder")}
                    placeholderTextColor={theme.textMuted}
                    accessibilityLabel={t("live_chat_placeholder")}
                    value={draft}
                    onChangeText={(value) => {
                      setDraft(value);
                      if (failed) setFailed(false);
                      if (slowWait) setSlowWait(false);
                    }}
                    multiline
                    editable={!isSending}
                    returnKeyType="send"
                    submitBehavior="submit"
                    onSubmitEditing={() => {
                      if (canSend) void handleSend();
                    }}
                  />
                  <Pressable
                    accessibilityRole="button"
                    accessibilityLabel={t("live_send")}
                    disabled={!canSend}
                    onPress={() => void handleSend()}
                    className="mb-0.5 h-9 w-9 items-center justify-center rounded-full active:scale-95"
                    style={{
                      backgroundColor: canSend ? theme.primary : theme.muted,
                    }}
                  >
                    {isSending ? (
                      <LoadingIndicator
                        size="sm"
                        color={theme.primaryForeground}
                      />
                    ) : (
                      <ArrowUpCircle
                        size={22}
                        color={
                          canSend
                            ? theme.primaryForeground
                            : theme.mutedForeground
                        }
                      />
                    )}
                  </Pressable>
                </View>
              </View>
            )}
          </View>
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
