<script lang="ts">
import * as m from "$lib/paraglide/messages";
/**
 * CanvasRoot — Pure GPU-composited infinite multi-page canvas viewport.
 *
 * Architecture (zero native scroll container):
 * 1. `overflow: hidden` viewport with GPU `transform: translate3d(x, y, 0)`
 *    for buttery-smooth wheel scrolling & panning with zero scrollbars.
 * 2. Canonical 1:1 page content layer (`zoom = 1`) scaled atomically on the GPU
 *    via `transform: scale(zoom)` → ZERO CanvasNode re-renders on scroll, pan,
 *    or zoom, and ZERO brief element-size jumps on any device.
 * 3. Separate 1:1 screen-space SVG overlay layer for Grid & SelectionOverlay so
 *    resize handles, borders, and snap guides stay razor-sharp at any zoom.
 * 4. RAF-coalesced synchronous zoom-to-cursor & wheel scrolling (zero async tick lag).
 */
import { onMount } from "svelte";
import type { EditorStore } from "../stores/editor-store.svelte";
import { mmToPx, pxToMm, screenToDoc } from "@docforge/core/canvas";
import CanvasPage from "./canvas-page.svelte";
import SelectionOverlay from "./selection-overlay.svelte";
import GridOverlay from "./grid-overlay.svelte";
import RulerBar from "./ruler-bar.svelte";
import FloatingActionBar from "../layout/floating-action-bar.svelte";
import { ChevronDown, ChevronUp, Clipboard, Plus, Trash } from "@orbis/icons";

// ── Props ────────────────────────────────────────────────────

let {
  store,
  onresize,
  oncursor,
}: {
  store: EditorStore;
  onresize?: (width: number, height: number) => void;
  oncursor?: (position: { x: number; y: number }) => void;
} = $props();

// ── Local State ──────────────────────────────────────────────

let containerEl: HTMLDivElement | undefined = $state();
let viewportEl: HTMLDivElement | undefined = $state();
let containerWidth = $state(800);
let containerHeight = $state(600);

// RAF-coalesced wheel pan & zoom state
let wheelRafId: number | null = null;
let pendingPanDx = 0;
let pendingPanDy = 0;
let pendingZoomFactor = 1;
let lastWheelClientX = 0;
let lastWheelClientY = 0;

let isPanning = $state(false);
let panStartX = 0;
let panStartY = 0;
let panStartOrigX = 0;
let panStartOrigY = 0;
let selectionOverlay: SelectionOverlay | undefined = $state();

// ── Derived ──────────────────────────────────────────────────

const vp = $derived(store.viewport);
const baseDpi = $derived(vp.dpi);
const pageSetup = $derived(store.document.meta.pageSetup);

const rulerOffset = $derived(store.rulersVisible ? 24 : 0);
const viewportW = $derived(Math.max(100, containerWidth - rulerOffset));
const viewportH = $derived(Math.max(100, containerHeight - rulerOffset));

const CANVAS_PAD = 40;
const PAGE_HEADER_H = 30;
const PAGE_GAP = 28;
const ADD_PAGE_BTN_H = 40;
const ADD_PAGE_GAP = 18;

const pageWidthMm = $derived(getPageDimensionMm("width"));
const pageHeightMm = $derived(getPageDimensionMm("height"));

// Canonical 1:1 page dimensions (NEVER change during zoom, pan, or scroll!)
const basePageWidthPx = $derived(mmToPx(pageWidthMm, baseDpi, 1));
const basePageHeightPx = $derived(mmToPx(pageHeightMm, baseDpi, 1));
const basePageSizePx = $derived({
  width: basePageWidthPx,
  height: basePageHeightPx,
});

// Visual screen-space dimensions at current zoom
const pageWidthPx = $derived(basePageWidthPx * vp.zoom);
const pageHeightPx = $derived(basePageHeightPx * vp.zoom);

const pageStridePx = $derived(pageHeightPx + PAGE_HEADER_H + PAGE_GAP);
const pageStrideMm = $derived(
  pageHeightMm + pxToMm(PAGE_HEADER_H + PAGE_GAP, baseDpi, vp.zoom),
);
const totalStackHeightPx = $derived(
  store.pages.length * (pageHeightPx + PAGE_HEADER_H) +
    Math.max(0, store.pages.length - 1) * PAGE_GAP +
    ADD_PAGE_GAP +
    ADD_PAGE_BTN_H,
);

