<script lang="ts">
import * as m from "$lib/paraglide/messages";
import SearchableSelect from "$lib/shared/components/searchable-select.svelte";
import { getStudyModeOptions } from "$lib/features/students/study-mode";

interface Props {
  value?: string | null;
  placeholder?: string;
  disabled?: boolean;
  size?: "sm" | "default";
  class?: string;
  id?: string;
  onchange?: (value: string | null) => void;
}

let {
  value = $bindable<string | null>(),
  placeholder = m.academics_select_study_mode(),
  disabled = false,
  size = "default",
  class: className = "",
  id,
  onchange,
}: Props = $props();

const options = $derived(
  getStudyModeOptions().map((opt) => ({
    id: opt.value,
    label: opt.label,
  })),
);
</script>

<SearchableSelect
  {id}
  bind:value
  items={options}
  {placeholder}
  {disabled}
  {size}
  class={className}
  getItemValue={(item) => item.id}
  getItemLabel={(item) => item.label}
  {onchange}
/>
