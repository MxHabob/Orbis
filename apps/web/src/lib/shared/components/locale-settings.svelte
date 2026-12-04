<!--
  @component LocaleSettings
  Reusable language selection row backed by `LanguageSelect` and `SettingsRow`.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import LanguageSelect from "$lib/shared/components/language-select.svelte";
import SettingsRow from "$lib/shared/components/settings-row.svelte";

let {
  title = m.settings_general_locale(),
  description = m.settings_general_locale_desc(),
  currentLocale = $bindable("ar"),
  selectionMode: _selectionMode = "language",
  disabled = false,
  last = false,
  onchange,
}: {
  title?: string;
  description?: string;
  currentLocale?: string;
  selectionMode?: "language" | "regional";
  disabled?: boolean;
  last?: boolean;
  onchange?: (locale: string) => void | boolean | Promise<void | boolean>;
} = $props();
</script>

<SettingsRow {title} {description} {last}>
  {#snippet children()}
    <LanguageSelect
      bind:value={currentLocale}
      {disabled}
      {onchange}
    />
  {/snippet}
</SettingsRow>
