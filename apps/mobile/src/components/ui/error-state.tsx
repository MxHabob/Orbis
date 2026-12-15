/**
 * @module @orbis/mobile/components/ui/error-state
 *
 * Calm, semantic error state with clear recovery action.
 * Kept visually distinct from EmptyState so users never confuse errors with empty data.
 */

import { ExclamationCircle } from "@orbis/icons/native";
import type React from "react";
import { View, type ViewStyle } from "react-native";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";
import { Button } from "./button";

export interface ErrorStateProps {
  title?: string;
  description?: string;
  retryTitle?: string;
  onRetry?: () => void;
  fullScreen?: boolean;
  style?: ViewStyle;
}

export function ErrorState({
  title,
  description,
  retryTitle,
  onRetry,
  fullScreen = false,
  style,
}: ErrorStateProps) {
  const theme = useTheme();
  const { t } = useI18n();

  return (
    <View
      className={`items-center justify-center gap-two px-five py-eight ${fullScreen ? "w-full flex-1" : ""}`}
      style={[
        fullScreen ? { flex: 1, alignSelf: "stretch" } : undefined,
        style,
      ]}
    >
      <View className="mb-1 h-14 w-14 items-center justify-center rounded-full bg-destructive/10">
        <ExclamationCircle size={26} color={theme.destructive} />
      </View>

      <Text className="max-w-[300px] text-center text-base leading-[22px] font-semibold text-foreground">
        {title ?? t("common_error")}
      </Text>

      {description ? (
        <Text className="max-w-[320px] text-center text-sm leading-5 text-muted-foreground">
          {description}
        </Text>
      ) : null}

      {onRetry ? (
        <View className="mt-three">
          <Button
            title={retryTitle ?? t("common_retry")}
            onPress={onRetry}
            variant="outline"
            size="sm"
          />
        </View>
      ) : null}
    </View>
  );
}
