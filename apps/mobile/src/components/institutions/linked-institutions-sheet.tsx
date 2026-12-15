/**
 * @module @orbis/mobile/components/institutions/linked-institutions-sheet
 *
 * Clean Drawer sheet for viewing, searching, switching, and linking institutions.
 */

import { BuildingOffice } from "@orbis/icons/native";
import { useQuery } from "@tanstack/react-query";
import { useRouter } from "expo-router";
import React, { useCallback, useMemo, useState } from "react";
import { View } from "react-native";
import { InstitutionCard } from "@/components/institutions/institution-card";
import { Button } from "@/components/ui/button";
import {
  Drawer,
  DrawerContent,
  DrawerFooter,
  DrawerScrollView,
} from "@/components/ui/drawer";
import { EmptyState } from "@/components/ui/empty-state";
import { SearchInput } from "@/components/ui/search-input";
import { Skeleton } from "@/components/ui/skeleton";
import { Text } from "@/components/ui/text";
import { useToast } from "@/components/ui/toast";
import { useAuth } from "@/lib/api";
import {
  checkInstitutionConnection,
  type DirectoryInstitution,
  searchInstitutionDirectory,
} from "@/lib/api/institution-discovery";
import { useI18n } from "@/lib/i18n";

export interface LinkedInstitutionsSheetProps {
  visible: boolean;
  onClose: () => void;
  onBeforeNavigate?: () => void;
}

