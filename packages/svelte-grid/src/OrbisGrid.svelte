<script lang="ts">
import { setContext, untrack, type Snippet } from "svelte";
import {
  arabicFilterTranslations,
  defaultFilterTranslations,
  type FieldDefinition,
  type FilterTranslations,
  type UniversalFilter,
} from "@orbis/ui/filter-builder";
import "./orbis-grid.css";
import { DEFAULT_PAGE_SIZE } from "./data-source";
import {
  applyPaste,
  autoscrollDelta,
  clampIndex,
  clearRangeDetailed,
  coerceValue,
  colFromOffset,
  contextMenuItems,
  countFrozenColumns,
  defaultAlign,
  detectEntryAxis,
  duplicateRows,
  emptySelection,
  extendRange,
  extractMatrix,
  fillDown,
  fillRight,
  formatCell,
  interpretKey,
  isRowSelected,
  normalizeRange,
  parseClipboard,
  queryClient,
  resolveCellStep,
  resolveRowOverscan,
  rowFromOffset,
  scrollForColumn,
  selectedCount,
  steppedVisibleWindow,
  toggleId,
  toTsv,
  visibleOffsetWindow,
  type ContextMenuItem,
  type EditMode,
  type EntryAxis,
} from "./engine";
import {
  countFilterConditions,
  isUtilityColumn,
  toBuilderFilter,
} from "./engine/cell-display";
import { headerLayout } from "./engine/headers";
import GridCellContent, {
  type EditingState,
} from "./components/GridCellContent.svelte";
import GridContextMenu from "./components/GridContextMenu.svelte";
import GridEmptyState from "./components/GridEmptyState.svelte";
import GridHeader, { type HeaderPane } from "./components/GridHeader.svelte";
import GridSkeleton from "./components/GridSkeleton.svelte";
import GridToolbar from "./components/GridToolbar.svelte";
import type {
  ActiveCellEvent,
  BulkResult,
  CellEditEvent,
  CellRange,
  DataQuery,
  GridActionEvent,
  GridFilter,
  GridRow,
  GridRowsChangeEvent,
  OrbisColumnDef,
  SelectionSnapshot,
  SortSpec,
} from "./types";
import {
  columnHeader,
  columnId,
  columnWidth,
  getCellValue,
  isColumnPinnedLeft,
  isColumnSortable,
  isEditableColumn,
} from "./types";

interface Props {
  columns: OrbisColumnDef[];
  source: GridRow[];
  loading?: boolean;
  emptyTitle?: string;
  emptyDescription?: string;
  emptyActions?: Snippet;
  height?: string;
  rtl?: boolean;
  readonly?: boolean;
  rowIdKey?: string;
  selectedRowIds?: ReadonlySet<string>;
  rowSize?: number;
  headerRowSize?: number;
  fixedRows?: boolean;
  range?: boolean;
  clipboard?: boolean;
  autoSize?: boolean;
  autoFit?: boolean;
  clientQuery?: boolean;
  serverQuery?: boolean;
  headerSort?: boolean;
  showSearch?: boolean;
  showFilterButton?: boolean;
  showAddRow?: boolean;
  toolbarFilters?: Snippet;
  filterTranslations?: FilterTranslations;
  uniformColumns?: boolean;
  search?: string;
  searchPlaceholder?: string;
  filter?: GridFilter | null;
  toolbar?: boolean;
  toolbarActions?: Snippet;
  onquerychange?: (query: DataQuery) => void;
  onfilterchange?: (filter: GridFilter | null) => void;
  oncelledit?: (event: CellEditEvent) => void;
  onbeforeedit?: (event: CellEditEvent) => boolean | void;
  onaction?: (event: GridActionEvent) => void;
  onrowschange?: (event: GridRowsChangeEvent) => void;
  onpasteResult?: (result: BulkResult) => void;
  onselection?: (sel: SelectionSnapshot) => void;
  onactivecellchange?: (event: ActiveCellEvent) => void;
  cellStyle?: (row: GridRow, col: OrbisColumnDef) => string;
  createEmptyRow?: () => GridRow;
  hasMore?: boolean;
  onloadmore?: () => void | Promise<unknown>;
}

let {
  columns,
  source = $bindable([]),
  loading = false,
  emptyTitle = "No data",
  emptyDescription = "",
  emptyActions,
  height = "100%",
  rtl = false,
  readonly = false,
  rowIdKey = "id",
  selectedRowIds,
  rowSize = 40,
  headerRowSize = 40,
  fixedRows = false,
  range = true,
  clipboard = true,
  autoSize = false,
  autoFit = true,
  clientQuery = false,
  serverQuery = false,
  headerSort = false,
  showSearch = true,
  showFilterButton = true,
  showAddRow = false,
  toolbarFilters,
  filterTranslations,
  uniformColumns = false,
  search = $bindable(""),
  searchPlaceholder,
  filter = $bindable(null),
  toolbar = true,
  toolbarActions,
  onquerychange,
  onfilterchange,
  oncelledit,
  onbeforeedit,
  onaction,
  onrowschange,
  onpasteResult,
  onselection,
  onactivecellchange,
  cellStyle,
  createEmptyRow,
  hasMore = false,
  onloadmore,
}: Props = $props();

let pinOverrides = $state<Record<string, boolean>>({});
let hiddenOverrides = $state<Record<string, boolean>>({});
let refreshVersion = $state(0);

const visibleCols = $derived.by(() => {
  void refreshVersion;
  const pinned: OrbisColumnDef[] = [];
  const scrolling: OrbisColumnDef[] = [];
  for (const column of columns) {
    const id = columnId(column);
    if (hiddenOverrides[id] ?? column.hidden) continue;
    const requested =
      pinOverrides[id] ??
      (isColumnPinnedLeft(column) || (id === "__selected" && !column.pin));
    const effective =
      requested === isColumnPinnedLeft(column)
        ? column
        : { ...column, pin: requested ? ("colPinStart" as const) : undefined };
    (requested ? pinned : scrolling).push(effective);
  }
  return [...pinned, ...scrolling];
});

let root: HTMLDivElement | null = $state(null);
let bodyEl: HTMLDivElement | null = $state(null);
let sentinelEl: HTMLDivElement | null = $state(null);
let scrollTop = $state(0);
let virtualScrollTop = $state(0);
let scrollLeft = $state(0);
let isScrolledX = $state(false);
let measureRafId: number | null = null;
let mountLoadRafId: number | null = null;
let scrollLeftRafId: number | null = null;
let scrollTopRafId: number | null = null;
let viewportH = $state(400);
let viewportW = $state(800);
let sorts = $state<SortSpec[]>([]);
let selection = $state<SelectionSnapshot>(emptySelection());
let editing = $state<EditingState | null>(null);
let tabAnchorCol: number | null = null;
let lastEditCell: { row: number; col: number } | null = null;
let entryAxis: EntryAxis | null = null;
let filterPanelOpen = $state(false);
let filterDraft = $state<UniversalFilter>({
  logic: "AND",
  conditions: [],
  groups: [],
});
let menu = $state<{
  x: number;
  y: number;
  items: ContextMenuItem[];
  row: number;
  col: number;
} | null>(null);
type MarkColor = "yellow" | "green" | "blue" | "rose";
let markedCells = $state<Map<string, MarkColor>>(new Map());
let markedRows = $state<Map<string, MarkColor>>(new Map());
let markedCols = $state<Map<string, MarkColor>>(new Map());
let pasteBanner = $state<BulkResult | null>(null);
let columnWidths = $state<Record<string, number>>({});
let resizing = $state<{
  id: string;
  startX: number;
  startW: number;
  minW: number;
  maxW: number;
  pointerId: number;
  handle: HTMLElement | null;
} | null>(null);
let origin = $state<{ row: number; col: number } | null>(null);
let dragging = $state(false);
let skipBlur = $state(false);
let isLoadingMore = $state(false);
let loadMoreError = $state<unknown>(null);
let serverQueryTimer: ReturnType<typeof setTimeout> | null = null;
let lastServerQueryKey = "";

setContext("orbis-grid-onaction", (event: GridActionEvent) => {
  onaction?.(event);
});

const usesServerQuery = $derived(serverQuery || Boolean(onquerychange));
const effectiveSorts = $derived(headerSort ? sorts : []);
const shouldRunClientQuery = $derived(
  clientQuery ||
    (!usesServerQuery &&
      (Boolean(search) || Boolean(filter) || effectiveSorts.length > 0)),
);

