<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { getLocale } from "$lib/paraglide/runtime";
import { Button } from "@orbis/ui/button";
import { HoldButton } from "@orbis/ui/hold-button";
import { toast } from "@orbis/ui";
import { Refresh } from "@orbis/icons";
import {
  OrbisGrid,
  indexColumn,
  selectionColumn,
  type GridActionEvent,
  type OrbisColumnDef,
  type SelectionSnapshot,
} from "@orbis/svelte-grid";
import SearchableMultiFilter, {
  type SearchableMultiFilterGroup,
} from "$lib/shared/components/searchable-multi-filter.svelte";
import SettingsBottomBar from "$lib/shared/components/settings-bottom-bar.svelte";
import {
  useTrashDocuments,
  useRestoreDocument,
  usePurgeDocument,
} from "$lib/features/documents/queries";
import {
  createTrashStudentsQuery,
  createRestoreStudentMutation,
} from "$lib/features/students/queries";
import {
  createTrashEmployeesQuery,
  createRestoreEmployeeMutation,
} from "$lib/features/employees/queries";
import {
  createTrashSectionsQuery,
  createRestoreSectionMutation,
} from "$lib/features/academics/queries";

type TrashEntityType = "document" | "student" | "employee" | "section";

interface UnifiedTrashRow {
  [key: string]: unknown;
  id: string;
  entityId: string;
  entityType: TrashEntityType;
  entityTypeLabel: string;
  title: string;
  reference: string;
  deletedAt: string | null;
}

const PAGE_CHUNK = 50;

let { orgId }: { orgId: string } = $props();

let searchQuery = $state("");
let selectedFilters = $state<string[]>([]);
let selectedIds = $state<Set<string>>(new Set());
let visibleLimit = $state(PAGE_CHUNK);
let isBulkActing = $state(false);

const isArabic = $derived(getLocale() === "ar");

const docsQuery = useTrashDocuments();
const studentsQuery = createTrashStudentsQuery();
const employeesQuery = createTrashEmployeesQuery();
const sectionsQuery = createTrashSectionsQuery(() => orgId);

const restoreDocMutation = useRestoreDocument();
const purgeDocMutation = usePurgeDocument();
const restoreStudentMutation = createRestoreStudentMutation();
const restoreEmployeeMutation = createRestoreEmployeeMutation();
const restoreSectionMutation = createRestoreSectionMutation(() => orgId);

const allRows = $derived.by((): UnifiedTrashRow[] => {
  const rows: UnifiedTrashRow[] = [];

  for (const doc of docsQuery.data ?? []) {
    rows.push({
      id: `document:${doc.id}`,
      entityId: doc.id,
      entityType: "document",
      entityTypeLabel: m.settings_trash_tab_documents(),
      title: doc.name,
      reference: doc.category || doc.extension || "",
      deletedAt: doc.deleted_at ?? doc.updated_at ?? null,
    });
  }

  for (const s of studentsQuery.data ?? []) {
    const title = isArabic
      ? s.name_ar || s.full_name || `${s.first_name} ${s.last_name}`
      : s.full_name || `${s.first_name} ${s.last_name}`;
    rows.push({
      id: `student:${s.id}`,
      entityId: s.id,
      entityType: "student",
      entityTypeLabel: m.settings_trash_tab_students(),
      title,
      reference: s.student_number,
      deletedAt: s.updated_at ?? null,
    });
  }

  for (const e of employeesQuery.data ?? []) {
    const title = isArabic
      ? e.full_name_ar || e.full_name || `${e.first_name} ${e.last_name}`
      : e.full_name || `${e.first_name} ${e.last_name}`;
    rows.push({
      id: `employee:${e.id}`,
      entityId: e.id,
      entityType: "employee",
      entityTypeLabel: m.settings_trash_tab_employees(),
      title,
      reference: e.employee_number,
      deletedAt: e.updated_at ?? null,
    });
  }

  for (const sec of sectionsQuery.data ?? []) {
    const title = isArabic ? sec.name_ar || sec.name : sec.name;
    rows.push({
      id: `section:${sec.id}`,
      entityId: sec.id,
      entityType: "section",
      entityTypeLabel: m.settings_trash_tab_sections(),
      title,
      reference: [sec.code, sec.level].filter(Boolean).join(" · "),
      deletedAt: sec.updated_at ?? null,
    });
  }

  return rows.sort((a, b) => {
    const da = a.deletedAt ? Date.parse(a.deletedAt) : 0;
    const db = b.deletedAt ? Date.parse(b.deletedAt) : 0;
    return db - da;
  });
});