export function LinkedInstitutionsSheet({
  visible,
  onClose,
  onBeforeNavigate,
}: LinkedInstitutionsSheetProps) {
  const router = useRouter();
  const toast = useToast();
  const { t, isArabic } = useI18n();
  const {
    isInitializing,
    institutions,
    selectedInstitution,
    selectInstitution,
  } = useAuth();
  const [switchingId, setSwitchingId] = useState<string | null>(null);
  const [search, setSearch] = useState("");

  const selectedLocalInstitution =
    selectedInstitution?.is_local &&
    (selectedInstitution.local_source === "qr" ||
      selectedInstitution.local_source === "discovery")
      ? selectedInstitution
      : null;

  const selectedLocalHealthQuery = useQuery({
    queryKey: [
      "institution-local-health",
      selectedLocalInstitution?.deployment_id,
    ],
    queryFn: async () => {
      if (!selectedLocalInstitution) {
        throw new Error("No local institution is selected.");
      }
      await checkInstitutionConnection(selectedLocalInstitution);
      return true;
    },
    enabled: visible && !isInitializing && selectedLocalInstitution !== null,
    retry: false,
    staleTime: 30_000,
  });

  const directoryQuery = useQuery({
    queryKey: ["institution-directory"],
    queryFn: ({ signal }: { signal: AbortSignal }) =>
      searchInstitutionDirectory(undefined, signal),
    enabled: visible,
    staleTime: 5 * 60 * 1000,
  });

  const linkedInstitutions = useMemo(() => {
    const byDeploymentId = new Map<string, DirectoryInstitution>();
    for (const institution of institutions) {
      if (institution.is_local) continue;
      byDeploymentId.set(institution.deployment_id, institution);
    }
    if (selectedInstitution && !selectedInstitution.is_local) {
      byDeploymentId.set(
        selectedInstitution.deployment_id,
        selectedInstitution,
      );
    }
    if (selectedLocalInstitution && selectedLocalHealthQuery.isSuccess) {
      byDeploymentId.set(
        selectedLocalInstitution.deployment_id,
        selectedLocalInstitution,
      );
    }
    return [...byDeploymentId.values()];
  }, [
    institutions,
    selectedInstitution,
    selectedLocalHealthQuery.isSuccess,
    selectedLocalInstitution,
  ]);

  const trimmedQuery = search.trim().toLocaleLowerCase();

  const filteredLinkedInstitutions = useMemo(() => {
    if (!trimmedQuery) return linkedInstitutions;
    return linkedInstitutions.filter((institution) =>
      [
        institution.name,
        institution.name_ar ?? "",
        institution.slug,
        institution.deployment_name,
      ].some((value) => value.toLocaleLowerCase().includes(trimmedQuery)),
    );
  }, [linkedInstitutions, trimmedQuery]);

  const directoryInstitutions = useMemo(() => {
    const linkedIds = new Set(
      linkedInstitutions.map((item) => item.deployment_id),
    );
    return (directoryQuery.data ?? []).filter((institution) => {
      if (institution.is_local || linkedIds.has(institution.deployment_id)) {
        return false;
      }
      if (!trimmedQuery) return true;
      return [
        institution.name,
        institution.name_ar ?? "",
        institution.slug,
        institution.deployment_name,
      ].some((value) => value.toLocaleLowerCase().includes(trimmedQuery));
    });
  }, [directoryQuery.data, linkedInstitutions, trimmedQuery]);

  const isCheckingSelectedLocal =
    selectedLocalInstitution !== null && selectedLocalHealthQuery.isPending;

  const handleClose = useCallback(() => {
    setSearch("");
    onClose();
  }, [onClose]);

  const switchInstitution = useCallback(
    async (institution: DirectoryInstitution) => {
      if (
        switchingId !== null ||
        institution.deployment_id === selectedInstitution?.deployment_id
      ) {
        return;
      }
      setSwitchingId(institution.deployment_id);
      try {
        await checkInstitutionConnection(institution);
        await selectInstitution(institution);
        setSearch("");
        onClose();
        onBeforeNavigate?.();
        router.replace("/");
      } catch {
        toast.error(t("auth_institution_connection_error"));
      } finally {
        setSwitchingId(null);
      }
    },
    [
      onBeforeNavigate,
      onClose,
      router,
      selectInstitution,
      selectedInstitution?.deployment_id,
      switchingId,
      t,
      toast,
    ],
  );

  const handleFindMore = useCallback(() => {
    setSearch("");
    onClose();
    onBeforeNavigate?.();
    router.push("/institution-select");
  }, [onBeforeNavigate, onClose, router]);

  return (
    <Drawer visible={visible} onClose={handleClose} snapPoints={[0.92]}>
      <DrawerContent>
        <View className="px-four pb-2 pt-1">
          <SearchInput
            value={search}
            onChangeText={setSearch}
            placeholder={t("auth_institution_search_title")}
            loading={directoryQuery.isFetching}
          />
        </View>

        <DrawerScrollView
          showsVerticalScrollIndicator={false}
          keyboardShouldPersistTaps="handled"
          contentContainerClassName="gap-2.5 px-four pb-four pt-1"
        >
          {isInitializing || isCheckingSelectedLocal ? (
            <View className="gap-2.5">
              <Skeleton className="h-28 w-full rounded-lg" />
              <Skeleton className="h-28 w-full rounded-lg" />
            </View>
          ) : filteredLinkedInstitutions.length > 0 ? (
            filteredLinkedInstitutions.map((institution) => (
              <InstitutionCard
                key={institution.deployment_id}
                institution={institution}
                name={
                  isArabic && institution.name_ar
                    ? institution.name_ar
                    : institution.name
                }
                isCurrent={
                  selectedInstitution?.deployment_id ===
                  institution.deployment_id
                }
                isBusy={switchingId === institution.deployment_id}
                disabled={switchingId !== null}
                localLabel={t("auth_institution_local_label")}
                currentLabel={t("auth_institution_current")}
                onPress={(item) => void switchInstitution(item)}
                variant="linked"
              />
            ))
          ) : null}

          <View className="mt-1 gap-2.5">
            {directoryInstitutions.length > 0 ? (
              <Text className="text-start text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                {t("auth_institution_directory_title")}
              </Text>
            ) : null}
            {directoryQuery.isPending ? (
              <View className="gap-2.5">
                <Skeleton className="h-28 w-full rounded-lg" />
                <Skeleton className="h-28 w-full rounded-lg" />
              </View>
            ) : directoryInstitutions.length > 0 ? (
              directoryInstitutions.map((institution) => (
                <InstitutionCard
                  key={institution.deployment_id}
                  institution={institution}
                  name={
                    isArabic && institution.name_ar
                      ? institution.name_ar
                      : institution.name
                  }
                  isCurrent={false}
                  isBusy={switchingId === institution.deployment_id}
                  disabled={switchingId !== null}
                  localLabel={t("auth_institution_local_label")}
                  onPress={(item) => void switchInstitution(item)}
                  variant="row"
                />
              ))
            ) : filteredLinkedInstitutions.length === 0 ? (
              <EmptyState
                icon={BuildingOffice}
                title={t("auth_institution_linked_empty_title")}
              />
            ) : null}
          </View>
        </DrawerScrollView>

        {!isInitializing ? (
          <DrawerFooter>
            <Button
              title={t("auth_institution_find_more")}
              variant="outline"
              size="lg"
              fullWidth
              onPress={handleFindMore}
            />
          </DrawerFooter>
        ) : null}
      </DrawerContent>
    </Drawer>
  );
}
