/**
 * @module @orbis/mobile/app/(app)/notifications
 *
 * Notification center — displays the user's notification inbox with
 * category filtering, read/dismiss actions, and mark-all-read.
 */

import {
  AcademicCap,
  Bell,
  BookOpen,
  Calendar,
  CheckCircle,
  CreditCard,
  ExclamationCircle,
  SoundHigh,
  Computer,
  ShieldCheck,
  UserPlus,
  AdjustmentsHorizontal,
} from "@orbis/icons/native";
import { useRouter } from "expo-router";
import { openBrowserAsync } from "expo-web-browser";
import { useQueryClient } from "@tanstack/react-query";
import { queryKeys } from "@/lib/api/query-keys";
import { useMemo, useState } from "react";
import { FlatList, Pressable, RefreshControl, View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { Header } from "@/components/header";
import {
  useDismissNotificationMutation,
  useMarkAllReadMutation,
  useMarkNotificationReadMutation,
  useNotificationsQuery,
  useUnreadCountQuery,
} from "@/hooks/use-api-queries";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";
import type { TranslationKey } from "@/lib/i18n";
import type { NotificationDto } from "@/lib/api/types";
import { Text } from "@/components/ui/text";
import { Button } from "@/components/ui/button";
import {
  Drawer,
  DrawerContent,
  DrawerFooter,
  DrawerHeader,
  DrawerScrollView,
  DrawerTitle,
} from "@/components/ui/drawer";
import { LoadingIndicator } from "@/components/ui/loading-indicator";

// ── Category helpers ───────────────────────────────────────────

const CATEGORIES = [
  "all",
  "enrollment",
  "grades",
  "attendance",
  "finance",
  "behavior",
  "schedule",
  "approval",
  "system",
  "announcement",
] as const;

type Category = (typeof CATEGORIES)[number];

function getCategoryIcon(category: string, size: number, color: string) {
  switch (category) {
    case "enrollment":
      return <UserPlus size={size} color={color} />;
    case "grades":
      return <AcademicCap size={size} color={color} />;
    case "attendance":
      return <Calendar size={size} color={color} />;
    case "finance":
      return <CreditCard size={size} color={color} />;
    case "behavior":
      return <ShieldCheck size={size} color={color} />;
    case "schedule":
      return <BookOpen size={size} color={color} />;
    case "approval":
      return <CheckCircle size={size} color={color} />;
    case "system":
      return <Computer size={size} color={color} />;
    case "announcement":
      return <SoundHigh size={size} color={color} />;
    default:
      return <Bell size={size} color={color} />;
  }
}

const CATEGORY_LABEL_MAP: Record<Category, TranslationKey> = {
  all: "filter_all",
  enrollment: "notifications_category_enrollment",
  grades: "notifications_category_grades",
  attendance: "notifications_category_attendance",
  finance: "notifications_category_finance",
  behavior: "notifications_category_behavior",
  schedule: "notifications_category_schedule",
  approval: "notifications_category_approval",
  system: "notifications_category_system",
  announcement: "notifications_category_announcement",
};

function notificationRoute(route?: string | null): string | undefined {
  if (
    !route ||
    !route.startsWith("/") ||
    route.startsWith("//") ||
    route.includes("\\") ||
    route.includes("://")
  ) {
    return undefined;
  }
  return route;
}

function hostedCheckout(item: NotificationDto | null) {
  if (
    item?.source_event !== "GuardianCheckoutLink" ||
    item.category !== "finance" ||
    !item.action_route
  )
    return undefined;
  try {
    const url = new URL(item.action_route);
    return url.protocol === "https:" &&
      url.hostname &&
      !url.username &&
      !url.password
      ? url.href
      : undefined;
  } catch {
    return undefined;
  }
}

export default function NotificationsScreen() {
  const { t, isArabic, formatDate, formatNumber } = useI18n();
  const router = useRouter();
  const queryClient = useQueryClient();
  const insets = useSafeAreaInsets();
  const theme = useTheme();
  const [activeCategory, setActiveCategory] = useState<Category>("all");
  const [filterOpen, setFilterOpen] = useState(false);
  const [selected, setSelected] = useState<NotificationDto | null>(null);
  const [detailOpen, setDetailOpen] = useState(false);
  const [openingCheckout, setOpeningCheckout] = useState(false);
  const [checkoutFeedback, setCheckoutFeedback] = useState<TranslationKey>();
  const filter = useMemo(
    () => (activeCategory === "all" ? undefined : { category: activeCategory }),
    [activeCategory],
  );
  const query = useNotificationsQuery(filter);
  const { data: unreadCount } = useUnreadCountQuery();
  const markRead = useMarkNotificationReadMutation();
  const markAllRead = useMarkAllReadMutation();
  const dismiss = useDismissNotificationMutation();

  function formatTime(isoDate: string) {
    const elapsed = Math.max(
      0,
      Math.floor((query.dataUpdatedAt - new Date(isoDate).getTime()) / 60000),
    );
    if (elapsed < 1) return t("notifications_just_now");
    if (elapsed < 60)
      return t("notifications_minutes_ago", { count: formatNumber(elapsed) });
    if (elapsed < 1440)
      return t("notifications_hours_ago", {
        count: formatNumber(Math.floor(elapsed / 60)),
      });
    if (elapsed < 43200)
      return t("notifications_days_ago", {
        count: formatNumber(Math.floor(elapsed / 1440)),
      });
    return formatDate(isoDate);
  }

  function openNotification(item: NotificationDto) {
    setCheckoutFeedback(undefined);
    setSelected(item);
    setDetailOpen(true);
    if (!item.is_read) markRead.mutate(item.id);
  }

  const checkoutUrl = hostedCheckout(selected);

  async function openCheckout(url: string) {
    setOpeningCheckout(true);
    setCheckoutFeedback(undefined);
    try {
      const result = await openBrowserAsync(url);
      if (
        result.type === "dismiss" ||
        result.type === "cancel" ||
        result.type === "opened"
      ) {
        setCheckoutFeedback("notifications_payment_pending_confirmation");
      }
      void queryClient.invalidateQueries({ queryKey: queryKeys.finance.all });
      void query.refetch();
    } catch {
      setCheckoutFeedback("notifications_payment_open_error");
    } finally {
      setOpeningCheckout(false);
    }
  }

  const actionRoute = notificationRoute(selected?.action_route);
  const title = (item: NotificationDto) =>
    (isArabic && item.title_ar) || item.title;
  const body = (item: NotificationDto) =>
    (isArabic && item.body_ar) || item.body;

  return (
    <View className="flex-1 bg-background">
      <Header
        title={t("home_notifications")}
        showBack
        onBack={() => router.back()}
      />
      <View className="flex-1">
        <View className="min-h-14 flex-row items-center justify-between border-b border-border-subtle px-four">
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={t("notifications_filter")}
            accessibilityState={{ expanded: filterOpen }}
            onPress={() => setFilterOpen(true)}
            className="min-h-11 flex-row items-center gap-two px-two"
          >
            <AdjustmentsHorizontal size={18} color={theme.mutedForeground} />
            <Text className="text-sm font-medium">
              {t(CATEGORY_LABEL_MAP[activeCategory])}
            </Text>
          </Pressable>
          {(unreadCount ?? 0) > 0 ? (
            <Pressable
              accessibilityRole="button"
              onPress={() => markAllRead.mutate()}
              disabled={markAllRead.isPending}
              className="min-h-11 justify-center px-two"
            >
              <Text className="text-end text-sm font-semibold text-primary">
                {t("notifications_mark_all_read")}
              </Text>
            </Pressable>
          ) : null}
        </View>

        <FlatList
          data={query.data ?? []}
          keyExtractor={(item) => item.id}
          contentContainerStyle={{
            flexGrow: 1,
            paddingBottom: insets.bottom + 16,
          }}
          refreshControl={
            <RefreshControl
              refreshing={query.isRefetching}
              onRefresh={() => void query.refetch()}
              tintColor={theme.primary}
            />
          }
          ItemSeparatorComponent={() => (
            <View className="mx-four h-px bg-border-subtle" />
          )}
          ListEmptyComponent={
            <View className="flex-1 items-center justify-center gap-three px-five py-eight">
              {query.isPending ? (
                <LoadingIndicator size="md" />
              ) : (
                <>
                  {query.isError ? (
                    <ExclamationCircle size={28} color={theme.destructive} />
                  ) : (
                    <Bell size={28} color={theme.mutedForeground} />
                  )}
                  <Text className="text-center text-base font-semibold">
                    {t(
                      query.isError
                        ? "notifications_error_title"
                        : "notifications_empty_title",
                    )}
                  </Text>
                  {query.isError ? (
                    <Button
                      variant="outline"
                      title={t("common_retry")}
                      onPress={() => void query.refetch()}
                    />
                  ) : null}
                </>
              )}
            </View>
          }
          renderItem={({ item }) => (
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={title(item)}
              onPress={() => openNotification(item)}
              className="min-h-20 flex-row items-start gap-three px-four py-three active:bg-muted"
            >
              <View
                className={`h-10 w-10 items-center justify-center rounded-full ${item.is_read ? "bg-muted" : "bg-primary/10"}`}
              >
                {getCategoryIcon(
                  item.category,
                  19,
                  item.is_read ? theme.mutedForeground : theme.primary,
                )}
              </View>
              <View className="min-w-0 flex-1 gap-one">
                <View className="flex-row items-center gap-two">
                  <Text
                    numberOfLines={2}
                    className="min-w-0 flex-1 text-start text-sm font-semibold"
                  >
                    {title(item)}
                  </Text>
                  <Text className="text-xs text-muted-foreground">
                    {formatTime(item.created_at)}
                  </Text>
                  {!item.is_read ? (
                    <View className="h-2 w-2 shrink-0 rounded-full bg-primary" />
                  ) : null}
                </View>
                <Text
                  numberOfLines={2}
                  className="text-start text-sm text-muted-foreground"
                >
                  {body(item)}
                </Text>
              </View>
            </Pressable>
          )}
        />
      </View>

      <Drawer visible={filterOpen} onClose={() => setFilterOpen(false)}>
        <DrawerContent>
          <DrawerHeader>
            <DrawerTitle>{t("notifications_filter")}</DrawerTitle>
          </DrawerHeader>
          <DrawerScrollView className="px-four pb-four">
            {CATEGORIES.map((category) => (
              <Pressable
                key={category}
                accessibilityRole="radio"
                accessibilityState={{ checked: category === activeCategory }}
                className="min-h-11 flex-row items-center justify-between rounded-xl px-three active:bg-muted"
                onPress={() => {
                  setActiveCategory(category);
                  setFilterOpen(false);
                }}
              >
                <Text className="text-base">
                  {t(CATEGORY_LABEL_MAP[category])}
                </Text>
                {category === activeCategory ? (
                  <CheckCircle size={19} color={theme.primary} />
                ) : null}
              </Pressable>
            ))}
          </DrawerScrollView>
        </DrawerContent>
      </Drawer>

      <Drawer visible={detailOpen} onClose={() => setDetailOpen(false)}>
        <DrawerContent>
          {selected ? (
            <>
              <DrawerHeader>
                <DrawerTitle>{title(selected)}</DrawerTitle>
              </DrawerHeader>
              <DrawerScrollView contentContainerClassName="gap-three px-five pb-four">
                <Text className="text-start text-xs text-muted-foreground">
                  {formatDate(selected.created_at)}
                </Text>
                <Text className="text-start text-base leading-7">
                  {body(selected)}
                </Text>
                {checkoutFeedback ? (
                  <Text
                    accessibilityLiveRegion="polite"
                    className="text-start text-sm text-muted-foreground"
                  >
                    {t(checkoutFeedback)}
                  </Text>
                ) : null}
              </DrawerScrollView>
              <DrawerFooter>
                {checkoutUrl ? (
                  <Button
                    title={t("notifications_payment_continue")}
                    loading={openingCheckout}
                    disabled={openingCheckout}
                    onPress={() => void openCheckout(checkoutUrl)}
                  />
                ) : null}
                {actionRoute ? (
                  <Button
                    title={t("notifications_open_details")}
                    onPress={() => {
                      setDetailOpen(false);
                      router.push(actionRoute as never);
                    }}
                  />
                ) : null}
                <Button
                  title={t("notifications_dismiss")}
                  variant="ghost"
                  loading={dismiss.isPending}
                  onPress={() => {
                    dismiss.mutate(selected.id, {
                      onSuccess: () => setDetailOpen(false),
                    });
                  }}
                />
              </DrawerFooter>
            </>
          ) : null}
        </DrawerContent>
      </Drawer>
    </View>
  );
}
