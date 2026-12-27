import { participantLabel } from "@/lib/live/participant-label";
import type { Participant } from "livekit-client";
import React from "react";
import { View } from "react-native";
import { Avatar } from "@/components/ui/avatar";
import { Badge } from "@/components/ui/badge";
import {
  Drawer,
  DrawerContent,
  DrawerScrollView,
} from "@/components/ui/drawer";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";

export interface LiveParticipantsDrawerProps {
  visible: boolean;
  localName?: string;
  participants: Participant[];
  raisedHands: Record<string, boolean>;
  onClose: () => void;
}

export function LiveParticipantsDrawer({
  visible,
  participants,
  localName,
  raisedHands,
  onClose,
}: LiveParticipantsDrawerProps) {
  const { t } = useI18n();
  const theme = useTheme();

  return (
    <Drawer visible={visible} onClose={onClose}>
      <DrawerContent borderless>
        <DrawerScrollView>
          <View
            className="gap-2 px-five py-four"
            onAccessibilityEscape={onClose}
          >
            {participants.map((p) => {
              const displayName = participantLabel(
                p,
                t("live_you"),
                t("live_participant"),
                localName,
              );
              const isRaised = Boolean(raisedHands[p.identity]);
              return (
                <View
                  key={p.identity}
                  className="flex-row items-center justify-between gap-3 rounded-xl px-3 py-2.5"
                >
                  <View className="min-w-0 flex-1 flex-row items-center gap-2.5">
                    <Avatar name={displayName} size={40} />
                    <View className="min-w-0 flex-1">
                      <Text
                        numberOfLines={1}
                        className="text-sm font-semibold text-foreground"
                      >
                        {displayName}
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
