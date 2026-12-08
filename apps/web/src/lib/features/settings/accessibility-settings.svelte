<!-- @component Personal accessibility settings and a live reading sample. -->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { Switch } from "@orbis/ui/switch";
import SettingsRow from "$lib/shared/components/settings-row.svelte";
import { appearanceStore } from "$lib/stores/appearance.svelte";
import { speechEngine } from "$lib/core/a11y/speech-engine.svelte";

type Option = { value: string; label: string; select: () => void };

const sizes = $derived(
  (
    [
      { value: "default", label: m.appearance_font_size_default() },
      { value: "comfortable", label: m.appearance_font_size_comfortable() },
      { value: "large", label: m.appearance_font_size_large() },
      { value: "larger", label: m.appearance_font_size_larger() },
    ] as const
  ).map(({ value, label }) => ({
    value,
    label,
    select: () => appearanceStore.setFontSize(value),
  })),
);

const weights = $derived(
  (
    [
      { value: "default", label: m.appearance_font_weight_default() },
      { value: "medium", label: m.appearance_font_weight_medium() },
      { value: "bold", label: m.appearance_font_weight_bold() },
    ] as const
  ).map(({ value, label }) => ({
    value,
    label,
    select: () => appearanceStore.setFontWeight(value),
  })),
);

const contrasts = $derived(
  (
    [
      { value: "normal", label: m.appearance_contrast_normal() },
      { value: "enhanced", label: m.appearance_contrast_enhanced() },
      { value: "high", label: m.appearance_high_contrast_label() },
    ] as const
  ).map(({ value, label }) => ({
    value,
    label,
    select: () => appearanceStore.setContrast(value),
  })),
);

const motions = $derived(
  (
    [
      { value: "system", label: m.appearance_motion_system() },
      { value: "reduce", label: m.appearance_motion_reduce() },
      { value: "full", label: m.appearance_motion_full() },
    ] as const
  ).map(({ value, label }) => ({
    value,
    label,
    select: () => appearanceStore.setMotion(value),
  })),
);

const speechScopes = $derived(
  (
    [
      { value: "tables_only", label: m.accessibility_speech_scope_tables() },
      { value: "inputs_only", label: m.accessibility_speech_scope_inputs() },
      { value: "all", label: m.accessibility_speech_scope_all() },
      { value: "off", label: m.accessibility_speech_scope_off() },
    ] as const
  ).map(({ value, label }) => ({
    value,
    label,
    select: () => speechEngine.setScope(value),
  })),
);

const speechTableDetails = $derived(
  (
    [
      { value: "value_only", label: m.accessibility_speech_detail_value() },
      { value: "cell_and_value", label: m.accessibility_speech_detail_full() },
    ] as const
  ).map(({ value, label }) => ({
    value,
    label,
    select: () => speechEngine.setTableDetail(value),
  })),
);

const speechLanguages = $derived(
  (
    [
      { value: "auto", label: m.accessibility_speech_language_auto() },
      { value: "ar", label: m.accessibility_speech_language_ar() },
      { value: "en", label: m.accessibility_speech_language_en() },
    ] as const
  ).map(({ value, label }) => ({
    value,
    label,
    select: () => speechEngine.setLanguage(value),
  })),
);

const speechRates = $derived(
  (
    [
      { value: "0.75", label: "0.75x", num: 0.75 },
      { value: "1", label: "1.0x", num: 1 },
      { value: "1.25", label: "1.25x", num: 1.25 },
      { value: "1.5", label: "1.5x", num: 1.5 },
    ] as const
  ).map(({ value, label, num }) => ({
    value,
    label,
    select: () => speechEngine.setRate(num),
  })),
);

const upcomingFeatures = $derived([
  {
    key: "screen_reader",
    title: m.accessibility_screen_reader_title(),
    description: m.accessibility_screen_reader_description(),
  },
  {
    key: "keyboard",
    title: m.accessibility_keyboard_title(),
    description: m.accessibility_keyboard_description(),
  },
  {
    key: "zoom",
    title: m.accessibility_zoom_title(),
    description: m.accessibility_zoom_description(),
  },
  {
    key: "form_guidance",
    title: m.accessibility_form_guidance_title(),
    description: m.accessibility_form_guidance_description(),
  },
  {
    key: "visual_alerts",
    title: m.accessibility_visual_alerts_title(),
    description: m.accessibility_visual_alerts_description(),
  },
]);
</script>

