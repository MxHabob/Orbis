import React, {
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
  useWindowDimensions,
  View,
} from "react-native";
import { useRouter } from "expo-router";
import { Trash } from "@orbis/icons/native";
import { Gesture, GestureDetector } from "react-native-gesture-handler";
import {
  Easing,
  runOnJS,
  useSharedValue,
  withSpring,
  withTiming,
} from "react-native-reanimated";
import {
  AI_SHEET_HEADER_OFFSET,
  AiSheetHeader,
} from "@/components/ai/ai-sheet-header";
import { ChatComposer } from "@/components/ai/chat-composer";
import {
  ChatMessageBubble,
  type ChatMessageItem,
} from "@/components/ai/chat-message-bubble";
import { Drawer, DrawerContent, useDrawer } from "@/components/ui/drawer";
import { EmptyState } from "@/components/ui/empty-state";
import { ListItem } from "@/components/ui/list-item";
import { LoadingIndicator } from "@/components/ui/loading-indicator";
import { Text } from "@/components/ui/text";
import { useSystemSettingsQuery } from "@/hooks/use-api-queries";
import { useTheme } from "@/hooks/use-theme";
import {
  type AiChatThread,
  isAiThreadPending,
  loadActiveAiThreadId,
  loadAiThreads,
  runAiRequestInBackground,
  saveActiveAiThreadId,
  saveAiThreads,
  subscribeAiHistory,
} from "@/lib/ai/chat-history";
import { useAuth } from "@/lib/api";
import { useI18n } from "@/lib/i18n";

interface MessagesListProps {
  listRef: React.RefObject<FlatList<ChatMessageItem> | null>;
  messages: ChatMessageItem[];
  renderMessage: ({ item }: { item: ChatMessageItem }) => React.ReactElement;
  isPending: boolean;
  thinkingLabel: string;
}

function MessagesListWithTopDismiss({
  listRef,
  messages,
  renderMessage,
  isPending,
  thinkingLabel,
}: MessagesListProps) {
  const { translateY, onClose } = useDrawer();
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
        data={messages}
        keyExtractor={(item) => item.id}
        renderItem={renderMessage}
        onScroll={handleScroll}
        scrollEventThrottle={16}
        contentContainerStyle={{
          paddingTop: AI_SHEET_HEADER_OFFSET,
          paddingHorizontal: 16,
          paddingBottom: 16,
          gap: 16,
        }}
        keyboardDismissMode="on-drag"
        keyboardShouldPersistTaps="handled"
        initialNumToRender={12}
        maxToRenderPerBatch={8}
        windowSize={7}
        removeClippedSubviews
        onContentSizeChange={() =>
          listRef.current?.scrollToEnd({ animated: true })
        }
        ListFooterComponent={
          isPending ? (
            <View className="flex-row items-center gap-two pt-one">
              <LoadingIndicator size="sm" />
              <Text className="text-xs text-muted-foreground">
                {thinkingLabel}
              </Text>
            </View>
          ) : undefined
        }
      />
    </GestureDetector>
  );
}

