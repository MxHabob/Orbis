import React from "react";
import { Platform, Pressable, Share, View } from "react-native";
import { ArrowPath, DocumentDuplicate } from "@orbis/icons/native";
import { Badge } from "@/components/ui/badge";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import type { AiProposedAction, AiToolResult } from "@/lib/api";

export interface ChatMessageItem {
  id: string;
  role: "user" | "assistant";
  content: string;
  createdAt: string;
  executedTools?: AiToolResult[];
  proposedActions?: AiProposedAction[];
  isError?: boolean;
}

interface ChatMessageBubbleProps {
  message: ChatMessageItem;
  toolsLabel: string;
  copyLabel: string;
  retryLabel: string;
  onCopy?: (content: string) => void;
  onRetry?: (messageId: string) => void;
}

function renderInlineMarkdown(
  content: string,
  baseClass: string,
): React.ReactNode {
  const parts = content.split(/(\*\*[^*]+\*\*|`[^`]+`)/g);
  if (parts.length <= 1) return content;

  return parts.map((part, idx) => {
    if (part.startsWith("**") && part.endsWith("**") && part.length > 4) {
      return (
        <Text key={idx} className={`${baseClass} font-bold`}>
          {part.slice(2, -2)}
        </Text>
      );
    }
    if (part.startsWith("`") && part.endsWith("`") && part.length > 2) {
      return (
        <Text key={idx} className={`${baseClass} font-mono text-[13px]`}>
          {part.slice(1, -1)}
        </Text>
      );
    }
    return part;
  });
}

export const ChatMessageBubble = React.memo<ChatMessageBubbleProps>(
  ({ message, toolsLabel, copyLabel, retryLabel, onCopy, onRetry }) => {
    const theme = useTheme();
    const isUser = message.role === "user";

    const handleCopy = () => {
      if (onCopy) {
        onCopy(message.content);
        return;
      }
      if (
        Platform.OS === "web" &&
        typeof navigator !== "undefined" &&
        navigator.clipboard
      ) {
        void navigator.clipboard.writeText(message.content).catch(() => {});
        return;
      }
      void Share.share({ message: message.content }).catch(() => {});
    };

    if (isUser) {
      return (
        <View className="w-full items-end">
          <View className="max-w-[82%] rounded-[18px] bg-secondary px-4 py-2.5">
            <Text
              selectable
              className="text-start text-[15px] leading-[22px] text-foreground"
            >
              {message.content}
            </Text>
          </View>
        </View>
      );
    }

    return (
      <View
        className={`w-full gap-two ${
          message.isError ? "rounded-xl bg-destructive/10 px-4 py-3" : "py-1"
        }`}
      >
        <Text
          selectable
          className={`text-start text-[15px] leading-[24px] ${
            message.isError ? "text-destructive" : "text-foreground"
          }`}
        >
          {renderInlineMarkdown(
            message.content,
            `text-[15px] leading-[24px] ${message.isError ? "text-destructive" : "text-foreground"}`,
          )}
        </Text>

        {message.executedTools && message.executedTools.length > 0 ? (
          <View className="flex-row flex-wrap items-center gap-1.5 pt-1">
            <Text className="text-xs font-medium text-muted-foreground">
              {toolsLabel}:
            </Text>
            {message.executedTools.map((tool) => (
              <Badge
                key={tool.tool_call_id}
                variant={tool.is_error ? "destructive" : "secondary"}
                label={tool.tool_name.replace(/_/g, " ")}
                size="sm"
              />
            ))}
          </View>
        ) : null}

        {message.proposedActions && message.proposedActions.length > 0 ? (
          <View className="gap-1.5 pt-2">
            {message.proposedActions.map((action, index) => (
              <View
                key={`${message.id}-action-${index}`}
                className="rounded-lg bg-secondary/60 px-3 py-2"
              >
                <Text className="text-start text-xs font-semibold text-foreground">
                  {action.title}
                </Text>
                <Text className="text-start text-xs leading-4 text-muted-foreground">
                  {action.description}
                </Text>
              </View>
            ))}
          </View>
        ) : null}

        {/* Subtle Notion-style message actions: Copy & Retry */}
        <View className="flex-row items-center gap-3 pt-1">
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={copyLabel}
            hitSlop={8}
            onPress={handleCopy}
            className="h-8 w-8 items-center justify-center rounded-md active:opacity-60"
          >
            <DocumentDuplicate size={17} color={theme.mutedForeground} />
          </Pressable>

          {onRetry ? (
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={retryLabel}
              hitSlop={8}
              onPress={() => onRetry(message.id)}
              className="h-8 w-8 items-center justify-center rounded-md active:opacity-60"
            >
              <ArrowPath size={17} color={theme.mutedForeground} />
            </Pressable>
          ) : null}
        </View>
      </View>
    );
  },
);

ChatMessageBubble.displayName = "ChatMessageBubble";
