/**
 * @module @orbis/mobile/components/institutions/institution-switcher
 *
 * Lightweight DropdownMenu institution switcher for switching between linked
 * institutions, linking another institution, or opening the Linked Institutions sheet.
 */

import { BuildingOffice, ChevronDown, Plus } from "@orbis/icons/native";
import { useRouter } from "expo-router";
import React, { useCallback, useMemo, useState } from "react";
import { Text, View } from "react-native";
import { LinkedInstitutionsSheet } from "@/components/institutions/linked-institutions-sheet";
import { LoadingIndicator } from "@/components/ui/loading-indicator";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/drop-down-menu";
import { useToast } from "@/components/ui/toast";
import { useTheme } from "@/hooks/use-theme";
import { useAuth } from "@/lib/api";
import {
  checkInstitutionConnection,
  type DirectoryInstitution,
} from "@/lib/api/institution-discovery";
import { useI18n } from "@/lib/i18n";

export interface InstitutionSwitcherProps {
  onBeforeNavigate?: () => void;
}

export function InstitutionSwitcher({
  onBeforeNavigate,
}: InstitutionSwitcherProps) {
  const router = useRouter();
  const theme = useTheme();
  const toast = useToast();
  const { t, l, isArabic } = useI18n();
  const { institutions, selectedInstitution, selectInstitution } = useAuth();
  const [isSwitching, setIsSwitching] = useState(false);
  const [sheetOpen, setSheetOpen] = useState(false);

  const organizationName =
    l(selectedInstitution?.name_ar, selectedInstitution?.name) ||
    selectedInstitution?.name ||
    t("auth_institution_search_title");

  const availableInstitutions = useMemo(() => {
    const byId = new Map<string, DirectoryInstitution>();
    for (const inst of institutions) {
      if (!inst.is_local) {
        byId.set(inst.deployment_id, inst);
      }
    }
    if (selectedInstitution) {
      byId.set(selectedInstitution.deployment_id, selectedInstitution);
    }
    return [...byId.values()];
  }, [institutions, selectedInstitution]);

  const handleSwitch = useCallback(
    async (inst: DirectoryInstitution) => {
      if (
        isSwitching ||
        inst.deployment_id === selectedInstitution?.deployment_id
      ) {
        return;
      }
      setIsSwitching(true);
      try {
        await checkInstitutionConnection(inst);
        await selectInstitution(inst);
        onBeforeNavigate?.();
        router.replace("/");
      } catch {
        toast.error(t("auth_institution_connection_error"));
      } finally {
        setIsSwitching(false);
      }
    },
    [
      isSwitching,
      onBeforeNavigate,
      router,
      selectInstitution,
      selectedInstitution?.deployment_id,
      t,
      toast,
    ],
  );

  const handleLinkAnotherInstitution = useCallback(() => {
    onBeforeNavigate?.();
    router.push("/institution-select");
  }, [onBeforeNavigate, router]);

  return (
    <View style={{ flex: 1, minWidth: 0 }}>
      <DropdownMenu>
        <DropdownMenuTrigger>
          <View
            style={{
              flexDirection: "row",
              alignItems: "center",
              gap: 6,
              minHeight: 44,
            }}
          >
            <Text
              numberOfLines={1}
              style={{
                fontSize: 18,
                fontWeight: "700",
                letterSpacing: -0.4,
                color: theme.text,
                flexShrink: 1,
                textAlign: isArabic ? "right" : "left",
              }}
            >
              {organizationName}
            </Text>
            {isSwitching ? (
              <LoadingIndicator size="sm" color={theme.primary} />
            ) : (
              <ChevronDown size={16} color={theme.textSecondary} />
            )}
          </View>
        </DropdownMenuTrigger>

        <DropdownMenuContent menuWidth={240}>
          {availableInstitutions.map((inst) => {
            const label = l(inst.name_ar, inst.name) || inst.name;
            const isSelected =
              inst.deployment_id === selectedInstitution?.deployment_id;
            return (
              <DropdownMenuItem
                key={inst.deployment_id}
                selected={isSelected}
                disabled={isSwitching}
                icon={
                  <BuildingOffice
                    size={17}
                    color={isSelected ? theme.primary : theme.text}
                  />
                }
                onPress={() => void handleSwitch(inst)}
              >
                {label}
              </DropdownMenuItem>
            );
          })}

          {availableInstitutions.length > 0 ? <DropdownMenuSeparator /> : null}

          <DropdownMenuItem
            icon={<Plus size={17} color={theme.primary} />}
            onPress={handleLinkAnotherInstitution}
          >
            {t("auth_institution_find_more")}
          </DropdownMenuItem>

          <DropdownMenuItem
            icon={<BuildingOffice size={17} color={theme.textSecondary} />}
            onPress={() => setSheetOpen(true)}
          >
            {t("auth_institution_linked")}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>

      <LinkedInstitutionsSheet
        visible={sheetOpen}
        onClose={() => setSheetOpen(false)}
        onBeforeNavigate={onBeforeNavigate}
      />
    </View>
  );
}
