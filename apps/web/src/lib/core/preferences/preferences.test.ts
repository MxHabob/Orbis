import { describe, expect, it } from "bun:test";
import { MemoryStorageAdapter } from "../persistence/storage-adapter";
import { createEnvelope } from "../persistence/preference-envelope";
import { buildStorageKey } from "../persistence/storage-key";
import { PreferencesService } from "./preferences.svelte";

describe("PreferencesService & Isolation", () => {
  it("isolates user_org_screen preferences across users and organizations while sharing device scope", () => {
    const storage = new MemoryStorageAdapter();
    const service = new PreferencesService(storage);

    service.set("device.theme", "dark", undefined, { immediate: true });
    service.set(
      "results.selectedSectionId",
      "class-A",
      { userId: "u1", orgId: "o1" },
      { immediate: true },
    );
    service.set(
      "results.selectedSectionId",
      "class-B",
      { userId: "u1", orgId: "o2" },
      { immediate: true },
    );
    service.set(
      "results.selectedSectionId",
      "class-C",
      { userId: "u2", orgId: "o1" },
      { immediate: true },
    );

    expect(service.get("device.theme")).toBe("dark");
    expect(
      service.get("results.selectedSectionId", { userId: "u1", orgId: "o1" }),
    ).toBe("class-A");
    expect(
      service.get("results.selectedSectionId", { userId: "u1", orgId: "o2" }),
    ).toBe("class-B");
    expect(
      service.get("results.selectedSectionId", { userId: "u2", orgId: "o1" }),
    ).toBe("class-C");
  });

  it("enforces monotonic revision guard against stale incoming updates", () => {
    const storage = new MemoryStorageAdapter();
    const service = new PreferencesService(storage);
    const scope = { userId: "u1", orgId: "o1" };

    service.set("a11y.fontSize", "large", scope, { immediate: true });
    service.set("a11y.fontSize", "larger", scope, { immediate: true });
    const current = service.getEnvelope("a11y.fontSize", scope);
    expect(current?.rev).toBe(2);

    // Older rev=1 must be rejected
    const stale = createEnvelope("default" as const, 1, 0, Date.now() + 10_000);
    expect(service.applyIncoming("a11y.fontSize", stale, scope)).toBe(false);
    expect(service.get("a11y.fontSize", scope)).toBe("larger");

    // Newer rev=3 must be accepted
    const newer = createEnvelope("comfortable" as const, 1, 2);
    expect(service.applyIncoming("a11y.fontSize", newer, scope)).toBe(true);
    expect(service.get("a11y.fontSize", scope)).toBe("comfortable");
  });

  it("lazily migrates legacy v1 keys and device/a11y keys without data loss", () => {
    const storage = new MemoryStorageAdapter();
    storage.setItem("orbis_theme", "dark");
    storage.setItem(
      "orbis_appearance_preferences",
      JSON.stringify({
        fontSize: "large",
        strongFocus: true,
        toastPosition: "bottom-right",
      }),
    );
    storage.setItem(
      "orbis:ui-preferences:v1:u1:o1:results.selectedPeriodId",
      JSON.stringify("period-1448"),
    );

    const service = new PreferencesService(storage);
    expect(service.get("device.theme")).toBe("dark");
    expect(service.get("device.toastPosition")).toBe("bottom-right");
    expect(service.get("a11y.fontSize", { userId: "u1" })).toBe("large");
    expect(service.get("a11y.strongFocus", { userId: "u1" })).toBe(true);
    expect(
      service.get("results.selectedPeriodId", { userId: "u1", orgId: "o1" }),
    ).toBe("period-1448");

    const v2Key = buildStorageKey(
      "user_org_screen",
      "selection",
      "selected_period_id",
      {
        userId: "u1",
        orgId: "o1",
        screenId: "results",
      },
    );
    expect(v2Key).not.toBeNull();
    expect(storage.getItem(v2Key!)).not.toBeNull();
  });

  it("clears non-device in-memory cache on logout while keeping device settings", () => {
    const storage = new MemoryStorageAdapter();
    const service = new PreferencesService(storage);
    service.bindScope("u1", "o1");
    service.set("device.theme", "dark", undefined, { immediate: true });
    service.set("grades.selectedSectionId", "sec-9", undefined, {
      immediate: true,
    });

    service.clearUserMemoryCache();
    expect(service.getBoundScope()).toEqual({ userId: "", orgId: "" });
    expect(service.get("device.theme")).toBe("dark");
    expect(service.get("grades.selectedSectionId")).toBe("");
  });
});