// Centered base origin when panX = 0, panY = 0
const baseOriginX = $derived((viewportW - pageWidthPx) / 2);
const baseOriginY = $derived(
  store.pages.length === 1 && totalStackHeightPx + CANVAS_PAD * 2 <= viewportH
    ? (viewportH - totalStackHeightPx) / 2
    : CANVAS_PAD,
);

// Live GPU-translated stack position inside the viewport
const stackX = $derived(baseOriginX + vp.panX);
const stackY = $derived(baseOriginY + vp.panY);

function getPageTopPx(index: number): number {
  return index * pageStridePx + PAGE_HEADER_H;
}

// Active page screen offset for RulerBar & FloatingActionBar
const activePageScreenOffsetY = $derived(
  stackY + getPageTopPx(store.activePageIndex),
);

function findPageIndexAtStackY(stackLocalY: number): number {
  if (store.pages.length <= 1) return 0;
  for (let i = 0; i < store.pages.length; i++) {
    const top = getPageTopPx(i) - PAGE_HEADER_H;
    const bottom = getPageTopPx(i) + pageHeightPx + PAGE_GAP / 2;
    if (stackLocalY >= top && stackLocalY <= bottom) return i;
  }
  return stackLocalY < 0 ? 0 : store.pages.length - 1;
}

function clampPan(
  nextPanX: number,
  nextPanY: number,
  forPageW = pageWidthPx,
  forTotalH = totalStackHeightPx,
  forBaseX = baseOriginX,
  forBaseY = baseOriginY,
): { x: number; y: number } {
  const marginX = Math.max(160, viewportW * 0.45);
  const marginY = Math.max(160, viewportH * 0.45);
  const minStackX = Math.min(CANVAS_PAD, viewportW - forPageW - marginX);
  const maxStackX = Math.max(viewportW - forPageW - CANVAS_PAD, marginX);
  const minStackY = Math.min(CANVAS_PAD, viewportH - forTotalH - marginY);
  const maxStackY = Math.max(CANVAS_PAD, marginY);
  const clampedStackX = Math.max(
    minStackX,
    Math.min(maxStackX, forBaseX + nextPanX),
  );
  const clampedStackY = Math.max(
    minStackY,
    Math.min(maxStackY, forBaseY + nextPanY),
  );
  return {
    x: clampedStackX - forBaseX,
    y: clampedStackY - forBaseY,
  };
}

// ── Lifecycle ────────────────────────────────────────────────

onMount(() => {
  if (!containerEl) return;
  const obs = new ResizeObserver((entries) => {
    for (const entry of entries) {
      containerWidth = entry.contentRect.width;
      containerHeight = entry.contentRect.height;
      onresize?.(containerWidth, containerHeight);
    }
  });
  obs.observe(containerEl);
  return () => {
    obs.disconnect();
    if (wheelRafId !== null) cancelAnimationFrame(wheelRafId);
  };
});

// Register non-passive wheel listener for zero-scrollbar GPU pan & zoom
$effect(() => {
  const el = viewportEl;
  if (!el) return;
  el.addEventListener("wheel", handleWheel, { passive: false });
  return () => el.removeEventListener("wheel", handleWheel);
});

// ── Mouse Position ───────────────────────────────────────────

let cursorDocMm = $state({ x: 0, y: 0 });

function handleMouseMove(e: MouseEvent) {
  if (isPanning) {
    const nextX = panStartOrigX + (e.clientX - panStartX);
    const nextY = panStartOrigY + (e.clientY - panStartY);
    store.setPan(nextX, nextY);
    return;
  }
  if (!viewportEl) return;
  const rect = viewportEl.getBoundingClientRect();
  const screenX = e.clientX - rect.left - stackX;
  const screenY =
    e.clientY - rect.top - (stackY + getPageTopPx(store.activePageIndex));
  cursorDocMm = screenToDoc(screenX, screenY, { ...vp, panX: 0, panY: 0 });
  oncursor?.(cursorDocMm);
}

