import { AndroidAudioTypePresets, AudioSession } from "@livekit/react-native";
import { Platform } from "react-native";

export async function configureLiveAudio(speaker: boolean) {
  await AudioSession.configureAudio({
    android: {
      preferredOutputList: speaker
        ? ["bluetooth", "headset", "speaker", "earpiece"]
        : ["bluetooth", "headset", "earpiece", "speaker"],
      audioTypeOptions: AndroidAudioTypePresets.communication,
    },
    ios: { defaultOutput: speaker ? "speaker" : "earpiece" },
  });
}

export async function routeAudio(speaker: boolean) {
  if (Platform.OS === "ios") {
    // Clearing an override alone would restore the original default-to-speaker policy.
    await AudioSession.setAppleAudioConfiguration({
      audioCategory: "playAndRecord",
      audioMode: speaker ? "videoChat" : "voiceChat",
      audioCategoryOptions: speaker
        ? [
            "allowBluetooth",
            "allowBluetoothA2DP",
            "allowAirPlay",
            "defaultToSpeaker",
          ]
        : ["allowBluetooth", "allowBluetoothA2DP", "allowAirPlay"],
    });
    return;
  }

  const route = speaker ? "speaker" : "earpiece";
  const outputs = await AudioSession.getAudioOutputs();
  if (!outputs.includes(route)) throw new Error("Unavailable audio output");
  await AudioSession.selectAudioOutput(route);
}
