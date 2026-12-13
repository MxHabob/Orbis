<script lang="ts">
import type { Snippet } from "svelte";
import { Refresh } from "@orbis/icons";
import {
  FilterBuilder,
  FilterDialogFrame,
  type FieldDefinition,
  type FilterTranslations,
  type UniversalFilter,
} from "@orbis/ui/filter-builder";
import type { BulkResult } from "../types";

interface Props {
  rtl: boolean;
  search: string;
  searchPlaceholder?: string;
  showSearch: boolean;
  showFilterButton: boolean;
  showAddRow: boolean;
  showRefresh: boolean;
  readonly: boolean;
  fixedRows: boolean;
  loading: boolean;
  filterPanelOpen: boolean;
  filterDraft: UniversalFilter;
  filterFields: FieldDefinition[];
  filterTranslations: FilterTranslations;
  filterCount: number;
  pasteBanner: BulkResult | null;
  toolbarFilters?: Snippet;
  toolbarActions?: Snippet;
  onSearchInput: (event: Event) => void;
  onClearSearch: () => void;
  onOpenFilter: () => void;
  onClearFilter: () => void;
  onApplyFilter: () => void;
  onAddRow: () => void;
  onRefresh: () => void;
  onDismissPaste: () => void;
}

let {
  rtl,
  search,
  searchPlaceholder,
  showSearch,
  showFilterButton,
  showAddRow,
  showRefresh,
  readonly,
  fixedRows,
  loading,
  filterPanelOpen = $bindable(false),
  filterDraft = $bindable({ logic: "AND", conditions: [], groups: [] }),
  filterFields,
  filterTranslations,
  filterCount,
  pasteBanner,
  toolbarFilters,
  toolbarActions,
  onSearchInput,
  onClearSearch,
  onOpenFilter,
  onClearFilter,
  onApplyFilter,
  onAddRow,
  onRefresh,
  onDismissPaste,
}: Props = $props();

const hasQueryControls = $derived(
  showSearch || showFilterButton || Boolean(toolbarFilters),
);
const hasActionControls = $derived(
  Boolean(toolbarActions) ||
    showRefresh ||
    (!readonly && !fixedRows && showAddRow),
);
</script>

<div
  class="orbis-toolbar"
  role="toolbar"
  aria-label={rtl ? "أدوات الجدول" : "Grid tools"}
>
  {#if hasQueryControls}
    <div class="orbis-toolbar-controls">
      {#if showSearch}
        <label class="orbis-search">
          <svg viewBox="0 0 20 20" fill="none" aria-hidden="true">
            <circle cx="8.75" cy="8.75" r="5.75" stroke="currentColor" stroke-width="1.5" />
            <path d="m13 13 4 4" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
          </svg>
          <input
            type="text"
            value={search}
            placeholder={searchPlaceholder ?? (rtl ? "بحث في السجلات…" : "Search records…")}
            aria-label={rtl ? "بحث في جميع الأعمدة" : "Search all columns"}
            oninput={onSearchInput}
            onkeydown={(event) => {
              if (event.key === "Enter") event.preventDefault();
              event.stopPropagation();
            }}
          />
          {#if search}
            <button
              type="button"
              class="orbis-toolbar-clear"
              aria-label={rtl ? "مسح البحث" : "Clear search"}
              onclick={onClearSearch}
            >
              ×
            </button>
          {/if}
        </label>
      {/if}

      {#if showFilterButton}
        <FilterDialogFrame
          bind:open={filterPanelOpen}
          title={filterTranslations.advancedFilter}
          triggerLabel={filterTranslations.filter}
          count={filterCount}
          clearLabel={filterTranslations.clearAll}
          applyLabel={filterTranslations.applyFilter}
          disabled={filterFields.length === 0 && filterCount === 0}
          onOpen={onOpenFilter}
          onClear={onClearFilter}
          onApply={onApplyFilter}
        >
          <FilterBuilder
            bind:filter={filterDraft}
            fields={filterFields}
            translations={filterTranslations}
          />
        </FilterDialogFrame>
      {/if}

      {#if toolbarFilters}
        {@render toolbarFilters()}
      {/if}
    </div>
  {/if}

  {#if hasActionControls}
    <div
      class="orbis-toolbar-actions"
      class:has-query-controls={hasQueryControls}
    >
      {#if showRefresh}
        <button
          type="button"
          class="orbis-toolbar-button"
          aria-label={rtl ? "تحديث" : "Refresh"}
          title={rtl ? "تحديث" : "Refresh"}
          disabled={loading}
          onclick={onRefresh}
        >
          <Refresh size={14} aria-hidden="true" />
        </button>
      {/if}
      {#if toolbarActions}
        {@render toolbarActions()}
      {/if}
      {#if !readonly && !fixedRows && showAddRow}
        <button
          type="button"
          class="orbis-toolbar-button orbis-add-row"
          disabled={loading}
          onclick={onAddRow}
        >
          <span aria-hidden="true">+</span>
          {rtl ? "إضافة صف" : "Add row"}
        </button>
      {/if}
    </div>
  {/if}
</div>

{#if pasteBanner}
  <div class="orbis-paste-banner" role="status">
    <span class="ok">{pasteBanner.acceptedCount} accepted</span>
    {#if pasteBanner.rejectedCount}
      <span class="rej">{pasteBanner.rejectedCount} rejected</span>
    {/if}
    <button type="button" class="banner-dismiss" onclick={onDismissPaste}>
      Dismiss
    </button>
  </div>
{/if}
