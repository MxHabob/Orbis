import { useChat } from "@livekit/react-native";
import { ArrowUpCircle, XMark } from "@orbis/icons/native";
import React, { memo, useEffect, useRef, useState } from "react";
import { VirtualizedList, View } from "react-native";
import { Button } from "@/components/ui/button";
import {
  Drawer,
  DrawerContent,
  DrawerFooter,
  DrawerHeader,
  DrawerTitle,
} from "@/components/ui/drawer";
import { Input } from "@/components/ui/input";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";

type Messages = ReturnType<typeof useChat>["chatMessages"];
type Message = Messages[number];

// LiveKit supplies chronological messages. An inverted list reads the newest
// item at index zero without allocating another array on each update.
function getMessage(messages: Messages, index: number) {
  return messages[messages.length - 1 - index];
}

function messageCount(messages: Messages) {
  return messages.length;
}

function messageKey(message: Message) {
  return message.id;
}

const MessageBubble = memo(function MessageBubble({ item }: { item: Message }) {
  const { t, formatDate } = useI18n();
  const mine = item.from?.isLocal;
  return (
    <View
      className={
        mine
          ? "max-w-[85%] self-end gap-1 rounded-2xl rounded-ee-sm bg-primary px-3 py-2"
          : "max-w-[85%] self-start gap-1 rounded-2xl rounded-es-sm bg-muted px-3 py-2"
      }
    >
      {!mine && (
        <Text numberOfLines={1} className="text-xs font-bold text-foreground">
          {item.from?.name || item.from?.identity || t("live_chat")}
        </Text>
      )}
      <Text
        selectable
        className={
          mine ? "text-sm text-primary-foreground" : "text-sm text-foreground"
        }
      >
        {item.message}
      </Text>
      <Text
        className={
          mine
            ? "self-end text-xs text-primary-foreground/80"
            : "self-end text-xs text-muted-foreground"
        }
      >
        {formatDate(item.timestamp, "time")}
      </Text>
    </View>
  );
});

function renderMessage({ item }: { item: Message }) {
  return <MessageBubble item={item} />;
}

const MessageList = memo(function MessageList({
  messages,
}: {
  messages: Messages;
}) {
  const { t } = useI18n();
  return (
    <VirtualizedList
      style={{ flex: 1 }}
      inverted={messages.length > 0}
      data={messages}
      getItemCount={messageCount}
      getItem={getMessage}
      maintainVisibleContentPosition={{
        minIndexForVisible: 0,
        autoscrollToTopThreshold: 24,
      }}
      keyboardShouldPersistTaps="handled"
      keyboardDismissMode="on-drag"
      keyExtractor={messageKey}
      contentContainerStyle={{ padding: 12, gap: 8 }}
      ListEmptyComponent={
        <Text className="py-6 text-center text-sm text-muted-foreground">
          {t("live_chat_empty")}
        </Text>
      }
      renderItem={renderMessage}
    />
  );
});

interface LiveChatDrawerProps {
  visible: boolean;
  onClose: () => void;
  onUnreadChange: (count: number) => void;
}

export const LiveChatDrawer = memo(function LiveChatDrawer({
  visible,
  onClose,
  onUnreadChange,
}: LiveChatDrawerProps) {
  const { t } = useI18n();
  const theme = useTheme();
  const { chatMessages: messages, send, isSending } = useChat();
  const sending = useRef(false);
  const [failed, setFailed] = useState(false);
  const [draft, setDraft] = useState("");

  async function handleSend() {
    const trimmed = draft.trim();
    if (!trimmed || isSending || sending.current) return;
    sending.current = true;
    setFailed(false);
    try {
      await send(trimmed);
      setDraft((current) => (current === draft ? "" : current));
    } catch {
      setFailed(true);
    } finally {
      sending.current = false;
    }
  }

  const seen = useRef(0);

  useEffect(() => {
    if (visible || messages.length < seen.current)
      seen.current = messages.length;
    onUnreadChange(messages.length - seen.current);
  }, [visible, messages.length, onUnreadChange]);

  return (
    <Drawer visible={visible} onClose={onClose} snapPoints={[0.65, 0.92]}>
      <DrawerContent>
        <DrawerHeader>
          <View className="flex-row items-center justify-between">
            <DrawerTitle>{t("live_chat")}</DrawerTitle>
            <Button
              size="icon"
              variant="ghost"
              accessibilityLabel={t("common_close")}
              onPress={onClose}
            >
              <XMark size={22} color={theme.foreground} />
            </Button>
          </View>
        </DrawerHeader>
        <MessageList messages={messages} />
        <DrawerFooter>
          {failed && (
            <Text
              accessibilityRole="alert"
              className="text-sm text-destructive"
            >
              {t("live_send_failed")}
            </Text>
          )}
          <View className="flex-row items-center gap-2">
            <View className="flex-1">
              <Input
                value={draft}
                onChangeText={(value) => {
                  setDraft(value);
                  if (failed) setFailed(false);
                }}
                submitBehavior="submit"
                accessibilityLabel={t("live_chat_placeholder")}
                placeholder={t("live_chat_placeholder")}
                returnKeyType="send"
                onSubmitEditing={() => void handleSend()}
              />
            </View>
            <Button
              size="icon-lg"
              accessibilityLabel={t("live_send")}
              disabled={!draft.trim() || isSending}
              loading={isSending}
              onPress={() => void handleSend()}
            >
              <ArrowUpCircle size={26} color={theme.primaryForeground} />
            </Button>
          </View>
        </DrawerFooter>
      </DrawerContent>
    </Drawer>
  );
});