const safeSource = $derived.by(() => {
  void refreshVersion;
  return Array.isArray(source) ? source : [];
});

const filterableCols = $derived(
  visibleCols.filter(
    (col) =>
      col.filterable !== false &&
      !columnId(col).startsWith("__") &&
      col.type !== "action",
  ),
);

const filterFields = $derived<FieldDefinition[]>(
  filterableCols.map((col) => ({
    id: columnId(col),
    label: columnHeader(col),
    type:
      col.options?.length ||
      ["enum", "status", "relation"].includes(col.type ?? "")
        ? "select"
        : ["number", "integer", "decimal", "currency", "percentage"].includes(
              col.type ?? "",
            )
          ? "number"
          : ["date", "datetime"].includes(col.type ?? "")
            ? "date"
            : col.type === "boolean"
              ? "boolean"
              : "string",
    options: col.options?.map((option) => ({
      label: option.label,
      value:
        typeof option.value === "boolean" ? String(option.value) : option.value,
    })),
  })),
);

const activeFilterTranslations = $derived(
  filterTranslations ??
    (rtl ? arabicFilterTranslations : defaultFilterTranslations),
);
const filterCount = $derived(countFilterConditions(filter));

const displayRows = $derived(
  shouldRunClientQuery
    ? queryClient(safeSource, visibleCols, {
        filter,
        search: usesServerQuery ? undefined : search,
        sorts: usesServerQuery && !clientQuery ? [] : effectiveSorts,
      })
    : safeSource,
);

const DEFAULT_DATA_COLUMN_WIDTH = 144;

const autoSizeWidths = $derived.by<Record<string, number>>(() => {
  if (!autoSize || displayRows.length === 0) return {};
  const widths: Record<string, number> = {};
  let sharedDataWidth = DEFAULT_DATA_COLUMN_WIDTH;

  for (const col of visibleCols) {
    let max = columnHeader(col).length * 8 + 24;
    for (let index = 0; index < Math.min(displayRows.length, 80); index++) {
      max = Math.max(max, formatCell(displayRows[index]!, col).length * 7 + 24);
    }
    widths[columnId(col)] = Math.min(420, Math.max(64, max));
    if (!isUtilityColumn(col)) {
      sharedDataWidth = Math.max(sharedDataWidth, widths[columnId(col)]!);
    }
  }

  if (uniformColumns) {
    for (const col of visibleCols) {
      if (!isUtilityColumn(col)) {
        widths[columnId(col)] = sharedDataWidth;
      }
    }
  }
  return widths;
});

const computedWidthMap = $derived.by<Record<string, number>>(() => {
  const map: Record<string, number> = {};
  if (!visibleCols.length) return map;

  let totalBase = 0;
  let totalFlex = 0;

  const colDetails = visibleCols.map((col) => {
    const id = columnId(col);
    const userW = columnWidths[id];
    const isUtility = isUtilityColumn(col);
    const isDedicatedFixed = isUtility || col.flex === 0 || col.flexgrow === 0;

    const baseW =
      userW ??
      autoSizeWidths[id] ??
      (uniformColumns && !isUtility
        ? DEFAULT_DATA_COLUMN_WIDTH
        : (col.width ??
          col.size ??
          (isDedicatedFixed
            ? id === "__idx" || id === "__rowIndex"
              ? 48
              : id === "__selected"
                ? 40
                : 90
            : col.type === "avatar"
              ? 220
              : col.type === "badge" || col.type === "status"
                ? 110
                : 140)));

    const minW =
      uniformColumns && !isUtility
        ? 60
        : (col.minWidth ??
          (id === "__idx" || id === "__rowIndex"
            ? 48
            : id === "__selected"
              ? 40
              : col.type === "action" || id === "actions"
                ? 80
                : 60));

    const maxW =
      uniformColumns && !isUtility ? Infinity : (col.maxWidth ?? Infinity);
    const hasManualResize = userW !== undefined;
    const flex = hasManualResize
      ? 0
      : uniformColumns && !isUtility
        ? 1
        : (col.flex ??
          col.flexgrow ??
          (isDedicatedFixed ? 0 : col.type === "avatar" ? 2 : 1));

    const finalBaseW = Math.max(minW, baseW);
    totalBase += finalBaseW;
    totalFlex += flex;

    return {
      id,
      baseW: finalBaseW,
      minW,
      maxW,
      flex,
    };
  });

  const availableW = viewportW;
  const shouldAutoFit = autoFit || autoSize;
  const extraW =
    shouldAutoFit && availableW > totalBase ? availableW - totalBase : 0;

  if (extraW > 0 && totalFlex > 0) {
    let allocatedExtra = 0;
    for (const item of colDetails) {
      if (item.flex > 0) {
        const share = Math.floor((extraW * item.flex) / totalFlex);
        const targetW = Math.min(
          item.maxW,
          Math.max(item.minW, item.baseW + share),
        );
        map[item.id] = targetW;
        allocatedExtra += targetW - item.baseW;
      } else {
        map[item.id] = item.baseW;
      }
    }
    const remainder = Math.floor(extraW - allocatedExtra);
    if (remainder > 0) {
      const firstFlex = colDetails.find((d) => d.flex > 0);
      if (firstFlex && map[firstFlex.id] !== undefined) {
        map[firstFlex.id] = Math.min(
          firstFlex.maxW,
          map[firstFlex.id]! + remainder,
        );
      }
    }
  } else {
    for (const item of colDetails) {
      map[item.id] = item.baseW;
    }
  }

  return map;
});

function widthOf(col: OrbisColumnDef): number {
  const id = columnId(col);
  return computedWidthMap[id] ?? columnWidths[id] ?? columnWidth(col);
}

const columnSizes = $derived(visibleCols.map((col) => widthOf(col)));
const totalWidth = $derived(columnSizes.reduce((sum, width) => sum + width, 0));

const configuredPinCount = $derived(
  visibleCols.findIndex((col) => !isColumnPinnedLeft(col)),
);
const pinCount = $derived(
  configuredPinCount < 0 ? visibleCols.length : configuredPinCount,
);
const frozenCount = $derived(
  countFrozenColumns(columnSizes.slice(0, pinCount), viewportW),
);
const columnOffsets = $derived.by(() => {
  let offset = 0;
  return columnSizes.map((width) => {
    const start = offset;
    offset += width;
    return start;
  });
});
const frozenWidth = $derived(columnOffsets[frozenCount] ?? totalWidth);
const header = $derived(headerLayout(visibleCols, frozenCount));
const headerRowCount = $derived(header.rowCount);
const totalHeaderHeight = $derived(headerRowSize * headerRowCount);
const totalHeight = $derived(displayRows.length * rowSize);
const viewportBodyHeight = $derived(Math.max(0, viewportH - totalHeaderHeight));

$effect(() => {
  const maxTop = Math.max(0, totalHeight - viewportBodyHeight);
  if (scrollTop > maxTop + 1) {
    scrollTop = maxTop;
    virtualScrollTop = maxTop;
    if (bodyEl) bodyEl.scrollTop = maxTop;
  }
});

$effect(() => {
  if (
    !bodyEl ||
    !hasMore ||
    !onloadmore ||
    loading ||
    isLoadingMore ||
    loadMoreError
  ) {
    return;
  }
  const remaining = totalHeight - scrollTop - viewportBodyHeight;
  if (remaining <= rowSize * 8) {
    untrack(() => requestMoreIfNeeded());
  }
});

$effect(() => {
  if (!bodyEl || !sentinelEl || !hasMore || !onloadmore) return;
  const observer = new IntersectionObserver(
    (entries) => {
      if (entries.some((entry) => entry.isIntersecting)) {
        requestMoreIfNeeded();
      }
    },
    {
      root: bodyEl,
      rootMargin: `0px 0px ${Math.max(240, rowSize * 8)}px 0px`,
      threshold: 0,
    },
  );
  observer.observe(sentinelEl);
  return () => observer.disconnect();
});

const rowOverscan = $derived(
  Math.max(12, resolveRowOverscan(viewportBodyHeight, rowSize)),
);
const rowStep = $derived(Math.max(4, Math.floor(rowOverscan / 2)));
const rowWindow = $derived(
  steppedVisibleWindow(
    virtualScrollTop,
    viewportBodyHeight,
    rowSize,
    displayRows.length,
    rowOverscan,
    rowStep,
  ),
);

