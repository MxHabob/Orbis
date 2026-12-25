<!--
  @component SectionSubjectSelect
  Self-fetching Searchable Section-Subject Selector powered by TanStack Query & Academic Service.
-->
<script lang="ts">
import { page } from "$app/state";
import type { SectionSubjectDto } from "#lib/api";
import { l } from "#lib/core/i18n";
import {
  createAllSectionSubjectsQuery,
  createClassesQuery,
  createSubjectsQuery,
} from "#lib/features/academics/queries";
import * as m from "#lib/paraglide/messages";
import SearchableSelect from "#lib/shared/components/searchable-select.svelte";
import { authStore } from "#lib/stores";

interface Props {
  value?: string | null;
  orgId?: string;
  items?: SectionSubjectDto[];
  placeholder?: string;
  searchPlaceholder?: string;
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
  orgId,
  items = undefined,
  placeholder = m.common_form_select_class(),
  searchPlaceholder = m.shared_ui_search_classes_or_levels_placeholder(),
  disabled = false,
  size = "default",
  id = undefined,
  showAllOption = false,
  allOptionLabel = m.common_filter_all_classes(),
  allowClear = false,
  class: className = "",
  onchange = undefined,
}: Props = $props();

const resolvedOrgId = $derived(
  orgId || page.params.orgId || authStore.orgId || "default",
);

const sectionSubjectsQuery = createAllSectionSubjectsQuery(() => resolvedOrgId);
const classesQuery = createClassesQuery(() => resolvedOrgId);
const subjectsQuery = createSubjectsQuery(() => resolvedOrgId);

const sectionById = $derived(
  new Map((classesQuery.data ?? []).map((c) => [c.id, c])),
);
const subjectById = $derived(
  new Map((subjectsQuery.data ?? []).map((s) => [s.id, s])),
);

const activeItems = $derived(
  (items ?? sectionSubjectsQuery.data ?? []).filter((ss) => ss.is_active),
);

function getSectionSubjectLabel(ss: SectionSubjectDto): string {
  const sec = sectionById.get(ss.section_id);
  const subj = subjectById.get(ss.subject_id);
  const secLabel = sec ? l(sec.name_ar, sec.name) : ss.section_id.slice(0, 8);
  const subjLabel = subj
    ? l(subj.name_ar, subj.name)
    : ss.subject_id.slice(0, 8);
  return `${secLabel} — ${subjLabel}`;
}
</script>

<SearchableSelect
  bind:value
  items={activeItems}
  {placeholder}
  {searchPlaceholder}
  emptyText={m.common_classes_empty_title()}
  {disabled}
  {size}
  {id}
  {showAllOption}
  {allOptionLabel}
  {allowClear}
  class={className}
  getItemValue={(ss) => ss.id}
  getItemLabel={getSectionSubjectLabel}
  {onchange}
/>