const selectedTypes = $derived(
  selectedFilters
    .filter((v) => v.startsWith("type:"))
    .map((v) => v.slice("type:".length) as TrashEntityType),
);

const filterGroups = $derived<SearchableMultiFilterGroup[]>([
  {
    id: "entity-type",
    label: m.operations_ui_category(),
    options: [
      { value: "type:document", label: m.settings_trash_tab_documents() },
      { value: "type:student", label: m.settings_trash_tab_students() },
      { value: "type:employee", label: m.settings_trash_tab_employees() },
      { value: "type:section", label: m.settings_trash_tab_sections() },
    ],
  },
]);

const filteredRows = $derived.by(() => {
  const q = searchQuery.trim().toLowerCase();
  return allRows.filter((row) => {
    if (selectedTypes.length > 0 && !selectedTypes.includes(row.entityType)) {
      return false;
    }
    if (q) {
      return (
        row.title.toLowerCase().includes(q) ||
        row.reference.toLowerCase().includes(q) ||
        row.entityTypeLabel.toLowerCase().includes(q)
      );
    }
    return true;
  });
});

const pagedGridSource = $derived(
  filteredRows.slice(0, visibleLimit).map((row, idx) => ({
    ...row,
    __idx: idx + 1,
    __selected: selectedIds.has(row.id),
  })),
);

const hasMore = $derived(visibleLimit < filteredRows.length);

const selectedRows = $derived(allRows.filter((row) => selectedIds.has(row.id)));
const selectedDocRows = $derived(
  selectedRows.filter((row) => row.entityType === "document"),
);

const isLoading = $derived(
  docsQuery.isLoading ||
    studentsQuery.isLoading ||
    employeesQuery.isLoading ||
    sectionsQuery.isLoading,
);

const isFetching = $derived(
  docsQuery.isFetching ||
    studentsQuery.isFetching ||
    employeesQuery.isFetching ||
    sectionsQuery.isFetching,
);

const columns: OrbisColumnDef[] = $derived([
  indexColumn("#"),
  selectionColumn(),
  {
    pin: "colPinStart",
    id: "title",
    header: m.operations_ui_file(),
    width: 280,
    minWidth: 180,
    flex: 2,
    readonly: true,
    cellClass: "font-medium text-foreground",
  },
  {
    id: "entityTypeLabel",
    header: m.operations_ui_category(),
    width: 140,
    readonly: true,
    cellClass: "text-muted-foreground",
  },
  {
    id: "reference",
    header: "#",
    width: 180,
    readonly: true,
    cellClass: "font-mono text-xs text-muted-foreground",
  },
  {
    id: "deletedAt",
    header: m.operations_ui_deleted_date(),
    width: 160,
    type: "date",
    readonly: true,
    cellClass: "text-muted-foreground",
  },
  {
    id: "actions",
    header: m.operations_ui_actions(),
    width: 110,
    flex: 0,
    type: "action",
    meta: {
      items: [
        {
          id: "restore",
          icon: "Refresh",
          label: m.settings_trash_restore_action(),
        },
      ],
    },
  },
]);

function refreshAll() {
  void docsQuery.refetch();
  void studentsQuery.refetch();
  void employeesQuery.refetch();
  void sectionsQuery.refetch();
}

function loadMore() {
  if (hasMore) {
    visibleLimit += PAGE_CHUNK;
  }
}

function handleSelection(snapshot: SelectionSnapshot) {
  if (snapshot.mode === "allMatching") {
    selectedIds = new Set(filteredRows.map((r) => r.id));
  } else {
    selectedIds = new Set(snapshot.ids);
  }
}

async function restoreRow(row: UnifiedTrashRow) {
  if (row.entityType === "document") {
    await restoreDocMutation.mutateAsync(row.entityId);
  } else if (row.entityType === "student") {
    await restoreStudentMutation.mutateAsync(row.entityId);
  } else if (row.entityType === "employee") {
    await restoreEmployeeMutation.mutateAsync(row.entityId);
  } else if (row.entityType === "section") {
    await restoreSectionMutation.mutateAsync(row.entityId);
  }
}

