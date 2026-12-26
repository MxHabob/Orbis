/**
 * @module @orbis/mobile/components/custom-drawer-content
 *
 * ChatGPT-style Drawer Sidebar:
 * - Floating gradient Header with "Orbis" title + circular Search toggle
 * - Clean role-aware navigation links + hairline separator
 * - AI conversations list with active/pending dot indicator
 * - Sticky bottom bar with User Avatar (-> /profile) and "Orbis AI" pill CTA
 */

import {
  BookOpen,
  Camera,
  ClipboardCheck,
  Home,
  Mulverse,
  Sparkles,
} from "@orbis/icons/native";
import { useRouter } from "expo-router";
import React, { useEffect, useMemo, useState } from "react";
import {
  Keyboard,
  ScrollView,
  StyleSheet,
  Text,
  TouchableOpacity,
  View,
} from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { Header } from "@/components/header";
import { InstitutionSwitcher } from "@/components/institutions/institution-switcher";
import { Avatar } from "@/components/ui/avatar";
import { useEntitlements } from "@/hooks/use-entitlements";
import { useTheme } from "@/hooks/use-theme";
import {
  type AiChatThread,
  isAiThreadPending,
  loadActiveAiThreadId,
  loadAiThreads,
  saveActiveAiThreadId,
  subscribeAiHistory,
} from "@/lib/ai/chat-history";
import { useAuth } from "@/lib/api";
import { getRoleWorkspace } from "@/lib/api/roles";
import { useI18n } from "@/lib/i18n";
import { useEffectiveContext } from "@/providers/effective-context";

