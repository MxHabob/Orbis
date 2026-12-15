import { BuildingOffice, CheckCircle } from "@orbis/icons/native";
import { Image } from "expo-image";
import { memo, useCallback, useState } from "react";
import { Pressable, View } from "react-native";
import { Badge } from "@/components/ui/badge";
import { LoadingIndicator } from "@/components/ui/loading-indicator";
import { NavigationChevron } from "@/components/ui/navigation-chevron";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import type { DirectoryInstitution } from "@/lib/api/institution-discovery";

export interface InstitutionCardProps {
  institution: DirectoryInstitution;
  name: string;
  isCurrent: boolean;
  isBusy?: boolean;
  disabled?: boolean;
  localLabel: string;
  currentLabel?: string;
  onPress: (institution: DirectoryInstitution) => void;
  variant?: "featured" | "row" | "linked" | "launcher";
  width?: number;
}

export const InstitutionCard = memo(function InstitutionCard({
  institution,
  name,
  isCurrent,
  isBusy = false,
  disabled = false,
  localLabel,
  onPress,
  variant = "row",
  width,
}: InstitutionCardProps) {
  const [failedLogoUrl, setFailedLogoUrl] = useState<string | null>(null);
  const theme = useTheme();
  const isLinked = variant === "linked";
  const isLauncher = variant === "launcher";
  const logoUrl = institution.logo_url;
  const initials = Array.from(name.trim())[0]?.toLocaleUpperCase() ?? "?";

  const handlePress = useCallback(
    () => onPress(institution),
    [institution, onPress],
  );

  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={name}
      accessibilityState={{
        disabled: disabled || (isCurrent && !isLauncher),
        selected: isCurrent,
        busy: isBusy,
      }}
      disabled={disabled || (isCurrent && !isLauncher)}
      onPress={handlePress}
      className="w-full overflow-hidden rounded-lg border border-border bg-card active:opacity-85"
      style={width ? { width } : undefined}
    >
      {/* Top Notion-style neutral cover strip */}
      <View className="h-14 w-full bg-secondary/70" />

      {/* Card Body with overlapping logo badge */}
      <View className="px-4 pb-3.5 pt-2">
        <View className="-mt-7 mb-2 h-11 w-11 items-center justify-center overflow-hidden rounded-md border border-border bg-card">
          {logoUrl && failedLogoUrl !== logoUrl ? (
            <Image
              source={{ uri: logoUrl }}
              contentFit="contain"
              cachePolicy="memory-disk"
              transition={120}
              onError={() => setFailedLogoUrl(logoUrl)}
              style={{ width: 32, height: 32 }}
            />
          ) : institution.logo_url ? (
            <BuildingOffice size={19} color={theme.mutedForeground} />
          ) : (
            <Text className="text-center text-base font-bold text-foreground">
              {initials}
            </Text>
          )}
        </View>

        <View className="flex-row items-center justify-between gap-2">
          <View className="min-w-0 flex-1 flex-row items-center gap-2">
            <Text
              numberOfLines={1}
              className="shrink text-start text-[15px] font-semibold text-foreground"
            >
              {name}
            </Text>
            {institution.is_local ? (
              <Badge label={localLabel} variant="outline" size="sm" />
            ) : null}
          </View>

          <View className="h-7 w-7 shrink-0 items-center justify-center">
            {isBusy ? (
              <LoadingIndicator size="sm" />
            ) : isCurrent ? (
              <CheckCircle size={18} color={theme.foreground} />
            ) : isLinked || isLauncher ? (
              <NavigationChevron size={16} color={theme.mutedForeground} />
            ) : null}
          </View>
        </View>
      </View>
    </Pressable>
  );
});

InstitutionCard.displayName = "InstitutionCard";
