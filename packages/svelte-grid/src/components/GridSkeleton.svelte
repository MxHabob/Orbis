<script lang="ts">
import { Skeleton } from "@orbis/ui/skeleton";
import type { HeaderCellModel } from "../engine/headers";
import { columnId, type OrbisColumnDef } from "../types";

interface Props {
  headerRowCount: number;
  headerGridTemplateColumns: string;
  visibleCols: OrbisColumnDef[];
  headerCells: HeaderCellModel[];
  widthOf: (col: OrbisColumnDef) => number;
}

let {
  headerRowCount,
  headerGridTemplateColumns,
  visibleCols,
  headerCells,
  widthOf,
}: Props = $props();
</script>

<div class="orbis-skeleton-wrap">
  <div
    class="orbis-grid-head"
    class:orbis-grid-head--multi={headerRowCount > 1}
    role="row"
    style:grid-template-columns={headerRowCount > 1 ? headerGridTemplateColumns : undefined}
    style:grid-template-rows={headerRowCount > 1 ? `repeat(${headerRowCount}, var(--header-row-h))` : undefined}
  >
    {#if headerRowCount > 1}
      {#each headerCells as hc (hc.key)}
        <div
          class="orbis-hcell"
          class:orbis-hcell--group={hc.kind === "group"}
          class:orbis-hcell--sub={hc.kind === "sub"}
          class:orbis-hcell--span={hc.kind === "span"}
          style:grid-column={`${hc.colStart + 1} / span ${hc.colSpan}`}
          style:grid-row={`${hc.rowStart + 1} / span ${hc.rowSpan}`}
        >
          <Skeleton class="h-3 w-[70%] rounded-sm" />
        </div>
      {/each}
    {:else}
      {#each visibleCols as col (columnId(col))}
        <div class="orbis-hcell" style:width="{widthOf(col)}px">
          <Skeleton
            class="h-3 rounded-sm"
            style="width: {Math.min(widthOf(col) * 0.7, 90)}px"
          />
        </div>
      {/each}
    {/if}
  </div>

  {#each Array(8) as _, i (i)}
    <div class="orbis-skeleton-row" style:opacity={1 - i * 0.1}>
      {#each visibleCols as col, j (columnId(col) || j)}
        <Skeleton
          class="h-3.5 rounded-sm"
          style="width: {Math.min(widthOf(col) * (j === 0 ? 0.4 : 0.75), 110)}px"
        />
      {/each}
    </div>
  {/each}
</div>