{#snippet select(id: string, current: string, options: Option[])}
  <Select type="single" value={current} onValueChange={(value) => options.find((option) => option.value === value)?.select()}>
    <SelectTrigger {id} class="w-full">{options.find((option) => option.value === current)?.label}</SelectTrigger>
    <SelectContent>
      {#each options as option (option.value)}
        <SelectItem value={option.value}>{option.label}</SelectItem>
      {/each}
    </SelectContent>
  </Select>
{/snippet}

<div class="flex w-full min-w-0 flex-col gap-6">
  <Card>
    <CardHeader class="flex-wrap">
      <CardTitle>{m.appearance_accessibility_title()}</CardTitle>
      <div class="flex flex-wrap gap-2">
        <Button variant="secondary" size="sm" onclick={() => appearanceStore.applyReadingPreset()}
          disabled={appearanceStore.fontSize === "large" && appearanceStore.fontWeight === "medium" && appearanceStore.contrast !== "normal"}>
          {m.appearance_reading_preset()}
        </Button>
        <Button variant="outline" size="sm" onclick={() => appearanceStore.resetAccessibility()}>
          {m.appearance_reset()}
        </Button>
      </div>
    </CardHeader>
    <CardContent>
      <SettingsRow title={m.appearance_font_size_label()} labelFor="accessibility-size">
        {@render select("accessibility-size", appearanceStore.fontSize, sizes)}
      </SettingsRow>
      <SettingsRow title={m.appearance_font_weight_label()} labelFor="accessibility-weight">
        {@render select("accessibility-weight", appearanceStore.fontWeight, weights)}
      </SettingsRow>
      <SettingsRow title={m.appearance_contrast_title()} labelFor="accessibility-contrast">
        {@render select("accessibility-contrast", appearanceStore.contrast, contrasts)}
      </SettingsRow>
      <div class="px-4 py-4 sm:px-6">
        <div class="rounded-md border border-border bg-muted/40 px-3 py-2.5">
          <p class="text-xs text-muted-foreground">{m.appearance_live_preview()}</p>
          <p class="text-sm font-normal">{m.appearance_preview_student_name()}</p>
        </div>
      </div>
    </CardContent>
  </Card>

  <Card>
    <CardHeader><CardTitle>{m.appearance_accessibility_interaction()}</CardTitle></CardHeader>
    <CardContent>
      <SettingsRow title={m.appearance_motion_label()} labelFor="accessibility-motion">
        {@render select("accessibility-motion", appearanceStore.motion, motions)}
      </SettingsRow>
      <SettingsRow title={m.appearance_focus_label()} description={m.appearance_focus_description()} labelFor="accessibility-focus" last>
        <Switch id="accessibility-focus" dir="ltr" checked={appearanceStore.strongFocus}
          onCheckedChange={(value) => appearanceStore.setStrongFocus(value)} />
      </SettingsRow>
    </CardContent>
  </Card>
  <Card>
    <CardHeader class="flex-wrap">
      <CardTitle>{m.accessibility_speech_title()}</CardTitle>
      <Button
        variant="outline"
        size="sm"
        disabled={!speechEngine.isSupported}
        onclick={() =>
          speechEngine.speak("general", m.accessibility_speech_test_sample(), {
            force: true,
          })}
      >
        {m.accessibility_speech_test_btn()}
      </Button>
    </CardHeader>
    <CardContent>
      <SettingsRow
        title={m.accessibility_speech_enabled_label()}
        description={m.accessibility_speech_enabled_description()}
        labelFor="accessibility-speech-enabled"
      >
        <Switch
          id="accessibility-speech-enabled"
          dir="ltr"
          disabled={!speechEngine.isSupported}
          checked={speechEngine.enabled}
          onCheckedChange={(value) => speechEngine.setEnabled(value)}
        />
      </SettingsRow>
      <SettingsRow
        title={m.accessibility_speech_scope_label()}
        labelFor="accessibility-speech-scope"
      >
        {@render select("accessibility-speech-scope", speechEngine.scope, speechScopes)}
      </SettingsRow>
      <SettingsRow
        title={m.accessibility_speech_detail_label()}
        labelFor="accessibility-speech-detail"
      >
        {@render select(
          "accessibility-speech-detail",
          speechEngine.tableDetail,
          speechTableDetails,
        )}
      </SettingsRow>
      <SettingsRow
        title={m.accessibility_speech_on_edit_label()}
        labelFor="accessibility-speech-edit"
      >
        <Switch
          id="accessibility-speech-edit"
          dir="ltr"
          disabled={!speechEngine.isSupported || !speechEngine.enabled}
          checked={speechEngine.readOnEditCommit}
          onCheckedChange={(value) => speechEngine.setReadOnEditCommit(value)}
        />
      </SettingsRow>
      <SettingsRow
        title={m.accessibility_speech_on_focus_label()}
        labelFor="accessibility-speech-focus"
      >
        <Switch
          id="accessibility-speech-focus"
          dir="ltr"
          disabled={!speechEngine.isSupported || !speechEngine.enabled}
          checked={speechEngine.readOnCellFocus}
          onCheckedChange={(value) => speechEngine.setReadOnCellFocus(value)}
        />
      </SettingsRow>
      <SettingsRow
        title={m.accessibility_speech_language_label()}
        labelFor="accessibility-speech-language"
      >
        {@render select(
          "accessibility-speech-language",
          speechEngine.language,
          speechLanguages,
        )}
      </SettingsRow>
      <SettingsRow
        title={m.accessibility_speech_rate_label()}
        labelFor="accessibility-speech-rate"
        last={speechEngine.isSupported && speechEngine.hasArabicVoice}
      >
        {@render select(
          "accessibility-speech-rate",
          String(speechEngine.rate),
          speechRates,
        )}
      </SettingsRow>
      {#if !speechEngine.isSupported}
        <div class="px-4 py-3 text-xs text-muted-foreground sm:px-6">
          {m.accessibility_speech_unsupported()}
        </div>
      {:else if !speechEngine.hasArabicVoice}
        <div class="px-4 py-3 text-xs text-muted-foreground sm:px-6">
          {m.accessibility_speech_no_arabic_voice()}
        </div>
      {/if}
    </CardContent>
  </Card>

  <Card>
    <CardHeader>
      <CardTitle>{m.accessibility_upcoming_title()}</CardTitle>
      <Badge variant="outline">{m.accessibility_coming_soon()}</Badge>
    </CardHeader>
    <CardContent>
      {#each upcomingFeatures as feature, index (feature.key)}
        <SettingsRow title={feature.title} description={feature.description} last={index === upcomingFeatures.length - 1} />
      {/each}
    </CardContent>
  </Card>
</div>
