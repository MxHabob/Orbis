<!--
@component StudentTable
Renders the list of students using OrbisGrid with exact backend contract alignment.
-->
<script lang="ts">
import { Button } from "@orbis/ui/button";
import type { Snippet } from "svelte";
import * as m from "$lib/paraglide/messages";
import type { StudentDetailDto, EnrollmentDto, ClassDto } from "$lib/api";
import { formatDate, l } from "$lib/core/i18n";
import { formatStudyMode, getStudyModeOptions } from "./study-mode";
import {
  OrbisGrid,
  selectionColumn,
  type OrbisColumnDef,
  type GridActionEvent,
} from "@orbis/svelte-grid";
import { goto } from "$app/navigation";
import { tabsStore } from "$lib/stores";
import { localizeHref, getLocale } from "$lib/paraglide/runtime";
import {
  defaultFilterTranslations,
  FilterTrigger,
  type FieldDefinition,
  type FilterTranslations,
  type UniversalFilter,
} from "@orbis/ui/filter-builder";
import { resolveEntityDocumentUrl } from "$lib/features/documents/queries";

let {
  students = [],
  enrollments = [],
  classes = [],
  enableSelection = true,
  selectedIds = $bindable(new Set()),
  search = $bindable(""),
  onSelectionChange,
  onsearchchange,
  hasMore = false,
  onloadmore,
  extraToolbarActions,
  hasDirectoryFilters = false,
  onClearDirectoryFilters,
  loading = false,
  orgId,
}: {
  students: StudentDetailDto[];
  enrollments?: EnrollmentDto[];
  classes?: ClassDto[];
  enableSelection?: boolean;
  selectedIds?: Set<string>;
  search?: string;
  onSelectionChange?: (ids: Set<string>) => void;
  onsearchchange?: (search: string) => void;
  hasMore?: boolean;
  onloadmore?: () => void | Promise<unknown>;
  extraToolbarActions?: Snippet;
  hasDirectoryFilters?: boolean;
  onClearDirectoryFilters?: () => void;
  loading?: boolean;
  orgId: string;
} = $props();

// Map student ID to active/pending enrollment class and status
const studentClassMap = $derived.by(() => {
  const map: Record<string, string> = {};
  const classLookup = new Map(
    classes.map((c) => [c.id, l(c.name_ar, c.name) || c.name]),
  );
  for (const e of enrollments) {
    if (
      e.section_id &&
      (e.status === "active" || e.status === "pending_approval")
    ) {
      const clsName = classLookup.get(e.section_id) || e.section_id;
      map[e.student_id] = clsName;
    }
  }
  return map;
});

const studentEnrollmentStatusMap = $derived.by(() => {
  const map = new Map<string, string>();
  for (const e of enrollments) {
    if (e.status === "active" || e.status === "pending_approval") {
      // Prefer active if multiple exist
      if (map.get(e.student_id) !== "active") {
        map.set(e.student_id, e.status);
      }
    }
  }
  return map;
});

const studentStudyModeMap = $derived.by(() => {
  const map = new Map<string, string>();
  for (const e of enrollments) {
    if (!e.study_mode) continue;
    if (e.status === "active") {
      map.set(e.student_id, e.study_mode);
    } else if (!map.has(e.student_id)) {
      map.set(e.student_id, e.study_mode);
    }
  }
  return map;
});

