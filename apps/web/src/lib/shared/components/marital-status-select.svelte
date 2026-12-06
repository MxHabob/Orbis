<!--
  @component MaritalStatusSelect
  Shared Marital Status selector powered by SearchableSelect.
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
  placeholder = m.employees_marital_status(),
  disabled = false,
  size = "default",
  class: className = "",
  id = undefined,
  onchange,
}: Props = $props();

const maritalOptions = $derived([
  { id: "single", label: m.employees_marital_status_single() },
  { id: "married", label: m.employees_marital_status_married() },
  { id: "divorced", label: m.employees_marital_status_divorced() },
  { id: "widowed", label: m.employees_marital_status_widowed() },
  { id: "separated", label: m.employees_marital_status_separated() },
]);
</script>

<SearchableSelect
  {id}
  bind:value
  items={maritalOptions}
  {placeholder}
  {disabled}
  {size}
  class={className}
  getItemValue={(item) => item.id}
  getItemLabel={(item) => item.label}
  {onchange}
/>