export default function AiChatSheetScreen() {
  const router = useRouter();
  const theme = useTheme();
  const { user } = useAuth();
  const { t, formatDate, formatNumber } = useI18n();
  const listRef = useRef<FlatList<ChatMessageItem>>(null);

  const scopeKey = `${user?.org_id ?? "default"}:${user?.id ?? "guest"}`;

  const settingsQuery = useSystemSettingsQuery();
  const isAiEnabled = settingsQuery.data?.ai?.mobile_chat_enabled !== false;

  const [visible, setVisible] = useState(true);
  const [showHistory, setShowHistory] = useState(false);
  const [threads, setThreads] = useState<AiChatThread[]>([]);
  const [activeThreadId, setActiveThreadId] = useState(
    () => `thread-${Date.now()}`,
  );
  const [messages, setMessages] = useState<ChatMessageItem[]>([]);
  const [draft, setDraft] = useState("");
  const [isPending, setIsPending] = useState(false);

  const syncFromStore = useCallback(
    async (restoreActive: boolean) => {
      const [loaded, savedActiveId] = await Promise.all([
        loadAiThreads(scopeKey),
        loadActiveAiThreadId(scopeKey),
      ]);
      setThreads(loaded);
      const targetId = restoreActive ? savedActiveId : activeThreadId;
      if (targetId) {
        const match = loaded.find((item) => item.id === targetId);
        if (match) {
          setActiveThreadId(match.id);
          setMessages(match.messages);
        }
        setIsPending(isAiThreadPending(scopeKey, targetId));
      } else {
        setIsPending(false);
      }
    },
    [activeThreadId, scopeKey],
  );

  useEffect(() => {
    let mounted = true;
    void Promise.all([
      loadAiThreads(scopeKey),
      loadActiveAiThreadId(scopeKey),
    ]).then(([loaded, savedActiveId]) => {
      if (!mounted) return;
      setThreads(loaded);
      if (savedActiveId) {
        const match = loaded.find((item) => item.id === savedActiveId);
        if (match) {
          setActiveThreadId(match.id);
          setMessages(match.messages);
        }
        setIsPending(isAiThreadPending(scopeKey, savedActiveId));
      }
    });
    const unsubscribe = subscribeAiHistory(() => {
      if (mounted) {
        void syncFromStore(false);
      }
    });
    return () => {
      mounted = false;
      unsubscribe();
    };
  }, [scopeKey, syncFromStore]);

  const handleClose = useCallback(() => {
    setVisible(false);
  }, []);

  const handleClosed = useCallback(() => {
    router.back();
  }, [router]);

  const sendPrompt = useCallback(
    async (rawText: string) => {
      const content = rawText.trim();
      if (!content || isPending) return;

      const userMsg: ChatMessageItem = {
        id: `user-${Date.now()}`,
        role: "user",
        content,
        createdAt: new Date().toISOString(),
      };

      const nextHistory = [...messages, userMsg];
      setShowHistory(false);
      setMessages(nextHistory);
      setDraft("");
      setIsPending(true);

      await runAiRequestInBackground({
        scopeKey,
        threadId: activeThreadId,
        history: nextHistory,
        errorFallback: t("common_error"),
      });
    },
    [activeThreadId, isPending, messages, scopeKey, t],
  );

  const handleSend = useCallback(() => {
    void sendPrompt(draft);
  }, [draft, sendPrompt]);

  const handleNewChat = useCallback(() => {
    setShowHistory(false);
    setActiveThreadId(`thread-${Date.now()}`);
    setMessages([]);
    setIsPending(false);
    void saveActiveAiThreadId(scopeKey, null);
  }, [scopeKey]);

  const handleSelectThread = useCallback(
    (thread: AiChatThread) => {
      setActiveThreadId(thread.id);
      setMessages(thread.messages);
      setShowHistory(false);
      setIsPending(isAiThreadPending(scopeKey, thread.id));
      void saveActiveAiThreadId(scopeKey, thread.id);
    },
    [scopeKey],
  );

  const handleDeleteThread = useCallback(
    (threadId: string) => {
      setThreads((prev) => {
        const updated = prev.filter((item) => item.id !== threadId);
        void saveAiThreads(scopeKey, updated);
        return updated;
      });
      if (threadId === activeThreadId) {
        setActiveThreadId(`thread-${Date.now()}`);
        setMessages([]);
        setIsPending(false);
        void saveActiveAiThreadId(scopeKey, null);
      }
    },
    [activeThreadId, scopeKey],
  );

  const handleRetryMessage = useCallback(
    async (assistantMsgId: string) => {
      if (isPending) return;
      const msgIndex = messages.findIndex((m) => m.id === assistantMsgId);
      if (msgIndex <= 0) return;

      const historyUpToUser = messages.slice(0, msgIndex);
      setMessages(historyUpToUser);
      setIsPending(true);

      await runAiRequestInBackground({
        scopeKey,
        threadId: activeThreadId,
        history: historyUpToUser,
        errorFallback: t("common_error"),
      });
    },
    [activeThreadId, isPending, messages, scopeKey, t],
  );

  const renderMessage = useCallback(
    ({ item }: { item: ChatMessageItem }) => (
      <ChatMessageBubble
        message={item}
        toolsLabel={t("ai_chat_tools_used")}
        copyLabel={t("ai_chat_send")}
        retryLabel={t("common_retry")}
        onRetry={(id) => void handleRetryMessage(id)}
      />
    ),
    [handleRetryMessage, t],
  );

  return (
    <Drawer
      visible={visible}
      onClose={handleClose}
      onClosed={handleClosed}
      snapPoints={[1]}
      disableContentDrag={messages.length > 0 || showHistory}
    >
      <DrawerContent showDragHandle={false} borderless>
        <View className="flex-1 bg-card">
          <AiSheetHeader
            title={showHistory ? t("ai_chat_history") : "Orbis AI"}
            isThinking={isPending}
            onLeftPress={() => setShowHistory((prev) => !prev)}
            leftLabel={
              showHistory ? t("digital_id_close") : t("ai_chat_history")
            }
            isHistoryOpen={showHistory}
            onNewChat={handleNewChat}
            newChatLabel={t("ai_chat_new")}
            canNewChat={messages.length > 0 || showHistory}
          />

          {!isAiEnabled ? (
            <View
              className="flex-1 items-center justify-center p-six"
              style={{ paddingTop: AI_SHEET_HEADER_OFFSET }}
            >
              <EmptyState title={t("ai_chat_disabled_title")} />
            </View>
          ) : showHistory ? (
            threads.length === 0 ? (
              <View
                className="flex-1 items-center justify-center p-six"
                style={{ paddingTop: AI_SHEET_HEADER_OFFSET }}
              >
                <EmptyState title={t("ai_chat_history_empty")} />
              </View>
            ) : (
              <FlatList
                data={threads}
                keyExtractor={(item) => item.id}
                keyboardDismissMode="on-drag"
                keyboardShouldPersistTaps="handled"
                contentContainerStyle={{
                  paddingTop: AI_SHEET_HEADER_OFFSET,
                  paddingHorizontal: 16,
                  paddingBottom: 16,
                }}
                renderItem={({ item }) => (
                  <ListItem
                    title={item.title}
                    subtitle={`${formatDate(item.updatedAt, "relative")} · ${formatNumber(item.messages.length)}`}
                    onPress={() => handleSelectThread(item)}
                    right={
                      <Pressable
                        accessibilityRole="button"
                        accessibilityLabel={t("ai_chat_clear")}
                        hitSlop={8}
                        onPress={() => handleDeleteThread(item.id)}
                        className="p-2"
                      >
                        <Trash size={16} color={theme.mutedForeground} />
                      </Pressable>
                    }
                  />
                )}
              />
            )
          ) : (
            <View className="flex-1 bg-card">
              {messages.length === 0 ? (
                <Pressable
                  accessible={false}
                  onPress={Keyboard.dismiss}
                  className="flex-1 bg-card"
                />
              ) : (
                <MessagesListWithTopDismiss
                  listRef={listRef}
                  messages={messages}
                  renderMessage={renderMessage}
                  isPending={isPending}
                  thinkingLabel={t("ai_chat_thinking")}
                />
              )}

              <ChatComposer
                value={draft}
                onChangeText={setDraft}
                onSend={handleSend}
                placeholder={t("ai_chat_placeholder")}
                sendLabel={t("ai_chat_send")}
                isSending={isPending}
              />
            </View>
          )}
        </View>
      </DrawerContent>
    </Drawer>
  );
}