async function handleGridAction(event: GridActionEvent) {
  if (event.actionId === "toggle-select" || event.actionId === "select") {
    const id = String(event.row?.id || "");
    if (!id) return;
    const next = new Set(selectedIds);
    if (
      event.selected === false ||
      (event.selected === undefined && next.has(id))
    ) {
      next.delete(id);
    } else {
      next.add(id);
    }
    selectedIds = next;
    return;
  }

  if (event.actionId === "select-all") {
    const next = new Set(selectedIds);
    for (const id of event.selectedIds ?? []) {
      if (event.selected) next.add(id);
      else next.delete(id);
    }
    selectedIds = next;
    return;
  }

  if (event.actionId !== "restore") return;
  const row = allRows.find((r) => r.id === String(event.row.id));
  if (!row) return;

  try {
    await restoreRow(row);
    const next = new Set(selectedIds);
    next.delete(row.id);
    selectedIds = next;
    toast.success(m.settings_trash_restore_success());
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.settings_trash_restore_error(),
    );
  }
}

async function handleBulkRestore() {
  if (selectedRows.length === 0) return;
  isBulkActing = true;
  try {
    await Promise.all(selectedRows.map((row) => restoreRow(row)));
    selectedIds = new Set();
    toast.success(m.settings_trash_restore_success());
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.settings_trash_restore_error(),
    );
  } finally {
    isBulkActing = false;
  }
}

async function handleBulkPurgeDocs() {
  if (selectedDocRows.length === 0) return;
  isBulkActing = true;
  try {
    await Promise.all(
      selectedDocRows.map((row) => purgeDocMutation.mutateAsync(row.entityId)),
    );
    const next = new Set(selectedIds);
    for (const row of selectedDocRows) next.delete(row.id);
    selectedIds = next;
    toast.success(
      m.operations_ui_trash_delete_many_success({
        count: selectedDocRows.length,
      }),
    );
  } catch (err) {
    toast.error(
      err instanceof Error
        ? err.message
        : m.operations_ui_trash_delete_many_error(),
    );
  } finally {
    isBulkActing = false;
  }
}
</script>

<div class="flex h-full flex-col overflow-hidden bg-background p-4">
  <div class="min-h-0 flex-1 overflow-hidden">
    <OrbisGrid
      columns={columns}
      source={pagedGridSource}
      loading={isLoading}
      emptyTitle={m.settings_trash_empty_title()}
      emptyDescription={m.settings_trash_empty_desc()}
      rtl={isArabic}
      readonly
      toolbar={true}
      showSearch={true}
      bind:search={searchQuery}
      searchPlaceholder={m.operations_ui_trash_search_placeholder()}
      selectedRowIds={selectedIds}
      hasMore={hasMore}
      onloadmore={loadMore}
      onselection={handleSelection}
      onaction={handleGridAction}
    >
      {#snippet toolbarFilters()}
        <SearchableMultiFilter
          groups={filterGroups}
          bind:selectedValues={selectedFilters}
          placeholder={m.settings_ui_archive_filters()}
          searchPlaceholder={m.settings_ui_archive_filter_search()}
          emptyText={m.settings_ui_archive_no_matching_filters()}
        />
      {/snippet}
      {#snippet toolbarActions()}
        <Button
          variant="outline"
          size="sm"
          class="h-8 gap-1.5 text-xs"
          disabled={isFetching}
          onclick={refreshAll}
        >
          <Refresh class="h-3.5 w-3.5 {isFetching ? 'animate-spin' : ''}" />
          {m.operations_ui_refresh()}
        </Button>
      {/snippet}
    </OrbisGrid>
  </div>
</div>

<SettingsBottomBar
  visible={selectedIds.size > 0}
  isDirty={selectedIds.size > 0}
  isSaving={isBulkActing}
  message={m.settings_ui_archive_selected_items({ count: selectedIds.size })}
  statusVariant="primary"
>
  {#snippet actions()}
    <Button
      type="button"
      variant="ghost"
      size="xs"
      class="h-7 px-2.5 text-xs font-medium text-muted-foreground hover:text-foreground"
      disabled={isBulkActing}
      onclick={() => (selectedIds = new Set())}
    >
      {m.settings_ui_archive_clear_selection()}
    </Button>
    <Button
      type="button"
      variant="default"
      size="xs"
      class="h-7 px-2.5 text-xs font-medium"
      disabled={isBulkActing}
      onclick={handleBulkRestore}
    >
      {m.settings_trash_restore_action()}
    </Button>
    {#if selectedDocRows.length > 0}
      <HoldButton
        variant="destructive"
        size="xs"
        class="h-7 px-2.5 text-xs font-medium"
        duration={1200}
        disabled={isBulkActing}
        onComplete={handleBulkPurgeDocs}
      >
        {m.common_hold_to_confirm({
          label: m.operations_ui_trash_permanently_delete(),
        })}
      </HoldButton>
    {/if}
  {/snippet}
</SettingsBottomBar>
