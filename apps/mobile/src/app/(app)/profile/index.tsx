/**
 * @module @orbis/mobile/app/(app)/profile/index
 *
 * Unified Settings & Profile hub matching Authen's exact architecture:
 * Floating gradient Header, centered SettingsProfileHeader, grouped
 * SettingsSectionCard rows, and destructive sign-out action.
 */

import {
  AppNotification,
  ArrowUpCircle,
  BuildingOffice,
  CheckCircle,
  Cog6,
  GlobeAlt,
  Headphone,
  InfoCircle,
  LockClosed,
} from "@orbis/icons/native";
import Constants from "expo-constants";
import { useRouter } from "expo-router";
import React, { useState } from "react";
import { TouchableOpacity, View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { FLOATING_HEADER_OFFSET, Header } from "@/components/header";
import { LinkedInstitutionsSheet } from "@/components/institutions/linked-institutions-sheet";
import { ScreenScrollView } from "@/components/layout/screen-scroll-view";
import {
  SettingsActionButton,
  SettingsRow,
  SettingsSectionCard,
  SettingsSectionLabel,
} from "@/components/settings/settings-primitives";
import { SettingsProfileHeader } from "@/components/settings/settings-profile-header";
import { SupportDrawer } from "@/components/support-drawer";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Text } from "@/components/ui/text";
import { useToast } from "@/components/ui/toast";
import { useCurrentOrgQuery } from "@/hooks/use-api-queries";
import { useTheme } from "@/hooks/use-theme";
import { useAuth } from "@/lib/api";
import { useLiveCall } from "@/components/live/live-call-provider";
import {
  checkForMobileAppUpdate,
  installMobileUpdate,
  type AvailableRelease,
} from "@/lib/app-updates";
import { useI18n } from "@/lib/i18n";
import type { TranslationKey } from "@/lib/i18n/types";
import { getOrganizationWebsite } from "@/lib/web-urls";

const roleKeys: Record<string, TranslationKey> = {
  teacher: "auth_role_teacher",
  student: "auth_role_student",
  parent: "auth_role_parent",
  guardian: "auth_role_parent",
  admin: "auth_role_admin",
};

