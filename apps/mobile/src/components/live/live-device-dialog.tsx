import { ArrowsRightLeft, Headphone, SoundHigh } from "@orbis/icons/native";
import React from "react";
import { View } from "react-native";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";

export interface LiveDeviceDialogProps {
  visible: boolean;
  onClose: () => void;
  speakerOn: boolean;
  onSelectSpeaker: (speaker: boolean) => void;
  isHost?: boolean;
  facingMode?: "user" | "environment";
  onFlipCamera?: () => void;
}

export function LiveDeviceDialog({
  visible,
  onClose,
  speakerOn,
  onSelectSpeaker,
  isHost = false,
  facingMode = "user",
  onFlipCamera,
}: LiveDeviceDialogProps) {
  const { t } = useI18n();
  const theme = useTheme();

  return (
    <Dialog visible={visible} onClose={onClose}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>
            {speakerOn ? t("live_speaker") : t("live_earpiece")}
          </DialogTitle>
        </DialogHeader>

        <View className="gap-3">
          <View className="gap-2">
            <Button
              size="sm"
              variant={speakerOn ? "primary" : "outline"}
              icon={
                <SoundHigh
                  size={16}
                  color={speakerOn ? theme.primaryForeground : theme.foreground}
                />
              }
              onPress={() => {
                onSelectSpeaker(true);
                onClose();
              }}
              fullWidth
            >
              {t("live_speaker")}
            </Button>

            <Button
              size="sm"
              variant={!speakerOn ? "primary" : "outline"}
              icon={
                <Headphone
                  size={16}
                  color={
                    !speakerOn ? theme.primaryForeground : theme.foreground
                  }
                />
              }
              onPress={() => {
                onSelectSpeaker(false);
                onClose();
              }}
              fullWidth
            >
              {t("live_earpiece")}
            </Button>
          </View>

          {isHost && onFlipCamera ? (
            <View className="gap-2 border-t border-border pt-3">
              <Text className="text-xs font-medium text-muted-foreground">
                {t("live_camera")}
              </Text>
              <Button
                size="sm"
                variant={facingMode === "environment" ? "primary" : "outline"}
                icon={
                  <ArrowsRightLeft
                    size={16}
                    color={
                      facingMode === "environment"
                        ? theme.primaryForeground
                        : theme.foreground
                    }
                  />
                }
                onPress={() => {
                  onFlipCamera();
                  onClose();
                }}
                fullWidth
              >
                {t("live_flip_camera")}
              </Button>
            </View>
          ) : null}
        </View>

        <DialogFooter>
          <Button size="sm" variant="outline" onPress={onClose}>
            {t("common_cancel")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