// ── Column Definitions ─────────────────────────────────────────────
const baseColumns: OrbisColumnDef[] = [
  {
    id: "full_name",
    prop: "full_name",
    header: m.common_word_student(),
    name: m.common_word_student(),
    width: 240,
    size: 240,
    type: "avatar",
    readonly: true,
    pin: "left",
  },
  {
    id: "student_number",
    prop: "student_number",
    header: m.common_table_student_number(),
    name: m.common_table_student_number(),
    width: 140,
    size: 140,
    readonly: true,
    cellClass: "font-mono font-medium text-foreground",
  },
  {
    id: "national_id",
    prop: "national_id",
    header: m.ui_copy_national_id_passport_f63e7620(),
    name: "National ID",
    width: 140,
    size: 140,
    readonly: true,
    cellClass: "font-mono text-muted-foreground",
  },
  {
    id: "class_name",
    prop: "class_name",
    header: m.common_table_class(),
    name: m.common_table_class(),
    width: 150,
    size: 150,
    readonly: true,
  },
  {
    id: "enrollment_status",
    prop: "enrollment_status",
    header: m.students_enrollment_column(),
    name: m.students_enrollment_column(),
    width: 145,
    size: 145,
    type: "badge",
    align: "center",
    readonly: true,
  },
  {
    id: "study_mode",
    prop: "study_mode",
    header: m.bulk_entry_localized_study_mode(),
    name: m.bulk_entry_localized_study_mode(),
    width: 130,
    size: 130,
    type: "badge",
    align: "center",
    readonly: true,
  },
  {
    id: "status",
    prop: "status",
    header: m.common_word_status(),
    name: m.common_word_status(),
    width: 120,
    size: 120,
    type: "badge",
    align: "center",
    readonly: true,
  },
  {
    id: "standing",
    prop: "standing",
    header: m.ui_copy_academic_standing_04c8e5f1(),
    name: "Standing",
    width: 140,
    size: 140,
    type: "badge",
    align: "center",
    readonly: true,
  },
  {
    id: "gender_display",
    prop: "gender_display",
    header: m.common_form_sex(),
    name: m.common_form_sex(),
    width: 100,
    size: 100,
    readonly: true,
    align: "center",
  },
  {
    id: "admitted_at_display",
    prop: "admitted_at_display",
    header: m.common_table_enrolled_at(),
    name: m.common_table_enrolled_at(),
    width: 140,
    size: 140,
    readonly: true,
    cellClass: "text-xs font-mono text-muted-foreground",
  },
  {
    id: "created_at_display",
    prop: "created_at_display",
    header: m.ui_copy_created_at_01f6ea5f(),
    name: "Created At",
    width: 140,
    size: 140,
    readonly: true,
    cellClass: "text-xs font-mono text-muted-foreground",
  },
  {
    id: "updated_at_display",
    prop: "updated_at_display",
    header: m.ui_copy_updated_at_ba0d0a9f(),
    name: "Updated At",
    width: 140,
    size: 140,
    readonly: true,
    cellClass: "text-xs font-mono text-muted-foreground",
  },
];

const columns = $derived.by<OrbisColumnDef[]>(() => {
  const cols = [...baseColumns];
  if (enableSelection) {
    cols.unshift(selectionColumn());
  }
  return cols;
});

let activeFilter = $state<UniversalFilter>({
  logic: "AND",
  conditions: [],
  groups: [],
});
const hasFilters = $derived(
  hasDirectoryFilters ||
    !!search.trim() ||
    activeFilter.conditions.length > 0 ||
    (activeFilter.groups?.length ?? 0) > 0,
);

function clearFilters() {
  activeFilter = { logic: "AND", conditions: [], groups: [] };
  search = "";
  onsearchchange?.("");
  onClearDirectoryFilters?.();
}

