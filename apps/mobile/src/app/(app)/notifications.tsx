/**
 * @module @orbis/mobile/app/(app)/notifications
 *
 * Instagram-inspired unified Notifications & Approvals feed:
 * - Horizontal pill category filters (All, Approvals, Archived, Grades, Attendance, Finance, etc.)
 * - Backend-supported bulk actions (Approve all, Mark all read, Archive all)
 * - Clean borderless rows with 44x44 circular icons, time-grouped sections,
 *   and inline trailing action pills (Approve/Reject, Archive, Pay).
 */

import { Header } from "@/components/header";
import { Button } from "@/components/ui/button";
import {
  Drawer,
  DrawerContent,
  DrawerFooter,
  DrawerHeader,
  DrawerScrollView,
  DrawerTitle,
} from "@/components/ui/drawer";
import { Input } from "@/components/ui/input";
import {
  SkeletonList,
  SkeletonNotificationsList,
} from "@/components/ui/skeleton";
import { Text } from "@/components/ui/text";
import { useToast } from "@/components/ui/toast";
import {
  useApproveOverrideMutation,
  useBulkApproveOverridesMutation,
  useDismissAllNotificationsMutation,
  useDismissNotificationMutation,
  useMarkAllReadMutation,
  useMarkNotificationReadMutation,
  useNotificationsQuery,
  useOverrideRequestsQuery,
  useRejectOverrideMutation,
  useUnreadCountQuery,
} from "@/hooks/use-api-queries";
import { useTheme } from "@/hooks/use-theme";
import { useAuth, type OverrideRequestDto } from "@/lib/api";
import { queryKeys } from "@/lib/api/query-keys";
import type { NotificationDto } from "@/lib/api/types";
import type { TranslationKey } from "@/lib/i18n";
import { useI18n } from "@/lib/i18n";
import { useEffectiveContext } from "@/providers/effective-context";
import {
  AcademicCap,
  ArchiveBox,
  Bell,
  BookOpen,
  Calendar,
  CheckCircle,
  Computer,
  CreditCard,
  ExclamationCircle,
  ShieldCheck,
  SoundHigh,
  UserPlus,
} from "@orbis/icons/native";
import { useQueryClient } from "@tanstack/react-query";
import { useRouter } from "expo-router";
import { openBrowserAsync } from "expo-web-browser";
import { useMemo, useState } from "react";
import {
  Alert,
  FlatList,
  Pressable,
  RefreshControl,
  ScrollView,
  Share,
  View,
} from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

const FILTER_CHIPS = [
  "all",
  "approval",
  "archived",
  "grades",
  "attendance",
  "finance",
  "behavior",
  "schedule",
  "enrollment",
  "system",
  "announcement",
] as const;

type FilterChip = (typeof FILTER_CHIPS)[number];

const CHIP_LABEL_MAP: Record<FilterChip, TranslationKey> = {
  all: "filter_all",
  approval: "notifications_category_approval",
  archived: "notifications_archived_filter",
  grades: "notifications_category_grades",
  attendance: "notifications_category_attendance",
  finance: "notifications_category_finance",
  behavior: "notifications_category_behavior",
  schedule: "notifications_category_schedule",
  enrollment: "notifications_category_enrollment",
  system: "notifications_category_system",
  announcement: "notifications_category_announcement",
};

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

type TimeBucket = "today" | "week" | "month" | "older";

function getTimeBucket(isoDate: string, baseTime: number): TimeBucket {
  const diffDays = Math.max(
    0,
    (baseTime - new Date(isoDate).getTime()) / (1000 * 60 * 60 * 24),
  );
  if (diffDays < 1) return "today";
  if (diffDays <= 7) return "week";
  if (diffDays <= 30) return "month";
  return "older";
}

const BUCKET_LABEL_MAP: Record<TimeBucket, TranslationKey> = {
  today: "notifications_section_today",
  week: "notifications_section_last_7_days",
  month: "notifications_section_last_30_days",
  older: "notifications_section_older",
};

type FeedRow =
  | { kind: "section"; id: string; labelKey: TranslationKey }
  | { kind: "notification"; id: string; item: NotificationDto };

