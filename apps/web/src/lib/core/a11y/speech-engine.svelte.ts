import { preferencesService } from "../preferences/preferences.svelte";
import type {
  SpeechLanguage,
  SpeechScope,
  SpeechTableDetail,
} from "../preferences/schema";
import { getLocale } from "$lib/paraglide/runtime";
import {
  WebSpeechDriver,
  type SpeechDriver,
  type SpeechVoiceInfo,
} from "./speech-driver";
import { SpeechScheduler, type SpeechPriority } from "./speech-scheduler";

export type SpeechTargetKind = "table" | "input" | "general";

export class SpeechEngine {
  private readonly driver: SpeechDriver;
  private readonly scheduler: SpeechScheduler;
  voices = $state<SpeechVoiceInfo[]>([]);
  hasArabicVoice = $state(false);

  constructor(driver: SpeechDriver = new WebSpeechDriver()) {
    this.driver = driver;
    this.scheduler = new SpeechScheduler(driver);
    this.refreshVoices();
    if (this.driver.onVoicesChanged) {
      this.driver.onVoicesChanged(() => this.refreshVoices());
    }
  }

  get isSupported(): boolean {
    return this.driver.isSupported;
  }

  get enabled(): boolean {
    return preferencesService.get("speech.enabled");
  }

  get scope(): SpeechScope {
    return preferencesService.get("speech.scope");
  }

  get tableDetail(): SpeechTableDetail {
    return preferencesService.get("speech.tableDetail");
  }

  get readOnCellFocus(): boolean {
    return preferencesService.get("speech.readOnCellFocus");
  }

  get readOnEditCommit(): boolean {
    return preferencesService.get("speech.readOnEditCommit");
  }

  get language(): SpeechLanguage {
    return preferencesService.get("speech.language");
  }

  get voiceURI(): string {
    return preferencesService.get("device.speech.voiceURI");
  }

  get rate(): number {
    return preferencesService.get("device.speech.rate");
  }

  get pitch(): number {
    return preferencesService.get("device.speech.pitch");
  }

  setEnabled(value: boolean): void {
    preferencesService.set("speech.enabled", value, undefined, {
      immediate: true,
    });
    if (!value) {
      this.scheduler.cancelAll();
    }
  }

  setScope(value: SpeechScope): void {
    preferencesService.set("speech.scope", value, undefined, {
      immediate: true,
    });
  }

  setTableDetail(value: SpeechTableDetail): void {
    preferencesService.set("speech.tableDetail", value);
  }

  setReadOnCellFocus(value: boolean): void {
    preferencesService.set("speech.readOnCellFocus", value);
  }

  setReadOnEditCommit(value: boolean): void {
    preferencesService.set("speech.readOnEditCommit", value);
  }

  setLanguage(value: SpeechLanguage): void {
    preferencesService.set("speech.language", value);
  }

  setVoiceURI(value: string): void {
    preferencesService.set("device.speech.voiceURI", value);
  }

  setRate(value: number): void {
    preferencesService.set("device.speech.rate", value);
  }

  refreshVoices(): void {
    this.voices = this.driver.getVoices();
    this.hasArabicVoice = this.driver.hasArabicVoice();
  }

  shouldSpeakFor(target: SpeechTargetKind): boolean {
    if (!this.driver.isSupported || !this.enabled) return false;
    const scope = this.scope;
    if (scope === "off") return false;
    if (scope === "all") return true;
    if (scope === "tables_only") return target === "table";
    if (scope === "inputs_only") return target === "input";
    return false;
  }

  resolveLang(): string {
    const pref = this.language;
    if (pref === "ar") return "ar-SA";
    if (pref === "en") return "en-US";
    return getLocale() === "ar" ? "ar-SA" : "en-US";
  }

  speak(
    target: SpeechTargetKind,
    text: string,
    opts?: {
      priority?: SpeechPriority;
      dedupeKey?: string;
      debounceMs?: number;
      force?: boolean;
    },
  ): void {
    if (!opts?.force && !this.shouldSpeakFor(target)) return;
    this.scheduler.schedule({
      text,
      priority: opts?.priority ?? "interrupt",
      dedupeKey: opts?.dedupeKey,
      debounceMs: opts?.debounceMs,
      options: {
        lang: this.resolveLang(),
        rate: this.rate,
        pitch: this.pitch,
        voiceURI: this.voiceURI || undefined,
      },
    });
  }

  cancel(): void {
    this.scheduler.cancelAll();
  }
}

export const speechEngine = new SpeechEngine();
