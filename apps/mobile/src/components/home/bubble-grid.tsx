/**
 * @module @orbis/mobile/components/home/bubble-grid
 *
 * Reusable, memoized circular bubble tile & grid components for the Home
 * dashboard. Inspired by friendly educational quick-access bubbles:
 * - Circular ring housing an OrbisAvatar (for people) or colored icon
 * - Overlapping bottom pill label (`rounded-full`)
 * - Tactile press feedback + FlatList virtualization for large lists
 */

import React, { memo, useCallback } from "react";
import { FlatList, Pressable, View } from "react-native";
import { Avatar as OrbisAvatar } from "@orbis/avatar-engine/native";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import type { BubbleItem } from "./types";

interface BubbleTileProps {
  item: BubbleItem;
  size?: number;
}

export const BubbleTile = memo(function BubbleTile({
  item,
  size = 76,
}: BubbleTileProps) {
  const theme = useTheme();
  const ringColor = item.selected
    ? theme.primary
    : item.accentColor || theme.border;

  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={
        item.sublabel ? `${item.label} - ${item.sublabel}` : item.label
      }
      accessibilityState={{ selected: Boolean(item.selected) }}
      onPress={item.onPress}
      onLongPress={item.onLongPress}
      className="items-center active:opacity-80"
      style={{ width: size + 24 }}
    >
      <View className="items-center">
        {/* Outer circular ring */}
        <View
          className="items-center justify-center rounded-full bg-card"
          style={{
            width: size,
            height: size,
            borderWidth: item.selected ? 3 : 2,
            borderColor: ringColor,
          }}
        >
          {item.showAvatar ? (
            <OrbisAvatar
              state="idle"
              size={size - 12}
              faceColor={theme.background}
              featureColor={item.accentColor || theme.foreground}
            />
          ) : (
            <View
              className="items-center justify-center rounded-full"
              style={{
                width: size - 12,
                height: size - 12,
                backgroundColor: item.accentColor
                  ? `${item.accentColor}1A`
                  : `${theme.primary}14`,
              }}
            >
              {item.icon}
            </View>
          )}
        </View>

        {/* Optional top-right badge */}
        {item.badgeText ? (
          <View
            className="absolute -end-1 -top-1 min-w-5 items-center justify-center rounded-full px-1.5 py-0.5"
            style={{ backgroundColor: item.accentColor || theme.primary }}
          >
            <Text className="text-xs font-bold text-white">
              {item.badgeText}
            </Text>
          </View>
        ) : null}

        {/* Overlapping bottom pill label */}
        <View
          className="-mt-3 max-w-full rounded-full border px-2.5 py-1"
          style={{
            backgroundColor: item.selected ? theme.primary : theme.card,
            borderColor: item.selected ? theme.primary : theme.border,
          }}
        >
          <Text
            numberOfLines={1}
            className="text-center text-xs font-semibold"
            style={{
              color: item.selected ? theme.primaryForeground : theme.foreground,
            }}
          >
            {item.label}
          </Text>
        </View>
      </View>

      {item.sublabel ? (
        <Text
          numberOfLines={1}
          className="mt-1 text-center text-xs text-muted-foreground"
        >
          {item.sublabel}
        </Text>
      ) : null}
    </Pressable>
  );
});

interface BubbleGridProps {
  items: BubbleItem[];
  horizontal?: boolean;
  bubbleSize?: number;
}

export const BubbleGrid = memo(function BubbleGrid({
  items,
  horizontal = false,
  bubbleSize = 76,
}: BubbleGridProps) {
  const keyExtractor = useCallback((item: BubbleItem) => item.id, []);
  const renderItem = useCallback(
    ({ item }: { item: BubbleItem }) => (
      <BubbleTile item={item} size={bubbleSize} />
    ),
    [bubbleSize],
  );

  if (items.length === 0) return null;

  if (horizontal || items.length > 12) {
    return (
      <FlatList
        data={items}
        keyExtractor={keyExtractor}
        renderItem={renderItem}
        horizontal={horizontal}
        numColumns={horizontal ? 1 : 3}
        scrollEnabled={horizontal}
        showsHorizontalScrollIndicator={false}
        contentContainerStyle={{ gap: 12, paddingVertical: 4 }}
        columnWrapperStyle={
          horizontal
            ? undefined
            : { justifyContent: "flex-start", gap: 10, marginBottom: 12 }
        }
        initialNumToRender={9}
        maxToRenderPerBatch={9}
        windowSize={5}
      />
    );
  }

  return (
    <View className="flex-row flex-wrap justify-center gap-3 py-1">
      {items.map((item) => (
        <BubbleTile key={item.id} item={item} size={bubbleSize} />
      ))}
    </View>
  );
});
