<!-- @component Personal appearance controls and a live preview using the app theme. -->
<script lang="ts">
import { Check, Moon, Sun } from "@orbis/icons";
import { toast } from "@orbis/ui";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
import { languagePackStore } from "$lib/core/i18n";
import * as m from "$lib/paraglide/messages";
import { getLocale } from "$lib/paraglide/runtime";
import { appearanceStore } from "$lib/stores/appearance.svelte";
import { THEME_PACKS, themeStore } from "$lib/stores/theme.svelte";

type Choice = {
  value: string;
  label: string;
  select: () => void;
};

let packFileInput = $state<HTMLInputElement | null>(null);
let isImportingPack = $state(false);
const isArabic = $derived(getLocale() === "ar");

const themes = $derived(
  (
    [
      {
        value: "light",
        label: m.settings_user_detail_theme_light(),
        icon: Sun,
      },
      { value: "dark", label: m.settings_user_detail_theme_dark(), icon: Moon },
      {
        value: "system",
        label: m.settings_user_detail_theme_system(),
        icon: undefined,
      },
    ] as const
  ).map(({ value, label, ...visual }) => ({
    value,
    label,
    ...visual,
    select: () => themeStore.set(value),
  })),
);

const toastPositions = $derived(
  (
    [
      { value: "top-left", label: m.appearance_toast_position_top_left() },
      { value: "top-center", label: m.appearance_toast_position_top_center() },
      { value: "top-right", label: m.appearance_toast_position_top_right() },
      {
        value: "bottom-left",
        label: m.appearance_toast_position_bottom_left(),
      },
      {
        value: "bottom-center",
        label: m.appearance_toast_position_bottom_center(),
      },
      {
        value: "bottom-right",
        label: m.appearance_toast_position_bottom_right(),
      },
    ] as const
  ).map(({ value, label }) => ({
    value,
    label,
    select: () => appearanceStore.setToastPosition(value),
  })),
);

async function handleImportPack(event: Event) {
  const input = event.currentTarget as HTMLInputElement;
  const file = input.files?.[0];
  if (!file) return;

  isImportingPack = true;
  try {
    const installed = await languagePackStore.importFromFile(file);
    toast.success(
      m.settings_language_packs_installed({
        name: installed.manifest.nativeName,
      }),
    );
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.settings_language_packs_invalid(),
    );
  } finally {
    isImportingPack = false;
    input.value = "";
  }
}

const themePacks = $derived(
  THEME_PACKS.map((pack) => ({
    value: pack.id,
    label: pack.label(),
    palette: pack.swatches[themeStore.resolved],
    select: () => themeStore.setPack(pack.id),
  })),
);

function resetPreferences() {
  appearanceStore.resetVisual();
  themeStore.set("system");
  themeStore.setPack("orbis-modern");
}
</script>