export function CustomDrawerContent(props: {
  state?: { index: number; routes: { name: string }[] };
  navigation: {
    closeDrawer: () => void;
    addListener?: (event: string, cb: () => void) => () => void;
  };
}) {
  const DRAWER_HEADER_HEIGHT = 68;
  const insets = useSafeAreaInsets();
  const router = useRouter();
  const { user } = useAuth();
  const { t, isArabic } = useI18n();
  const theme = useTheme();
  const { activeRole, hasAnyPermission } = useEffectiveContext();
  const { isModuleEnabled } = useEntitlements();

  const scopeKey = `${user?.org_id ?? "default"}:${user?.id ?? "guest"}`;
  const [threads, setThreads] = useState<AiChatThread[]>([]);
  const [activeThreadId, setActiveThreadId] = useState<string | null>(null);

  useEffect(() => {
    let mounted = true;
    const refresh = () => {
      void Promise.all([
        loadAiThreads(scopeKey),
        loadActiveAiThreadId(scopeKey),
      ]).then(([items, savedId]) => {
        if (!mounted) return;
        setThreads(items);
        setActiveThreadId(savedId);
      });
    };
    refresh();
    const unsub = subscribeAiHistory(refresh);
    return () => {
      mounted = false;
      unsub();
    };
  }, [scopeKey]);

  // Dismiss keyboard when drawer opens
  useEffect(() => {
    if (!props.navigation?.addListener) return;
    const unsubscribe = props.navigation.addListener("drawerOpen", () => {
      Keyboard.dismiss();
    });
    return unsubscribe;
  }, [props.navigation]);

  const displayName = user
    ? isArabic
      ? user.full_name_ar || user.full_name
      : user.full_name
    : t("profile_user_default");

  const workspace = getRoleWorkspace(activeRole);
  const learningEnabled = isModuleEnabled("learning");
  const liveEnabled = isModuleEnabled("live");
  const canApprove = hasAnyPermission([
    "approvals:read",
    "approvals:decide",
    "*",
  ]);

  const handleLinkPress = (route: string) => {
    props.navigation.closeDrawer();
    router.push(route as never);
  };

  const handleOpenThread = (threadId: string) => {
    props.navigation.closeDrawer();
    void saveActiveAiThreadId(scopeKey, threadId).then(() => {
      router.push("/(app)/ai-chat");
    });
  };

  const handleAvatarPress = () => {
    props.navigation.closeDrawer();
    router.push("/profile");
  };

  const navItems = useMemo(() => {
    const list: {
      id: string;
      label: string;
      icon: React.ReactNode;
      route: string;
    }[] = [
      {
        id: "home",
        label: t("tab_home"),
        icon: <Home size={20} color={theme.text} />,
        route: "/(app)/(tabs)",
      },
      {
        id: "behavior",
        label: t("tab_behavior_ai"),
        icon: <ClipboardCheck size={20} color={theme.text} />,
        route: "/(app)/(tabs)/behavior",
      },
    ];

    if (learningEnabled) {
      list.push({
        id: "learning",
        label: t("learning_title"),
        icon: <BookOpen size={20} color={theme.text} />,
        route: "/(app)/learning",
      });
    }

    if (liveEnabled) {
      list.push({
        id: "live",
        label: t("live_title"),
        icon: <Camera size={20} color={theme.text} />,
        route: "/(app)/live",
      });
    }

    if (workspace === "staff" && canApprove) {
      list.push({
        id: "approvals",
        label: t("approvals_title"),
        icon: <ClipboardCheck size={20} color={theme.text} />,
        route: "/(app)/notifications",
      });
    }

    list.push({
      id: "vision",
      label: t("sidebar_vision_title"),
      icon: <Sparkles size={20} color={theme.text} />,
      route: "/(app)/(modal)/about-orbis",
    });

    return list;
  }, [canApprove, learningEnabled, liveEnabled, t, theme.text, workspace]);

  return (
    <View
      style={[
        styles.drawerContainer,
        {
          backgroundColor: theme.background,
          paddingRight: isArabic ? insets.right : 0,
          paddingLeft: isArabic ? 0 : insets.left,
          direction: isArabic ? "rtl" : "ltr",
        },
      ]}
    >
      {/* Top Floating Gradient Header: Institution Switcher + User Avatar */}
      <Header floating height={DRAWER_HEADER_HEIGHT} showTitle={false}>
        <View style={styles.headerRow}>
          <InstitutionSwitcher
            onBeforeNavigate={() => props.navigation.closeDrawer()}
          />

          <TouchableOpacity
            activeOpacity={0.8}
            onPress={handleAvatarPress}
            accessibilityRole="button"
            accessibilityLabel={t("header_profile")}
          >
            <Avatar name={displayName} imageUrl={user?.avatar_url} size={42} />
          </TouchableOpacity>
        </View>
      </Header>

      <ScrollView
        style={styles.scrollArea}
        contentContainerStyle={{
          paddingTop: DRAWER_HEADER_HEIGHT + insets.top + 4,
          paddingBottom: 72 + insets.bottom,
        }}
        directionalLockEnabled
        alwaysBounceHorizontal={false}
        showsVerticalScrollIndicator={false}
        keyboardDismissMode="on-drag"
        keyboardShouldPersistTaps="handled"
      >
        {/* Primary Navigation Links (uniform flat style, no active highlight) */}
        <View style={styles.navSection}>
          {navItems.map((item) => (
            <TouchableOpacity
              key={item.id}
              activeOpacity={0.7}
              style={styles.navItem}
              onPress={() => handleLinkPress(item.route)}
            >
              <View style={styles.navIconWrap}>{item.icon}</View>
              <Text
                style={[styles.navLabel, { color: theme.text }]}
                numberOfLines={1}
              >
                {item.label}
              </Text>
            </TouchableOpacity>
          ))}
        </View>

        {/* Subtle Divider */}
        <View style={[styles.divider, { backgroundColor: theme.border }]} />

        {/* AI Conversations */}
        <View style={styles.threadsSection}>
          {threads.length === 0 ? (
            <Text style={[styles.emptyThreads, { color: theme.textSecondary }]}>
              {t("ai_chat_history_empty")}
            </Text>
          ) : (
            threads.slice(0, 12).map((thread) => {
              const isActive =
                thread.id === activeThreadId ||
                isAiThreadPending(scopeKey, thread.id);
              return (
                <TouchableOpacity
                  key={thread.id}
                  activeOpacity={0.7}
                  onPress={() => handleOpenThread(thread.id)}
                  style={styles.threadRow}
                >
                  <Text
                    style={[styles.threadTitle, { color: theme.text }]}
                    numberOfLines={1}
                  >
                    {thread.title}
                  </Text>
                  {isActive ? (
                    <View
                      style={[
                        styles.activeDot,
                        { backgroundColor: theme.primary },
                      ]}
                    />
                  ) : null}
                </TouchableOpacity>
              );
            })
          )}
        </View>
      </ScrollView>

      {/* Bottom Sticky Footer: Powered by Mulverse */}
      <View
        style={[
          styles.bottomFooter,
          {
            backgroundColor: theme.background,
            paddingBottom: Math.max(insets.bottom, 12) + 8,
            justifyContent: "center",
            direction: "ltr",
            gap: 6,
          },
        ]}
      >
        <Mulverse size={12} color={theme.textSecondary} />
        <Text
          numberOfLines={1}
          style={{
            fontSize: 12,
            fontWeight: "500",
            color: theme.textSecondary,
          }}
        >
          Powered by Mulverse
        </Text>
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  drawerContainer: {
    flex: 1,
  },
  headerRow: {
    flex: 1,
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingHorizontal: 20,
  },
  brandTitle: {
    fontSize: 22,
    fontWeight: "700",
    letterSpacing: -0.4,
  },
  searchCircleBtn: {
    width: 40,
    height: 40,
    borderRadius: 20,
    alignItems: "center",
    justifyContent: "center",
  },
  scrollArea: {
    flex: 1,
  },
  searchBoxWrap: {
    paddingHorizontal: 16,
    paddingBottom: 8,
  },
  navSection: {
    paddingVertical: 4,
  },
  navItem: {
    flexDirection: "row",
    alignItems: "center",
    paddingVertical: 11,
    paddingHorizontal: 16,
    marginHorizontal: 10,
    borderRadius: 10,
    gap: 14,
  },
  navIconWrap: {
    width: 24,
    alignItems: "center",
    justifyContent: "center",
  },
  navLabel: {
    flex: 1,
    fontSize: 15,
  },
  divider: {
    height: StyleSheet.hairlineWidth,
    marginHorizontal: 20,
    marginVertical: 12,
  },
  threadsSection: {
    paddingHorizontal: 16,
    gap: 2,
  },
  threadRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingVertical: 11,
    paddingHorizontal: 6,
    gap: 10,
  },
  threadTitle: {
    flex: 1,
    fontSize: 15,
    fontWeight: "400",
  },
  activeDot: {
    width: 8,
    height: 8,
    borderRadius: 4,
  },
  emptyThreads: {
    fontSize: 13,
    paddingHorizontal: 6,
    paddingVertical: 8,
  },
  bottomFooter: {
    position: "absolute",
    left: 0,
    right: 0,
    bottom: 0,
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingHorizontal: 18,
    paddingTop: 10,
  },
  chatPillBtn: {
    height: 44,
    borderRadius: 22,
    paddingHorizontal: 18,
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "center",
    gap: 8,
  },
  chatPillText: {
    fontSize: 15,
    fontWeight: "600",
  },
});
