<!--
  @component NationalitySelect
  Dedicated Nationality & Country selector powered by @orbis/location and SearchableSelect.
  Supports bilingual Arabic/English nationality names, flags, search, and ISO codes.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";

import { isAr } from "$lib/core/i18n";
import { countries } from "@orbis/location/countries-intl";
import { orgContext } from "$lib/stores/org-context.svelte";
import {
  NATIONALITY_MESSAGES,
  resolveNationalityForCountry,
} from "$lib/shared/utils/nationality";
import SearchableSelect from "$lib/shared/components/searchable-select.svelte";

interface Props {
  value?: string;
  placeholder?: string;
  disabled?: boolean;
  required?: boolean;
  preferredCountry?: string;
  autoSelectDefault?: boolean;
  size?: "sm" | "default";
  class?: string;
  id?: string;
  onchange?: (val: string | null) => void;
}

let {
  value = $bindable(),
  placeholder = m.common_select_nationality(),
  disabled = false,
  required = false,
  preferredCountry = "",
  autoSelectDefault = false,
  size = "default",
  class: className = "",
  id = undefined,
  onchange,
}: Props = $props();

// Priority countries displayed at top of list
const PRIORITY_CODES = [
  "YE",
  "SA",
  "EG",
  "AE",
  "JO",
  "SY",
  "LB",
  "PS",
  "KW",
  "QA",
  "BH",
  "OM",
  "IQ",
  "SD",
  "MA",
  "IN",
  "PK",
  "BD",
  "PH",
  "US",
  "GB",
];

interface CountryItem {
  alpha2: string;
  alpha3: string;
  name: string;
  name_ar: string;
  emoji: string;
  demonym: string;
  searchNames: string[];
}

const effectivePreferredCountry = $derived(
  (
    preferredCountry ||
    (typeof orgContext.metadata?.country_code === "string"
      ? orgContext.metadata.country_code
      : "")
  )
    .trim()
    .toUpperCase(),
);

$effect(() => {
  if (autoSelectDefault && !(value ?? "").trim() && effectivePreferredCountry) {
    const resolved = resolveNationalityForCountry(effectivePreferredCountry);
    if (resolved) {
      value = resolved;
      onchange?.(resolved);
    }
  }
});

const countryList = $derived.by<CountryItem[]>(() => {
  const preferred = effectivePreferredCountry;
  const arabicCountryNames = new Intl.DisplayNames(["ar"], {
    type: "region",
  });

  const mapped: CountryItem[] = countries.map((c) => {
    const known = NATIONALITY_MESSAGES[c.alpha2];
    const demonym = known ? known() : c.name;
    const nameAr = arabicCountryNames.of(c.alpha2) || c.name;
    return {
      alpha2: c.alpha2,
      alpha3: c.alpha3,
      name: c.name,
      name_ar: nameAr,
      emoji: c.emoji || "🌐",
      demonym,
      searchNames: [
        c.alpha2,
        c.alpha3,
        c.name,
        nameAr,
        ...(known
          ? [known({}, { locale: "ar" }), known({}, { locale: "en" })]
          : []),
      ],
    };
  });

  return mapped.sort((a, b) => {
    if (a.alpha2 === preferred || b.alpha2 === preferred) {
      return Number(b.alpha2 === preferred) - Number(a.alpha2 === preferred);
    }
    const aPri = PRIORITY_CODES.indexOf(a.alpha2);
    const bPri = PRIORITY_CODES.indexOf(b.alpha2);
    if (aPri !== -1 && bPri !== -1) return aPri - bPri;
    if (aPri !== -1) return -1;
    if (bPri !== -1) return 1;
    return a.demonym.localeCompare(b.demonym);
  });
});

const selectedValue = $derived.by(() => {
  const key = (value ?? "").trim().toLowerCase();
  if (!key) return "";

  const selected = countryList.find((country) =>
    [...country.searchNames, country.demonym].some(
      (name) => name.toLowerCase() === key,
    ),
  );
  return selected?.demonym ?? value;
});

function getCountryValue(c: CountryItem): string {
  return c.demonym;
}

function getCountryLabel(c: CountryItem): string {
  const name =
    isAr() && !NATIONALITY_MESSAGES[c.alpha2] ? c.name_ar : c.demonym;
  return `${c.emoji} ${name}`;
}

function handleChange(val: string | null) {
  const next = val || "";
  value = next;
  onchange?.(next);
}
</script>

<SearchableSelect
  value={selectedValue}
  items={countryList}
  {placeholder}
  searchPlaceholder={m.ui_copy_search_nationality_9c3a6b9d()}
  emptyText={m.ui_copy_no_matching_nationalities_found_65a71c81()}
  {disabled}
  {required}
  {size}
  {id}
  getItemValue={getCountryValue}
  getItemLabel={getCountryLabel}
  getItemSearchText={(country) => country.searchNames.join(" ")}
  onchange={handleChange}
  class={className}
/>