const scrollingOffsets = $derived(
  [...columnOffsets.slice(frozenCount), totalWidth].map(
    (offset) => offset - frozenWidth,
  ),
);
const colWindow = $derived(
  visibleCols.length < 24
    ? {
        start: 0,
        end: visibleCols.length - frozenCount,
        offset: 0,
        count: visibleCols.length - frozenCount,
      }
    : visibleOffsetWindow(
        Math.abs(scrollLeft),
        Math.max(0, viewportW - frozenWidth),
        scrollingOffsets,
        4,
      ),
);
const firstScrollingColumn = $derived(frozenCount + colWindow.start);
const lastScrollingColumn = $derived(frozenCount + colWindow.end);
const scrollingColumnOffset = $derived(colWindow.offset);
const windowedCols = $derived([
  ...visibleCols.slice(0, frozenCount).map((col, index) => ({ col, index })),
  ...visibleCols
    .slice(firstScrollingColumn, lastScrollingColumn)
    .map((col, index) => ({ col, index: firstScrollingColumn + index })),
]);
const colIds = $derived(visibleCols.map((col) => columnId(col)));
const colAligns = $derived(visibleCols.map((col) => defaultAlign(col)));
const editableCols = $derived(
  readonly
    ? []
    : visibleCols.flatMap((col, index) =>
        isEditableColumn(col) ? [index] : [],
      ),
);
const normalizedRange = $derived(
  selection.range ? normalizeRange(selection.range) : null,
);

const headerTracks = $derived(columnSizes.map((width) => `${width}px`));
const headerGridTemplateColumns = $derived(headerTracks.join(" "));
const headerPanes = $derived.by<HeaderPane[]>(() => {
  const multi = headerRowCount > 1;
  const start = multi ? frozenCount : firstScrollingColumn;
  const end = multi ? visibleCols.length : lastScrollingColumn;
  const panes = [
    { start: 0, end: frozenCount, pinned: true, offset: 0 },
    { start, end, pinned: false, offset: multi ? 0 : scrollingColumnOffset },
  ];
  return panes
    .filter((pane) => pane.end > pane.start)
    .map((pane) => ({
      ...pane,
      tracks: headerTracks.slice(pane.start, pane.end).join(" "),
      cells: header.cells.filter(
        (cell) => cell.colStart >= pane.start && cell.colStart < pane.end,
      ),
    }));
});

function rowKey(row: GridRow, index: number): string {
  const id = row[rowIdKey];
  return id == null ? `__i${index}` : String(id);
}

function resetQueryView() {
  if (bodyEl) bodyEl.scrollTop = 0;
  scrollTop = 0;
  virtualScrollTop = 0;
  requestMoreIfNeeded();
}

function notifyQueryChange() {
  loadMoreError = null;
  resetQueryView();
  if (!usesServerQuery || !onquerychange) return;
  const query: DataQuery = {
    page: 1,
    pageSize: DEFAULT_PAGE_SIZE,
    filter: filter ?? undefined,
    search: search || undefined,
    sorts: effectiveSorts,
  };
  const queryKey = JSON.stringify(query);
  if (serverQueryTimer) clearTimeout(serverQueryTimer);
  if (queryKey === lastServerQueryKey) return;
  serverQueryTimer = setTimeout(() => {
    lastServerQueryKey = queryKey;
    serverQueryTimer = null;
    onquerychange?.(query);
  }, 120);
}

function setFilter(next: GridFilter | null) {
  filter = next;
  onfilterchange?.(next);
  notifyQueryChange();
}

function handleSearchInput(event: Event) {
  search = (event.currentTarget as HTMLInputElement).value;
  notifyQueryChange();
}

function clearSearch() {
  search = "";
  notifyQueryChange();
}

function openFilterBuilder() {
  filterDraft = toBuilderFilter(filter);
  filterPanelOpen = true;
}

function clearGridFilter() {
  filterDraft = { logic: "AND", conditions: [], groups: [] };
  setFilter(null);
}

function applyGridFilter() {
  setFilter({
    ...filter,
    logic: filterDraft.logic,
    conditions: filterDraft.conditions,
    groups: filterDraft.groups,
  });
}

function createEmptyGridRow(): GridRow {
  const newRow = { ...(createEmptyRow?.() ?? {}) };
  if (!createEmptyRow) {
    for (const col of columns) {
      const id = columnId(col);
      if (
        id &&
        !id.startsWith("__") &&
        !col.readonly &&
        col.type !== "action" &&
        col.type !== "computed" &&
        col.type !== "formula"
      ) {
        newRow[id] = null;
      }
    }
  }
  if (
    rowIdKey &&
    !rowIdKey.startsWith("__") &&
    newRow[rowIdKey] == null &&
    typeof crypto !== "undefined" &&
    typeof crypto.randomUUID === "function"
  ) {
    newRow[rowIdKey] = crypto.randomUUID();
  }
  return newRow;
}

function appendEmptyRow(): GridRow {
  const newRow = createEmptyGridRow();
  updateRows([...safeSource, newRow], "insert", [newRow]);
  return newRow;
}

function firstEditableColumnIndex(): number {
  return editableCols[0] ?? 0;
}

function addRowFromToolbar() {
  search = "";
  if (filter) setFilter(null);
  filterPanelOpen = false;
  const newRow = appendEmptyRow();
  requestAnimationFrame(() => {
    const index = displayRows.indexOf(newRow);
    if (index >= 0) setActive(index, firstEditableColumnIndex());
  });
}

function moveActiveAfterEdit(
  row: number,
  col: number,
  rowDelta: number,
  colDelta: number,
  allowAppend = true,
) {
  const step = resolveCellStep(row, col, rowDelta, colDelta, {
    rowCount: displayRows.length,
    colCount: visibleCols.length,
    editableCols,
    range: selection.range,
    tabAnchorCol,
    entryAxis,
  });

  if (step.withinRange) {
    tabAnchorCol = null;
    selection = {
      ...selection,
      active: { row: step.row, col: step.col },
    };
    onselection?.(selection);
    emitActiveCellChange(step.row, step.col);
    scrollActiveCellIntoView(step.row, step.col);
    return;
  }

  if (
    allowAppend &&
    step.pastEnd &&
    !readonly &&
    showAddRow &&
    !fixedRows &&
    displayRows.length === safeSource.length
  ) {
    const targetCol = step.col;
    tabAnchorCol = null;
    const newRow = appendEmptyRow();
    requestAnimationFrame(() => {
      const index = displayRows.indexOf(newRow);
      if (index >= 0) setActive(index, targetCol);
    });
    return;
  }

  setActive(step.row, step.col);
  tabAnchorCol = step.tabAnchorCol;
}

function isGridRowSelected(row: GridRow, index: number) {
  const id = rowKey(row, index);
  return (
    selectedRowIds?.has(id) ??
    (Object.hasOwn(row, "__selected")
      ? row.__selected === true
      : isRowSelected(selection, id, displayRows.length))
  );
}

const hasSelectionColumn = $derived(
  visibleCols.some((column) => columnId(column) === "__selected"),
);

const headerSelection = $derived.by(() => {
  if (!hasSelectionColumn || !displayRows.length) {
    return { all: false, mixed: false };
  }
  if (selectedRowIds !== undefined && selectedRowIds.size === 0) {
    return { all: false, mixed: false };
  }
  if (
    selectedRowIds === undefined &&
    !Object.hasOwn(displayRows[0]!, "__selected")
  ) {
    if (selection.mode === "explicit" && selection.ids.size === 0) {
      return { all: false, mixed: false };
    }
    if (selection.mode === "allMatching" && selection.ids.size === 0) {
      return { all: true, mixed: false };
    }
  }
  const first = isGridRowSelected(displayRows[0]!, 0);
  for (let i = 1; i < displayRows.length; i++) {
    if (isGridRowSelected(displayRows[i]!, i) !== first) {
      return { all: false, mixed: true };
    }
  }
  return { all: first, mixed: false };
});

function selectDisplayedRows(
  event: GridActionEvent["originalEvent"],
  selected: boolean,
) {
  const controlled =
    selectedRowIds !== undefined ||
    displayRows.some((row) => Object.hasOwn(row, "__selected"));
  if (!controlled) {
    selection = selected
      ? { ...selection, mode: "allMatching", ids: new Set() }
      : { ...selection, mode: "explicit", ids: new Set() };
    onselection?.(selection);
  }
  onaction?.({
    actionId: "select-all",
    row: {},
    rowIndex: -1,
    prop: "__selected",
    originalEvent: event,
    selected,
    selectedIds: displayRows.map(rowKey),
  });
}

