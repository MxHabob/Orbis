export interface SpeechVoiceInfo {
  voiceURI: string;
  name: string;
  lang: string;
  localService: boolean;
}

export interface SpeechSpeakOptions {
  lang?: string;
  rate?: number;
  pitch?: number;
  voiceURI?: string;
}

export interface SpeechDriver {
  readonly isSupported: boolean;
  getVoices(): SpeechVoiceInfo[];
  hasArabicVoice(): boolean;
  speak(text: string, options?: SpeechSpeakOptions): void;
  cancel(): void;
  onVoicesChanged?(listener: () => void): () => void;
}

export class WebSpeechDriver implements SpeechDriver {
  get isSupported(): boolean {
    return (
      typeof window !== "undefined" &&
      "speechSynthesis" in window &&
      typeof SpeechSynthesisUtterance !== "undefined"
    );
  }

  getVoices(): SpeechVoiceInfo[] {
    if (!this.isSupported) return [];
    try {
      return window.speechSynthesis.getVoices().map((v) => ({
        voiceURI: v.voiceURI,
        name: v.name,
        lang: v.lang,
        localService: v.localService,
      }));
    } catch {
      return [];
    }
  }

  hasArabicVoice(): boolean {
    return this.getVoices().some((v) => v.lang.toLowerCase().startsWith("ar"));
  }

  speak(text: string, options: SpeechSpeakOptions = {}): void {
    if (!this.isSupported) return;
    const trimmed = text.trim();
    if (!trimmed) return;

    try {
      const utterance = new SpeechSynthesisUtterance(trimmed);
      if (options.lang) utterance.lang = options.lang;
      if (typeof options.rate === "number") utterance.rate = options.rate;
      if (typeof options.pitch === "number") utterance.pitch = options.pitch;

      if (options.voiceURI) {
        const match = window.speechSynthesis
          .getVoices()
          .find((v) => v.voiceURI === options.voiceURI);
        if (match) {
          utterance.voice = match;
        }
      }
      window.speechSynthesis.speak(utterance);
    } catch {
      // Ignore WebKitGTK / browser speechSynthesis runtime errors
    }
  }

  cancel(): void {
    if (!this.isSupported) return;
    try {
      window.speechSynthesis.cancel();
    } catch {
      // Ignore cancel errors
    }
  }

  onVoicesChanged(listener: () => void): () => void {
    if (!this.isSupported) return () => {};
    try {
      window.speechSynthesis.addEventListener("voiceschanged", listener);
      return () => {
        window.speechSynthesis.removeEventListener("voiceschanged", listener);
      };
    } catch {
      return () => {};
    }
  }
}

export class MemorySpeechDriver implements SpeechDriver {
  readonly isSupported = true;
  spoken: Array<{ text: string; options?: SpeechSpeakOptions }> = [];
  cancelCount = 0;
  voices: SpeechVoiceInfo[] = [
    {
      voiceURI: "ar-local",
      name: "Arabic Local",
      lang: "ar-SA",
      localService: true,
    },
    {
      voiceURI: "en-local",
      name: "English Local",
      lang: "en-US",
      localService: true,
    },
  ];

  getVoices(): SpeechVoiceInfo[] {
    return this.voices;
  }

  hasArabicVoice(): boolean {
    return this.voices.some((v) => v.lang.toLowerCase().startsWith("ar"));
  }

  speak(text: string, options?: SpeechSpeakOptions): void {
    this.spoken.push({ text, options });
  }

  cancel(): void {
    this.cancelCount += 1;
  }
}
