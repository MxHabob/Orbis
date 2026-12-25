import {
  BuildingOffice,
  Camera,
  CheckCircle,
  Search,
} from "@orbis/icons/native";
import { useLocalSearchParams, useRouter } from "expo-router";
import { useCallback } from "react";
import {
  FlatList,
  type ListRenderItemInfo,
  Platform,
  Pressable,
  RefreshControl,
  View,
} from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";
import { InstitutionCard } from "@/components/institutions/institution-card";
import {
  isLocalDiscoveryAvailable,
  LocalInstitutionDiscovery,
} from "@/components/institutions/local-institution-discovery";
import { Screen } from "@/components/layout/screen";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { Input } from "@/components/ui/input";
import { Skeleton } from "@/components/ui/skeleton";
import { Text } from "@/components/ui/text";
import { useInstitutionSelect } from "@/hooks/use-institution-select";
import { useTheme } from "@/hooks/use-theme";
import type { DirectoryInstitution } from "@/lib/api/institution-discovery";
import { useI18n } from "@/lib/i18n";

const CardSeparator = () => <View className="h-three" />;

export default function InstitutionSelectScreen() {
  const router = useRouter();
  const { institutionQr } = useLocalSearchParams<{
    institutionQr?: string;
  }>();
  const insets = useSafeAreaInsets();
  const theme = useTheme();
  const { t, locale, isArabic } = useI18n();

  const qrValue = typeof institutionQr === "string" ? institutionQr : null;
  const {
    isInitializing,
    search,
    setSearch,
    screenError,
    selectedInstitution,
    selectedLocalInstitution,
    selectedLocalNeedsReconnect,
    selectedLocalHealthQuery,
    directoryQuery,
    visibleInstitutions,
    connectingId,
    connectInstitution,
  } = useInstitutionSelect({ qrValue });

  const renderInstitution = useCallback(
    ({ item }: ListRenderItemInfo<DirectoryInstitution>) => (
      <InstitutionCard
        institution={item}
        name={isArabic && item.name_ar ? item.name_ar : item.name}
        isCurrent={selectedInstitution?.deployment_id === item.deployment_id}
        isBusy={connectingId === item.deployment_id}
        disabled={connectingId !== null}
        localLabel={t("auth_institution_local_label")}
        variant="launcher"
        onPress={connectInstitution}
      />
    ),
    [
      connectInstitution,
      connectingId,
      isArabic,
      selectedInstitution?.deployment_id,
      t,
    ],
  );

  const directoryError = directoryQuery.isError
    ? t("auth_institution_search_error")
    : null;

  const renderEmpty = useCallback(() => {
    if (isInitializing || directoryQuery.isPending) {
      return (
        <View className="gap-three py-four">
          <Skeleton width="100%" height={84} borderRadius={8} />
          <Skeleton width="100%" height={84} borderRadius={8} />
          <Skeleton width="100%" height={84} borderRadius={8} />
        </View>
      );
    }

    if (directoryError) {
      return (
        <View className="items-center gap-4 px-5 py-8">
          <Text
            accessibilityRole="alert"
            className="text-center text-sm leading-5 text-destructive"
          >
            {directoryError}
          </Text>
          <Button
            title={t("common_retry")}
            variant="outline"
            onPress={() => void directoryQuery.refetch()}
          />
        </View>
      );
    }

    return (
      <EmptyState
        icon={BuildingOffice}
        title={t("auth_institution_no_matches")}
        actionTitle={
          search ? t("auth_institution_empty_search_action") : undefined
        }
        onAction={search ? () => setSearch("") : undefined}
      />
    );
  }, [directoryError, directoryQuery, isInitializing, search, setSearch, t]);

  return (
    <Screen edges={["top", "left", "right"]}>
      <View className="w-full max-w-[680px] flex-1 self-center bg-background">
        {/* Large Calm Title (No Header Bar) */}
        <View className="px-four pb-1 pt-four">
          <Text
            accessibilityRole="header"
            className="text-3xl font-bold tracking-tight text-foreground"
          >
            {t("auth_institution_search_title")}
          </Text>
        </View>

        {/* Search & QR Action Bar */}
        <View className="flex-row items-center gap-two bg-background px-four py-3">
          <View className="min-w-0 flex-1">
            <Input
              accessibilityLabel={t("auth_institution_filter_label")}
              placeholder={t("auth_institution_search_placeholder")}
              value={search}
              onChangeText={setSearch}
              icon={<Search size={18} color={theme.textMuted} />}
              returnKeyType="search"
              autoCapitalize="none"
              autoCorrect={false}
              clearButtonMode="while-editing"
            />
          </View>
          {Platform.OS !== "web" ? (
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={t("auth_institution_local_scan")}
              onPress={() => router.push("/institution-scan")}
              className="h-12 w-12 shrink-0 items-center justify-center rounded-md border border-border bg-card active:bg-muted"
            >
              <Camera size={20} color={theme.foreground} />
            </Pressable>
          ) : null}
        </View>

        <FlatList
          data={visibleInstitutions}
          keyExtractor={(institution) => institution.deployment_id}
          renderItem={renderInstitution}
          ItemSeparatorComponent={CardSeparator}
          ListHeaderComponent={
            <View>
              {Platform.OS !== "web" && isLocalDiscoveryAvailable ? (
                <View className="-mx-four">
                  <LocalInstitutionDiscovery
                    connectingId={connectingId}
                    selectedInstitution={selectedInstitution}
                    onConnect={connectInstitution}
                  />
                </View>
              ) : null}

              {visibleInstitutions.length > 0 ? (
                <Text className="pb-2 pt-3 text-xs font-semibold tracking-wider text-muted-foreground">
                  {t("auth_institution_directory_title").toLocaleUpperCase(
                    locale,
                  )}
                </Text>
              ) : null}
            </View>
          }
          ListEmptyComponent={renderEmpty}
          ListFooterComponent={
            directoryError && visibleInstitutions.length > 0 ? (
              <View className="mt-four flex-row items-center justify-between gap-3 rounded-md border border-destructive/30 bg-destructive/10 px-3 py-2">
                <Text
                  accessibilityRole="alert"
                  className="flex-1 text-xs leading-5 text-destructive"
                >
                  {directoryError}
                </Text>
                <Button
                  title={t("common_retry")}
                  variant="outline"
                  size="sm"
                  onPress={() => void directoryQuery.refetch()}
                />
              </View>
            ) : undefined
          }
          contentContainerStyle={{
            flexGrow: 1,
            paddingHorizontal: 16,
            paddingBottom: Math.max(insets.bottom, 16) + 12,
          }}
          keyboardShouldPersistTaps="handled"
          keyboardDismissMode="on-drag"
          automaticallyAdjustKeyboardInsets
          showsVerticalScrollIndicator={false}
          refreshControl={
            <RefreshControl
              refreshing={directoryQuery.isRefetching}
              onRefresh={() => void directoryQuery.refetch()}
              tintColor={theme.primary}
              colors={[theme.primary]}
              progressBackgroundColor={theme.backgroundElement}
            />
          }
          initialNumToRender={10}
          maxToRenderPerBatch={10}
          windowSize={7}
          removeClippedSubviews={Platform.OS === "android"}
        />

        {/* Calm Bottom Action Bar (shown only when an institution is selected or an error occurs) */}
        {selectedInstitution || screenError ? (
          <View
            className="bg-background px-four pt-3"
            style={{ paddingBottom: Math.max(insets.bottom, 16) }}
          >
            {screenError ? (
              <Text
                accessibilityRole="alert"
                className="mb-2 text-center text-xs leading-4 text-destructive"
              >
                {screenError}
              </Text>
            ) : null}
            {selectedLocalInstitution && !selectedLocalHealthQuery.isSuccess ? (
              <Text
                accessibilityRole={
                  selectedLocalHealthQuery.isError ? "alert" : undefined
                }
                className="mb-3 text-center text-xs leading-4 text-muted-foreground"
              >
                {selectedLocalHealthQuery.isError
                  ? t("auth_institution_connection_error")
                  : t("auth_institution_lan_checking")}
              </Text>
            ) : selectedLocalNeedsReconnect ? (
              <Text
                accessibilityRole="alert"
                className="mb-3 text-center text-xs leading-4 text-muted-foreground"
              >
                {t("auth_institution_local_reconnect_required")}
              </Text>
            ) : selectedInstitution ? (
              <View className="mb-3 flex-row items-center gap-two">
                <CheckCircle size={16} color={theme.primary} />
                <Text
                  numberOfLines={1}
                  className="flex-1 text-sm font-semibold text-foreground"
                >
                  {isArabic && selectedInstitution.name_ar
                    ? selectedInstitution.name_ar
                    : selectedInstitution.name}
                </Text>
              </View>
            ) : null}
            {selectedInstitution ? (
              <Button
                title={t("auth_sign_in")}
                size="lg"
                fullWidth
                onPress={() => router.replace("/(auth)/sign-in")}
                disabled={
                  connectingId !== null ||
                  selectedLocalNeedsReconnect ||
                  (selectedLocalInstitution !== null &&
                    !selectedLocalHealthQuery.isSuccess)
                }
              />
            ) : null}
          </View>
        ) : null}
      </View>
    </Screen>
  );
}
