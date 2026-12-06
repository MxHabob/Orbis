<!--
@component StudentTable
Renders the list of students using OrbisGrid with exact backend contract alignment.
-->
<script lang="ts">
import { Button } from "@orbis/ui/button";
import type { Snippet } from "svelte";
import * as m from "$lib/paraglide/messages";
import type { StudentDetailDto, EnrollmentDto, ClassDto } from "$lib/api";
import { getLocale } from "$lib/paraglide/runtime";
import { OrbisGrid } from "@orbis/svelte-grid";
import { FilterTrigger } from "@orbis/ui/filter-builder";
import { createStudentTableState } from "./student-table.svelte.ts";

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

const state = createStudentTableState({
  getOrgId: () => orgId,
  getStudents: () => students,
  getEnrollments: () => enrollments,
  getClasses: () => classes,
  getEnableSelection: () => enableSelection,
  getSelectedIds: () => selectedIds,
  setSelectedIds: (ids) => (selectedIds = ids),
  getSearch: () => search,
  setSearch: (value) => (search = value),
  getHasDirectoryFilters: () => hasDirectoryFilters,
  onSelectionChange: (ids) => onSelectionChange?.(ids),
  onSearchChange: (value) => onsearchchange?.(value),
  onClearDirectoryFilters: () => onClearDirectoryFilters?.(),
});
</script>

<div class="flex h-full w-full flex-col gap-3">
  <div class="min-h-0 flex-1">
    <OrbisGrid
      columns={state.columns}
      {loading}
      source={state.gridSource}
      selectedRowIds={enableSelection ? selectedIds : undefined}
      height="100%"
      rtl={getLocale() === "ar"}
      clientQuery
      serverQuery
      showFilterButton={false}
      bind:search
      searchPlaceholder={m.students_search_placeholder()}
      onquerychange={(query) => onsearchchange?.(query.search ?? "")}
      filter={state.activeFilter}
      onaction={state.handleGridAction}
      {hasMore}
      {onloadmore}
      emptyTitle={state.hasFilters ? m.academics_schedule_no_search_results() : m.common_table_no_students()}
      emptyDescription={state.hasFilters ? m.academics_schedule_no_search_results_desc() : m.common_table_no_students_hint()}
      readonly
    >
      {#snippet emptyActions()}
        {#if state.hasFilters}
          <Button variant="outline" size="sm" onclick={state.clearFilters}>{m.common_filter_clear()}</Button>
        {/if}
      {/snippet}
      {#snippet toolbarFilters()}
        <FilterTrigger
          bind:filter={state.activeFilter}
          fields={state.studentFilterFields}
          translations={state.studentFilterTranslations}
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