function toggleRowSelection(
  row: GridRow,
  index: number,
  event: GridActionEvent["originalEvent"],
) {
  const selected = !isGridRowSelected(row, index);
  if (selectedRowIds === undefined && !Object.hasOwn(row, "__selected")) {
    selection = toggleId(selection, rowKey(row, index));
    onselection?.(selection);
  }
  onaction?.({
    actionId: "toggle-select",
    row,
    rowIndex: index,
    prop: "__selected",
    originalEvent: event,
    selected,
  });
}

function measure() {
  if (measureRafId !== null) {
    cancelAnimationFrame(measureRafId);
    measureRafId = null;
  }
  const target = bodyEl || root;
  if (!target) return;
  if (target.clientHeight > 0 && target.clientHeight !== viewportH) {
    viewportH = target.clientHeight;
  }
  if (target.clientWidth > 0 && target.clientWidth !== viewportW) {
    viewportW = target.clientWidth;
  }
}

function scheduleMeasure() {
  if (measureRafId !== null) return;
  measureRafId = requestAnimationFrame(measure);
}

/**
 * The sticky header shares the native scroll viewport with the cells.
 * Update virtualization in steps so scrolling does not rebuild every rendered row.
 */
function syncScrollNow() {
  if (!bodyEl) return;
  const nextTop = bodyEl.scrollTop;
  const nextLeft = bodyEl.scrollLeft;

  const scrolledX = Math.abs(nextLeft) > 1;
  if (scrolledX !== isScrolledX) {
    isScrolledX = scrolledX;
  }

  if (visibleCols.length >= 24 && nextLeft !== scrollLeft) {
    if (scrollLeftRafId === null) {
      scrollLeftRafId = requestAnimationFrame(() => {
        scrollLeftRafId = null;
        if (bodyEl && bodyEl.scrollLeft !== scrollLeft) {
          scrollLeft = bodyEl.scrollLeft;
        }
      });
    }
  }

  if (scrollTopRafId === null) {
    scrollTopRafId = requestAnimationFrame(() => {
      scrollTopRafId = null;
      if (!bodyEl) return;
      const top = bodyEl.scrollTop;
      const stepPx = Math.max(1, rowStep * rowSize);
      const currentBucket = Math.floor(virtualScrollTop / stepPx);
      const nextBucket = Math.floor(top / stepPx);
      if (
        currentBucket !== nextBucket ||
        (top === 0 && virtualScrollTop !== 0)
      ) {
        virtualScrollTop = top;
        scrollTop = top;
      } else if (totalHeight - top - viewportBodyHeight <= rowSize * 8) {
        scrollTop = top;
      }
      requestMoreIfNeeded();
    });
  }
}

function requestMoreIfNeeded(force = false) {
  if (
    (!bodyEl && !force) ||
    !hasMore ||
    !onloadmore ||
    loading ||
    isLoadingMore ||
    (!force && loadMoreError)
  ) {
    return;
  }
  if (!force && bodyEl) {
    const remaining =
      bodyEl.scrollHeight - bodyEl.scrollTop - bodyEl.clientHeight;
    if (remaining > rowSize * 8) return;
  }

  const previousCount = safeSource.length;
  isLoadingMore = true;
  loadMoreError = null;
  Promise.resolve()
    .then(() => onloadmore?.())
    .catch((error: unknown) => {
      console.error("OrbisGrid failed to load the next row batch:", error);
      loadMoreError = error;
    })
    .finally(() => {
      isLoadingMore = false;
      if (!loadMoreError && safeSource.length > previousCount) {
        requestAnimationFrame(() => requestMoreIfNeeded());
      }
    });
}

function setActive(row: number, col: number, extend = false, reveal = true) {
  tabAnchorCol = null;
  if (displayRows.length === 0 || visibleCols.length === 0) {
    selection = emptySelection();
    onselection?.(selection);
    return;
  }
  const r = clampIndex(row, displayRows.length - 1);
  const c = clampIndex(col, Math.max(0, visibleCols.length - 1));
  if (extend && origin) {
    selection = {
      ...selection,
      active: { row: r, col: c },
      range: extendRange(origin, { row: r, col: c }),
    };
  } else {
    origin = { row: r, col: c };
    selection = {
      ...selection,
      active: { row: r, col: c },
      range: range
        ? { startRow: r, startCol: c, endRow: r, endCol: c }
        : selection.range,
    };
  }
  onselection?.(selection);
  emitActiveCellChange(r, c);
  if (reveal) scrollActiveCellIntoView(r, c);
}

function emitActiveCellChange(rowIndex: number, colIndex: number) {
  if (!onactivecellchange) return;
  const row = displayRows[rowIndex];
  const column = visibleCols[colIndex];
  if (!row || !column) return;
  onactivecellchange({
    row,
    column,
    rowIndex,
    colIndex,
    value: getCellValue(row, column),
  });
}

export function focusCell(rowId: string, colId: string): boolean {
  const rowIndex = displayRows.findIndex(
    (row, index) => rowKey(row, index) === rowId,
  );
  const colIndex = visibleCols.findIndex((col) => columnId(col) === colId);
  if (rowIndex < 0 || colIndex < 0) return false;
  setActive(rowIndex, colIndex, false, true);
  root?.focus({ preventScroll: true });
  return true;
}

function scrollActiveCellIntoView(row: number, col: number) {
  if (!bodyEl) return;

  const top = row * rowSize;
  const visibleTop = bodyEl.scrollTop;
  const visibleBottom = visibleTop + viewportBodyHeight;
  if (top < visibleTop) {
    bodyEl.scrollTop = top;
  } else if (top + rowSize > visibleBottom) {
    bodyEl.scrollTop = top + rowSize - viewportBodyHeight;
  }
  virtualScrollTop = bodyEl.scrollTop;
  scrollTop = bodyEl.scrollTop;
  syncScrollNow();

  revealColumn(col);
}

function revealColumn(col: number) {
  if (!bodyEl || col < frozenCount || col >= visibleCols.length) return;
  const next = scrollForColumn({
    columnStart: columnOffsets[col] ?? 0,
    columnWidth: columnSizes[col] ?? 0,
    viewportWidth: bodyEl.clientWidth,
    frozenWidth,
    scrollLeft: bodyEl.scrollLeft,
    rtl,
  });
  if (next !== bodyEl.scrollLeft) {
    bodyEl.scrollLeft = next;
    syncScrollNow();
  }
}

function commitOverlay(
  rowIndex: number,
  col: OrbisColumnDef,
  newValue: unknown,
): boolean {
  const row = displayRows[rowIndex];
  if (!row || readonly || col.readonly) return false;
  const id = columnId(col);
  const oldValue = getCellValue(row, col);
  const validation = coerceValue(newValue, col, row);
  if (!validation.ok) {
    if (editing?.row === rowIndex && editing.col === visibleCols.indexOf(col)) {
      editing = { ...editing, error: validation.message ?? "Invalid value" };
    }
    return false;
  }
  const sourceIndex = source.indexOf(row);
  if (sourceIndex < 0) return false;
  const updatedRow: GridRow = { ...row, [id]: validation.value };
  if (updatedRow.__errors instanceof Map && updatedRow.__errors.has(id)) {
    const nextErrors = new Map(updatedRow.__errors);
    nextErrors.delete(id);
    if (nextErrors.size > 0) updatedRow.__errors = nextErrors;
    else delete updatedRow.__errors;
  }
  const evt: CellEditEvent = {
    row: updatedRow,
    rowIndex,
    columnId: id,
    prop: id,
    oldValue,
    newValue: validation.value,
    action: "update",
  };
  if (onbeforeedit && onbeforeedit(evt) === false) return true;
  const rows = source.slice();
  rows[sourceIndex] = updatedRow;
  updateRows(rows, "edit", [updatedRow]);
  oncelledit?.(evt);
  return true;
}

function updateRows(
  rows: GridRow[],
  action: GridRowsChangeEvent["action"],
  changedRows: GridRow[],
) {
  source = rows;
  onrowschange?.({ rows, changedRows, action });
}

