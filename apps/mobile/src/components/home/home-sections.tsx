import React, { type ReactNode } from "react";
import { View } from "react-native";
import { Divider } from "@/components/layout/divider";
import { ListItem } from "@/components/ui/list-item";
import { Skeleton } from "@/components/ui/skeleton";
import { Text } from "@/components/ui/text";
import type { HomeTileData } from "./types";

export function HomeSection({
  title,
  children,
}: {
  title: string;
  children: ReactNode;
}) {
  return (
    <View className="gap-two">
      <Text
        accessibilityRole="header"
        className="px-one text-start text-xs font-semibold uppercase tracking-wider text-muted-foreground"
      >
        {title}
      </Text>
      {children}
    </View>
  );
}

export function HomeTileGrid({ items }: { items: HomeTileData[] }) {
  if (items.length === 0) return null;

  return (
    <View className="overflow-hidden rounded-md border border-border bg-card">
      {items.map((item, idx) => (
        <React.Fragment key={item.id}>
          {idx > 0 ? <Divider /> : null}
          <ListItem
            title={item.title}
            subtitle={item.subtitle}
            left={item.icon}
            chevron
            onPress={item.onPress}
          />
        </React.Fragment>
      ))}
    </View>
  );
}

export function HomeTileSkeletonGrid() {
  return (
    <View className="overflow-hidden rounded-md border border-border bg-card p-three gap-three">
      <Skeleton width="100%" height={40} borderRadius={6} />
      <Skeleton width="100%" height={40} borderRadius={6} />
    </View>
  );
}
