import type { useChat } from "@livekit/react-native";
import React, { useState } from "react";
import { View } from "react-native";
import { Button } from "@/components/ui/button";
import {
  Drawer,
  DrawerContent,
  DrawerFooter,
  DrawerHeader,
  DrawerScrollView,
  DrawerTitle,
} from "@/components/ui/drawer";
import { Input } from "@/components/ui/input";
import { Text } from "@/components/ui/text";
import { useI18n } from "@/lib/i18n";

export interface LiveChatDrawerProps {
  visible: boolean;
  messages: ReturnType<typeof useChat>["chatMessages"];
  isSending: boolean;
  onClose: () => void;
  onSend: (message: string) => Promise<unknown>;
}

export function LiveChatDrawer({
  visible,
  messages,
  isSending,
  onClose,
  onSend,
}: LiveChatDrawerProps) {
  const { t, formatDate } = useI18n();
  const [draft, setDraft] = useState("");

  async function handleSend() {
    const trimmed = draft.trim();
    if (!trimmed || isSending) return;
    setDraft("");
    await onSend(trimmed);
  }

  return (
    <Drawer visible={visible} onClose={onClose}>
      <DrawerContent>
        <DrawerHeader>
          <DrawerTitle>{t("live_chat")}</DrawerTitle>
        </DrawerHeader>
        <DrawerScrollView>
          <View className="gap-2.5 px-five py-four">
            {messages.length === 0 ? (
              <Text className="py-6 text-center text-xs text-muted-foreground">
                {t("live_chat_empty")}
              </Text>
            ) : (
              messages.map((msg) => (
                <View
                  key={msg.id}
                  className="gap-1 rounded-xl border border-border/60 bg-muted/40 px-3 py-2"
                >
                  <View className="flex-row items-center justify-between gap-2">
                    <Text className="text-xs font-bold text-foreground">
                      {msg.from?.name || msg.from?.identity || ""}
                    </Text>
                    <Text className="font-mono text-[10px] text-muted-foreground">
                      {formatDate(
                        new Date(msg.timestamp).toISOString(),
                        "time",
                      )}
                    </Text>
                  </View>
                  <Text className="text-sm text-foreground">{msg.message}</Text>
                </View>
              ))
            )}
          </View>
        </DrawerScrollView>
        <DrawerFooter>
          <View className="flex-row items-center gap-2">
            <View className="flex-1">
              <Input
                value={draft}
                onChangeText={setDraft}
                placeholder={t("live_chat_placeholder")}
                returnKeyType="send"
                onSubmitEditing={() => void handleSend()}
              />
            </View>
            <Button
              size="sm"
              disabled={!draft.trim()}
              loading={isSending}
              onPress={() => void handleSend()}
            >
              {t("live_send")}
            </Button>
          </View>
        </DrawerFooter>
      </DrawerContent>
    </Drawer>
  );
}
