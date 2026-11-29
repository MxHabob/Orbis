<script lang="ts">
import { defaultAlign } from "../engine";
import type { HeaderCellModel } from "../engine/headers";
import {
  columnId,
  isColumnSortable,
  type GridActionEvent,
  type OrbisColumnDef,
  type SortSpec,
} from "../types";

export interface HeaderPane {
  start: number;
  end: number;
  pinned: boolean;
  offset: number;
  tracks: string;
  cells: HeaderCellModel[];
}

interface Props {
  panes: HeaderPane[];
  headerRowCount: number;
  headerSort: boolean;
  sorts: SortSpec[];
  rtl: boolean;
  headerSelection: { all: boolean; mixed: boolean };
  isGridControl: (target: EventTarget | null) => boolean;
  onHeaderClick: (col: OrbisColumnDef, event: MouseEvent) => void;
  onSortColumn: (col: OrbisColumnDef, shiftKey: boolean) => void;
  onSelectDisplayedRows: (
    event: GridActionEvent["originalEvent"],
    selected: boolean,
  ) => void;
  onResizeStart: (col: OrbisColumnDef, event: PointerEvent) => void;
  onResizeDblClick: (col: OrbisColumnDef, event: MouseEvent) => void;
}

let {
  panes,
  headerRowCount,
  headerSort,
  sorts,
  rtl,
  headerSelection,
  isGridControl,
  onHeaderClick,
  onSortColumn,
  onSelectDisplayedRows,
  onResizeStart,
  onResizeDblClick,
}: Props = $props();
</script>

<div class="orbis-grid-head" role="row">
  {#each panes as pane (pane.pinned)}
    <div
      class="orbis-header-pane orbis-grid-head--multi"
      class:pinned={pane.pinned}
      role="presentation"
      style:margin-inline-start={pane.offset ? `${pane.offset}px` : undefined}
      style:grid-template-columns={pane.tracks}
      style:grid-template-rows={`repeat(${headerRowCount}, var(--header-row-h))`}
    >
      {#each pane.cells as hc (hc.key)}
        {@const id = columnId(hc.col)}
        {@const Header = hc.col.headerCell}
        {@const isFieldHeader = hc.kind === "leaf" || hc.kind === "span"}
        {@const sortable = headerSort && isFieldHeader && isColumnSortable(hc.col)}
        {@const sortSpec = sortable ? sorts.find((s) => s.id === id) : undefined}
        <div
          class="orbis-hcell align-{defaultAlign(hc.col)}"
          class:orbis-hcell--sortable={sortable}
          class:emphasis={hc.col.emphasis && hc.kind !== "group"}
          class:orbis-hcell--group={hc.kind === "group"}
          class:orbis-hcell--sub={hc.kind === "sub"}
          class:orbis-hcell--span={hc.kind === "span"}
          role="columnheader"
          tabindex={sortable ? 0 : undefined}
          aria-colindex={hc.colStart + 1}
          aria-colspan={hc.colSpan}
          aria-rowspan={hc.rowSpan}
          aria-sort={sortable ? (sortSpec?.dir === "desc" ? "descending" : sortSpec ? "ascending" : "none") : undefined}
          title={hc.label}
          style:grid-column={`${hc.colStart - pane.start + 1} / span ${hc.colSpan}`}
          style:grid-row={`${hc.rowStart + 1} / span ${hc.rowSpan}`}
          onclick={(event) => {
            if (sortable) onHeaderClick(hc.col, event);
          }}
          onkeydown={(event) => {
            if (
              sortable &&
              !isGridControl(event.target) &&
              (event.key === "Enter" || event.key === " ")
            ) {
              event.preventDefault();
              onSortColumn(hc.col, event.shiftKey);
            }
          }}
        >
          {#if isFieldHeader && Header}
            <Header row={{}} column={{ ...hc.col, id }} />
          {:else if isFieldHeader && id === "__selected"}
            <input
              type="checkbox"
              class="orbis-grid-checkbox"
              aria-label={rtl ? "تحديد كل الصفوف المعروضة" : "Select all displayed rows"}
              checked={headerSelection.all}
              indeterminate={headerSelection.mixed}
              onclick={(event) => {
                event.preventDefault();
                onSelectDisplayedRows(event, !headerSelection.all);
              }}
            />
          {:else}
            <span class="hlabel" class:hlabel--static={!isFieldHeader}>
              {hc.label}
            </span>
          {/if}
          {#if isFieldHeader && id !== "__selected" && hc.col.resizable !== false && hc.col.resize !== false}
            <button
              type="button"
              class="resize-handle"
              aria-label="Resize column"
              onpointerdown={(event) => onResizeStart(hc.col, event)}
              ondblclick={(event) => onResizeDblClick(hc.col, event)}
            ></button>
          {/if}
        </div>
      {/each}
    </div>
  {/each}
</div>
