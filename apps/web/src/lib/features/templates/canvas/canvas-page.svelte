<script lang="ts">
/**
 * CanvasPage — Renders a single page's child nodes recursively in canonical 1:1 scale.
 */
import type { PageNode } from "@docforge/core";
import type { EditorStore } from "../stores/editor-store.svelte";
import CanvasNode from "./canvas-node.svelte";

let {
  page,
  store,
  pageSizePx,
  dpi = 96,
}: {
  page: PageNode;
  store: EditorStore;
  pageSizePx: { width: number; height: number };
  dpi?: number;
} = $props();
</script>

<g class="canvas-page" data-page-id={page.id}>
  {#each page.children as child (child.id)}
    <CanvasNode node={child} {store} {pageSizePx} {dpi} />
  {/each}
</g>
