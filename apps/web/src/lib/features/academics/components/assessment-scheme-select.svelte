<!--
  @component AssessmentSchemeSelect
  Self-fetching Searchable Assessment Scheme Selector powered by TanStack Query.
-->
<script lang="ts">
import { page } from "$app/state";
import { l } from "$lib/core/i18n";
import { createAssessmentSchemesQuery } from "$lib/features/academics/queries-assessment";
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
  showDefaultOption?: boolean;
  defaultOptionLabel?: string;
  class?: string;
  onchange?: (val: string | null) => void;
}

let {
  value = $bindable<string | null>(null),
  orgId,
  items = undefined,
  placeholder = m.common_cs_assessment_default(),
  searchPlaceholder = m.shared_ui_search_placeholder(),
  disabled = false,
  size = "default",
  id = undefined,
  showDefaultOption = true,
  defaultOptionLabel = m.common_cs_assessment_default(),
  class: className = "",
  onchange = undefined,
}: Props = $props();

const resolvedOrgId = $derived(
  orgId || page.params.orgId || authStore.orgId || "default",
);

const schemesQuery = createAssessmentSchemesQuery(() => resolvedOrgId);
const schemes = $derived(
  items ?? (schemesQuery.data as any[] | undefined) ?? [],
);

function getSchemeLabel(scheme: any): string {
  if (!scheme) return "";
  return l(
    scheme.name_ar || scheme.name,
    scheme.name || String(scheme.id || ""),
  );
}

function getSchemeSubtitle(scheme: any): string | undefined {
  if (scheme?.max_score == null) return undefined;
  return `${scheme.max_score}`;
}
</script>

<SearchableSelect
  bind:value
  items={schemes}
  {placeholder}
  {searchPlaceholder}
  emptyText={m.settings_ui_assessment_schemes_empty()}
  {disabled}
  {size}
  {id}
  showAllOption={showDefaultOption}
  allOptionLabel={defaultOptionLabel}
  class={className}
  getItemValue={(s) => String(s?.id ?? "")}
  getItemLabel={getSchemeLabel}
  getItemSubtitle={getSchemeSubtitle}
  {onchange}
/>