function updateDisplayedRows(
  updatedDisplayRows: GridRow[],
  action: GridRowsChangeEvent["action"],
  changedStart: number,
  changedEnd: number,
) {
  const rows = safeSource.slice();
  const sourceIndexes = new Map(
    safeSource.map((row, index) => [row, index] as const),
  );
  const existingCount = Math.min(displayRows.length, updatedDisplayRows.length);
  for (let index = 0; index < existingCount; index++) {
    const sourceIndex = sourceIndexes.get(displayRows[index]!);
    if (
      sourceIndex !== undefined &&
      updatedDisplayRows[index] !== displayRows[index]
    ) {
      rows[sourceIndex] = updatedDisplayRows[index]!;
    }
  }
  if (updatedDisplayRows.length > displayRows.length) {
    rows.push(...updatedDisplayRows.slice(displayRows.length));
  }
  updateRows(
    rows,
    action,
    updatedDisplayRows.slice(
      changedStart,
      Math.min(changedEnd, updatedDisplayRows.length),
    ),
  );
}

function deleteSelectedRows() {
  if (readonly || fixedRows || displayRows.length === 0) return;
  const selectedRows = displayRows.filter((row, index) =>
    isGridRowSelected(row, index),
  );
  let removedRows: Set<GridRow>;
  if (selectedRows.length > 0) {
    removedRows = new Set(selectedRows);
  } else {
    const activeRow = menu?.row ?? selection.active?.row ?? 0;
    const selected = normalizeRange(currentRange());
    const hasMultiRowRange =
      selection.range && selected.startRow !== selected.endRow;
    removedRows = new Set(
      hasMultiRowRange
        ? displayRows.slice(selected.startRow, selected.endRow + 1)
        : displayRows.slice(activeRow, activeRow + 1),
    );
  }
  if (removedRows.size === 0) return;

  const rows = safeSource.filter((row) => !removedRows.has(row));
  if (rows.length === safeSource.length) return;
  updateRows(rows, "delete-rows", [...removedRows]);
  selection = emptySelection();
  onselection?.(selection);
}

function isGridControl(target: EventTarget | null): boolean {
  return (
    target instanceof Element &&
    Boolean(
      target.closest(
        "button,input,select,textarea,a,[role=checkbox],[contenteditable=true]",
      ),
    )
  );
}

function startEdit(row: number, col: number, seed?: string, mode?: EditMode) {
  const column = visibleCols[col];
  if (
    !column ||
    readonly ||
    column.readonly ||
    columnId(column) === "__selected"
  )
    return;
  const type = column.type;
  if (type === "boolean" || column.editor === "checkbox") {
    const current = displayRows[row]
      ? getCellValue(displayRows[row]!, column)
      : false;
    commitOverlay(
      row,
      column,
      !(current === true || current === 1 || current === "true"),
    );
    return;
  }
  const value = displayRows[row] ? getCellValue(displayRows[row]!, column) : "";
  const initialText = value == null ? "" : String(value);
  editing = {
    row,
    col,
    draft: seed ?? initialText,
    mode: mode ?? (seed !== undefined || initialText === "" ? "entry" : "edit"),
  };
}

function commitEdit(
  moveRow = 0,
  moveCol = 0,
  stepMode: "smart" | "arrow" = "smart",
) {
  if (!editing) return;
  const column = visibleCols[editing.col];
  if (column && !commitOverlay(editing.row, column, editing.draft)) return;
  const r = editing.row;
  const c = editing.col;
  entryAxis = detectEntryAxis(lastEditCell, r, c, entryAxis);
  lastEditCell = { row: r, col: c };
  skipBlur = true;
  editing = null;
  root?.focus({ preventScroll: true });
  if (moveRow || moveCol) {
    if (stepMode === "arrow") setActive(r + moveRow, c + moveCol);
    else moveActiveAfterEdit(r, c, moveRow, moveCol);
  }
}

function cancelEdit() {
  skipBlur = true;
  tabAnchorCol = null;
  editing = null;
  root?.focus({ preventScroll: true });
}

function handleEditorBlur() {
  if (skipBlur) {
    skipBlur = false;
    return;
  }
  commitEdit();
}

function updateEditorDraft(draft: string) {
  if (!editing) return;
  editing = { ...editing, draft };
}

function toggleEditorMode() {
  if (!editing) return;
  editing = {
    ...editing,
    mode: editing.mode === "entry" ? "edit" : "entry",
  };
}

function currentRange(): CellRange {
  return (
    selection.range ?? {
      startRow: selection.active?.row ?? 0,
      startCol: selection.active?.col ?? 0,
      endRow: selection.active?.row ?? 0,
      endCol: selection.active?.col ?? 0,
    }
  );
}

function copySelection() {
  if (!clipboard) return;
  const matrix = extractMatrix(displayRows, visibleCols, currentRange());
  const text = toTsv(matrix);
  void navigator.clipboard?.writeText(text);
}

function syncChangedDisplayRows(
  updatedDisplayRows: GridRow[],
  action: GridRowsChangeEvent["action"],
  changedDisplayRows: GridRow[],
) {
  if (changedDisplayRows.length === 0) return;
  const rows = safeSource.slice();
  const sourceIndexes = new Map(
    safeSource.map((row, index) => [row, index] as const),
  );
  const existingCount = Math.min(displayRows.length, updatedDisplayRows.length);
  for (let index = 0; index < existingCount; index++) {
    const sourceIndex = sourceIndexes.get(displayRows[index]!);
    if (
      sourceIndex !== undefined &&
      updatedDisplayRows[index] !== displayRows[index]
    ) {
      rows[sourceIndex] = updatedDisplayRows[index]!;
    }
  }
  updateRows(rows, action, changedDisplayRows);
}

function clearSelectedCells(action: "delete" | "cut" = "delete") {
  if (readonly || displayRows.length === 0) return;
  const selected = normalizeRange(currentRange());
  const cleared = clearRangeDetailed(
    displayRows,
    visibleCols,
    selected,
    onbeforeedit
      ? (evt) => onbeforeedit({ ...evt, action }) !== false
      : undefined,
  );
  if (cleared.changedRows.length === 0) return;
  syncChangedDisplayRows(cleared.rows, action, cleared.changedRows);
  for (const evt of cleared.edits) {
    oncelledit?.({ ...evt, action });
  }
}

function cutSelection() {
  copySelection();
  clearSelectedCells("cut");
}

function pasteText(text: string) {
  if (!clipboard || readonly) return;
  const matrix = parseClipboard(text, fixedRows ? "\t" : undefined);
  const start = normalizeRange(currentRange());
  const { rows, result } = applyPaste({
    rows: displayRows,
    columns: visibleCols,
    startRow: start.startRow,
    startCol: start.startCol,
    matrix,
    createEmptyRow: createEmptyGridRow,
    fixedRows,
  });
  updateDisplayedRows(
    rows,
    "paste",
    start.startRow,
    Math.min(start.startRow + matrix.length, rows.length),
  );
  pasteBanner = result;
  onpasteResult?.(result);
}

async function pasteFromClipboard() {
  const text = await navigator.clipboard?.readText();
  if (text) pasteText(text);
}

function hitFromEvent(e: PointerEvent): { row: number; col: number } | null {
  const node = document.elementFromPoint(e.clientX, e.clientY);
  const cell = node instanceof Element ? node.closest("[data-grid-r]") : null;
  if (
    cell instanceof HTMLElement &&
    bodyEl?.contains(cell) &&
    cell.dataset.gridR != null &&
    cell.dataset.gridC != null
  ) {
    return { row: Number(cell.dataset.gridR), col: Number(cell.dataset.gridC) };
  }
  if (!bodyEl || !displayRows.length) return null;
  const rect = bodyEl.getBoundingClientRect();
  const relY =
    e.clientY -
    rect.top -
    bodyEl.clientTop -
    totalHeaderHeight +
    bodyEl.scrollTop;
  const left = rect.left + bodyEl.clientLeft;
  const inlineX = rtl
    ? left + bodyEl.clientWidth - e.clientX
    : e.clientX - left;
  const relX =
    inlineX < frozenWidth ? inlineX : inlineX + Math.abs(bodyEl.scrollLeft);
  return {
    row: rowFromOffset(relY, 0, rowSize, displayRows.length),
    col: colFromOffset(relX, columnSizes),
  };
}

