/**
 * @module @orbis/mobile/components/ai/chat-composer
 *
 * Reusable Notion-AI-style 2-row rounded composer inside the sheet.
 */

import React from "react";
import { Pressable, TextInput, View } from "react-native";
import { ArrowRight, Plus, ShieldCheck } from "@orbis/icons/native";
import { LoadingIndicator } from "@/components/ui/loading-indicator";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";

export interface ChatComposerProps {
  value: string;
  onChangeText: (text: string) => void;
  onSend: () => void;
  placeholder: string;
  sendLabel: string;
  isSending: boolean;
  modeLabel?: string;
  onAddPress?: () => void;
  leftActions?: React.ReactNode;
}

export const ChatComposer = React.memo<ChatComposerProps>(
  ({
    value,
    onChangeText,
    onSend,
    placeholder,
    sendLabel,
    isSending,
    modeLabel = "Auto",
    onAddPress,
    leftActions,
  }) => {
    const theme = useTheme();
    const { isArabic } = useI18n();
    const canSend = value.trim().length > 0 && !isSending;

    return (
      <View className="bg-card px-four pb-2.5 pt-1">
        <View className="rounded-[22px] border border-border bg-card px-4 pb-2.5 pt-3">
          <TextInput
            className="min-h-[36px] max-h-28 text-[15px] leading-5 text-foreground"
            style={{ textAlign: isArabic ? "right" : "left" }}
            placeholder={placeholder}
            placeholderTextColor={theme.textMuted}
            value={value}
            onChangeText={onChangeText}
            multiline
            editable={!isSending}
            returnKeyType="send"
            blurOnSubmit={false}
            onSubmitEditing={() => {
              if (canSend) onSend();
            }}
          />

          <View className="mt-2 flex-row items-center justify-between">
            <View className="flex-row items-center gap-3">
              {leftActions ?? (
                <>
                  <Pressable
                    accessibilityRole="button"
                    disabled={!onAddPress}
                    onPress={onAddPress}
                    hitSlop={8}
                    className="h-7 w-7 items-center justify-center rounded-full active:opacity-70"
                  >
                    <Plus size={19} color={theme.mutedForeground} />
                  </Pressable>
                  <View className="h-7 w-7 items-center justify-center">
                    <ShieldCheck size={18} color={theme.mutedForeground} />
                  </View>
                </>
              )}
            </View>

            <View className="flex-row items-center gap-2.5">
              {modeLabel ? (
                <Text className="text-xs font-medium text-muted-foreground">
                  {modeLabel}
                </Text>
              ) : null}

              <Pressable
                accessibilityRole="button"
                accessibilityLabel={sendLabel}
                disabled={!canSend}
                onPress={onSend}
                className="h-8 w-8 items-center justify-center rounded-full active:scale-95"
                style={{
                  backgroundColor: canSend ? theme.primary : theme.muted,
                }}
              >
                {isSending ? (
                  <LoadingIndicator size="sm" />
                ) : (
                  <View style={{ transform: [{ rotate: "-90deg" }] }}>
                    <ArrowRight
                      size={16}
                      color={
                        canSend
                          ? theme.primaryForeground
                          : theme.mutedForeground
                      }
                    />
                  </View>
                )}
              </Pressable>
            </View>
          </View>
        </View>
      </View>
    );
  },
);

ChatComposer.displayName = "ChatComposer";
