// ── UI Store ─────────────────────────────────────────────────────────
// Manages ephemeral application chrome state (`showAskOrbis`, `showSearch`,
// `focusMode`, dialogs) and delegates all persisted preferences to `preferencesService`.

import { page } from "$app/state";
import { preferencesService } from "$lib/core/preferences/preferences.svelte";
import {
  PREFERENCE_DEFINITIONS,
  type PreferenceKey,
  type PreferenceValueMap,
} from "$lib/core/preferences/schema";

export interface UiPreferenceScope {
  userId: string;
  organizationId: string;
}

export type UiPreferenceValues = PreferenceValueMap;
type UiPreferenceKey = PreferenceKey;

export interface TimeSlotRangePreference {
  startTime: string;
  endTime: string;
}

const DEFAULT_TIME_SLOT_RANGE: TimeSlotRangePreference = {
  startTime: "08:00",
  endTime: "08:45",
};

function isTimeOfDay(value: unknown): value is string {
  return typeof value === "string" && /^([01]\d|2[0-3]):[0-5]\d$/.test(value);
}

function getMinutes(value: string): number {
  const [hours, minutes] = value.split(":").map(Number);
  return hours * 60 + minutes;
}

class UIStore {
  globalLoading = $state(false);
  _showAskOrbis = $state(false);
  showUpgradeDialog = $state(false);
  showActivationDialog = $state(false);
  focusMode = $state(
    typeof localStorage !== "undefined" &&
      localStorage.getItem("orbis_focus_mode") === "true",
  );
  showSearch = $state(false);

  get showAskOrbis() {
    try {
      return this._showAskOrbis || !!page.url.searchParams.get("ask_orbis");
    } catch {
      return this._showAskOrbis;
    }
  }

  setGlobalLoading(loading: boolean) {
    this.globalLoading = loading;
  }

  toggleAskOrbis() {
    this._showAskOrbis = !this.showAskOrbis;
  }

  setAskOrbis(show: boolean) {
    this._showAskOrbis = show;
  }

  toggleFocusMode() {
    this.focusMode = !this.focusMode;
    if (typeof localStorage !== "undefined") {
      localStorage.setItem("orbis_focus_mode", String(this.focusMode));
    }
  }

  toggleUpgradeDialog() {
    this.showUpgradeDialog = !this.showUpgradeDialog;
  }

  setUpgradeDialog(show: boolean) {
    this.showUpgradeDialog = show;
  }

  setActivationDialog(show: boolean) {
    this.showActivationDialog = show;
  }

  toggleSearch() {
    this.showSearch = !this.showSearch;
  }

  setSearch(show: boolean) {
    this.showSearch = show;
  }

  getPreference<Key extends UiPreferenceKey>(
    scope: UiPreferenceScope,
    key: Key,
    fallback: UiPreferenceValues[Key],
    isValid: (value: unknown) => value is UiPreferenceValues[Key],
  ): UiPreferenceValues[Key] {
    if (key in PREFERENCE_DEFINITIONS) {
      const value = preferencesService.get(key, {
        userId: scope.userId,
        orgId: scope.organizationId,
      });
      return isValid(value) ? value : fallback;
    }
    return fallback;
  }

  setPreference<Key extends UiPreferenceKey>(
    scope: UiPreferenceScope,
    key: Key,
    value: UiPreferenceValues[Key],
  ): void {
    if (key in PREFERENCE_DEFINITIONS) {
      preferencesService.set(key, value, {
        userId: scope.userId,
        orgId: scope.organizationId,
      });
    }
  }

  getTimeSlotRangePreference(
    scope: UiPreferenceScope,
  ): TimeSlotRangePreference {
    const startTime = this.getPreference(
      scope,
      "schedule.timeSlotStart",
      DEFAULT_TIME_SLOT_RANGE.startTime,
      isTimeOfDay,
    );
    const endTime = this.getPreference(
      scope,
      "schedule.timeSlotEnd",
      DEFAULT_TIME_SLOT_RANGE.endTime,
      isTimeOfDay,
    );

    return getMinutes(endTime) > getMinutes(startTime)
      ? { startTime, endTime }
      : DEFAULT_TIME_SLOT_RANGE;
  }

  setTimeSlotRangePreference(
    scope: UiPreferenceScope,
    range: TimeSlotRangePreference,
  ): void {
    if (
      !isTimeOfDay(range.startTime) ||
      !isTimeOfDay(range.endTime) ||
      getMinutes(range.endTime) <= getMinutes(range.startTime)
    ) {
      return;
    }

    this.setPreference(scope, "schedule.timeSlotStart", range.startTime);
    this.setPreference(scope, "schedule.timeSlotEnd", range.endTime);
  }

  getAiProviderModel(orgId: string): { provider: string; model: string } {
    if (!orgId) return { provider: "", model: "" };
    return {
      provider: preferencesService.get("ai.provider", { orgId }),
      model: preferencesService.get("ai.model", { orgId }),
    };
  }

  setAiProviderModel(orgId: string, provider: string, model: string) {
    if (!orgId) return;
    preferencesService.set("ai.provider", provider, { orgId });
    preferencesService.set("ai.model", model, { orgId });
  }
}

export const uiStore = new UIStore();
