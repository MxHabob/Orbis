<!--
  @component LanguageSelect
  Shared, real language selector backed by installed/built-in packs in `languagePackStore`.
-->
<script lang="ts">
import type { LanguagePackManifest } from "@orbis/i18n";
import { languagePackStore } from "$lib/core/i18n/packs.svelte";
import * as m from "$lib/paraglide/messages";
import SearchableSelect from "$lib/shared/components/searchable-select.svelte";

let {
  value = $bindable("ar"),
  disabled = false,
  size = "default",
  class: className = "",
  onchange,
}: {
  value?: string;
  disabled?: boolean;
  size?: "sm" | "default";
  class?: string;
  onchange?: (code: string) => void | boolean | Promise<void | boolean>;
} = $props();

const manifests = $derived(languagePackStore.availableManifests);

const resolvedValue = $derived.by(() => {
  const normalized = value.trim().toLowerCase();
  const exact = manifests.find((pack) => pack.code === normalized);
  if (exact) return exact.code;
  const baseLang = normalized.split("-")[0];
  return (
    manifests.find((pack) => pack.code === baseLang)?.code ??
    manifests[0]?.code ??
    "ar"
  );
});

async function handleChange(nextCode: string | null) {
  if (!nextCode) return;
  const matched = manifests.find((pack) => pack.code === nextCode)?.code;
  if (!matched || matched === resolvedValue) return;
  const previous = value;
  value = matched;
  const saved = await onchange?.(matched);
  if (saved === false) {
    value = previous;
  }
}
</script>

<SearchableSelect
  value={resolvedValue}
  items={manifests}
  placeholder={m.settings_appearance_language()}
  searchPlaceholder={m.shared_ui_search_locales_placeholder()}
  emptyText={m.shared_ui_no_matching_locales()}
  {disabled}
  {size}
  class={className}
  getItemValue={(pack: LanguagePackManifest) => pack.code}
  getItemLabel={(pack: LanguagePackManifest) => pack.nativeName}
  getItemSubtitle={(pack: LanguagePackManifest) =>
    pack.name !== pack.nativeName ? pack.name : undefined}
  getItemBadge={(pack: LanguagePackManifest) => pack.code.toUpperCase()}
  getItemSearchText={(pack: LanguagePackManifest) =>
    `${pack.code} ${pack.name} ${pack.nativeName}`}
  onchange={handleChange}
/>