// ── RAF-Coalesced GPU Wheel Pan & Zoom ───────────────────────

function handleWheel(e: WheelEvent) {
  e.preventDefault();
  if (!viewportEl) return;

  if (e.ctrlKey || e.metaKey) {
    // Smooth exponential zoom factor for both trackpad pinch and mouse wheel
    const clampedDelta = Math.max(-120, Math.min(120, e.deltaY));
    pendingZoomFactor *= Math.exp(-clampedDelta * 0.0022);
    lastWheelClientX = e.clientX;
    lastWheelClientY = e.clientY;
  } else if (e.shiftKey) {
    pendingPanDx -= e.deltaY;
  } else {
    pendingPanDx -= e.deltaX;
    pendingPanDy -= e.deltaY;
  }

  if (wheelRafId !== null) return;
  wheelRafId = requestAnimationFrame(flushWheel);
}

function flushWheel() {
  wheelRafId = null;
  const factor = pendingZoomFactor;
  const dx = pendingPanDx;
  const dy = pendingPanDy;
  pendingZoomFactor = 1;
  pendingPanDx = 0;
  pendingPanDy = 0;
  if (!viewportEl) return;

  // Synchronous cursor-locked GPU zoom (zero async tick lag!)
  if (Math.abs(factor - 1) > 0.0001) {
    const oldZoom = vp.zoom;
    const newZoom = Math.max(0.15, Math.min(4.0, oldZoom * factor));
    if (Math.abs(newZoom - oldZoom) >= 0.0005) {
      const rect = viewportEl.getBoundingClientRect();
      const pointerX = lastWheelClientX - rect.left;
      const pointerY = lastWheelClientY - rect.top;

      const hoveredIdx = findPageIndexAtStackY(pointerY - stackY);
      const oldPageTop = stackY + getPageTopPx(hoveredIdx);
      const docMmX = pxToMm(pointerX - stackX, baseDpi, oldZoom);
      const docMmY = pxToMm(pointerY - oldPageTop, baseDpi, oldZoom);

      const newPageW = basePageWidthPx * newZoom;
      const newPageH = basePageHeightPx * newZoom;
      const newStride = newPageH + PAGE_HEADER_H + PAGE_GAP;
      const newTotalH =
        store.pages.length * (newPageH + PAGE_HEADER_H) +
        Math.max(0, store.pages.length - 1) * PAGE_GAP +
        ADD_PAGE_GAP +
        ADD_PAGE_BTN_H;
      const newBaseX = (viewportW - newPageW) / 2;
      const newBaseY =
        store.pages.length === 1 && newTotalH + CANVAS_PAD * 2 <= viewportH
          ? (viewportH - newTotalH) / 2
          : CANVAS_PAD;

      const targetPanX = pointerX - mmToPx(docMmX, baseDpi, newZoom) - newBaseX;
      const targetPanY =
        pointerY -
        (hoveredIdx * newStride + PAGE_HEADER_H) -
        mmToPx(docMmY, baseDpi, newZoom) -
        newBaseY;

      store.setViewport(newZoom, targetPanX, targetPanY);
    }
  }

  // Smooth GPU wheel scrolling (vertical + horizontal)
  if (dx !== 0 || dy !== 0) {
    const next = clampPan(vp.panX + dx, vp.panY + dy);
    store.setPan(next.x, next.y);
  }
}

// ── Pan (Middle mouse or Space+drag) ─────────────────────────

function handleMouseDown(e: MouseEvent) {
  if (e.button === 1 || (e.button === 0 && store.activeTool === "pan")) {
    e.preventDefault();
    isPanning = true;
    panStartX = e.clientX;
    panStartY = e.clientY;
    panStartOrigX = vp.panX;
    panStartOrigY = vp.panY;
    return;
  }

  // Left click on empty canvas or empty page area → rubber band selection or clear
  const target = e.target as Element | null;
  if (
    e.button === 0 &&
    (target === viewportEl ||
      target?.classList?.contains("canvas-viewport") ||
      target?.classList?.contains("page-bg"))
  ) {
    if (selectionOverlay && viewportEl) {
      const rect = viewportEl.getBoundingClientRect();
      const canvasX = e.clientX - rect.left - stackX;
      const canvasY =
        e.clientY - rect.top - (stackY + getPageTopPx(store.activePageIndex));
      selectionOverlay.startRubberBand(e, canvasX, canvasY);
    } else {
      store.clearSelection();
    }
  }
}

