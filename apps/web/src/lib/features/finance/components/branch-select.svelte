<!--
  @component BranchSelect
  Reusable Searchable Branch (OrgUnit) Selector for Finance & Operations.
-->
<script lang="ts">
import { onMount } from "svelte";
import { api, type OrgUnitDto } from "$lib/api";
import { l } from "$lib/core/i18n";
import * as m from "$lib/paraglide/messages";
import SearchableSelect from "$lib/shared/components/searchable-select.svelte";

interface Props {
  value?: string | null;
  items?: OrgUnitDto[];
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
  placeholder = m.finance_ui_je_default_branch_placeholder(),
  disabled = false,
  size = "sm",
  id = undefined,
  showAllOption = false,
  allOptionLabel = m.finance_ui_oc_all_branches(),
  allowClear = false,
  class: className = "",
  onchange = undefined,
}: Props = $props();

let fetchedBranches = $state<OrgUnitDto[]>([]);
onMount(async () => {
  if (items === undefined) {
    try {
      const units = await api.listOrgUnits();
      fetchedBranches = units.filter(
        (u) => u.is_active && u.unit_type === "branch",
      );
    } catch {
      fetchedBranches = [];
    }
  }
});

const branches = $derived(items !== undefined ? items : fetchedBranches);
</script>

<SearchableSelect
  bind:value
  items={branches}
  {placeholder}
  {disabled}
  {size}
  {id}
  {showAllOption}
  {allOptionLabel}
  {allowClear}
  class={className}
  getItemValue={(b) => b.id ?? ""}
  getItemLabel={(b) => l(b.name_ar, b.name) ?? ""}
  {onchange}
/>
