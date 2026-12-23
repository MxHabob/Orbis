<!--
  @component PhoneInput
  Country-aware phone number input powered by SearchableSelect and @orbis/location.
  Automatically formats numbers per country, detects dial codes from existing values,
  and supports full keyboard arrow navigation for country selection.
-->
<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { isAr } from "#lib/core/i18n";
import { orgContext } from "#lib/stores/org-context.svelte";
import SearchableSelect from "#lib/shared/components/searchable-select.svelte";
import {
  formatLocalDigits,
  getMaxDigits,
  getPhoneCountries,
  parsePhoneValue,
  type PhoneCountryItem,
} from "#lib/shared/utils/phone";
import { Input } from "@orbis/ui/input";
import { cn } from "@orbis/ui/utils";

interface Props {
  value?: string | null;
  id?: string;
  placeholder?: string;
  disabled?: boolean;
  required?: boolean;
  preferredCountry?: string;
  size?: "sm" | "default";
  class?: string;
  onchange?: (value: string) => void;
}

let {
  value = $bindable<string | null>(),
  id,
  placeholder,
  disabled = false,
  required = false,
  preferredCountry = "",
  size = "default",
  class: className = "",
  onchange,
}: Props = $props();

const countries = getPhoneCountries();

const defaultCountryCode = $derived(
  (
    preferredCountry ||
    (typeof orgContext.metadata?.country_code === "string"
      ? orgContext.metadata.country_code
      : "") ||
    "YE"
  )
    .trim()
    .toUpperCase(),
);

let selectedAlpha2 = $state<string>("");
let localInput = $state<string>("");
let userSelectedCountry = $state(false);

const activeCountry = $derived(
  countries.find((c) => c.alpha2 === (selectedAlpha2 || defaultCountryCode)) ??
    countries[0],
);

const maxFormattedLength = $derived(
  getMaxDigits(activeCountry.groups) +
    Math.max(0, activeCountry.groups.length - 1),
);

// Sync external value or preferredCountry changes into selected country + formatted local input
$effect(() => {
  const preferred = defaultCountryCode;
  if (!value?.trim() && !userSelectedCountry) {
    selectedAlpha2 = preferred;
  }
  const parsed = parsePhoneValue(value, countries, selectedAlpha2 || preferred);
  if (
    value &&
    (value.trim().startsWith("+") || value.trim().startsWith("00"))
  ) {
    selectedAlpha2 = parsed.country.alpha2;
  } else if (!selectedAlpha2) {
    selectedAlpha2 = parsed.country.alpha2;
  }
  localInput = parsed.formattedLocal;
});

function emitFormatted(
  country: PhoneCountryItem,
  rawDigits: string,
  inputEl?: HTMLInputElement | null,
) {
  const maxDigits = getMaxDigits(country.groups);
  const cleanDigits = rawDigits.replace(/\D/g, "").slice(0, maxDigits);
  const formattedLocal = formatLocalDigits(cleanDigits, country.groups);
  localInput = formattedLocal;
  if (inputEl && inputEl.value !== formattedLocal) {
    inputEl.value = formattedLocal;
  }
  const nextValue = cleanDigits ? `${country.dialCode} ${formattedLocal}` : "";
  value = nextValue;
  onchange?.(nextValue);
}

function handleInput(e: Event) {
  const target = e.currentTarget as HTMLInputElement;
  const raw = target.value;
  // If user pasted a full international number (+...), auto-detect country
  if (raw.trim().startsWith("+") || raw.trim().startsWith("00")) {
    const parsed = parsePhoneValue(raw, countries, activeCountry.alpha2);
    selectedAlpha2 = parsed.country.alpha2;
    emitFormatted(parsed.country, parsed.localDigits, target);
    return;
  }
  emitFormatted(activeCountry, raw, target);
}

function handleCountryChange(alpha2: string | null) {
  if (!alpha2) return;
  const nextCountry = countries.find((c) => c.alpha2 === alpha2);
  if (!nextCountry) return;
  userSelectedCountry = true;
  selectedAlpha2 = nextCountry.alpha2;
  emitFormatted(nextCountry, localInput);
}
</script>

<div class={cn("flex items-center gap-1.5 w-full min-w-0", className)} dir="ltr">
  <SearchableSelect
    value={activeCountry.alpha2}
    items={countries}
    {disabled}
    {size}
    searchPlaceholder={m.common_header_search()}
    emptyText={m.shared_ui_select_no_results()}
    wrapperClass="w-[116px] shrink-0"
    contentClass="w-[270px]"
    class="font-mono text-xs"
    getItemValue={(c) => c.alpha2}
    getItemLabel={(c) => `${c.emoji} ${c.dialCode}`}
    getItemBadge={(c) => c.dialCode}
    getItemSearchText={(c) => `${c.name_ar} ${c.name} ${c.dialCode} ${c.alpha2}`}
    onchange={handleCountryChange}
  >
    {#snippet itemSnippet(c)}
      <div class="flex items-center justify-between gap-2 w-full min-w-0">
        <span class="flex items-center gap-2 truncate text-xs">
          <span class="shrink-0">{c.emoji}</span>
          <span class="truncate">{isAr() ? c.name_ar : c.name}</span>
        </span>
        <span class="font-mono text-[11px] text-muted-foreground shrink-0" dir="ltr">
          {c.dialCode}
        </span>
      </div>
    {/snippet}
  </SearchableSelect>

  <Input
    {id}
    type="tel"
    dir="ltr"
    inputmode="tel"
    autocomplete="tel"
    maxlength={maxFormattedLength}
    {disabled}
    {required}
    value={localInput}
    oninput={handleInput}
    placeholder={placeholder || activeCountry.example}
    class={cn(
      "flex-1 min-w-0 font-mono tabular-nums text-start",
      size === "sm" ? "h-8 text-xs" : "h-9 text-xs",
    )}
  />
</div>
