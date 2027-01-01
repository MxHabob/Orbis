<script lang="ts">
import { onMount } from "svelte";
import * as m from "#lib/paraglide/messages";
import { Switch, toast } from "@orbis/ui";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
import { Input } from "@orbis/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import SettingsRow from "#lib/shared/components/settings-row.svelte";
import { formatDate } from "#lib/core/i18n";
import { ministryApi } from "#lib/api/ministry";
import type { LicenseStatus } from "#lib/types";
import { getLocale, setLocale, type Locale } from "#lib/i18n/index.svelte";
import {
  getThemeMode,
  setThemeMode,
  type ThemeMode,
} from "#lib/theme/index.svelte";
import { useMinistryOffice } from "#lib/features/ministry/office-state.svelte";

const office = useMinistryOffice();
const locale = $derived(getLocale());
const themeMode = $derived(getThemeMode());
let license = $state<LicenseStatus | null>(null);
let licenseKey = $state("");

onMount(async () => {
  try {
    license = await ministryApi.getLicense();
  } catch {
    // Ignore if unauthenticated
  }
});

async function handleActivateLicense(event: SubmitEvent) {
  event.preventDefault();
  if (!licenseKey.trim()) return;
  try {
    license = await ministryApi.activateLicense(licenseKey);
    licenseKey = "";
    toast.success(m.ministry_license_activated_toast());
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err));
  }
}

const selectedOfficeLabel = $derived.by(() => {
  const entry = office.catalog.find(
    (c) => c.code === office.settings.office_code,
  );
  if (!entry)
    return (
      office.settings.office_name_ar || m.ministry_status_office_unconfigured()
    );
  return locale === "ar"
    ? `${entry.region_ar} — ${entry.name_ar}`
    : `${entry.region_en} — ${entry.name}`;
});

function handleSubmit(event: SubmitEvent) {
  event.preventDefault();
  void office.saveSettings({ ...office.settings });
}
</script>

