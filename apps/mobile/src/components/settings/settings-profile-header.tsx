/**
 * @module @orbis/mobile/components/settings/settings-profile-header
 *
 * Centered Settings Profile Header matching Authen's exact layout.
 */

import { memo } from "react";
import { StyleSheet, View } from "react-native";
import { Avatar } from "@/components/ui/avatar";
import { Text } from "@/components/ui/text";

interface SettingsProfileHeaderProps {
  displayName: string;
  email?: string;
  avatarUrl?: string | null;
}

export const SettingsProfileHeader = memo(function SettingsProfileHeader({
  displayName,
  email,
  avatarUrl,
}: SettingsProfileHeaderProps) {
  return (
    <View style={styles.profileHeader}>
      <Avatar name={displayName} imageUrl={avatarUrl} size={68} />

      <View style={styles.profileDetails}>
        <Text className="text-[15px] font-semibold text-foreground">
          {displayName}
        </Text>
        {email ? (
          <Text className="mt-0.5 text-xs text-muted-foreground">{email}</Text>
        ) : null}
      </View>
    </View>
  );
});

const styles = StyleSheet.create({
  profileHeader: {
    flexDirection: "column",
    alignItems: "center",
  },
  profileDetails: {
    alignItems: "center",
    marginTop: 6,
  },
});