export default function ProfileSettingsScreen() {
  const router = useRouter();
  const theme = useTheme();
  const toast = useToast();
  const insets = useSafeAreaInsets();
  const { user, logout, institutions, selectedInstitution } = useAuth();
  const { t, isArabic, locale } = useI18n();
  const organizationQuery = useCurrentOrgQuery();

  const [isSupportDrawerVisible, setIsSupportDrawerVisible] = useState(false);
  const [institutionsSheetOpen, setInstitutionsSheetOpen] = useState(false);
  const [activeDialog, setActiveDialog] = useState<"signOut" | "update" | null>(
    null,
  );
  const [availableRelease, setAvailableRelease] =
    useState<AvailableRelease | null>(null);
  const [downloading, setDownloading] = useState(false);
  const [progress, setProgress] = useState<number>();
  const [needsPermission, setNeedsPermission] = useState(false);
  const { activeSessionId } = useLiveCall();
  const [isCheckingUpdates, setIsCheckingUpdates] = useState(false);

  const organizationWebsite = getOrganizationWebsite(organizationQuery.data);
  const appVersion =
    Constants.nativeAppVersion ?? Constants.expoConfig?.version ?? "1.0.0";

  const displayName = user
    ? isArabic
      ? user.full_name_ar || user.full_name
      : user.full_name
    : t("profile_user_default");

  const roles = (user?.roles ?? []).map((role) => {
    const key = roleKeys[role.toLowerCase()];
    return key ? t(key) : role;
  });

  const activeOrgName = selectedInstitution
    ? isArabic
      ? selectedInstitution.name_ar || selectedInstitution.name
      : selectedInstitution.name
    : t("auth_institution_switch");

  const handleCheckUpdates = async () => {
    setIsCheckingUpdates(true);
    try {
      const update = await checkForMobileAppUpdate(appVersion);
      if (update.status === "update_available") {
        setAvailableRelease(update);
        setNeedsPermission(false);
        setProgress(undefined);
        setActiveDialog("update");
      } else if (update.status === "no_mobile_release") {
        toast.info(t("update_unavailable"));
      } else {
        toast.info(`${t("profile_about_version")}: ${appVersion}`);
      }
    } catch {
      toast.error(t("common_error"));
    } finally {
      setIsCheckingUpdates(false);
    }
  };

  const handleInstall = async () => {
    if (!availableRelease || downloading) return;
    if (activeSessionId) {
      toast.info(t("update_in_call"));
      return;
    }
    setDownloading(true);
    setProgress(undefined);
    try {
      const status = await installMobileUpdate(availableRelease, setProgress);
      if (status === "permission") {
        setNeedsPermission(true);
      } else {
        setActiveDialog(null);
      }
    } catch {
      toast.error(t("update_failed"));
    } finally {
      setDownloading(false);
    }
  };

  return (
    <View className="flex-1 bg-background">
      <Header floating showBack showTitle={false} />

      <ScreenScrollView
        edges={["bottom", "left", "right"]}
        contentContainerStyle={{
          paddingTop: insets.top + FLOATING_HEADER_OFFSET + 8,
          paddingBottom: insets.bottom + 32,
          gap: 16,
        }}
      >
        <TouchableOpacity
          activeOpacity={0.8}
          onPress={() => router.push("/(app)/profile/account")}
          className="my-2 items-center"
        >
          <SettingsProfileHeader
            displayName={displayName}
            email={user?.email || undefined}
            avatarUrl={user?.avatar_url}
          />
        </TouchableOpacity>

        {/* Account Section */}
        <View>
          <SettingsSectionLabel>
            {t("profile_account_section_title")}
          </SettingsSectionLabel>
          <SettingsSectionCard>
            <SettingsRow
              icon={<BuildingOffice size={20} color={theme.mutedForeground} />}
              title={t("auth_institution_switch")}
              value={
                institutions.length > 1
                  ? `${activeOrgName} (${institutions.length})`
                  : activeOrgName
              }
              onPress={() => setInstitutionsSheetOpen(true)}
            />
            <SettingsRow
              icon={<CheckCircle size={20} color={theme.mutedForeground} />}
              title={t("profile_menu_account")}
              value={roles[0] || undefined}
              onPress={() => router.push("/(app)/profile/account")}
            />
            <SettingsRow
              icon={<InfoCircle size={20} color={theme.mutedForeground} />}
              title={t("profile_email")}
              value={user?.email || "—"}
              showChevron={false}
              isLast
            />
          </SettingsSectionCard>
        </View>

        {/* General Preferences */}
        <View>
          <SettingsSectionLabel>
            {t("profile_personalization_title")}
          </SettingsSectionLabel>
          <SettingsSectionCard>
            <SettingsRow
              icon={<Cog6 size={20} color={theme.mutedForeground} />}
              title={t("profile_menu_preferences")}
              value={locale === "ar" ? "العربية" : "English"}
              onPress={() => router.push("/(app)/profile/preferences")}
            />
            <SettingsRow
              icon={<AppNotification size={20} color={theme.mutedForeground} />}
              title={t("home_notifications")}
              onPress={() =>
                router.push("/(app)/profile/notification-preferences")
              }
            />
            <SettingsRow
              icon={<LockClosed size={20} color={theme.mutedForeground} />}
              title={t("profile_menu_security")}
              onPress={() => router.push("/(app)/profile/security")}
              isLast
            />
          </SettingsSectionCard>
        </View>

        {/* Help & Support */}
        <View>
          <SettingsSectionLabel>
            {t("profile_help_center_title")}
          </SettingsSectionLabel>
          <SettingsSectionCard>
            <SettingsRow
              icon={<Headphone size={20} color={theme.mutedForeground} />}
              title={t("profile_help_title")}
              onPress={() => setIsSupportDrawerVisible(true)}
              isLast={!organizationWebsite}
            />
            {organizationWebsite ? (
              <SettingsRow
                icon={<GlobeAlt size={20} color={theme.mutedForeground} />}
                title={t("profile_organization_website")}
                onPress={() =>
                  router.push({
                    pathname: "/(app)/webviewer",
                    params: {
                      url: organizationWebsite,
                      title: t("profile_organization_website"),
                    },
                  })
                }
                isLast
              />
            ) : null}
          </SettingsSectionCard>
        </View>

        {/* About */}
        <View>
          <SettingsSectionLabel>
            {t("profile_about_title")}
          </SettingsSectionLabel>
          <SettingsSectionCard>
            <SettingsRow
              icon={<GlobeAlt size={20} color={theme.mutedForeground} />}
              title={t("profile_about_mulverse")}
              onPress={() =>
                router.push({
                  pathname: "/(app)/webviewer",
                  params: {
                    url: "https://mulverse.com",
                    title: t("profile_about_mulverse"),
                  },
                })
              }
            />
            <SettingsRow
              icon={<ArrowUpCircle size={20} color={theme.mutedForeground} />}
              title={t("update_check")}
              onPress={() => void handleCheckUpdates()}
              isLoading={isCheckingUpdates}
              isLast
            />
          </SettingsSectionCard>
        </View>

        {/* Sign Out */}
        <View className="mt-4">
          <SettingsActionButton
            label={t("profile_sign_out")}
            variant="destructive"
            onPress={() => setActiveDialog("signOut")}
          />
        </View>

        {/* Simple Boxless App Footer */}
        <View className="items-center gap-0.5 pt-2">
          <Text className="text-xs font-medium text-muted-foreground">
            {t("profile_footer_app_name")}
          </Text>
          <Text className="text-xs text-muted-foreground">
            {t("profile_footer_app_details", { version: appVersion })}
          </Text>
          <Text className="text-xs text-muted-foreground">
            {t("profile_about_company")}
          </Text>
        </View>
      </ScreenScrollView>

      <SupportDrawer
        visible={isSupportDrawerVisible}
        onClose={() => setIsSupportDrawerVisible(false)}
      />

      <LinkedInstitutionsSheet
        visible={institutionsSheetOpen}
        onClose={() => setInstitutionsSheetOpen(false)}
      />

      <Dialog
        visible={activeDialog === "signOut"}
        onClose={() => setActiveDialog(null)}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("profile_sign_out")}</DialogTitle>
            <DialogDescription>
              {t("profile_sign_out_confirm")}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button
              title={t("common_cancel")}
              variant="outline"
              onPress={() => setActiveDialog(null)}
            />
            <Button
              title={t("profile_sign_out")}
              variant="destructive"
              onPress={() => {
                setActiveDialog(null);
                void logout();
              }}
            />
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog
        visible={activeDialog === "update" && Boolean(availableRelease)}
        onClose={() => {
          if (!downloading) setActiveDialog(null);
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("update_new")}</DialogTitle>
            <DialogDescription>
              {downloading
                ? [
                    t("update_downloading"),
                    progress === undefined ? "" : progress + "%",
                  ]
                    .join(" ")
                    .trim()
                : needsPermission
                  ? t("update_permission")
                  : availableRelease?.latestVersion}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button
              title={t("common_cancel")}
              variant="outline"
              disabled={downloading}
              onPress={() => setActiveDialog(null)}
            />
            <Button
              title={t("update_install")}
              loading={downloading}
              onPress={() => void handleInstall()}
            />
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </View>
  );
}
