/**
 * @module @orbis/mobile/components/empty-state
 *
 * Polished empty state indicator with icons, explanatory text, and optional action button.
 */

import { ArchiveBox } from "@orbis/icons/native";
import type React from "react";
import { View, type ViewStyle } from "react-native";
import { useTheme } from "@/hooks/use-theme";
import { Button } from "./button";
import { Text } from "@/components/ui/text";

export interface EmptyStateProps {
  icon?:
    | React.ComponentType<{ size?: number; color?: string }>
    | React.ReactNode;
  title: string;
  description?: string;
  actionTitle?: string;
  onAction?: () => void;
  fullScreen?: boolean;
  style?: ViewStyle;
}

export function EmptyState({
  icon: IconComponent,
  title,
  description,
  actionTitle,
  onAction,
  fullScreen = false,
  style,
}: EmptyStateProps) {
  const theme = useTheme();

  return (
    <View
      className={`items-center justify-center gap-two px-five py-eight ${fullScreen ? "w-full flex-1" : ""}`}
      style={[
        fullScreen ? { flex: 1, alignSelf: "stretch" } : undefined,
        style,
      ]}
    >
      <View className="mb-1 h-14 w-14 items-center justify-center rounded-full bg-muted/60">
        {IconComponent ? (
          typeof IconComponent === "function" ? (
            <IconComponent size={26} color={theme.mutedForeground} />
          ) : (
            IconComponent
          )
        ) : (
          <ArchiveBox size={26} color={theme.mutedForeground} />
        )}
      </View>
      <Text className="max-w-[300px] text-center text-base leading-[22px] font-semibold text-foreground">
        {title}
      </Text>
      {description && (
        <Text className="max-w-[320px] text-center text-sm leading-5 text-muted-foreground">
          {description}
        </Text>
      )}
      {actionTitle && onAction && (
        <View className="mt-three">
          <Button
            title={actionTitle}
            onPress={onAction}
            variant="secondary"
            size="sm"
          />
        </View>
      )}
    </View>
  );
}