function maybeAutoScroll(e: PointerEvent) {
  if (!bodyEl) return;
  const rect = bodyEl.getBoundingClientRect();
  const dy = autoscrollDelta(
    e.clientY,
    rect.top + totalHeaderHeight,
    rect.bottom,
  );
  const dx = autoscrollDelta(e.clientX, rect.left, rect.right);
  if (dy) bodyEl.scrollTop += dy;
  if (dx) bodyEl.scrollLeft += rtl ? -dx : dx;
}

function handlePointer(row: number, col: number, e: PointerEvent) {
  if (e.button !== 0 || e.pointerType === "touch" || isGridControl(e.target))
    return;
  e.preventDefault();
  root?.focus({ preventScroll: true });
  if (e.ctrlKey || e.metaKey) {
    const data = displayRows[row];
    if (data) {
      toggleRowSelection(data, row, e);
    }
    return;
  }
  setActive(row, col, e.shiftKey && !!origin, false);
  if (range && !editing) dragging = true;
  const data = displayRows[row];
  if (data) {
    onaction?.({
      actionId: "select",
      row: data,
      rowIndex: row,
      prop: columnId(visibleCols[col] ?? {}),
      originalEvent: e,
    });
  }
}

function handleDblClick(row: number, col: number, e: MouseEvent) {
  if (isGridControl(e.target)) return;
  startEdit(row, col, undefined, "edit");
  const data = displayRows[row];
  if (data) {
    onaction?.({
      actionId: "dblclick",
      row: data,
      rowIndex: row,
      prop: columnId(visibleCols[col] ?? {}),
      originalEvent: e,
    });
  }
}

function handleRootKeydown(event: KeyboardEvent) {
  if (event.defaultPrevented || isGridControl(event.target)) return;
  if (
    event.target instanceof Element &&
    (event.target.closest(".orbis-grid-head") ||
      event.target.closest(".orbis-toolbar"))
  ) {
    return;
  }
  handleKeydown(event);
}

function handleKeydown(e: KeyboardEvent) {
  const active = selection.active ?? { row: 0, col: 0 };
  const row = displayRows[active.row];
  if (
    row &&
    !editing &&
    visibleCols[active.col] &&
    columnId(visibleCols[active.col]!) === "__selected" &&
    (e.key === " " || e.key === "Enter")
  ) {
    e.preventDefault();
    toggleRowSelection(row, active.row, e);
    return;
  }
  const cmd = interpretKey(e, !!editing, rtl);
  if (cmd.action === "paste") return;
  if (cmd.preventDefault) e.preventDefault();
  const page = Math.max(1, Math.floor(viewportBodyHeight / rowSize) - 1);

  switch (cmd.action) {
    case "move":
      setActive(
        Number.isFinite(cmd.rowDelta)
          ? active.row + cmd.rowDelta
          : cmd.rowDelta,
        Number.isFinite(cmd.colDelta)
          ? active.col + cmd.colDelta
          : cmd.colDelta,
      );
      break;
    case "extend":
      setActive(active.row + cmd.rowDelta, active.col + cmd.colDelta, true);
      break;
    case "tab":
      if (editing) commitEdit(0, cmd.colDelta);
      else moveActiveAfterEdit(active.row, active.col, 0, cmd.colDelta, false);
      break;
    case "edit":
      startEdit(
        active.row,
        active.col,
        e.key.length === 1 ? e.key : undefined,
        e.key === "F2" ? "edit" : undefined,
      );
      break;
    case "commit":
      commitEdit(cmd.rowDelta, cmd.colDelta);
      break;
    case "cancel":
      cancelEdit();
      menu = null;
      break;
    case "delete":
      clearSelectedCells("delete");
      break;
    case "copy":
      copySelection();
      break;
    case "cut":
      cutSelection();
      break;
    case "selectAll":
      selectDisplayedRows(e, true);
      break;
    case "home":
      setActive(
        cmd.rowDelta < 0 ? 0 : active.row,
        cmd.colDelta < 0 ? 0 : active.col,
      );
      break;
    case "end":
      setActive(
        cmd.rowDelta > 0 ? displayRows.length - 1 : active.row,
        cmd.colDelta > 0 ? visibleCols.length - 1 : active.col,
      );
      break;
    case "page":
      setActive(active.row + cmd.rowDelta * page, active.col);
      break;
    case "fillDown":
      if (!readonly) {
        const selected = normalizeRange(currentRange());
        const rows = fillDown(displayRows, visibleCols, selected);
        updateDisplayedRows(
          rows,
          "fill-down",
          selected.startRow,
          Math.min(selected.endRow + 1, rows.length),
        );
      }
      break;
    case "fillRight":
      if (!readonly) {
        const selected = normalizeRange(currentRange());
        const rows = fillRight(displayRows, visibleCols, selected);
        updateDisplayedRows(
          rows,
          "fill-right",
          selected.startRow,
          Math.min(selected.endRow + 1, rows.length),
        );
      }
      break;
    default:
      break;
  }
}

function columnMenuItems(col: OrbisColumnDef): ContextMenuItem[] {
  const id = columnId(col);
  const pinned = isColumnPinnedLeft(col);
  const items: ContextMenuItem[] = [];
  if (headerSort && isColumnSortable(col)) {
    items.push(
      { id: "sort-asc", label: rtl ? "فرز تصاعدي" : "Sort ascending" },
      { id: "sort-desc", label: rtl ? "فرز تنازلي" : "Sort descending" },
    );
    if (sorts.some((sort) => sort.id === id)) {
      items.push({
        id: "clear-sort",
        label: rtl ? "إلغاء فرز العمود" : "Clear column sort",
      });
    }
  }
  items.push({
    id: "pin-column",
    label: pinned
      ? rtl
        ? "إلغاء تثبيت العمود"
        : "Unpin column"
      : rtl
        ? "تثبيت العمود في البداية"
        : "Pin column to start",
    disabled: !pinned && frozenWidth + widthOf(col) > viewportW - 96,
  });
  if (col.resizable !== false && col.resize !== false) {
    items.push({
      id: "fit-column",
      label: rtl ? "ملاءمة عرض العمود" : "Fit column width",
    });
  }
  if (
    visibleCols.some(
      (other) => columnId(other) !== id && !isUtilityColumn(other),
    )
  ) {
    items.push({
      id: "hide-column",
      label: rtl ? "إخفاء العمود" : "Hide column",
    });
  }
  items.push({
    id: "reset-columns",
    label: rtl ? "استعادة ترتيب وعرض الأعمدة" : "Restore column layout",
  });
  return items;
}

function runColumnMenu(id: string, col: OrbisColumnDef) {
  const key = columnId(col);
  switch (id) {
    case "sort-asc":
    case "sort-desc":
      sorts = [{ id: key, dir: id === "sort-asc" ? "asc" : "desc" }];
      notifyQueryChange();
      return true;
    case "clear-sort":
      sorts = sorts.filter((sort) => sort.id !== key);
      notifyQueryChange();
      return true;
    case "hide-column":
      hiddenOverrides[key] = true;
      root?.focus({ preventScroll: true });
      break;
    case "pin-column":
      pinOverrides[key] = !isColumnPinnedLeft(col);
      break;
    case "fit-column":
      fitColumn(col);
      return true;
    case "reset-columns":
      hiddenOverrides = {};
      pinOverrides = {};
      columnWidths = {};
      break;
    default:
      return false;
  }
  selection = emptySelection();
  origin = null;
  onselection?.(selection);
  return true;
}

function onContext(row: number, col: number, e: MouseEvent) {
  e.preventDefault();
  setActive(row, col, e.shiftKey);
  const range = selection.range ? normalizeRange(selection.range) : null;
  const hasSelection =
    selectedCount(selection, displayRows.length) > 1 ||
    (range !== null &&
      (range.endRow !== range.startRow || range.endCol !== range.startCol));
  const items = contextMenuItems({
    context: "cell",
    hasSelection: !!hasSelection,
    canEdit: !readonly,
    filtered: (shouldRunClientQuery || usesServerQuery) && Boolean(filter),
    arabic: rtl,
  }).filter(
    (item) =>
      (!fixedRows || (item.id !== "duplicate" && item.id !== "delete-row")) &&
      ((headerSort && isColumnSortable(visibleCols[col] ?? {})) ||
        (item.id !== "sort-asc" && item.id !== "sort-desc")),
  );
  menu = {
    x: e.clientX,
    y: e.clientY,
    row,
    col,
    items,
  };
}