function handleMouseUp() {
  isPanning = false;
}

// ── Helpers ──────────────────────────────────────────────────

function getPageDimensionMm(dim: "width" | "height"): number {
  const sizes: Record<string, { w: number; h: number }> = {
    A4: { w: 210, h: 297 },
    A3: { w: 297, h: 420 },
    A5: { w: 148, h: 210 },
    Letter: { w: 216, h: 279 },
    Legal: { w: 216, h: 356 },
    ID_CARD: { w: 53.98, h: 85.6 },
    BADGE: { w: 54, h: 86 },
  };
  const size = sizes[pageSetup.size] ?? {
    w: pageSetup.width ?? 210,
    h: pageSetup.height ?? 297,
  };
  const isLandscape = pageSetup.orientation === "landscape";
  if (dim === "width") return isLandscape ? size.h : size.w;
  return isLandscape ? size.w : size.h;
}

// ── Drag & Drop ──────────────────────────────────────────────

let isDragOver = $state(false);

function handleDragOver(e: DragEvent) {
  e.preventDefault();
  if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
  isDragOver = true;
}

function handleDragLeave() {
  isDragOver = false;
}

function handleDrop(e: DragEvent) {
  e.preventDefault();
  isDragOver = false;
  if (!viewportEl || !e.dataTransfer) return;

  const rect = viewportEl.getBoundingClientRect();
  const stackLocalY = e.clientY - rect.top - stackY;
  const targetPageIdx = findPageIndexAtStackY(stackLocalY);
  if (targetPageIdx !== store.activePageIndex) {
    store.setActivePage(targetPageIdx);
  }
  const screenX = e.clientX - rect.left - stackX;
  const screenY = stackLocalY - getPageTopPx(targetPageIdx);
  const rawPos = screenToDoc(screenX, screenY, { ...vp, panX: 0, panY: 0 });
  const docPos = {
    x: Math.max(2, Math.min(pageWidthMm - 10, rawPos.x)),
    y: Math.max(2, Math.min(pageHeightMm - 10, rawPos.y)),
  };

  const elementType = e.dataTransfer.getData("application/x-docforge-element");
  if (elementType) {
    store.addElement(elementType, undefined, docPos.x, docPos.y);
    return;
  }

  const varName = e.dataTransfer.getData("application/x-docforge-variable");
  if (varName) {
    const selectedNode = store.selectedNode;
    if (selectedNode && selectedNode.type === "Text") {
      const currentContent = (selectedNode as any).props?.content || "";
      store.updateSelectedProps({
        props: {
          ...(selectedNode as any).props,
          content: currentContent + `{{${varName}}}`,
        },
      } as any);
    } else {
      store.addElement(
        "Text",
        {
          content: `{{${varName}}}`,
          fontSize: 12,
          fontFamily: "IBM Plex Sans Arabic",
        },
        docPos.x,
        docPos.y,
      );
    }
    return;
  }

  const assetRef = e.dataTransfer.getData("application/x-docforge-asset");
  if (assetRef) {
    const asset = store.document.assets[assetRef];
    const assetUrl = e.dataTransfer.getData("text/uri-list");
    store.addAsset(assetRef, "image");
    store.addElement(
      "Image",
      {
        assetRef,
        src: assetUrl || (asset as any)?.url || "",
        width: 40,
        height: 30,
        fit: "contain",
      },
      docPos.x,
      docPos.y,
    );
  }
}
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div
  bind:this={containerEl}
  class="relative grow overflow-hidden bg-muted/45 select-none"
  role="application"
  aria-label={m.docforge_canvas_label()}
  tabindex="0"
  onmousemove={handleMouseMove}
  onmousedown={handleMouseDown}
  onmouseup={handleMouseUp}
  onmouseleave={handleMouseUp}
  ondragover={handleDragOver}
  ondragleave={handleDragLeave}
  ondrop={handleDrop}
