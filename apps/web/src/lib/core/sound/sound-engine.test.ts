import { describe, expect, test } from "bun:test";
import { preferencesService } from "../preferences/preferences.svelte";
import {
  SoundEngine,
  type SoundDriver,
  type SoundToneStep,
} from "./sound-engine.svelte";

function createMockDriver(isSupported = true) {
  const calls: { steps: SoundToneStep[]; volume: number }[] = [];
  let stopCount = 0;
  const driver: SoundDriver = {
    isSupported,
    playSteps(steps, volume) {
      calls.push({ steps, volume });
    },
    stop() {
      stopCount += 1;
    },
  };
  return {
    driver,
    calls,
    get stopCount() {
      return stopCount;
    },
  };
}

describe("SoundEngine", () => {
  test("respects master toggle, category toggles, and stops active sound on disable", () => {
    let clock = 10_000;
    const mock = createMockDriver();
    const engine = new SoundEngine(mock.driver, () => clock);

    engine.setEnabled(true);
    engine.setVolume(0.5);
    engine.setCategoryEnabled("toasts", true);

    expect(engine.playForToast("spinner")).toBe(false);
    expect(engine.playForToast("progress")).toBe(false);
    expect(engine.playForToast("success")).toBe(true);
    expect(mock.calls.length).toBe(1);

    // Different cue within global min gap (140ms) is throttled to avoid cacophony
    expect(engine.playForToast("error")).toBe(false);
    expect(mock.calls.length).toBe(1);

    engine.setEnabled(false);
    expect(mock.stopCount).toBe(1);
    expect(engine.play("notification", { category: "notifications" })).toBe(
      false,
    );
    expect(engine.play("notification", { force: true })).toBe(true);
    expect(mock.calls.length).toBe(2);

    // Rapid repeated force click within 70ms is throttled smoothly
    expect(engine.play("notification", { force: true })).toBe(false);
    expect(mock.calls.length).toBe(2);

    preferencesService.set("device.sound.enabled", true);
    preferencesService.set("device.sound.toasts", true);
  });

  test("deduplicates rapid identical cues within cooldown window", () => {
    const mock = createMockDriver();
    const engine = new SoundEngine(mock.driver);
    engine.setEnabled(true);
    engine.setCategoryEnabled("notifications", true);

    expect(
      engine.play("notification", {
        category: "notifications",
        dedupeKey: "notif-1",
        cooldownMs: 500,
      }),
    ).toBe(true);
    expect(
      engine.play("notification", {
        category: "notifications",
        dedupeKey: "notif-1",
        cooldownMs: 500,
      }),
    ).toBe(false);
    expect(mock.calls.length).toBe(1);
  });
});