function applyMark(scope: "cell" | "row" | "column", color: MarkColor | null) {
  const range = normalizeRange(currentRange());
  if (scope === "cell") {
    const next = new Map(markedCells);
    for (let r = range.startRow; r <= range.endRow; r++) {
      const row = displayRows[r];
      if (!row) continue;
      const rKey = rowKey(row, r);
      for (let c = range.startCol; c <= range.endCol; c++) {
        const col = visibleCols[c];
        if (!col) continue;
        const key = `${rKey}:${columnId(col)}`;
        if (color) next.set(key, color);
        else next.delete(key);
      }
    }
    markedCells = next;
  } else if (scope === "row") {
    const next = new Map(markedRows);
    for (let r = range.startRow; r <= range.endRow; r++) {
      const row = displayRows[r];
      if (!row) continue;
      const rKey = rowKey(row, r);
      if (color) next.set(rKey, color);
      else next.delete(rKey);
    }
    markedRows = next;
  } else if (scope === "column") {
    const next = new Map(markedCols);
    for (let c = range.startCol; c <= range.endCol; c++) {
      const col = visibleCols[c];
      if (!col) continue;
      const cKey = columnId(col);
      if (color) next.set(cKey, color);
      else next.delete(cKey);
    }
    markedCols = next;
  }
  menu = null;
}

function runMenu(id: string, event: MouseEvent) {
  const active = selection.active ?? {
    row: menu?.row ?? 0,
    col: menu?.col ?? 0,
  };
  const col = visibleCols[active.col];
  menu = null;
  switch (id) {
    case "copy":
    case "copy-selection":
      copySelection();
      break;
    case "copy-row":
      if (selection.active) {
        selection = {
          ...selection,
          range: {
            startRow: selection.active.row,
            startCol: 0,
            endRow: selection.active.row,
            endCol: visibleCols.length - 1,
          },
        };
        copySelection();
      }
      break;
    case "paste":
      void pasteFromClipboard();
      break;
    case "fill-down":
      if (!readonly) {
        const selected = normalizeRange(currentRange());
        const rows = fillDown(displayRows, visibleCols, selected);
        updateDisplayedRows(
          rows,
          "fill-down",
          selected.startRow,
          Math.min(selected.endRow + 1, rows.length),
        );
      }
      break;
    case "fill-right":
      if (!readonly) {
        const selected = normalizeRange(currentRange());
        const rows = fillRight(displayRows, visibleCols, selected);
        updateDisplayedRows(
          rows,
          "fill-right",
          selected.startRow,
          Math.min(selected.endRow + 1, rows.length),
        );
      }
      break;
    case "edit":
      startEdit(active.row, active.col);
      break;
    case "delete":
      clearSelectedCells("delete");
      break;
    case "delete-row":
      deleteSelectedRows();
      break;
    case "duplicate":
      if (!readonly && !fixedRows) {
        const row = displayRows[active.row];
        const sourceIndex = row ? safeSource.indexOf(row) : -1;
        if (sourceIndex >= 0) {
          const rows = duplicateRows(safeSource, [sourceIndex], () =>
            crypto.randomUUID(),
          );
          const originalRows = new Set(safeSource);
          const addedRows = rows.filter((item) => !originalRows.has(item));
          updateRows(rows, "duplicate", addedRows);
        }
      }
      break;
    case "select-row": {
      const row = displayRows[active.row];
      if (row) toggleRowSelection(row, active.row, event);
      break;
    }
    case "select-all":
      selectDisplayedRows(event, true);
      break;
    case "sort-asc":
    case "sort-desc":
    case "hide-column":
    case "pin-column":
      if (
        col &&
        columnMenuItems(col).some((item) => item.id === id && !item.disabled)
      ) {
        runColumnMenu(id, col);
      }
      break;
    default:
      onaction?.({
        actionId: id,
        row: displayRows[active.row] ?? {},
        rowIndex: active.row,
        prop: col ? columnId(col) : "",
        originalEvent: event,
      });
  }
}

function onResizeStart(col: OrbisColumnDef, e: PointerEvent) {
  e.preventDefault();
  e.stopPropagation();
  const handle =
    e.currentTarget instanceof HTMLElement ? e.currentTarget : null;
  handle?.setPointerCapture?.(e.pointerId);
  resizing = {
    id: columnId(col),
    startX: e.clientX,
    startW: widthOf(col),
    minW: col.minWidth ?? 48,
    maxW: col.maxWidth ?? Infinity,
    pointerId: e.pointerId,
    handle,
  };
}

function onResizeDblClick(col: OrbisColumnDef, e: MouseEvent) {
  e.preventDefault();
  e.stopPropagation();
  fitColumn(col);
}

function fitColumn(col: OrbisColumnDef) {
  const id = columnId(col);
  let maxChars = columnHeader(col).length;
  const sample = displayRows.slice(0, 100);
  for (const row of sample) {
    const val = getCellValue(row, col);
    if (val != null) {
      const str = String(val);
      if (str.length > maxChars) maxChars = str.length;
    }
  }
  const fitted = Math.min(
    col.maxWidth ?? 600,
    Math.max(col.minWidth ?? 60, Math.round(maxChars * 9 + 40)),
  );
  columnWidths = {
    ...columnWidths,
    [id]: fitted,
  };
}

function onPointerMove(e: PointerEvent) {
  if (resizing) {
    const delta = rtl
      ? resizing.startX - e.clientX
      : e.clientX - resizing.startX;
    columnWidths = {
      ...columnWidths,
      [resizing.id]: Math.min(
        resizing.maxW,
        Math.max(resizing.minW, resizing.startW + delta),
      ),
    };
    return;
  }
  if (!dragging || !range || editing) return;
  maybeAutoScroll(e);
  const hit = hitFromEvent(e);
  if (
    hit &&
    (selection.active?.row !== hit.row || selection.active?.col !== hit.col)
  ) {
    setActive(hit.row, hit.col, true, false);
  }
}

function onPointerUp() {
  if (resizing?.handle) {
    try {
      resizing.handle.releasePointerCapture?.(resizing.pointerId);
    } catch {
      // Handle may already be unmounted or capture released.
    }
  }
  resizing = null;
  dragging = false;
}

function cellClass(
  row: GridRow,
  col: OrbisColumnDef,
  r: number,
  c: number,
  rowSelected: boolean,
): string {
  const parts: string[] = ["orbis-cell"];
  const id = colIds[c] ?? columnId(col);
  const errors = row.__errors as Map<string, string> | undefined;
  if (errors?.has(id)) parts.push("is-error");
  if (selection.active?.row === r && selection.active?.col === c)
    parts.push("is-active");
  if (
    normalizedRange &&
    r >= normalizedRange.startRow &&
    r <= normalizedRange.endRow &&
    c >= normalizedRange.startCol &&
    c <= normalizedRange.endCol
  ) {
    parts.push("is-ranged");
  }
  if (rowSelected) parts.push("is-row-selected");
  const mark =
    markedCells.get(`${rowKey(row, r)}:${columnId(col)}`) ??
    markedRows.get(rowKey(row, r)) ??
    markedCols.get(columnId(col));
  if (mark) parts.push(`orbis-mark-${mark}`);
  if (cellStyle) {
    const extra = cellStyle(row, col);
    if (extra) parts.push(extra);
  }
  const align = colAligns[c] ?? defaultAlign(col);
  parts.push(`align-${align}`);
  if (col.cellClass) parts.push(String(col.cellClass));
  return parts.join(" ");
}

export function getGridElement() {
  return root;
}
export function getSource() {
  return source;
}
export function getColumns() {
  return columns;
}
export function refresh() {
  refreshVersion += 1;
}
export function setDataAt(rowIndex: number, colId: string, val: unknown) {
  if (!source[rowIndex]) return;
  const row = { ...source[rowIndex]!, [colId]: val };
  const rows = source.slice();
  rows[rowIndex] = row;
  source = rows;
  onrowschange?.({ rows, changedRows: [row], action: "edit" });
}
export function clearFocus() {
  selection = emptySelection();
}
export function scrollToRow(index: number) {
  if (!bodyEl) return;
  const targetTop = index * rowSize;
  bodyEl.scrollTop = targetTop;
  virtualScrollTop = targetTop;
  scrollTop = targetTop;
  syncScrollNow();
}
export function scrollToColumnIndex(index: number) {
  revealColumn(index);
}
export function scrollToColumnProp(prop: string) {
  const i = visibleCols.findIndex((c) => columnId(c) === prop);
  if (i >= 0) scrollToColumnIndex(i);
}
</script>

