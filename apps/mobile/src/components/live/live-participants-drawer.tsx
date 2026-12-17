import type { Participant } from "livekit-client";
import React from "react";
import { View } from "react-native";
import { Avatar } from "@/components/ui/avatar";
import { Badge } from "@/components/ui/badge";
import {
  Drawer,
  DrawerContent,
  DrawerHeader,
  DrawerScrollView,
  DrawerTitle,
} from "@/components/ui/drawer";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";

export interface LiveParticipantsDrawerProps {
  visible: boolean;
  participants: Participant[];
  raisedHands: Record<string, boolean>;
  onClose: () => void;
}

export function LiveParticipantsDrawer({
  visible,
  participants,
  raisedHands,
  onClose,
}: LiveParticipantsDrawerProps) {
  const { t, formatNumber } = useI18n();
  const theme = useTheme();

  return (
    <Drawer visible={visible} onClose={onClose}>
      <DrawerContent>
        <DrawerHeader>
          <DrawerTitle>
            {`${t("live_participants")} (${formatNumber(participants.length)})`}
          </DrawerTitle>
        </DrawerHeader>
        <DrawerScrollView>
          <View className="gap-2 px-five py-four">
            {participants.map((p) => {
              const displayName = p.name || p.identity;
              const isRaised = Boolean(raisedHands[p.identity]);
              return (
                <View
                  key={p.identity}
                  className="flex-row items-center justify-between gap-3 rounded-xl border border-border/60 bg-muted/30 px-3 py-2.5"
                >
                  <View className="min-w-0 flex-1 flex-row items-center gap-2.5">
                    <Avatar name={displayName} size={32} />
                    <View className="min-w-0 flex-1">
                      <Text
                        numberOfLines={1}
                        className="text-sm font-semibold text-foreground"
                      >
                        {p.isLocal
                          ? `${displayName} (${t("live_you")})`
                          : displayName}
                      </Text>
                      <Text className="text-xs text-muted-foreground">
                        {p.isSpeaking
                          ? t("live_speaking")
                          : p.isMicrophoneEnabled
                            ? t("live_mic")
                            : t("live_mute")}
                      </Text>
                    </View>
                  </View>

                  <View className="flex-row items-center gap-1.5">
                    {isRaised ? (
                      <Badge size="sm" variant="warning">
                        {t("live_hand_raised")}
                      </Badge>
                    ) : null}
                    {p.isSpeaking ? (
                      <View
                        className="h-2.5 w-2.5 rounded-full"
                        style={{ backgroundColor: theme.success }}
                      />
                    ) : null}
                  </View>
                </View>
              );
            })}
          </View>
        </DrawerScrollView>
      </DrawerContent>
    </Drawer>
  );
}
