import React from "react";
import { Pressable, TouchableOpacity, View } from "react-native";
import { useRouter } from "expo-router";
import { Badge } from "@/components/ui/badge";
import { NavigationChevron } from "@/components/ui/navigation-chevron";
import { Skeleton } from "@/components/ui/skeleton";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";
import { type MobileLiveSession } from "@/lib/api/live";

export interface LiveSessionsSectionProps {
  sessions: MobileLiveSession[];
  isLoading: boolean;
  enabled: boolean;
}

export function LiveSessionsSection({
  sessions,
  isLoading,
  enabled,
}: LiveSessionsSectionProps) {
  const router = useRouter();
  const theme = useTheme();
  const { t, isArabic, formatDate } = useI18n();

  if (!enabled) return null;

  if (isLoading) {
    return (
      <View className="gap-2">
        <Skeleton height={16} width={120} borderRadius={4} />
        <Skeleton height={52} borderRadius={16} />
      </View>
    );
  }

  if (sessions.length === 0) return null;

  return (
    <View className="gap-2">
      <View className="flex-row items-center justify-between px-0.5">
        <Text className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
          {t("live_title")}
        </Text>
        <TouchableOpacity
          onPress={() => router.push("/(app)/live")}
          hitSlop={{ top: 8, bottom: 8, left: 8, right: 8 }}
        >
          <Text className="text-xs font-semibold text-primary">
            {t("live_view_all")}
          </Text>
        </TouchableOpacity>
      </View>

      <View className="gap-2">
        {sessions.map((session) => {
          const title =
            isArabic && session.title_ar ? session.title_ar : session.title;
          const isLive = session.status === "live";
          const scheduledText = session.scheduled_start_at
            ? formatDate(session.scheduled_start_at, "datetime")
            : undefined;

          return (
            <Pressable
              key={session.id}
              accessibilityRole="button"
              accessibilityLabel={title}
              onPress={() =>
                router.push(`/(app)/live/${encodeURIComponent(session.id)}`)
              }
              className="min-h-[52px] flex-row items-center justify-between gap-3 rounded-2xl border border-border bg-card px-4 py-3 active:opacity-90"
            >
              <View className="min-w-0 flex-1 gap-0.5">
                <View className="flex-row items-center gap-2">
                  <View
                    className="h-2 w-2 shrink-0 rounded-full"
                    style={{
                      backgroundColor: isLive
                        ? theme.success
                        : theme.mutedForeground,
                    }}
                  />
                  <Text
                    numberOfLines={1}
                    className="min-w-0 flex-1 text-start text-[15px] font-bold text-foreground"
                  >
                    {title}
                  </Text>
                </View>
                {scheduledText ? (
                  <Text
                    numberOfLines={1}
                    className="ps-4 text-xs text-muted-foreground"
                  >
                    {scheduledText}
                  </Text>
                ) : null}
              </View>

              <View className="flex-row items-center gap-2">
                <Badge
                  variant={isLive ? "success" : "secondary"}
                  size="sm"
                  label={
                    isLive ? t("live_status_live") : t("live_status_scheduled")
                  }
                />
                <NavigationChevron size={16} color={theme.mutedForeground} />
              </View>
            </Pressable>
          );
        })}
      </View>
    </View>
  );
}
