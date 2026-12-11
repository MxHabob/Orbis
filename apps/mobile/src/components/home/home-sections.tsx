import { type ReactNode } from "react";
import { View } from "react-native";
import { Card } from "@/components/ui/card";
import { Skeleton } from "@/components/ui/skeleton";
import type { HomeTileData } from "./types";
import { Text } from "@/components/ui/text";

export function HomeSection({
  title,
  children,
}: {
  title: string;
  children: ReactNode;
}) {
  return (
    <View className="gap-three">
      <View className="gap-one">
        <Text
          accessibilityRole="header"
          className="text-start text-lg font-semibold text-foreground"
        >
          {title}
        </Text>
      </View>
      {children}
    </View>
  );
}

export function HomeTileGrid({ items }: { items: HomeTileData[] }) {
  return (
    <View className="gap-two">
      {items.map((item) => (
        <Card
          key={item.id}
          variant="interactive"
          padding="three"
          onPress={item.onPress}
          accessibilityRole="button"
          accessibilityState={{ selected: item.selected }}
          className={item.selected ? "border-ring" : undefined}
        >
          <View className="min-h-10 flex-row items-center gap-three">
            <View className="h-10 w-10 items-center justify-center rounded-md bg-primary/10">
              {item.icon}
            </View>
            <View className="min-w-0 flex-1 gap-half">
              <Text className="text-start text-sm font-semibold text-foreground">
                {item.title}
              </Text>
              {item.subtitle ? (
                <Text className="text-start text-xs text-muted-foreground">
                  {item.subtitle}
                </Text>
              ) : null}
            </View>
          </View>
        </Card>
      ))}
    </View>
  );
}

export function HomeTileSkeletonGrid() {
  return (
    <View className="gap-two">
      <Skeleton width="100%" height={60} borderRadius={8} />
      <Skeleton width="100%" height={60} borderRadius={8} />
    </View>
  );
}