const studentFilterFields = $derived<FieldDefinition[]>([
  { id: "full_name", label: m.common_word_fullname(), type: "string" },
  {
    id: "student_number",
    label: m.common_table_student_number(),
    type: "string",
  },
  {
    id: "national_id",
    label: m.ui_copy_national_id_passport_f63e7620(),
    type: "string",
  },
  { id: "class_name", label: m.common_table_class(), type: "string" },
  {
    id: "enrollment_status",
    label: m.students_enrollment_column(),
    type: "select",
    options: [
      {
        label: m.students_enrollment_active(),
        value: m.students_enrollment_active(),
      },
      {
        label: m.students_enrollment_pending_approval(),
        value: m.students_enrollment_pending_approval(),
      },
      {
        label: m.common_status_not_enrolled(),
        value: m.common_status_not_enrolled(),
      },
    ],
  },
  {
    id: "study_mode",
    label: m.bulk_entry_localized_study_mode(),
    type: "select",
    options: getStudyModeOptions().map((opt) => ({
      label: opt.label,
      value: opt.label,
    })),
  },
  {
    id: "gender_display",
    label: m.common_form_sex(),
    type: "select",
    options: [
      { label: m.common_form_male(), value: m.common_form_male() },
      { label: m.common_form_female(), value: m.common_form_female() },
    ],
  },
  {
    id: "status",
    label: m.common_word_status(),
    type: "select",
    options: [
      { label: m.common_phase_active(), value: "active" },
      { label: m.operations_ui_inactive(), value: "inactive" },
      { label: m.students_status_on_leave(), value: "on_leave" },
      { label: m.students_status_suspended(), value: "suspended" },
      { label: m.common_status_withdrawn(), value: "withdrawn" },
      {
        label: m.students_status_transferred_out(),
        value: "transferred_out",
      },
      {
        label: m.ui_copy_graduated_dc58b020(),
        value: "graduated",
      },
      { label: m.students_status_expelled(), value: "expelled" },
    ],
  },
  {
    id: "admitted_at",
    label: m.common_table_enrolled_at(),
    type: "date",
  },
]);
const studentFilterTranslations = $derived<FilterTranslations>({
  ...defaultFilterTranslations,
  filter: m.common_filter(),
  advancedFilter: m.common_filter_advanced(),
  matchAll: m.common_filter_match_all(),
  matchAny: m.common_filter_match_any(),
  rule: m.common_filter_rule(),
  group: m.common_filter_group(),
  removeGroup: m.common_filter_remove_group(),
  noRules: m.common_filter_no_rules(),
  addRule: m.common_filter_add_rule(),
  addSubGroup: m.common_filter_add_sub_group(),
  removeCondition: m.common_filter_remove_condition(),
  clearAll: m.common_filter_clear(),
  applyFilter: m.common_filter_apply(),
  selectField: m.common_filter_select_field(),
  selectValue: m.common_filter_select_value(),
  valuePlaceholder: m.common_filter_value_placeholder(),
  notApplicable: m.common_filter_not_applicable(),
  operatorEqual: m.common_filter_operator_equal(),
  operatorNotEqual: m.common_filter_operator_not_equal(),
  operatorGreaterThan: m.common_filter_operator_greater_than(),
  operatorGreaterThanOrEqual: m.common_filter_operator_greater_than_or_equal(),
  operatorLessThan: m.common_filter_operator_less_than(),
  operatorLessThanOrEqual: m.common_filter_operator_less_than_or_equal(),
  operatorContains: m.common_filter_operator_contains(),
  operatorNotContains: m.common_filter_operator_not_contains(),
  operatorIn: m.common_filter_operator_in(),
  operatorNotIn: m.common_filter_operator_not_in(),
  operatorStartsWith: m.common_filter_operator_starts_with(),
  operatorEndsWith: m.common_filter_operator_ends_with(),
  operatorBetween: m.common_filter_operator_between(),
  operatorIs: m.common_filter_operator_is(),
  operatorIsEmpty: m.common_filter_operator_is_empty(),
  operatorIsNotEmpty: m.common_filter_operator_is_not_empty(),
  trueValue: m.common_filter_true(),
  falseValue: m.common_filter_false(),
});
let resolvedAvatarUrls = $state<Record<string, string>>({});

$effect(() => {
  const avatars = (students || [])
    .map((detail) => ({
      id: String(detail.student.id),
      source: detail.person.avatar_url ?? detail.student.avatar_url,
    }))
    .filter((avatar): avatar is { id: string; source: string } =>
      Boolean(avatar.source),
    );
  let isCurrent = true;

  void Promise.all(
    avatars.map(async ({ id, source }) => {
      try {
        const url = await resolveEntityDocumentUrl(source, "student", id);
        return [id, url] as const;
      } catch (error) {
        console.error(`Failed to resolve avatar for student ${id}:`, error);
        return [id, ""] as const;
      }
    }),
  ).then((entries) => {
    if (isCurrent) resolvedAvatarUrls = Object.fromEntries(entries);
  });

  return () => {
    isCurrent = false;
  };
});

function formatStanding(standing: string): string {
  switch (standing) {
    case "good_standing":
      return m.ui_copy_good_standing_97d50066();
    case "honor_list":
      return m.ui_copy_honor_list_2fbe9f9c();
    case "warning_1":
      return m.ui_copy_warning_1_d56eb3db();
    case "warning_2":
      return m.ui_copy_warning_2_7d80f6e1();
    case "warning_3":
      return m.ui_copy_warning_3_9d03bb80();
    case "probation":
      return m.ui_copy_probation_fe016d19();
    case "dismissed":
      return m.ui_copy_dismissed_99b10f56();
    default:
      return standing || "—";
  }
}