>
  <!-- Rulers (fixed to viewport edges) -->
  {#if store.rulersVisible}
    <RulerBar
      axis="horizontal"
      pageSizeMm={pageWidthMm}
      viewport={vp}
      offsetX={stackX}
      offsetY={activePageScreenOffsetY}
      cursorMm={cursorDocMm.x}
      containerSizePx={containerWidth}
    />
    <RulerBar
      axis="vertical"
      pageSizeMm={pageHeightMm}
      viewport={vp}
      offsetX={stackX}
      offsetY={activePageScreenOffsetY}
      cursorMm={cursorDocMm.y}
      containerSizePx={containerHeight}
    />
  {/if}

  <!-- Pure infinite viewport (no native scroll container / scrollbars) -->
  <div
    bind:this={viewportEl}
    class="canvas-viewport {isPanning ? 'cursor-grabbing' : store.activeTool === 'pan' ? 'cursor-grab' : ''}"
    style="top: {rulerOffset}px; left: {rulerOffset}px; right: 0; bottom: 0;"
  >
    <!-- Canva-style vertical page stack -->
    <div
      class="page-stack"
      style="width: {pageWidthPx}px; transform: translate({stackX}px, {stackY}px);"
    >
      {#each store.pages as page, pageIdx (page.id)}
        {@const isActivePage = pageIdx === store.activePageIndex}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class="page-wrapper"
          style="top: {pageIdx * pageStridePx}px; width: {pageWidthPx}px; z-index: {isActivePage ? 10 : 1};"
          onmousedown={() => {
            if (!isActivePage) store.setActivePage(pageIdx);
          }}
        >
          <!-- Crisp unscaled HTML Page Header Bar -->
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="page-header flex items-center justify-between px-1 text-xs select-none"
            style="height: {PAGE_HEADER_H}px; min-width: {Math.max(pageWidthPx, 180)}px;"
            onmousedown={(e: MouseEvent) => e.stopPropagation()}
          >
            <button
              type="button"
              class="font-medium transition-colors cursor-pointer {isActivePage ? 'text-foreground' : 'text-muted-foreground hover:text-foreground'}"
              onclick={() => store.setActivePage(pageIdx)}
            >
              {m.template_page_number({ num: pageIdx + 1 })}
            </button>

            <div class="flex items-center gap-1">
              {#if pageIdx > 0}
                <button
                  type="button"
                  class="h-6 w-6 inline-flex items-center justify-center rounded hover:bg-accent text-muted-foreground hover:text-foreground cursor-pointer"
                  title={m.template_page_move_prev()}
                  onclick={() => store.movePage(pageIdx, pageIdx - 1)}
                >
                  <ChevronUp size={13} />
                </button>
              {/if}
              {#if pageIdx < store.pageCount - 1}
                <button
                  type="button"
                  class="h-6 w-6 inline-flex items-center justify-center rounded hover:bg-accent text-muted-foreground hover:text-foreground cursor-pointer"
                  title={m.template_page_move_next()}
                  onclick={() => store.movePage(pageIdx, pageIdx + 1)}
                >
                  <ChevronDown size={13} />
                </button>
              {/if}
              <button
                type="button"
                class="h-6 w-6 inline-flex items-center justify-center rounded hover:bg-accent text-muted-foreground hover:text-foreground cursor-pointer"
                title={m.template_page_duplicate()}
                onclick={() => store.duplicatePage(pageIdx)}
              >
                <Clipboard size={13} />
              </button>
              {#if store.pageCount > 1}
                <button
                  type="button"
                  class="h-6 w-6 inline-flex items-center justify-center rounded hover:bg-destructive/15 text-muted-foreground hover:text-destructive cursor-pointer"
                  title={m.template_page_delete()}
                  onclick={() => store.removePage(pageIdx)}
                >
                  <Trash size={13} />
                </button>
              {/if}
              <button
                type="button"
                class="h-6 w-6 inline-flex items-center justify-center rounded hover:bg-accent text-muted-foreground hover:text-foreground cursor-pointer"
                title={m.template_page_add_tooltip()}
                onclick={() => store.addPage(pageIdx + 1)}
              >
                <Plus size={13} />
              </button>
            </div>
          </div>

          <!-- Page Paper Surface -->
          <div
            class="page-paper {isActivePage ? 'page-paper-active' : ''}"
            style="width: {pageWidthPx}px; height: {pageHeightPx}px;"
          >
            <!-- Layer 1: Native SVG viewBox scaling of canonical 1:1 content (ZERO node re-renders & ZERO compositor texture flash!) -->
            <svg
              width={pageWidthPx}
              height={pageHeightPx}
              viewBox="0 0 {basePageWidthPx} {basePageHeightPx}"
              class="block overflow-visible"
            >
              <rect
                class="page-bg"
                width={basePageWidthPx}
                height={basePageHeightPx}
                fill="transparent"
              />
              <CanvasPage
                {page}
                {store}
                pageSizePx={basePageSizePx}
                dpi={baseDpi}
              />
            </svg>

            <!-- Layer 2: Crisp 1:1 screen-space overlay (Grid, Selection handles, Snap guides) -->
            <svg
              class="page-overlay-layer"
              width={pageWidthPx}
              height={pageHeightPx}
            >
              {#if store.gridVisible}
                <GridOverlay
                  widthPx={pageWidthPx}
                  heightPx={pageHeightPx}
                  gridSizeMm={store.gridSize}
                  viewport={vp}
                />
              {/if}

              {#if isActivePage}
                <SelectionOverlay
                  bind:this={selectionOverlay}
                  {store}
                  pageSizePx={{ width: pageWidthPx, height: pageHeightPx }}
                  {pageStrideMm}
                  {pageHeightMm}
                />
              {/if}

              {#if isDragOver && isActivePage}
                <rect
                  x="0"
                  y="0"
                  width={pageWidthPx}
                  height={pageHeightPx}
                  fill="none"
                  stroke="#3b82f6"
                  stroke-width="3"
                  stroke-dasharray="8,4"
                  rx="4"
                  pointer-events="none"
                  opacity="0.5"
                />
              {/if}
            </svg>
          </div>
        </div>
      {/each}

      <!-- Crisp unscaled HTML "+ Add page" button directly below the last page -->
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="add-page-wrapper flex items-center"
        style="top: {totalStackHeightPx - ADD_PAGE_BTN_H}px; width: {pageWidthPx}px; height: {ADD_PAGE_BTN_H}px;"
        onmousedown={(e: MouseEvent) => e.stopPropagation()}
      >
        <button
          type="button"
          class="w-full h-9 inline-flex items-center justify-center gap-1.5 rounded-md border border-border bg-card/90 hover:bg-accent text-xs font-medium text-foreground transition-colors cursor-pointer shadow-xs"
          onclick={() => store.addPage()}
        >
          <Plus size={14} />
          <span>{m.template_page_add()}</span>
        </button>
      </div>
    </div>
  </div>

  <!-- HTML Overlays -->
  <FloatingActionBar
    {store}
    offsetX={stackX}
    offsetY={activePageScreenOffsetY}
    pageSizePx={{ width: pageWidthPx, height: pageHeightPx }}
    containerSize={{ width: containerWidth, height: containerHeight }}
    rulersVisible={store.rulersVisible}
  />
</div>

<style>
  .canvas-viewport {
    position: absolute;
    overflow: hidden;
    background-image: radial-gradient(
      circle,
      color-mix(in srgb, var(--color-muted-foreground) 18%, transparent) 1px,
      transparent 1px
    );
    background-size: 20px 20px;
  }

  .page-stack {
    position: absolute;
    top: 0;
    left: 0;
  }

  .page-wrapper {
    position: absolute;
    left: 0;
  }

  .page-paper {
    position: relative;
    background: #ffffff;
    border-radius: 2px;
    box-shadow: 0 2px 10px rgba(0, 0, 0, 0.08);
    outline: 1px solid var(--color-border);
    overflow: visible;
  }

  .page-paper-active {
    outline: 1.5px solid var(--color-primary);
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.11);
  }

  .page-overlay-layer {
    position: absolute;
    top: 0;
    left: 0;
    pointer-events: none;
    overflow: visible;
  }

  .add-page-wrapper {
    position: absolute;
    left: 0;
  }
</style>
