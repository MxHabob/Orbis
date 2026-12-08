<!--
  @component CostCenterSelect
  Reusable Searchable Cost Center Selector for Finance vouchers and filters.
-->
<script lang="ts">
import { onMount } from "svelte";
import { api, type CostCenterDto } from "$lib/api";
import { l } from "$lib/core/i18n";
import * as m from "$lib/paraglide/messages";
import SearchableSelect from "$lib/shared/components/searchable-select.svelte";

interface Props {
  value?: string | null;
  items?: CostCenterDto[];
  placeholder?: string;
  disabled?: boolean;
  size?: "sm" | "default";
  id?: string;
  showAllOption?: boolean;
  allOptionLabel?: string;
  allowClear?: boolean;
  class?: string;
  onchange?: (val: string | null) => void;
}

let {
  value = $bindable<string | null>(null),
  items = undefined,
  placeholder = m.finance_ui_je_cost_center_optional(),
  disabled = false,
  size = "sm",
  id = undefined,
  showAllOption = false,
  allOptionLabel = m.finance_ui_oc_all_cost_centers(),
  allowClear = false,
  class: className = "",
  onchange = undefined,
}: Props = $props();

let fetchedCenters = $state<CostCenterDto[]>([]);
onMount(async () => {
  if (items === undefined) {
    try {
      const list = await api.listCostCenters();
      fetchedCenters = list.filter((c) => c.is_active);
    } catch {
      fetchedCenters = [];
    }
  }
});

const centers = $derived(items !== undefined ? items : fetchedCenters);
</script>

<SearchableSelect
  bind:value
  items={centers}
  {placeholder}
  {disabled}
  {size}
  {id}
  {showAllOption}
  {allOptionLabel}
  {allowClear}
  class={className}
  getItemValue={(cc) => cc.id}
  getItemLabel={(cc) => `${cc.code} · ${l(cc.name_ar, cc.name) ?? ""}`}
  {onchange}
/>