{#snippet choice(name: string, option: Choice, current: string, visual?: import("svelte").Snippet)}
  <label dir="auto" class="relative flex min-w-0 cursor-pointer flex-col items-start justify-center gap-2 rounded-md border border-border bg-card px-3 py-2.5 text-sm font-medium has-checked:border-primary has-checked:bg-primary/10 has-focus-visible:ring-2 has-focus-visible:ring-ring hover:bg-accent">
    <input
      type="radio"
      class="sr-only"
      {name}
      value={option.value}
      checked={current === option.value}
      onchange={option.select}
    />
    {#if visual}{@render visual()}{/if}
    <span class="flex w-full min-w-0 items-center justify-between gap-1">
      <span class="min-w-0 break-words">{option.label}</span>
      {#if current === option.value}
        <Check size={14} class="shrink-0 text-primary" aria-hidden="true" />
      {/if}
    </span>
  </label>
{/snippet}

<div class="@container/appearance flex w-full min-w-0 flex-col gap-6">
  <Card>
    <CardHeader>
      <CardTitle>{m.appearance_theme_label()}</CardTitle>
      <Button variant="outline" size="sm" onclick={resetPreferences}>
        {m.appearance_reset()}
      </Button>
    </CardHeader>
    <CardContent class="px-4 py-4 sm:px-6">
      <fieldset class="min-w-0" aria-label={m.appearance_theme_label()}>
        <div class="grid gap-2 @min-[26rem]/appearance:grid-cols-3">
          {#each themes as theme (theme.value)}
            {#snippet visual()}
              <span
                aria-hidden="true"
                class="flex h-9 w-full items-center justify-center rounded border border-border {theme.value === 'light' ? 'bg-white text-slate-800' : theme.value === 'dark' ? 'bg-slate-900 text-white' : 'bg-muted text-foreground'}"
              >
                {#if theme.icon}
                  <theme.icon size={16} />
                {:else}
                  <Sun size={14} /><Moon size={14} class="ms-1.5" />
                {/if}
              </span>
            {/snippet}
            {@render choice("appearance-theme", theme, themeStore.current, visual)}
          {/each}
        </div>
      </fieldset>

      <fieldset class="mt-4 min-w-0" aria-label={m.appearance_theme_packs_aria()}>
        <div class="grid gap-2 @min-[26rem]/appearance:grid-cols-2 @min-[42rem]/appearance:grid-cols-4">
          {#each themePacks as pack (pack.value)}
            {#snippet visual()}
              <span
                aria-hidden="true"
                class="flex h-9 w-full overflow-hidden rounded border border-border"
                style="background-color: {pack.palette.bg}; border-color: {pack.palette.border};"
              >
                <span
                  class="h-full w-3 shrink-0 border-e"
                  style="background-color: {pack.palette.sidebar}; border-color: {pack.palette.border};"
                ></span>
                <span class="flex flex-1 items-center gap-1.5 px-2">
                  <span
                    class="h-4 flex-1 rounded-xs border"
                    style="background-color: {pack.palette.card}; border-color: {pack.palette.border};"
                  ></span>
                  <span
                    class="h-3.5 w-3.5 shrink-0 rounded-full"
                    style="background-color: {pack.palette.primary};"
                  ></span>
                </span>
              </span>
            {/snippet}
            {@render choice("appearance-theme-pack", pack, themeStore.pack, visual)}
          {/each}
        </div>
      </fieldset>

    </CardContent>
  </Card>

  <Card>
    <CardHeader><CardTitle>{m.appearance_toast_position_label()}</CardTitle></CardHeader>
    <CardContent class="px-4 py-4 sm:px-6">
      <fieldset class="min-w-0" aria-label={m.appearance_toast_position_label()}>
        <div dir="ltr" class="grid grid-cols-3 gap-2">
          {#each toastPositions as option (option.value)}
            {@render choice("appearance-toast", option, appearanceStore.toastPosition)}
          {/each}
        </div>
      </fieldset>
      <Button variant="outline" size="sm" class="mt-3 self-start"
        onclick={() => toast.info(m.appearance_toast_preview_message())}>
        {m.appearance_toast_preview()}
      </Button>
    </CardContent>
  </Card>

  <details class="min-w-0 rounded-md border border-border overflow-hidden">
    <summary class="cursor-pointer bg-muted/50 px-4 py-3 text-xs font-bold text-muted-foreground focus-visible:ring-2 focus-visible:ring-inset sm:px-6">
      {m.settings_language_packs_title()}
    </summary>
    <CardContent class="gap-3 border-t border-border px-4 py-4 sm:px-6">
      <div class="flex flex-wrap items-center gap-2">
        <input
          bind:this={packFileInput}
          type="file"
          accept=".json,application/json"
          class="hidden"
          onchange={handleImportPack}
        />
        <Button
          variant="ghost"
          size="sm"
          onclick={() => void languagePackStore.exportPackTemplate(isArabic ? "ar" : "en")}
        >
          {m.settings_language_packs_export()}
        </Button>
        <Button
          variant="outline"
          size="sm"
          disabled={isImportingPack}
          onclick={() => packFileInput?.click()}
        >
          {m.settings_language_packs_import()}
        </Button>
      </div>
      {#each languagePackStore.availableManifests as pack (pack.code)}
        {@const isActive = languagePackStore.activeCode === pack.code}
        {@const isBuiltin = pack.code === "ar" || pack.code === "en"}
        <div class="flex flex-wrap items-center justify-between gap-3 rounded-md border border-border px-3.5 py-2.5">
          <div class="flex min-w-0 flex-wrap items-center gap-2">
            <span class="min-w-0 break-words text-sm font-medium text-foreground">
              {pack.nativeName}
            </span>
            <Badge variant="outline" class="font-mono text-xs">
              {pack.code}
            </Badge>
            <Badge variant="outline" class="font-mono text-xs">
              {pack.dir.toUpperCase()}
            </Badge>
          </div>

          <div class="flex shrink-0 items-center gap-2">
            {#if isActive}
              <Badge variant="secondary" class="text-xs">
                {m.settings_language_packs_active()}
              </Badge>
            {:else}
              <Button
                variant="outline"
                size="sm"
                onclick={() => void languagePackStore.activatePack(pack.code)}
              >
                {m.settings_language_packs_activate()}
              </Button>
            {/if}

            {#if !isBuiltin}
              <Button
                variant="ghost"
                size="sm"
                class="text-muted-foreground hover:text-destructive"
                onclick={() => void languagePackStore.removePack(pack.code)}
              >
                {m.common_action_delete()}
              </Button>
            {/if}
          </div>
        </div>
      {/each}
    </CardContent>
  </details>
</div>