export default function NotificationsScreen() {
  const { t, isArabic, formatDate, formatNumber } = useI18n();
  const router = useRouter();
  const queryClient = useQueryClient();
  const insets = useSafeAreaInsets();
  const theme = useTheme();
  const toast = useToast();
  const { user } = useAuth();
  const { hasAnyPermission } = useEffectiveContext();

  const canReadApprovals = hasAnyPermission([
    "workflow:read",
    "workflow:write",
    "workflow:approve",
    "approvals:read",
    "approvals:decide",
    "*",
  ]);
  const canApprove = hasAnyPermission([
    "workflow:approve",
    "approvals:decide",
    "*",
  ]);

  const [activeChip, setActiveChip] = useState<FilterChip>("all");
  const [selected, setSelected] = useState<NotificationDto | null>(null);
  const [detailOpen, setDetailOpen] = useState(false);
  const [openingCheckout, setOpeningCheckout] = useState(false);
  const [checkoutFeedback, setCheckoutFeedback] = useState<TranslationKey>();

  const [selectedApproval, setSelectedApproval] =
    useState<OverrideRequestDto | null>(null);
  const [approvalNotes, setApprovalNotes] = useState("");
  const [processingApprovalId, setProcessingApprovalId] = useState<
    string | null
  >(null);

  const isArchivedView = activeChip === "archived";
  const notifFilter = useMemo(
    () =>
      isArchivedView
        ? { is_dismissed: true }
        : activeChip === "all"
          ? { is_dismissed: false }
          : { category: activeChip, is_dismissed: false },
    [activeChip, isArchivedView],
  );

  const query = useNotificationsQuery(notifFilter);
  const { data: unreadCount } = useUnreadCountQuery();
  const markRead = useMarkNotificationReadMutation();
  const markAllRead = useMarkAllReadMutation();
  const dismiss = useDismissNotificationMutation();
  const dismissAll = useDismissAllNotificationsMutation();

  const approvalsQuery = useOverrideRequestsQuery(
    canReadApprovals ? { status: "pending" } : { mine: true },
  );
  const approveMutation = useApproveOverrideMutation(showTemporaryPassword);
  const rejectMutation = useRejectOverrideMutation();
  const bulkApprove = useBulkApproveOverridesMutation();

  const pendingApprovals = useMemo(() => {
    const items =
      approvalsQuery.data?.pages.flatMap((page) => page.items) ?? [];
    return items.filter((req) => req.status === "pending");
  }, [approvalsQuery.data]);

  const bulkEligibleApprovalsCount = useMemo(
    () =>
      canApprove
        ? pendingApprovals.filter(
            (req) =>
              req.requested_by !== user?.id &&
              req.override_type !== "password_recovery",
          ).length
        : 0,
    [canApprove, pendingApprovals, user?.id],
  );

  const showApprovalsSection =
    (canReadApprovals || pendingApprovals.length > 0) &&
    (activeChip === "all" || activeChip === "approval") &&
    (approvalsQuery.isPending || pendingApprovals.length > 0);

  function showTemporaryPassword(password: string) {
    Alert.alert(
      t("auth_recovery_temporary_password"),
      `${t("auth_recovery_share_password")}\n\n${password}`,
      [
        { text: t("common_confirm"), style: "cancel" },
        {
          text: t("auth_recovery_share_action"),
          onPress: () => {
            void Share.share({ message: password }).catch(() =>
              toast.error(t("common_error")),
            );
          },
        },
      ],
    );
  }

  const getApprovalTypeLabel = (type: string) => {
    switch (type) {
      case "password_recovery":
        return t("auth_recovery_approval");
      case "admission_approval":
        return t("approvals_type_admission");
      case "capacity_override":
        return t("approvals_type_capacity");
      case "grade_change":
        return t("approvals_type_grade_change");
      case "prerequisite_bypass":
        return t("approvals_type_prerequisite");
      case "late_enrollment":
        return t("approvals_type_late_enrollment");
      case "discount_override":
        return t("approvals_type_discount");
      default:
        return type.replace(/_/g, " ");
    }
  };

  const canDecide = (request: OverrideRequestDto) =>
    canApprove &&
    request.status === "pending" &&
    request.requested_by !== user?.id &&
    (request.override_type !== "password_recovery" ||
      hasAnyPermission(["user:password_write", "*"]));

  async function handleApprovalDecision(
    request: OverrideRequestDto,
    action: "approve" | "reject",
    notes?: string,
  ) {
    if (!canDecide(request) || processingApprovalId) return;
    setProcessingApprovalId(request.id);
    const trimmedNotes = notes?.trim() || "";
    try {
      if (action === "approve") {
        await approveMutation.mutateAsync({
          id: request.id,
          notes: trimmedNotes || undefined,
        });
        toast.success(t("approvals_approved_toast"));
      } else {
        await rejectMutation.mutateAsync({
          id: request.id,
          notes: trimmedNotes || t("approvals_default_rejection_reason"),
        });
        toast.success(t("approvals_rejected_toast"));
      }
      setApprovalNotes("");
      setSelectedApproval(null);
    } catch (error: unknown) {
      toast.error(error instanceof Error ? error.message : t("common_error"));
    } finally {
      setProcessingApprovalId(null);
    }
  }

  async function handleBulkApprove() {
    if (bulkApprove.isPending || bulkEligibleApprovalsCount === 0) return;
    try {
      const res = await bulkApprove.mutateAsync({});
      toast.success(
        t("approvals_bulk_approved_toast", {
          count: formatNumber(res.approved_count),
        }),
      );
    } catch (error: unknown) {
      toast.error(error instanceof Error ? error.message : t("common_error"));
    }
  }

  async function handleArchiveAll() {
    if (dismissAll.isPending) return;
    try {
      await dismissAll.mutateAsync();
      toast.success(t("notifications_archive_all_toast"));
    } catch (error: unknown) {
      toast.error(error instanceof Error ? error.message : t("common_error"));
    }
  }

  function formatShortTime(isoDate: string) {
    const baseTime = query.dataUpdatedAt || approvalsQuery.dataUpdatedAt;
    if (!baseTime) return formatDate(isoDate);
    const elapsedMins = Math.max(
      0,
      Math.floor((baseTime - new Date(isoDate).getTime()) / 60000),
    );
    if (elapsedMins < 1) return t("notifications_just_now");
    if (elapsedMins < 60)
      return t("notifications_minutes_ago", {
        count: formatNumber(elapsedMins),
      });
    if (elapsedMins < 1440)
      return t("notifications_hours_ago", {
        count: formatNumber(Math.floor(elapsedMins / 60)),
      });
    if (elapsedMins < 43200)
      return t("notifications_days_ago", {
        count: formatNumber(Math.floor(elapsedMins / 1440)),
      });
    return formatDate(isoDate);
  }

  const feedRows = useMemo<FeedRow[]>(() => {
    const items = query.data ?? [];
    if (items.length === 0) return [];
    const baseTime = query.dataUpdatedAt || 0;
    const rows: FeedRow[] = [];
    let lastBucket: TimeBucket | null = null;
    for (const item of items) {
      if (baseTime > 0) {
        const bucket = getTimeBucket(item.created_at, baseTime);
        if (bucket !== lastBucket) {
          rows.push({
            kind: "section",
            id: `section-${bucket}`,
            labelKey: BUCKET_LABEL_MAP[bucket],
          });
          lastBucket = bucket;
        }
      }
      rows.push({ kind: "notification", id: item.id, item });
    }
    return rows;
  }, [query.data, query.dataUpdatedAt]);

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

  const hasActiveNotifications =
    (query.data?.length ?? 0) > 0 && !isArchivedView;
  const showBulkBar =
    (!isArchivedView && (unreadCount ?? 0) > 0) ||
    hasActiveNotifications ||
    (showApprovalsSection && bulkEligibleApprovalsCount > 1);

  const listHeader = (
    <View className="pb-2">
      {/* Bulk Actions Bar (only actions supported by backend) */}
      {showBulkBar ? (
        <ScrollView
          horizontal
          showsHorizontalScrollIndicator={false}
          contentContainerClassName="flex-row items-center gap-2 px-four pb-3"
        >
          {showApprovalsSection && bulkEligibleApprovalsCount > 1 ? (
            <Pressable
              accessibilityRole="button"
              disabled={bulkApprove.isPending}
              onPress={() => void handleBulkApprove()}
              className="h-8 flex-row items-center gap-1.5 rounded-full bg-primary px-3 active:opacity-80"
            >
              <CheckCircle size={14} color={theme.primaryForeground} />
              <Text className="text-xs font-semibold text-primary-foreground">
                {t("approvals_approve_all")} (
                {formatNumber(bulkEligibleApprovalsCount)})
              </Text>
            </Pressable>
          ) : null}

          {!isArchivedView && (unreadCount ?? 0) > 0 ? (
            <Pressable
              accessibilityRole="button"
              disabled={markAllRead.isPending}
              onPress={() => markAllRead.mutate()}
              className="h-8 flex-row items-center gap-1.5 rounded-full bg-secondary px-3 active:opacity-80"
            >
              <Text className="text-xs font-semibold text-foreground">
                {t("notifications_mark_all_read")}
              </Text>
            </Pressable>
          ) : null}

          {hasActiveNotifications ? (
            <Pressable
              accessibilityRole="button"
              disabled={dismissAll.isPending}
              onPress={() => void handleArchiveAll()}
              className="h-8 flex-row items-center gap-1.5 rounded-full bg-secondary px-3 active:opacity-80"
            >
              <ArchiveBox size={14} color={theme.mutedForeground} />
              <Text className="text-xs font-semibold text-foreground">
                {t("notifications_archive_all")}
              </Text>
            </Pressable>
          ) : null}
        </ScrollView>
      ) : null}

      {/* Inline Pending Approvals (Instagram Follow-Request style rows) */}
      {showApprovalsSection ? (
        <View className="pb-2">
          <View className="flex-row items-center justify-between px-four pb-2">
            <Text className="text-sm font-bold text-foreground">
              {t("approvals_title")}
            </Text>
            {pendingApprovals.length > 0 ? (
              <Text className="font-mono text-xs font-semibold text-primary">
                {formatNumber(pendingApprovals.length)}
              </Text>
            ) : null}
          </View>

          {approvalsQuery.isPending ? (
            <View className="px-four">
              <SkeletonList rows={2} />
            </View>
          ) : (
            pendingApprovals.map((req) => {
              const isBusy = processingApprovalId === req.id;
              const decidable = canDecide(req);
              return (
                <Pressable
                  key={req.id}
                  accessibilityRole="button"
                  onPress={() => {
                    setApprovalNotes("");
                    setSelectedApproval(req);
                  }}
                  className="min-h-[64px] flex-row items-center gap-3 px-four py-2.5 active:bg-muted/60"
                >
                  <View className="h-11 w-11 shrink-0 items-center justify-center rounded-full bg-primary/12">
                    <CheckCircle size={20} color={theme.primary} />
                  </View>

                  <View className="min-w-0 flex-1">
                    <Text
                      numberOfLines={2}
                      className="text-start text-sm leading-5 text-foreground"
                    >
                      <Text className="font-semibold text-foreground">
                        {getApprovalTypeLabel(req.override_type)}
                      </Text>
                      {req.reason ? ` — ${req.reason}` : ""}
                      <Text className="text-xs text-muted-foreground">
                        {" "}
                        {formatShortTime(req.created_at)}
                      </Text>
                    </Text>
                  </View>

                  {decidable ? (
                    <View className="shrink-0 flex-row items-center gap-1.5">
                      <Pressable
                        accessibilityRole="button"
                        disabled={isBusy}
                        onPress={() =>
                          void handleApprovalDecision(req, "approve")
                        }
                        className="h-8 items-center justify-center rounded-lg bg-primary px-3 active:opacity-80"
                      >
                        <Text className="text-xs font-semibold text-primary-foreground">
                          {t("approvals_approve")}
                        </Text>
                      </Pressable>
                      <Pressable
                        accessibilityRole="button"
                        disabled={isBusy}
                        onPress={() =>
                          void handleApprovalDecision(req, "reject")
                        }
                        className="h-8 items-center justify-center rounded-lg bg-secondary px-2.5 active:opacity-80"
                      >
                        <Text className="text-xs font-semibold text-foreground">
                          {t("approvals_reject")}
                        </Text>
                      </Pressable>
                    </View>
                  ) : null}
                </Pressable>
              );
            })
          )}
        </View>
      ) : null}
    </View>
  );

  return (
    <View className="flex-1 bg-background">
      <Header
        title={t("home_notifications")}
        showBack
        onBack={() => router.back()}
      />

      {/* Instagram-style Horizontal Pill Filters */}
      <View className="pb-2">
        <ScrollView
          horizontal
          showsHorizontalScrollIndicator={false}
          contentContainerClassName="flex-row items-center gap-2 px-four py-1.5"
        >
          {FILTER_CHIPS.map((chip) => {
            const active = chip === activeChip;
            return (
              <Pressable
                key={chip}
                accessibilityRole="tab"
                accessibilityState={{ selected: active }}
                onPress={() => setActiveChip(chip)}
                className={`h-8 items-center justify-center rounded-lg px-3.5 active:opacity-80 ${
                  active ? "bg-foreground" : "bg-secondary"
                }`}
              >
                <Text
                  className={`text-xs font-semibold ${
                    active ? "text-background" : "text-foreground"
                  }`}
                >
                  {t(CHIP_LABEL_MAP[chip])}
                </Text>
              </Pressable>
            );
          })}
        </ScrollView>
      </View>

      <FlatList
        data={feedRows}
        keyExtractor={(row) => row.id}
        showsVerticalScrollIndicator={false}
        ListHeaderComponent={listHeader}
        contentContainerStyle={{
          flexGrow: 1,
          paddingBottom: insets.bottom + 96,
        }}
        refreshControl={
          <RefreshControl
            refreshing={query.isRefetching || approvalsQuery.isRefetching}
            onRefresh={() => {
              void query.refetch();
              void approvalsQuery.refetch();
            }}
            tintColor={theme.primary}
          />
        }
        ListEmptyComponent={
          pendingApprovals.length > 0 && showApprovalsSection ? undefined : (
            <View className="flex-1 items-center justify-center gap-3 px-five py-eight">
              {query.isPending ? (
                <SkeletonNotificationsList rows={6} />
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
          )
        }
        renderItem={({ item: row }) => {
          if (row.kind === "section") {
            return (
              <View className="px-four pb-1.5 pt-3">
                <Text className="text-start text-sm font-bold text-foreground">
                  {t(row.labelKey)}
                </Text>
              </View>
            );
          }

          const notif = row.item;
          return (
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={title(notif)}
              onPress={() => openNotification(notif)}
              className="min-h-[64px] flex-row items-center gap-3 px-four py-2.5 active:bg-muted/60"
            >
              <View className="relative h-11 w-11 shrink-0 items-center justify-center rounded-full bg-secondary">
                {getCategoryIcon(notif.category, 20, theme.foreground)}
                {!notif.is_read ? (
                  <View className="absolute right-0 top-0 h-2.5 w-2.5 rounded-full border-2 border-background bg-primary" />
                ) : null}
              </View>

              <View className="min-w-0 flex-1">
                <Text
                  numberOfLines={2}
                  className="text-start text-sm leading-5 text-foreground"
                >
                  <Text className="font-semibold text-foreground">
                    {title(notif)}
                  </Text>
                  {body(notif) ? ` ${body(notif)}` : ""}
                  <Text className="text-xs text-muted-foreground">
                    {" "}
                    {formatShortTime(notif.created_at)}
                  </Text>
                </Text>
              </View>

              {!isArchivedView ? (
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel={t("notifications_dismiss")}
                  hitSlop={8}
                  onPress={() => dismiss.mutate(notif.id)}
                  className="h-8 w-8 shrink-0 items-center justify-center rounded-full active:bg-secondary"
                >
                  <ArchiveBox size={16} color={theme.mutedForeground} />
                </Pressable>
              ) : null}
            </Pressable>
          );
        }}
      />

      {/* Notification Detail Drawer */}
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
                {!isArchivedView ? (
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
                ) : null}
              </DrawerFooter>
            </>
          ) : null}
        </DrawerContent>
      </Drawer>

      {/* Approval Decision Drawer */}
      <Drawer
        visible={Boolean(selectedApproval)}
        onClose={() => setSelectedApproval(null)}
      >
        <DrawerContent>
          {selectedApproval ? (
            <>
              <DrawerHeader>
                <DrawerTitle>
                  {getApprovalTypeLabel(selectedApproval.override_type)}
                </DrawerTitle>
              </DrawerHeader>
              <DrawerScrollView contentContainerClassName="gap-three px-five pb-four">
                <Text className="text-start text-xs text-muted-foreground">
                  {formatDate(selectedApproval.created_at)}
                </Text>
                {selectedApproval.reason ? (
                  <Text className="text-start text-sm leading-6 text-foreground">
                    {selectedApproval.reason}
                  </Text>
                ) : null}
                {canDecide(selectedApproval) ? (
                  <Input
                    value={approvalNotes}
                    onChangeText={setApprovalNotes}
                    placeholder={t("approvals_notes_placeholder")}
                    multiline
                  />
                ) : null}
              </DrawerScrollView>
              {canDecide(selectedApproval) ? (
                <DrawerFooter>
                  <Button
                    title={t("approvals_approve")}
                    loading={processingApprovalId === selectedApproval.id}
                    disabled={Boolean(processingApprovalId)}
                    onPress={() =>
                      void handleApprovalDecision(
                        selectedApproval,
                        "approve",
                        approvalNotes,
                      )
                    }
                  />
                  <Button
                    title={t("approvals_reject")}
                    variant="outline"
                    disabled={Boolean(processingApprovalId)}
                    onPress={() =>
                      void handleApprovalDecision(
                        selectedApproval,
                        "reject",
                        approvalNotes,
                      )
                    }
                  />
                </DrawerFooter>
              ) : null}
            </>
          ) : null}
        </DrawerContent>
      </Drawer>
    </View>
  );
}
