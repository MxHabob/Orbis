/**
 * @module @orbis/mobile/components/settings/settings-primitives
 *
 * Settings UI primitives matching Authen's calm grouped layout.
 */

import type React from "react";
import {
  type StyleProp,
  StyleSheet,
  type TextStyle,
  TouchableOpacity,
  View,
  type ViewStyle,
} from "react-native";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { LoadingIndicator } from "@/components/ui/loading-indicator";
import { NavigationChevron } from "@/components/ui/navigation-chevron";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";

// ─── Section Label ───────────────────────────────────────────────────────────

interface SettingsSectionLabelProps {
  children: string;
  style?: StyleProp<TextStyle>;
}

export function SettingsSectionLabel({
  children,
  style,
}: SettingsSectionLabelProps) {
  return (
    <Text
      className="text-start text-xs font-semibold text-muted-foreground"
      style={[styles.sectionLabel, style]}
    >
      {children}
    </Text>
  );
}

// ─── Section Card ────────────────────────────────────────────────────────────

interface SettingsSectionCardProps {
  children: React.ReactNode;
  style?: StyleProp<ViewStyle>;
}

export function SettingsSectionCard({
  children,
  style,
}: SettingsSectionCardProps) {
  return (
    <Card
      padding="none"
      style={[styles.cardContainer, ...(style ? [style] : [])]}
    >
      {children}
    </Card>
  );
}

// ─── Settings Row ────────────────────────────────────────────────────────────

interface SettingsRowProps {
  icon?: React.ReactNode;
  title: string;
  value?: string;
  onPress?: () => void;
  isLast?: boolean;
  isLoading?: boolean;
  showChevron?: boolean;
}

export function SettingsRow({
  icon,
  title,
  value,
  onPress,
  isLast = false,
  isLoading = false,
  showChevron = true,
}: SettingsRowProps) {
  const theme = useTheme();

  const content = (
    <View style={styles.rowInner}>
      <View style={styles.rowLeft}>
        {icon ? <View style={styles.rowIconContainer}>{icon}</View> : null}
        <Text
          numberOfLines={1}
          className="shrink text-start text-[15px] text-foreground"
        >
          {title}
        </Text>
      </View>
      <View style={styles.rowRight}>
        {isLoading ? (
          <LoadingIndicator
            size="sm"
            color={theme.primary}
            style={{ marginEnd: 8 }}
          />
        ) : value ? (
          <Text
            numberOfLines={1}
            className="text-sm text-muted-foreground"
            style={styles.rowValue}
          >
            {value}
          </Text>
        ) : null}
        {showChevron ? (
          <NavigationChevron
            toward="end"
            size={16}
            color={theme.mutedForeground}
          />
        ) : null}
      </View>
    </View>
  );

  if (onPress) {
    return (
      <TouchableOpacity
        activeOpacity={0.75}
        style={[
          styles.row,
          !isLast && {
            borderBottomWidth: StyleSheet.hairlineWidth,
            borderBottomColor: theme.border,
          },
        ]}
        onPress={onPress}
        disabled={isLoading}
      >
        {content}
      </TouchableOpacity>
    );
  }

  return (
    <View
      style={[
        styles.row,
        !isLast && {
          borderBottomWidth: StyleSheet.hairlineWidth,
          borderBottomColor: theme.border,
        },
      ]}
    >
      {content}
    </View>
  );
}

// ─── Settings Action Button ──────────────────────────────────────────────────

interface SettingsActionButtonProps {
  label: string;
  onPress: () => void;
  icon?: React.ReactNode;
  variant?: "default" | "destructive" | "primary";
  isLoading?: boolean;
}

export function SettingsActionButton({
  label,
  onPress,
  icon,
  variant = "default",
  isLoading = false,
}: SettingsActionButtonProps) {
  const btnVariant =
    variant === "destructive"
      ? "destructive"
      : variant === "primary"
        ? "default"
        : "outline";

  return (
    <View style={styles.actionWrapper}>
      <Button
        title={label}
        icon={icon}
        variant={btnVariant}
        onPress={onPress}
        loading={isLoading}
        size="lg"
        fullWidth
      />
    </View>
  );
}

// ─── Styles ──────────────────────────────────────────────────────────────────

const styles = StyleSheet.create({
  sectionLabel: {
    paddingHorizontal: 20,
  },
  cardContainer: {
    marginHorizontal: 16,
    marginTop: 8,
  },
  row: {
    paddingHorizontal: 16,
    paddingVertical: 16,
  },
  rowInner: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 12,
  },
  rowLeft: {
    flexDirection: "row",
    alignItems: "center",
    flex: 1,
    minWidth: 0,
  },
  rowIconContainer: {
    width: 24,
    alignItems: "center",
    justifyContent: "center",
    marginEnd: 14,
  },
  rowRight: {
    flexDirection: "row",
    alignItems: "center",
    flexShrink: 0,
  },
  rowValue: {
    maxWidth: 160,
    marginEnd: 8,
  },
  actionWrapper: {
    marginHorizontal: 16,
  },
});
