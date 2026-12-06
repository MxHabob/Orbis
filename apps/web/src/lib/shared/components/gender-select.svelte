<!--
  @component GenderSelect
  Shared Gender (Male / Female) selector powered by SearchableSelect.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import SearchableSelect from "$lib/shared/components/searchable-select.svelte";

interface Props {
  value?: string | null;
  placeholder?: string;
  disabled?: boolean;
  size?: "sm" | "default";
  class?: string;
  id?: string;
  onchange?: (val: string | null) => void;
}

let {
  value = $bindable<string | null>(),
  placeholder = m.common_form_sex(),
  disabled = false,
  size = "default",
  class: className = "",
  id = undefined,
  onchange,
}: Props = $props();

const genderOptions = $derived([
  { id: "male", label: m.common_form_male() },
  { id: "female", label: m.common_form_female() },
]);
</script>

<SearchableSelect
  {id}
  bind:value
  items={genderOptions}
  {placeholder}
  {disabled}
  {size}
  class={className}
  getItemValue={(item) => item.id}
  getItemLabel={(item) => item.label}
  {onchange}
/>
