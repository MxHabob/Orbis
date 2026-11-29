<!--
  @component TeacherSelect
  Canonical Searchable Teacher Selector shared across Academics, Schedule Studio, Lessons, and Exams.
  Supports self-fetching via TanStack Query or pre-loaded/filtered `items`, plus optional clear/unassign actions.
-->
<script module lang="ts">
import { l } from "$lib/core/i18n";

/** Format a localized display name for any teacher/employee DTO shape. */
export function getTeacherDisplayName(teacher: any): string {
  if (!teacher) return "";
  const arName =
    teacher.full_name_ar ||
    teacher.name_ar ||
    teacher.nameAr ||
    teacher.full_name;
  const enName =
    teacher.full_name || teacher.name_en || teacher.nameEn || teacher.email;
  const localized = l(arName, enName);
  if (localized) return localized;
  const composite =
    `${teacher.first_name || ""} ${teacher.last_name || ""}`.trim();
  if (composite) return composite;
  return String(
    teacher.full_name ||
      teacher.full_name_ar ||
      teacher.display_name ||
      teacher.email ||
      teacher.employee_number ||
      teacher.id ||
      "",
  );
}

/** Extract compact secondary metadata (employee number, job title, or department). */
export function getTeacherSubtitle(teacher: any): string | undefined {
  if (teacher?.employee_number) return `#${teacher.employee_number}`;
  if (teacher?.job_title) return teacher.job_title;
  if (teacher?.department) return teacher.department;
  return undefined;
}
</script>

<script lang="ts">
import { page } from "$app/state";
import { createAllEmployeesQuery } from "$lib/features/employees/queries";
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
  required?: boolean;
  size?: "sm" | "default";
  id?: string;
  showAllOption?: boolean;
  allOptionLabel?: string;
  allowClear?: boolean;
  clearLabel?: string;
  quickClear?: boolean;
  clearTitle?: string;
  createLabel?: string;
  onCreate?: () => void;
  class?: string;
  contentClass?: string;
  onchange?: (val: string | null) => void;
}

let {
  value = $bindable<string | null>(null),
  orgId,
  items = undefined,
  placeholder = m.common_cs_form_select_teacher(),
  searchPlaceholder = m.shared_ui_search_by_name_or_employee_number(),
  disabled = false,
  required = false,
  size = "default",
  id = undefined,
  showAllOption = false,
  allOptionLabel = m.common_cs_form_all_teachers(),
  allowClear = false,
  clearLabel = undefined,
  quickClear = false,
  clearTitle = undefined,
  createLabel = m.shared_ui_add_teacher(),
  onCreate = undefined,
  class: className = "",
  contentClass = "",
  onchange = undefined,
}: Props = $props();

const resolvedOrgId = $derived(
  orgId || page.params.orgId || authStore.orgId || "default",
);

const teachersQuery = createAllEmployeesQuery(
  () => resolvedOrgId,
  () => ({ employee_type: "teacher", status: "active" }),
  () => items === undefined,
);

const teachers = $derived(items ?? teachersQuery.data?.items ?? []);
</script>

<SearchableSelect
  bind:value
  items={teachers}
  {placeholder}
  {searchPlaceholder}
  emptyText={m.common_cs_form_no_teachers()}
  {disabled}
  {required}
  {size}
  {id}
  {showAllOption}
  {allOptionLabel}
  {allowClear}
  {clearLabel}
  {quickClear}
  {clearTitle}
  {createLabel}
  {onCreate}
  class={className}
  {contentClass}
  getItemValue={(t) => String(t?.id ?? "")}
  getItemLabel={getTeacherDisplayName}
  getItemSubtitle={getTeacherSubtitle}
  {onchange}
/>
