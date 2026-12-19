<!--
  @component EmployeeDirectory
  Main workspace for Employee Affairs directory.
-->
<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { goto } from "$app/navigation";
import { getLocale, localizeHref } from "#lib/paraglide/runtime";
import { Button } from "@orbis/ui/button";
import { Card } from "@orbis/ui/card";
import { ArrowUpTray, DocumentChartBar, Plus, Printer } from "@orbis/icons";
import PersonDetailsSheet from "#lib/shared/components/person-details-sheet.svelte";
import SettingsBottomBar from "#lib/shared/components/settings-bottom-bar.svelte";
import { formatNumber } from "#lib/core/i18n";
import { extractErrorMessage } from "#lib/api";
import { OrbisGrid, type DataQuery } from "@orbis/svelte-grid";
import EmployeeSheet from "./components/employee-sheet.svelte";
import { createEmployeeDirectoryState } from "./employee-directory.svelte.ts";

interface Props {
  orgId: string;
}

let { orgId }: Props = $props();

const state = createEmployeeDirectoryState(() => orgId);
</script>

<div class="@container flex h-full min-w-0 flex-col gap-4 overflow-hidden p-3 lg:p-6">
  <div class="grid shrink-0 grid-cols-2 gap-3 @2xl:grid-cols-4">
    <Card class="flex items-center justify-between p-3.5 shadow-2xs">
      <div class="flex min-w-0 flex-col text-start">
        <span class="text-xs font-medium text-muted-foreground">{m.employees_total_count()}</span>
        <span class="mt-0.5 font-mono text-lg font-bold text-foreground">{formatNumber(state.stats.total)}</span>
      </div>
    </Card>

    <Card class="flex items-center justify-between p-3.5 shadow-2xs">
      <div class="flex min-w-0 flex-col text-start">
        <span class="text-xs font-medium text-muted-foreground">{m.employees_active_count()}</span>
        <span class="mt-0.5 font-mono text-lg font-bold text-emerald-600 dark:text-emerald-400">{formatNumber(state.stats.active)}</span>
      </div>
    </Card>

    <Card class="flex items-center justify-between p-3.5 shadow-2xs">
      <div class="flex min-w-0 flex-col text-start">
        <span class="text-xs font-medium text-muted-foreground">{m.employees_on_leave_count()}</span>
        <span class="mt-0.5 font-mono text-lg font-bold text-amber-600 dark:text-amber-400">{formatNumber(state.stats.on_leave)}</span>
      </div>
    </Card>

    <Card class="flex items-center justify-between p-3.5 shadow-2xs">
      <div class="flex min-w-0 flex-col text-start">
        <span class="text-xs font-medium text-muted-foreground">{m.employees_suspended_count()}</span>
        <span class="mt-0.5 font-mono text-lg font-bold text-rose-600 dark:text-rose-400">{formatNumber(state.stats.inactive_total)}</span>
      </div>
    </Card>
  </div>

  <div class="flex min-h-0 flex-1 flex-col">
    {#if state.error}
      <div class="flex h-full w-full flex-col items-center justify-center gap-3 p-6 text-center">
        <p class="text-xs font-semibold text-destructive">{extractErrorMessage(state.error)}</p>
        <Button variant="outline" size="sm" class="text-xs" onclick={state.refetch}>
          {m.common_retry()}
        </Button>
      </div>
    {:else}
      <OrbisGrid
        columns={state.columns}
        source={state.gridSource}
        selectedRowIds={state.selectedIds}
        loading={state.isLoading}
        height="100%"
        rtl={getLocale() === "ar"}
        clientQuery
        serverQuery
        search={state.searchQuery}
        searchPlaceholder={m.employees_search_placeholder()}
        onquerychange={(query: DataQuery) => state.updateSearch(query.search ?? "")}
        readonly
        onaction={state.handleGridAction}
        hasMore={state.hasNextPage}
        onloadmore={state.loadMoreEmployees}
        emptyTitle={state.hasActiveFilters ? m.academics_schedule_no_search_results() : m.ui_copy_no_employees_found_967f15bd()}
        emptyDescription={state.hasActiveFilters ? m.ui_copy_try_adjusting_your_search_or_filters_2c9b3cb2() : ""}
      >
        {#snippet emptyActions()}
          {#if state.hasActiveFilters}
            <Button variant="outline" size="sm" onclick={state.clearFilters}>{m.common_filter_clear()}</Button>
          {:else}
            <Button variant="lime" size="sm" onclick={() => state.openEmployeeSheet(null, "create")}>
              <Plus size={14} class="me-1.5" />
              {m.employees_new_title()}
            </Button>
          {/if}
        {/snippet}
        {#snippet toolbarActions()}
          <Button
            variant="outline"
            size="sm"
            class="h-8 px-3 text-xs"
            onclick={() => goto(localizeHref(`/${orgId}/settings/bulk-input/employees`))}
          >
            <ArrowUpTray size={14} class="me-1.5" />
            {m.common_bulk_hub_title()}
          </Button>

          <Button
            variant="outline"
            size="sm"
            class="h-8 px-3 text-xs"
            onclick={state.openDocumentPrint}
          >
            <Printer size={14} class="me-1.5" />
            {m.common_print_templates()}
          </Button>

          <Button variant="outline" size="sm" class="h-8 px-3 text-xs" onclick={state.handleExport}>
            <DocumentChartBar size={14} class="me-1.5" />
            {m.common_export()}
          </Button>

          <Button
            variant="lime"
            size="sm"
            class="h-8 px-3 text-xs font-semibold"
            onclick={() => state.openEmployeeSheet(null, "create")}
          >
            <Plus size={14} class="me-1.5" />
            {m.employees_new_title()}
          </Button>
        {/snippet}
      </OrbisGrid>
    {/if}
  </div>

  <SettingsBottomBar
    visible={state.selectedIds.size > 0}
    isDirty={state.selectedIds.size > 0}
    isSaving={state.isBulkProcessing}
    showReset={false}
    statusVariant="primary"
    message={`${formatNumber(state.selectedIds.size)} ${m.export_entity_employees()}`}
  >
    {#snippet actions()}
      <Button
        type="button"
        variant="ghost"
        size="sm"
        class="h-7 px-2 text-xs font-medium text-muted-foreground hover:text-foreground"
        onclick={state.clearSelection}
      >
        {m.common_action_cancel()}
      </Button>

      <Button
        type="button"
        variant="outline"
        size="sm"
        class="h-7 px-2.5 text-xs font-medium"
        disabled={state.isBulkProcessing}
        onclick={() => void state.bulkUpdateStatus("active")}
      >
        {m.employees_status_active()}
      </Button>

      <Button
        type="button"
        variant="outline"
        size="sm"
        class="h-7 px-2.5 text-xs font-medium"
        disabled={state.isBulkProcessing}
        onclick={() => void state.bulkUpdateStatus("on_leave")}
      >
        {m.employees_status_on_leave()}
      </Button>

      <Button
        type="button"
        variant="outline"
        size="sm"
        class="h-7 px-2.5 text-xs font-medium"
        disabled={state.isBulkProcessing}
        onclick={() => void state.bulkUpdateStatus("suspended")}
      >
        {m.employees_status_suspended()}
      </Button>

      <Button
        type="button"
        variant="outline"
        size="sm"
        class="h-7 px-2.5 text-xs font-medium"
        disabled={state.isBulkProcessing}
        onclick={() => void state.handleExport()}
      >
        {m.common_export()}
      </Button>

      <Button
        type="button"
        variant="destructive"
        size="sm"
        class="h-7 px-2.5 text-xs font-medium"
        disabled={state.isBulkProcessing}
        onclick={() => void state.bulkDeleteEmployees()}
      >
        {m.common_action_delete()}
      </Button>

      <Button
        type="button"
        variant="default"
        size="sm"
        class="h-7 px-2.5 text-xs font-semibold"
        onclick={state.openDocumentPrint}
      >
        <Printer size={13} class="me-1" />
        {m.common_print_templates()}
      </Button>
    {/snippet}
  </SettingsBottomBar>
</div>

<EmployeeSheet
  bind:open={state.sheetOpen}
  {orgId}
  bind:mode={state.sheetMode}
  employee={state.selectedEmployee}
  onSuccess={state.refetch}
/>

<PersonDetailsSheet
  bind:open={state.personSheetOpen}
  personId={state.selectedPersonId}
  onSuccess={state.refetch}
/>
