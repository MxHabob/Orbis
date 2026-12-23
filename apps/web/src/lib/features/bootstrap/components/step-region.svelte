<script lang="ts">
import * as m from "#lib/paraglide/messages";
import PhoneInput from "#lib/shared/components/phone-input.svelte";
import { COLOR_PRESETS, type OnboardingFormModel } from "../types";
import {
  setupCurrencies,
  setupRegions,
  regionName,
  applySetupRegion,
  type RegionDerivedField,
} from "../setup-regions";
import { getLocale } from "#lib/paraglide/runtime";
import { changeAppLocale, localeState, type AppLocale } from "#lib/core/i18n";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { Switch } from "@orbis/ui/switch";
import { Badge } from "@orbis/ui/badge";
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectItem,
} from "@orbis/ui/select";
import { Check } from "@orbis/icons";
import { Card, CardContent } from "@orbis/ui/card";
import SearchableSelect from "#lib/shared/components/searchable-select.svelte";
import LanguageSelect from "#lib/shared/components/language-select.svelte";
import CurrencySelector from "#lib/shared/components/currency-selector.svelte";
import TimezoneSettings from "#lib/shared/components/timezone-settings.svelte";

let {
  form = $bindable<OnboardingFormModel>(),
  errors = {},
  dirtyFields = new Set<RegionDerivedField>(),
  onFieldDirty,
}: {
  form: OnboardingFormModel;
  errors?: Record<string, string>;
  dirtyFields?: ReadonlySet<RegionDerivedField>;
  onFieldDirty?: (field: RegionDerivedField) => void;
} = $props();

const dateFormats = [
  {
    value: "YYYY-MM-DD",
    label: m.settings_general_date_iso(),
    example: "2026-06-24",
  },
  {
    value: "DD/MM/YYYY",
    label: m.settings_general_date_numeric_dmy(),
    example: "24/06/2026",
  },
  {
    value: "MM/DD/YYYY",
    label: m.settings_general_date_numeric_mdy(),
    example: "06/24/2026",
  },
  {
    value: "DD MMM YYYY",
    label: m.settings_general_date_short_dmy(),
    example: "24 Jun 2026",
  },
  {
    value: "MMM DD, YYYY",
    label: m.settings_general_date_short_mdy(),
    example: "Jun 24, 2026",
  },
  {
    value: "DD MMMM YYYY",
    label: m.settings_general_date_long_dmy(),
    example: "24 June 2026",
  },
  {
    value: "MMMM DD, YYYY",
    label: m.settings_general_date_long_mdy(),
    example: "June 24, 2026",
  },
  {
    value: "EEEE, DD MMMM YYYY",
    label: m.settings_general_date_full_dmy(),
    example: "Wednesday, 24 June 2026",
  },
];

const timeFormats = [
  { value: "locale", label: m.settings_general_time_format_locale() },
  { value: "12-hour", label: m.settings_general_time_format_12_hour() },
  { value: "24-hour", label: m.settings_general_time_format_24_hour() },
] as const;

const country = $derived(
  setupRegions.find((region) => region.code === form.countryCode),
);
const language = $derived.by(() => {
  void localeState.revision;
  return getLocale();
});
const selectedLocaleCode = $derived(
  form.locale.split("-")[0]?.toLowerCase() || "ar",
);
</script>

