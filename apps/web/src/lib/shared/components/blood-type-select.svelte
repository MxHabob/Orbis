<!--
  @component BloodTypeSelect
  Shared Blood Type selector powered by SearchableSelect.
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
  placeholder = m.employees_blood_type(),
  disabled = false,
  size = "default",
  class: className = "",
  id = undefined,
  onchange,
}: Props = $props();

const BLOOD_TYPES = ["A+", "A-", "B+", "B-", "AB+", "AB-", "O+", "O-"].map(
  (type) => ({ id: type, label: type }),
);
</script>

<SearchableSelect
  {id}
  bind:value
  items={BLOOD_TYPES}
  {placeholder}
  {disabled}
  {size}
  class={className}
  getItemValue={(item) => item.id}
  getItemLabel={(item) => item.label}
  {onchange}
/>