let gridSource = $derived(
  (students || []).map((detail, i) => {
    const s = detail.student;
    const p = detail.person;
    const studentName =
      l(p.full_name_ar, p.full_name) || p.first_name || m.common_word_student();
    const className = studentClassMap[s.id] || m.common_status_not_enrolled();
    const rawEnrollmentStatus = studentEnrollmentStatusMap.get(s.id);
    const enrollmentStatus =
      rawEnrollmentStatus === "pending_approval"
        ? m.students_enrollment_pending_approval()
        : rawEnrollmentStatus === "active"
          ? m.students_enrollment_active()
          : m.common_status_not_enrolled();

    const rawGender = String(p.gender || "").toLowerCase();
    const genderDisplay =
      rawGender === "male" || rawGender === "ذكر"
        ? m.common_form_male()
        : rawGender === "female" || rawGender === "أنثى"
          ? m.common_form_female()
          : "—";

    return {
      id: s.id,
      __idx: i + 1,
      full_name: studentName,
      student_number: s.student_number || "—",
      national_id: p.national_id || p.passport_number || "—",
      class_name: className,
      enrollment_status: enrollmentStatus,
      study_mode: formatStudyMode(
        studentStudyModeMap.get(s.id) ?? detail.enrollment?.study_mode,
      ),
      status: s.status || "active",
      standing: formatStanding(s.standing),
      gender_display: genderDisplay,
      admitted_at: s.admitted_at ?? null,
      admitted_at_display: s.admitted_at ? formatDate(s.admitted_at) : "—",
      created_at_display: s.created_at
        ? formatDate(s.created_at, "datetime")
        : "—",
      updated_at_display: s.updated_at
        ? formatDate(s.updated_at, "datetime")
        : "—",
      avatar_url: resolvedAvatarUrls[String(s.id)] || undefined,
    };
  }),
);

function handleGridAction(event: GridActionEvent) {
  if (event.actionId === "toggle-select" || event.actionId === "select") {
    const id = String(event.row?.id || "");
    if (!id) return;
    const newSet = new Set(selectedIds);
    if (
      event.selected === false ||
      (event.selected === undefined && newSet.has(id))
    ) {
      newSet.delete(id);
    } else {
      newSet.add(id);
    }
    selectedIds = newSet;
    onSelectionChange?.(newSet);
  } else if (event.actionId === "select-all") {
    const newSet = new Set(selectedIds);
    for (const id of event.selectedIds ?? []) {
      if (event.selected) {
        newSet.add(id);
      } else {
        newSet.delete(id);
      }
    }
    selectedIds = newSet;
    onSelectionChange?.(newSet);
  } else if (event.actionId === "dblclick") {
    if (event.row?.id) {
      tabsStore.markNextNavigationAsNewTab();
      goto(localizeHref(`/${orgId}/students/${event.row.id}`));
    }
  }
}
</script>

<div class="h-full w-full flex flex-col gap-3">
  <div class="flex-1 min-h-0">
    <OrbisGrid
      {columns}
      {loading}
      source={gridSource}
      selectedRowIds={enableSelection ? selectedIds : undefined}
      height="100%"
      rtl={getLocale() === "ar"}
      clientQuery
      serverQuery
      showFilterButton={false}
      bind:search
      searchPlaceholder={m.students_search_placeholder()}
      onquerychange={(query) => onsearchchange?.(query.search ?? "")}
      filter={activeFilter}
      onaction={handleGridAction}
      {hasMore}
      {onloadmore}
      emptyTitle={hasFilters ? m.academics_schedule_no_search_results() : m.common_table_no_students()}
      emptyDescription={hasFilters ? m.academics_schedule_no_search_results_desc() : m.common_table_no_students_hint()}
      readonly
    >
      {#snippet emptyActions()}
        {#if hasFilters}
          <Button variant="outline" size="sm" onclick={clearFilters}>{m.common_filter_clear()}</Button>
        {/if}
      {/snippet}
      {#snippet toolbarFilters()}
        <FilterTrigger
          bind:filter={activeFilter}
          fields={studentFilterFields}
          translations={studentFilterTranslations}
        />
      {/snippet}
      {#snippet toolbarActions()}
        {#if extraToolbarActions}
          {@render extraToolbarActions()}
        {/if}
      {/snippet}
    </OrbisGrid>
  </div>
</div>
