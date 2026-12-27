import { AudioSession } from "@livekit/react-native";
import { requireOptionalNativeModule } from "expo";
import { Platform } from "react-native";
import { configureLiveAudio, routeAudio } from "./audio-routing";

export interface PreviewOutput {
  kind: "speaker" | "earpiece" | "headset" | "default";
  name: string;
  hasReceiver: boolean;
}

interface PreviewAudioModule {
  prepare(speaker: boolean): Promise<void>;
  output(): Promise<PreviewOutput>;
  monitorMic(enabled: boolean): Promise<void>;
  testOutput(): Promise<void>;
  close(): Promise<void>;
  addListener(
    event: "onMicLevel",
    callback: (value: { level: number }) => void,
  ): { remove(): void };
  addListener(
    event: "onOutputChanged" | "onMicInterrupted",
    callback: () => void,
  ): { remove(): void };
}

export const previewAudio = requireOptionalNativeModule<PreviewAudioModule>(
  "OrbisLivePreviewAudio",
);

// Route changes, permission prompts and navigation can overlap. The next room
// must never acquire its audio session before the last preview has released it.
let pending = Promise.resolve();
function serialize<T>(work: () => Promise<T>) {
  const task = pending.then(work);
  pending = task.then(
    () => undefined,
    () => undefined,
  );
  return task;
}

export class PreviewAudioSession {
  private running = false;
  private listening = false;
  private preferredSpeaker?: boolean;
  private timer?: ReturnType<typeof setTimeout>;

  private async prepare(speaker: boolean) {
    if (this.running && this.preferredSpeaker === speaker) return;
    if (Platform.OS === "ios" && previewAudio) {
      try {
        await previewAudio.prepare(speaker);
      } catch (error) {
        await previewAudio.close();
        throw error;
      }
    } else if (!this.running) {
      await configureLiveAudio(speaker);
      await AudioSession.startAudioSession();
    } else {
      await routeAudio(speaker);
    }
    this.running = true;
    this.preferredSpeaker = speaker;
  }

  private async release() {
    clearTimeout(this.timer);
    this.timer = undefined;
    this.listening = false;
    if (!this.running) return;
    this.running = false;
    try {
      await previewAudio?.close();
    } finally {
      if (Platform.OS !== "ios" || !previewAudio) {
        await AudioSession.stopAudioSession();
      }
    }
  }

  monitor(speaker: boolean) {
    return serialize(async () => {
      if (!previewAudio) throw new Error("Audio preview unavailable");
      try {
        await this.prepare(speaker);
        await previewAudio.monitorMic(true);
        this.listening = true;
      } catch (error) {
        await this.release();
        throw error;
      }
    });
  }

  switchOutput(speaker: boolean) {
    return serialize(async () => {
      if (this.running) await this.prepare(speaker);
    });
  }

  test(speaker: boolean) {
    return serialize(async () => {
      if (!previewAudio) throw new Error("Audio preview unavailable");
      try {
        await this.prepare(speaker);
        await previewAudio.testOutput();
      } finally {
        clearTimeout(this.timer);
        if (!this.listening) {
          this.timer = setTimeout(() => void this.stop(), 850);
        }
      }
    });
  }

  stop() {
    return serialize(() => this.release()).catch((error: unknown) =>
      console.warn("Could not close audio preview", error),
    );
  }
}
