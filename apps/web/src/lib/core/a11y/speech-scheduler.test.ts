import { describe, expect, it } from "bun:test";
import { MemorySpeechDriver } from "./speech-driver";
import { SpeechScheduler } from "./speech-scheduler";

describe("SpeechScheduler", () => {
  it("debounces rapid navigation and cancels previous pending announcements", async () => {
    const driver = new MemorySpeechDriver();
    const scheduler = new SpeechScheduler(driver, 250);

    for (let i = 1; i <= 20; i++) {
      scheduler.schedule({
        text: String(i),
        priority: "interrupt",
        debounceMs: 40,
        dedupeKey: `cell:${i}`,
      });
    }

    await new Promise((resolve) => setTimeout(resolve, 80));
    expect(driver.spoken.length).toBe(1);
    expect(driver.spoken[0]?.text).toBe("20");
    expect(driver.cancelCount).toBe(1);
  });

  it("deduplicates identical cell announcements within the dedupe window", () => {
    const driver = new MemorySpeechDriver();
    let now = 1_000;
    const scheduler = new SpeechScheduler(driver, 250, () => now);

    scheduler.schedule({
      text: "95",
      priority: "interrupt",
      dedupeKey: "edit:1:math:95",
    });
    now += 50;
    scheduler.schedule({
      text: "95",
      priority: "interrupt",
      dedupeKey: "edit:1:math:95",
    });

    expect(driver.spoken.length).toBe(1);

    now += 300;
    scheduler.schedule({
      text: "95",
      priority: "interrupt",
      dedupeKey: "edit:1:math:95",
    });
    expect(driver.spoken.length).toBe(2);
  });
});