<section class="w-full py-2 text-start">
  <Card class="rounded-md border-border">
    <CardContent class="space-y-6 p-5 sm:p-6">
      {#if country}
        <div class="flex flex-wrap items-center gap-2 rounded-md border border-border bg-muted/30 px-3.5 py-2.5 text-xs">
          <span class="font-medium text-foreground">
            {regionName(country, language)}
          </span>
          <Badge variant="outline" class="font-mono text-[11px]">{form.baseCurrencyCode}</Badge>
          <Badge variant="outline" class="font-mono text-[11px]">{form.timezone}</Badge>
          <Badge variant="outline" class="font-mono text-[11px]">{form.dateFormat}</Badge>
          {#if form.isHijriEnabled}
            <Badge variant="secondary" class="text-[11px]">
              {m.settings_general_hijri()}
            </Badge>
          {/if}
        </div>
      {/if}

      <!-- 1. Country, City & Language -->
      <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
        <div class="space-y-1.5">
          <Label for="org-country" class="text-xs font-medium text-foreground">
            {m.ui_onboarding_organization_country_region()}
          </Label>
          <SearchableSelect
            id="org-country"
            value={form.countryCode}
            items={setupRegions}
            getItemValue={(region) => region.code}
            getItemLabel={(region) => regionName(region, language)}
            getItemSearchText={(region) =>
              `${region.code} ${region.name} ${region.name_ar} ${region.currency}`
            }
            onchange={(value) =>
              value &&
              applySetupRegion(form, value, language, dirtyFields)
            }
          />
        </div>

        <div class="space-y-1.5">
          <Label for="org-city" class="text-xs font-medium text-foreground">
            {m.ui_onboarding_organization_city_campus()}
          </Label>
          <Input
            id="org-city"
            type="text"
            bind:value={form.city}
            class="h-9 text-xs"
          />
        </div>

        <div class="space-y-1.5">
          <Label for="org-ministry-name" class="text-xs font-medium text-foreground">
            {m.onboarding_org_ministry_name()}
          </Label>
          <Input
            id="org-ministry-name"
            type="text"
            bind:value={form.ministryName}
            oninput={() => onFieldDirty?.("ministryName")}
            class="h-9 text-xs"
          />
        </div>

        <div class="space-y-1.5">
          <Label for="org-region-name" class="text-xs font-medium text-foreground">
            {m.onboarding_org_region_name()}
          </Label>
          <Input
            id="org-region-name"
            type="text"
            bind:value={form.regionName}
            class="h-9 text-xs"
          />
        </div>

        <div class="space-y-1.5">
          <Label for="org-locale" class="text-xs font-medium text-foreground">
            {m.settings_appearance_language()}
            <span class="text-destructive" aria-hidden="true"> *</span>
          </Label>
          <LanguageSelect
            value={selectedLocaleCode}
            size="sm"
            onchange={async (value) => {
              form.locale =
                value === "en" ? "en-US" : value === "ar" ? "ar-SA" : value;
              const lang = value.split("-")[0] || value;
              form.formatLocale = `${lang}-${form.countryCode}`;
              applySetupRegion(form, form.countryCode, value, dirtyFields);
              await changeAppLocale(value as AppLocale);
            }}
          />
          {#if errors.locale}
            <p id="org-locale-error" class="text-xs text-destructive" role="alert">
              {errors.locale}
            </p>
          {/if}
        </div>

        <CurrencySelector
          bind:currentCurrency={form.baseCurrencyCode}
          currencyOptions={setupCurrencies}
          compact
          title={m.ui_onboarding_organization_base_currency()}
          onchange={() => onFieldDirty?.("baseCurrencyCode")}
        />

        <div class="space-y-1.5 sm:col-span-2">
          <TimezoneSettings
            bind:currentTimezone={form.timezone}
            compact={true}
            title={m.ui_onboarding_organization_timezone()}
            required
            onchange={() => onFieldDirty?.("timezone")}
          />
          {#if errors.timezone}
            <p class="text-xs text-destructive" role="alert">{errors.timezone}</p>
          {/if}
        </div>

        <div class="space-y-1.5">
          <Label for="org-date-format" class="text-xs font-medium text-foreground">
            {m.settings_general_date_format()}
          </Label>
          <SearchableSelect
            id="org-date-format"
            bind:value={form.dateFormat}
            items={dateFormats}
            placeholder={m.settings_general_date_format()}
            searchPlaceholder={m.settings_ui_date_format_search_placeholder()}
            getItemValue={(df) => df.value}
            getItemLabel={(df) => df.label}
            getItemSubtitle={(df) => df.example}
            getItemBadge={(df) => df.value}
            onchange={() => onFieldDirty?.("dateFormat")}
            class="w-full"
          />
        </div>

        <div class="space-y-1.5">
          <Label for="org-time-format" class="text-xs font-medium text-foreground">
            {m.settings_general_time_format()}
          </Label>
          <SearchableSelect
            id="org-time-format"
            value={form.timeFormat}
            items={[...timeFormats]}
            placeholder={m.settings_general_time_format()}
            getItemValue={(item) => item.value}
            getItemLabel={(item) => item.label}
            onchange={(value) => {
              if (value === "locale" || value === "12-hour" || value === "24-hour") {
                form.timeFormat = value;
              }
            }}
            class="w-full"
          />
        </div>
      </div>

      <label class="flex cursor-pointer items-center justify-between gap-4 rounded-md border border-border px-3.5 py-3">
        <span class="text-xs font-medium text-foreground">
          {m.settings_general_hijri()}
        </span>
        <Switch
          id="hijri-toggle"
          bind:checked={form.isHijriEnabled}
          onCheckedChange={() => onFieldDirty?.("isHijriEnabled")}
        />
      </label>

      <!-- 2. Contact & Licensing -->
      <div class="grid grid-cols-1 gap-4 border-t border-border pt-5 sm:grid-cols-2">
        <div class="space-y-1.5">
          <Label for="org-phone" class="text-xs font-medium text-foreground">
            {m.setup_bootstrap_organization_phone_optional()}
          </Label>
          <PhoneInput id="org-phone" bind:value={form.phone} preferredCountry={form.countryCode} />
        </div>
        <div class="space-y-1.5">
          <Label for="org-website" class="text-xs font-medium text-foreground">
            {m.setup_bootstrap_website_optional()}
          </Label>
          <Input id="org-website" type="url" bind:value={form.website} autocomplete="url" class="h-9 text-xs" />
        </div>
        <div class="space-y-1.5">
          <Label for="org-tax-id" class="text-xs font-medium text-foreground">
            {m.setup_bootstrap_tax_id_optional()}
          </Label>
          <Input id="org-tax-id" bind:value={form.taxId} class="h-9 text-xs font-mono" />
        </div>
        <div class="space-y-1.5">
          <Label for="org-license-number" class="text-xs font-medium text-foreground">
            {m.setup_bootstrap_license_number_optional()}
          </Label>
          <Input id="org-license-number" bind:value={form.licenseNumber} class="h-9 text-xs font-mono" />
        </div>
      </div>

      <!-- 3. Accent Color -->
      <fieldset class="space-y-3 border-t border-border pt-5">
        <legend class="text-xs font-medium text-foreground">
          {m.ui_onboarding_organization_accent_color_theme()}
        </legend>
        <div class="flex flex-wrap items-center gap-3">
          {#each COLOR_PRESETS as color (color.name)}
            {@const isColorActive = form.primaryColor === color.value}
            <button
              type="button"
              aria-label={color.label()}
              aria-pressed={isColorActive}
              onclick={() => (form.primaryColor = color.value)}
              class="flex size-8 cursor-pointer items-center justify-center rounded-full transition-transform focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary focus-visible:ring-offset-2 {isColorActive
                ? 'scale-110 ring-2 ring-foreground ring-offset-2 ring-offset-background'
                : 'hover:scale-105'}"
              style="background-color: {color.value};"
              title={color.label()}
            >
              {#if isColorActive}
                <Check size={14} class="text-white" strokeWidth={3} />
              {/if}
            </button>
          {/each}
        </div>
      </fieldset>
    </CardContent>
  </Card>
</section>
