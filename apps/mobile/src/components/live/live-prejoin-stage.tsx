import {
  ArrowsRightLeft,
  Camera,
  Headphone,
  Mic,
  SoundHigh,
} from "@orbis/icons/native";
import React, { useState } from "react";
import { Pressable, View } from "react-native";
import { LiveDeviceDialog } from "@/components/live/live-device-dialog";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { useI18n } from "@/lib/i18n";
import {
  saveMobileLivePreferences,
  type MobileLivePreferences,
} from "@/lib/live/preferences";

export interface LivePrejoinStageProps {
  title: string;
  isHost: boolean;
  canPublishAudio?: boolean;
  canPublishVideo?: boolean;
  initialPreferences?: MobileLivePreferences;
  joining: boolean;
  onJoin: (prefs: MobileLivePreferences) => void;
  onCancel: () => void;
}

export function LivePrejoinStage({
  title,
  isHost,
  canPublishAudio = isHost,
  canPublishVideo = isHost,
  initialPreferences,
  joining,
  onJoin,
  onCancel,
}: LivePrejoinStageProps) {
  const { t } = useI18n();
  const theme = useTheme();

  const [micOn, setMicOn] = useState(
    canPublishAudio ? (initialPreferences?.joinMicOn ?? true) : false,
  );
  const [camOn, setCamOn] = useState(
    canPublishVideo ? (initialPreferences?.joinCamOn ?? true) : false,
  );
  const [facingMode, setFacingMode] = useState<"user" | "environment">(
    initialPreferences?.facingMode ?? "user",
  );
  const [speakerOn, setSpeakerOn] = useState(
    initialPreferences?.speakerOn ?? true,
  );
  const [deviceDialogOpen, setDeviceDialogOpen] = useState(false);

  function persist(next: Partial<MobileLivePreferences>) {
    const merged: MobileLivePreferences = {
      facingMode: next.facingMode ?? facingMode,
      speakerOn: next.speakerOn ?? speakerOn,
      joinMicOn: next.joinMicOn ?? micOn,
      joinCamOn: next.joinCamOn ?? camOn,
    };
    void saveMobileLivePreferences(merged);
  }

  return (
    <View className="flex-1 items-center justify-center bg-background px-five">
      <Card padding="five" className="w-full max-w-md gap-5">
        <View className="items-center gap-1">
          <Text
            numberOfLines={2}
            className="text-center text-lg font-bold text-foreground"
          >
            {title}
          </Text>
          <Text className="text-xs text-muted-foreground">
            {t("live_title")}
          </Text>
        </View>

        <View className="flex-row flex-wrap items-center justify-center gap-3 py-2">
          {canPublishAudio && (
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={micOn ? t("live_mute") : t("live_mic")}
              onPress={() => {
                const next = !micOn;
                setMicOn(next);
                persist({ joinMicOn: next });
              }}
              className="h-12 w-12 items-center justify-center rounded-full active:opacity-80"
              style={{
                backgroundColor: micOn ? theme.primary : theme.muted,
              }}
            >
              <Mic
                size={22}
                color={micOn ? theme.primaryForeground : theme.foreground}
              />
            </Pressable>
          )}
          {canPublishVideo && (
            <>
              <Pressable
                accessibilityRole="button"
                accessibilityLabel={
                  camOn ? t("live_stop_camera") : t("live_camera")
                }
                onPress={() => {
                  const next = !camOn;
                  setCamOn(next);
                  persist({ joinCamOn: next });
                }}
                className="h-12 w-12 items-center justify-center rounded-full active:opacity-80"
                style={{
                  backgroundColor: camOn ? theme.primary : theme.muted,
                }}
              >
                <Camera
                  size={22}
                  color={camOn ? theme.primaryForeground : theme.foreground}
                />
              </Pressable>

              <Pressable
                accessibilityRole="button"
                accessibilityLabel={t("live_flip_camera")}
                onPress={() => {
                  const next = facingMode === "user" ? "environment" : "user";
                  setFacingMode(next);
                  persist({ facingMode: next });
                }}
                className="h-12 w-12 items-center justify-center rounded-full active:opacity-80"
                style={{
                  backgroundColor:
                    facingMode === "environment" ? theme.primary : theme.muted,
                }}
              >
                <ArrowsRightLeft
                  size={22}
                  color={
                    facingMode === "environment"
                      ? theme.primaryForeground
                      : theme.foreground
                  }
                />
              </Pressable>
            </>
          )}

          <Pressable
            accessibilityRole="button"
            accessibilityLabel={
              speakerOn ? t("live_speaker") : t("live_earpiece")
            }
            onPress={() => setDeviceDialogOpen(true)}
            className="h-12 w-12 items-center justify-center rounded-full active:opacity-80"
            style={{
              backgroundColor: speakerOn ? theme.primary : theme.muted,
            }}
          >
            {speakerOn ? (
              <SoundHigh size={22} color={theme.primaryForeground} />
            ) : (
              <Headphone size={22} color={theme.foreground} />
            )}
          </Pressable>
        </View>

        <View className="flex-row justify-end gap-2">
          <Button size="sm" variant="outline" onPress={onCancel}>
            {t("common_cancel")}
          </Button>
          <Button
            size="sm"
            loading={joining}
            disabled={joining}
            onPress={() =>
              onJoin({
                facingMode,
                speakerOn,
                joinMicOn: micOn,
                joinCamOn: camOn,
              })
            }
          >
            {t("live_join")}
          </Button>
        </View>
      </Card>

      <LiveDeviceDialog
        visible={deviceDialogOpen}
        onClose={() => setDeviceDialogOpen(false)}
        speakerOn={speakerOn}
        onSelectSpeaker={(next) => {
          setSpeakerOn(next);
          persist({ speakerOn: next });
        }}
        facingMode={facingMode}
        onFlipCamera={
          canPublishVideo
            ? () => {
                const next = facingMode === "user" ? "environment" : "user";
                setFacingMode(next);
                persist({ facingMode: next });
              }
            : undefined
        }
      />
    </View>
  );
}
