<!--
  @component StudentSelect
  Reusable Searchable Student Selector supporting pre-loaded `items` or self-fetching via TanStack Query.
-->
<script lang="ts">
import { page } from "$app/state";
import { l } from "$lib/core/i18n";
import { createStudentsQuery } from "$lib/features/students/queries";
import * as m from "$lib/paraglide/messages";
import SearchableSelect from "$lib/shared/components/searchable-select.svelte";
import { authStore } from "$lib/stores";

interface Props {
  value?: string | null;
  orgId?: string;
  items?: any[];
  placeholder?: string;
  searchPlaceholder?: string;
  disabled?: boolean;
  size?: "sm" | "default";
  id?: string;
  showAllOption?: boolean;
  allOptionLabel?: string;
  allowClear?: boolean;
  class?: string;
  contentClass?: string;
  onchange?: (val: string | null) => void;
}

let {
  value = $bindable<string | null>(null),
  orgId,
  items = undefined,
  placeholder = m.finance_ui_student_select_placeholder(),
  searchPlaceholder = m.shared_ui_search(),
  disabled = false,
  size = "default",
  id = undefined,
  showAllOption = false,
  allOptionLabel = m.operations_ui_all_students_general_report(),
  allowClear = false,
  class: className = "",
  contentClass = "",
  onchange = undefined,
}: Props = $props();

const resolvedOrgId = $derived(
  orgId || page.params.orgId || authStore.orgId || "",
);
const query = createStudentsQuery(
  () => (items === undefined ? resolvedOrgId : ""),
  () => ({ page_size: 200 }),
);
const students = $derived(
  items !== undefined ? items : (query.data?.items ?? []),
);

function getStudentId(s: any): string {
  return String(s?.student?.id ?? s?.id ?? "");
}

function getStudentLabel(s: any): string {
  const person = s?.person ?? s;
  return (
    l(person?.full_name_ar, person?.full_name || person?.display_name) ||
    s?.student?.student_number ||
    s?.student_number ||
    getStudentId(s)
  );
}
</script>

<SearchableSelect
  bind:value
  items={students}
  {placeholder}
  {searchPlaceholder}
  {disabled}
  {size}
  {id}
  {showAllOption}
  {allOptionLabel}
  {allowClear}
  class={className}
  {contentClass}
  getItemValue={getStudentId}
  getItemLabel={getStudentLabel}
  {onchange}
/>