<div class="h-full w-full overflow-y-auto scrollbar-hide bg-background">
  <div class="flex w-full flex-col gap-6 p-4 sm:p-6">
    <div>
      <h1 class="text-xl font-semibold text-foreground">{m.ministry_settings_title()}</h1>
    </div>

    <Card>
      <CardHeader class="border-b border-border/60">
        <CardTitle class="text-base">{m.ministry_office_badge()}</CardTitle>
      </CardHeader>
      <CardContent class="p-0">
        <form onsubmit={handleSubmit}>
          <SettingsRow title={m.ministry_office_select_label()} labelFor="office-cat">
            {#snippet children()}
              <Select
                type="single"
                value={office.settings.office_code}
                onValueChange={(val) => {
                  if (!val) return;
                  const entry = office.catalog.find((c) => c.code === val);
                  office.settings = {
                    ...office.settings,
                    office_code: val,
                    office_name_ar: entry?.name_ar ?? office.settings.office_name_ar,
                    office_name: entry?.name ?? office.settings.office_name,
                  };
                }}
              >
                <SelectTrigger id="office-cat" class="h-9 w-full text-xs">
                  {selectedOfficeLabel}
                </SelectTrigger>
                <SelectContent>
                  {#each office.catalog as entry (entry.code)}
                    <SelectItem value={entry.code}>
                      {locale === "ar"
                        ? `${entry.region_ar} — ${entry.name_ar}`
                        : `${entry.region_en} — ${entry.name}`}
                    </SelectItem>
                  {/each}
                </SelectContent>
              </Select>
            {/snippet}
          </SettingsRow>

          <SettingsRow title={m.ministry_listen_port_label()} labelFor="office-port-input">
            {#snippet children()}
              <Input
                id="office-port-input"
                type="number"
                bind:value={office.settings.listen_port}
                dir="ltr"
                class="h-9 w-full max-w-44 font-mono text-xs"
              />
            {/snippet}
          </SettingsRow>

          <SettingsRow title={m.ministry_upstream_url_label()} labelFor="upstream-url-input">
            {#snippet children()}
              <Input
                id="upstream-url-input"
                type="url"
                value={office.settings.upstream_url ?? ""}
                oninput={(e) => {
                  office.settings = {
                    ...office.settings,
                    upstream_url: e.currentTarget.value,
                  };
                }}
                dir="ltr"
                placeholder="http://127.0.0.1:3200"
                class="h-9 w-full font-mono text-xs"
              />
            {/snippet}
          </SettingsRow>

          <SettingsRow title={m.ministry_upstream_secret_label()} labelFor="upstream-secret-input">
            {#snippet children()}
              <Input
                id="upstream-secret-input"
                type="password"
                value={office.settings.upstream_secret ?? ""}
                oninput={(e) => {
                  office.settings = {
                    ...office.settings,
                    upstream_secret: e.currentTarget.value,
                  };
                }}
                dir="ltr"
                placeholder="orb_off_..."
                class="h-9 w-full font-mono text-xs"
              />
            {/snippet}
          </SettingsRow>

          <SettingsRow title={m.ministry_upstream_auto_label()} labelFor="upstream-auto-switch" last>
            {#snippet children()}
              <Switch
                id="upstream-auto-switch"
                checked={office.settings.auto_forward_upstream ?? false}
                onCheckedChange={(val) => {
                  office.settings = {
                    ...office.settings,
                    auto_forward_upstream: val,
                  };
                }}
              />
            {/snippet}
          </SettingsRow>

          <div class="flex justify-end border-t border-border px-6 py-4">
            <Button type="submit" variant="default" size="sm">
              {m.ministry_save_settings_btn()}
            </Button>
          </div>
        </form>
      </CardContent>
    </Card>

    <Card>
      <CardHeader class="border-b border-border/60">
        <CardTitle class="text-base">{m.ministry_appearance_section()}</CardTitle>
      </CardHeader>
      <CardContent class="p-0">
        <SettingsRow title={m.ministry_theme_label()}>
          {#snippet children()}
            <div class="flex flex-wrap gap-1.5">
              {#each [
                ["light", m.ministry_theme_light()],
                ["dark", m.ministry_theme_dark()],
                ["system", m.ministry_theme_system()],
              ] as [id, label]}
                <Button
                  type="button"
                  size="sm"
                  variant={themeMode === id ? "default" : "outline"}
                  onclick={() => setThemeMode(id as ThemeMode)}
                >
                  {label}
                </Button>
              {/each}
            </div>
          {/snippet}
        </SettingsRow>

        <SettingsRow title={m.ministry_language_label()} last>
          {#snippet children()}
            <div class="flex flex-wrap gap-1.5">
              {#each [
                ["ar", m.ministry_lang_ar()],
                ["en", m.ministry_lang_en()],
              ] as [id, label]}
                <Button
                  type="button"
                  size="sm"
                  variant={locale === id ? "default" : "outline"}
                  onclick={() => setLocale(id as Locale)}
                >
                  {label}
                </Button>
              {/each}
            </div>
          {/snippet}
        </SettingsRow>
      </CardContent>
    </Card>

    <Card>
      <CardHeader class="flex flex-row items-center justify-between border-b border-border/60">
        <CardTitle class="text-base">{m.ministry_license_section()}</CardTitle>
        {#if license}
          <Badge variant={license.status === "active" ? "default" : license.status === "expired" ? "destructive" : "secondary"}>
            {license.status}
          </Badge>
        {/if}
      </CardHeader>
      <CardContent class="p-0">
        {#if license}
          <div class="grid grid-cols-1 gap-4 border-b border-border px-6 py-4 text-xs sm:grid-cols-3">
            <div>
              <p class="text-muted-foreground">{m.ministry_license_plan()}</p>
              <p class="mt-0.5 font-semibold uppercase">{license.plan}</p>
            </div>
            <div>
              <p class="text-muted-foreground">{m.ministry_license_schools_quota()}</p>
              <p class="mt-0.5 font-mono font-semibold">{license.current_schools} / {license.max_schools}</p>
            </div>
            <div>
              <p class="text-muted-foreground">{m.ministry_license_expires()}</p>
              <p class="mt-0.5 tabular-nums">{formatDate(license.expires_at, "date")}</p>
            </div>
          </div>
        {/if}
        <form onsubmit={handleActivateLicense}>
          <SettingsRow title={m.ministry_license_key_label()} labelFor="lic-key" last>
            {#snippet children()}
              <div class="flex w-full gap-2">
                <Input
                  id="lic-key"
                  bind:value={licenseKey}
                  dir="ltr"
                  placeholder="ORB-MIN-PRO-200-20281231-XXXXXXXX"
                  class="h-9 flex-1 font-mono text-xs"
                />
                <Button type="submit" variant="outline" size="sm">
                  {m.ministry_license_activate_btn()}
                </Button>
              </div>
            {/snippet}
          </SettingsRow>
        </form>
      </CardContent>
    </Card>
  </div>
</div>