<svelte:window
  onpointermove={onPointerMove}
  onpointerup={onPointerUp}
  onpointercancel={onPointerUp}
  onpointerdown={(e) => {
    if (
      menu &&
      e.target instanceof Node &&
      !(e.target as HTMLElement).closest(".orbis-menu")
    ) {
      menu = null;
    }
  }}
/>

<div
  bind:this={root}
  class="orbis-grid"
  class:is-rtl={rtl}
  class:is-scrolled-x={isScrolledX}
  class:is-selecting={dragging}
  class:has-active-cell={selection.active !== null}
  style:height
  style:--row-h="{rowSize}px"
  style:--header-h="{totalHeaderHeight}px"
  style:--header-row-h="{headerRowSize}px"
  dir={rtl ? "rtl" : "ltr"}
  role="grid"
  tabindex="0"
  aria-rowcount={displayRows.length}
  aria-colcount={visibleCols.length}
  onkeydown={handleRootKeydown}
  oncopy={(event) => {
    if (!clipboard || editing || event.target !== root) return;
    const matrix = extractMatrix(displayRows, visibleCols, currentRange());
    const text = toTsv(matrix);
    event.clipboardData?.setData("text/plain", text);
    event.preventDefault();
  }}
  onpaste={(event) => {
    if (!clipboard || readonly || editing || event.target !== root) return;
    const text = event.clipboardData?.getData("text/plain");
    if (!text) return;
    event.preventDefault();
    pasteText(text);
  }}
  onfocus={() => measure()}
  {@attach (el) => {
    const node = el as HTMLDivElement;
    return untrack(() => {
      root = node;
      measure();
      notifyQueryChange();
      mountLoadRafId = requestAnimationFrame(() => {
        mountLoadRafId = null;
        requestMoreIfNeeded();
      });
      const ro = new ResizeObserver(scheduleMeasure);
      ro.observe(node);
      return () => {
        ro.disconnect();
        if (measureRafId !== null) {
          cancelAnimationFrame(measureRafId);
          measureRafId = null;
        }
        if (mountLoadRafId !== null) {
          cancelAnimationFrame(mountLoadRafId);
          mountLoadRafId = null;
        }
        if (scrollLeftRafId !== null) {
          cancelAnimationFrame(scrollLeftRafId);
          scrollLeftRafId = null;
        }
        if (scrollTopRafId !== null) {
          cancelAnimationFrame(scrollTopRafId);
          scrollTopRafId = null;
        }
        if (serverQueryTimer !== null) {
          clearTimeout(serverQueryTimer);
          serverQueryTimer = null;
        }
        if (root === node) root = null;
      };
    });
  }}
>
  {#if toolbar}
    <GridToolbar
      {rtl}
      {search}
      {searchPlaceholder}
      {showSearch}
      {showFilterButton}
      {showAddRow}
      {readonly}
      {fixedRows}
      {loading}
      bind:filterPanelOpen
      bind:filterDraft
      {filterFields}
      filterTranslations={activeFilterTranslations}
      {filterCount}
      {pasteBanner}
      {toolbarFilters}
      {toolbarActions}
      onSearchInput={handleSearchInput}
      onClearSearch={clearSearch}
      onOpenFilter={openFilterBuilder}
      onClearFilter={clearGridFilter}
      onApplyFilter={applyGridFilter}
      onAddRow={addRowFromToolbar}
      onDismissPaste={() => (pasteBanner = null)}
    />
  {/if}

  {#if loading}
    <GridSkeleton
      {headerRowCount}
      {headerGridTemplateColumns}
      {visibleCols}
      headerCells={header.cells}
      {widthOf}
    />
  {:else if displayRows.length === 0}
    <GridEmptyState
      {rtl}
      {loadMoreError}
      {emptyTitle}
      {emptyDescription}
      {emptyActions}
      onRetry={() => requestMoreIfNeeded(true)}
    />
  {:else}
    <div
      class="orbis-grid-body"
      onscroll={syncScrollNow}
      {@attach (el) => {
        const node = el as HTMLDivElement;
        return untrack(() => {
          bodyEl = node;
          measure();
          syncScrollNow();
          const ro = new ResizeObserver(scheduleMeasure);
          ro.observe(node);
          return () => {
            ro.disconnect();
            if (bodyEl === node) bodyEl = null;
          };
        });
      }}
    >
      <div class="orbis-grid-sticky-header" style:width="{totalWidth}px">
          <GridHeader
            panes={headerPanes}
            {headerRowCount}
            {headerSort}
            {sorts}
            {rtl}
            {headerSelection}
            {columnMenuItems}
            {runColumnMenu}
            onSelectDisplayedRows={selectDisplayedRows}
            {onResizeStart}
            {onResizeDblClick}
          />
      </div>
      <div
        class="orbis-spacer"
        style:height="{totalHeight}px"
        style:width="{totalWidth}px"
      >
        {#each { length: rowWindow.count } as _, i (rowWindow.start + i)}
          {@const r = rowWindow.start + i}
          {@const row = displayRows[r]}
          {#if row}
            {@const rowSelected = isGridRowSelected(row, r)}
            <div
              class="orbis-row"
              class:selected={rowSelected}
              style:top="{r * rowSize}px"
              role="row"
              aria-rowindex={r + 1}
              aria-selected={rowSelected}
              data-row={rowKey(row, r)}
            >
              {#each windowedCols as { col, index: c }, colPos (columnId(col) || c)}
                {@const id = colIds[c] ?? columnId(col)}
                {@const isEdit = editing?.row === r && editing?.col === c}
                <div
                  class={cellClass(row, col, r, c, rowSelected)}
                  class:is-editing={isEdit}
                  class:pinned={c < frozenCount}
                  class:pinned-last={c === frozenCount - 1}
                  style:inset-inline-start={c < frozenCount ? `${columnOffsets[c]}px` : undefined}
                  class:emphasis={col.emphasis}
                  style:margin-inline-start={colPos === frozenCount && scrollingColumnOffset ? `${scrollingColumnOffset}px` : undefined}
                  role="gridcell"
                  tabindex="-1"
                  data-grid-r={r}
                  data-grid-c={c}
                  aria-colindex={c + 1}
                  aria-selected={selection.active?.row === r && selection.active?.col === c}
                  style:width="{widthOf(col)}px"
                  title={row.__errors instanceof Map ? row.__errors.get(id) : undefined}
                  onpointerdown={(e) => handlePointer(r, c, e)}
                  ondblclick={(e) => handleDblClick(r, c, e)}
                  oncontextmenu={(e) => onContext(r, c, e)}
                >
                  <GridCellContent
                    {row}
                    {col}
                    rowIndex={r}
                    colId={id}
                    {rtl}
                    {readonly}
                    isSelected={rowSelected}
                    editing={isEdit ? editing : null}
                    onAction={onaction}
                    onToggleRowSelection={toggleRowSelection}
                    onCommitOverlay={commitOverlay}
                    onCommitEdit={commitEdit}
                    onCancelEdit={cancelEdit}
                    onEditorBlur={handleEditorBlur}
                    onDraftChange={updateEditorDraft}
                    onToggleEditorMode={toggleEditorMode}
                  />
                </div>
              {/each}
            </div>
          {/if}
        {/each}

        {#if hasMore}
          <div bind:this={sentinelEl} class="orbis-scroll-sentinel" aria-hidden="true"></div>
        {/if}
      </div>
    </div>

    {#if isLoadingMore || loadMoreError}
      <div
        class="orbis-load-status"
        role={loadMoreError ? "alert" : "status"}
      >
        {#if loadMoreError}
          <span>
            {rtl ? "تعذر تحميل المزيد" : "Couldn't load more"}
            {loadMoreError instanceof Error ? `: ${loadMoreError.message}` : ""}
          </span>
          <button
            type="button"
            class="orbis-load-retry"
            onclick={() => requestMoreIfNeeded(true)}
          >
            {rtl ? "إعادة المحاولة" : "Retry"}
          </button>
        {:else}
          {rtl ? "جارٍ تحميل المزيد…" : "Loading more…"}
        {/if}
      </div>
    {/if}
  {/if}
</div>

{#if menu}
  <GridContextMenu
    x={menu.x}
    y={menu.y}
    items={menu.items}
    arabic={rtl}
    onRun={runMenu}
    onMark={applyMark}
  />
{/if}
