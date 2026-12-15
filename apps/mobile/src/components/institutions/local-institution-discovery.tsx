import { BuildingOffice, CheckCircle } from "@orbis/icons/native";
import { Image } from "expo-image";
import { useIsFocused } from "expo-router";
import { useEffect, useMemo, useState } from "react";
import {
  Platform,
  Pressable,
  ScrollView,
  TurboModuleRegistry,
  type TurboModule,
  useWindowDimensions,
  View,
} from "react-native";
import Zeroconf, { useZeroconf } from "react-native-zeroconf";
import { type InstitutionCardProps } from "@/components/institutions/institution-card";
import { LoadingIndicator } from "@/components/ui/loading-indicator";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import {
  createDiscoveredLocalInstitution,
  type DirectoryInstitution,
} from "@/lib/api/institution-discovery";
import { useI18n } from "@/lib/i18n";

type LocalNetworkAccess = "granted" | "denied" | "unknown";

export const isLocalDiscoveryAvailable =
  Platform.OS !== "web" &&
  typeof TurboModuleRegistry !== "undefined" &&
  typeof TurboModuleRegistry.get === "function" &&
  TurboModuleRegistry.get<TurboModule>("Zeroconf") !== null;

interface LocalInstitutionDiscoveryProps {
  title?: string;
  connectingId: string | null;
  selectedInstitution: DirectoryInstitution | null;
  onConnect: (institution: DirectoryInstitution) => void;
  institutionCardVariant?: InstitutionCardProps["variant"];
}

export function LocalInstitutionDiscovery({
  connectingId,
  selectedInstitution,
  onConnect,
}: LocalInstitutionDiscoveryProps) {
  const isFocused = useIsFocused();
  const theme = useTheme();
  const { isArabic } = useI18n();
  const { width } = useWindowDimensions();
  const cardWidth = Math.max(156, Math.min(210, Math.round(width * 0.45)));
  const [networkAccess, setNetworkAccess] = useState<
    LocalNetworkAccess | "checking" | "unavailable"
  >("checking");

  useEffect(() => {
    if (!isFocused) return;

    let active = true;
    let zeroconf: Zeroconf | undefined;
    void Promise.resolve()
      .then(() => {
        if (!active) return undefined;
        zeroconf = new Zeroconf();
        return zeroconf.checkLocalNetworkAccess({
          type: "orbis-api",
          protocol: "tcp",
        });
      })
      .then((access) => {
        if (active && access) setNetworkAccess(access);
      })
      .catch((error: unknown) => {
        console.warn(
          "[Institution Discovery] Local network permission check failed.",
          error,
        );
        if (active) setNetworkAccess("unavailable");
      })
      .finally(() => {
        zeroconf?.removeDeviceListeners();
      });

    return () => {
      active = false;
      zeroconf?.removeDeviceListeners();
    };
  }, [isFocused]);

  const { services } = useZeroconf({
    type: "orbis-api",
    protocol: "tcp",
    resolveTimeout: 4,
    enabled: isFocused && networkAccess === "granted",
  });

  const institutions = useMemo(() => {
    const uniqueInstitutions = new Map<string, DirectoryInstitution>();
    for (const service of services) {
      const institution = createDiscoveredLocalInstitution(service);
      if (institution) {
        uniqueInstitutions.set(institution.deployment_id, institution);
      }
    }
    return [...uniqueInstitutions.values()];
  }, [services]);

  if (institutions.length === 0) {
    return null;
  }

  return (
    <ScrollView
      horizontal
      showsHorizontalScrollIndicator={false}
      contentContainerStyle={{
        paddingHorizontal: 16,
        paddingVertical: 10,
        gap: 10,
      }}
    >
      {institutions.map((institution) => {
        const displayName =
          isArabic && institution.name_ar
            ? institution.name_ar
            : institution.name;
        const isCurrent =
          selectedInstitution?.deployment_id === institution.deployment_id;
        const isBusy = connectingId === institution.deployment_id;
        const initials =
          Array.from(displayName.trim())[0]?.toLocaleUpperCase() ?? "?";

        return (
          <Pressable
            key={institution.deployment_id}
            accessibilityRole="button"
            accessibilityLabel={displayName}
            disabled={connectingId !== null}
            onPress={() => onConnect(institution)}
            style={{ width: cardWidth }}
            className={`min-h-[144px] overflow-hidden rounded-xl border bg-card active:opacity-85 ${
              isCurrent ? "border-primary" : "border-border"
            }`}
          >
            {/* Subtle Notion-style top cover band */}
            <View className="h-14 w-full bg-muted/60" />

            <View className="-mt-5 flex-1 justify-between px-3.5 pb-3.5">
              <View className="mb-2.5 flex-row items-center justify-between">
                <View className="h-10 w-10 items-center justify-center overflow-hidden rounded-lg border border-border bg-background">
                  {institution.logo_url ? (
                    <Image
                      source={{ uri: institution.logo_url }}
                      contentFit="contain"
                      style={{ width: 28, height: 28 }}
                    />
                  ) : (
                    <BuildingOffice size={18} color={theme.mutedForeground} />
                  )}
                </View>

                {isBusy ? (
                  <LoadingIndicator size="sm" />
                ) : isCurrent ? (
                  <CheckCircle size={16} color={theme.primary} />
                ) : (
                  <View
                    className="h-2 w-2 rounded-full"
                    style={{ backgroundColor: theme.success }}
                  />
                )}
              </View>

              <Text
                numberOfLines={2}
                className="text-sm font-semibold leading-5 text-foreground"
              >
                {displayName || initials}
              </Text>
            </View>
          </Pressable>
        );
      })}
    </ScrollView>
  );
}
