<script lang="ts">
/**
 * SelectionOverlay — Renders selection handles, resize grips,
 * rotation handle, and rubber-band multi-select.
 *
 * Phase B enhancements:
 *   - Rotation handle (circle above element)
 *   - Rubber band selection (drag on empty canvas)
 *   - Selection outline with dashed border
 *   - Dimension label
 */
import type { EditorStore } from "../stores/editor-store.svelte";
import * as m from "#lib/paraglide/messages";
import { mmToPx, pxToMm } from "@docforge/core/canvas";
import { findNode, getPageDimensions, getPages } from "@docforge/core";
import type { SnapLine, BoundingBox, PageSetup } from "@docforge/core";
import {
  applyColumnResizeDelta,
  calcSmartResizeSnap,
  calcSmartSnap,
  computeTableColumnDividers,
} from "@docforge/core";
import SnapLinesOverlay from "./snap-lines-overlay.svelte";

let {
  store,
  pageSizePx,
  pageStrideMm = 0,
  pageHeightMm = 297,
}: {
  store: EditorStore;
  pageSizePx: { width: number; height: number };
  pageStrideMm?: number;
  pageHeightMm?: number;
} = $props();

const vp = $derived(store.viewport);
const HANDLE_SIZE = 8;
const ROTATION_OFFSET = 14; // px above the element

function resolveNodeRectPx(
  node: any,
  offsetMm: { x: number; y: number },
): { x: number; y: number; w: number; h: number } | null {
  const pos = node?.position ?? node?.props?.position;
  if (!pos) return null;

  const absXMm = (Number(pos.x) || 0) + offsetMm.x;
  const absYMm = (Number(pos.y) || 0) + offsetMm.y;
  const x = mmToPx(absXMm, vp.dpi, vp.zoom);
  const y = mmToPx(absYMm, vp.dpi, vp.zoom);

  let w: number;
  if (typeof pos.width === "string" && pos.width.endsWith("%")) {
    w = (parseFloat(pos.width) / 100) * pageSizePx.width;
  } else {
    w = mmToPx(Number(pos.width) || 50, vp.dpi, vp.zoom);
  }

  let h: number;
  if (pos.height == null) {
    h = mmToPx(20, vp.dpi, vp.zoom);
  } else if (typeof pos.height === "string" && pos.height.endsWith("%")) {
    h = (parseFloat(pos.height) / 100) * pageSizePx.height;
  } else {
    h = mmToPx(Number(pos.height) || 20, vp.dpi, vp.zoom);
  }

  // For Frame/Group containers, include visible children bounds so the selection
  // box always wraps all grouped elements even if children extend beyond frame bounds.
  if (
    node.type === "Frame" &&
    Array.isArray(node.children) &&
    node.children.length > 0
  ) {
    let minX = x;
    let minY = y;
    let maxX = x + w;
    let maxY = y + h;
    for (const child of node.children) {
      if (child?.visible === false) continue;
      const childRect = resolveNodeRectPx(child, { x: absXMm, y: absYMm });
      if (!childRect) continue;
      minX = Math.min(minX, childRect.x);
      minY = Math.min(minY, childRect.y);
      maxX = Math.max(maxX, childRect.x + childRect.w);
      maxY = Math.max(maxY, childRect.y + childRect.h);
    }
    return { x: minX, y: minY, w: maxX - minX, h: maxY - minY };
  }

  return { x, y, w, h };
}

// Compute selection bounds for each selected node
const selectionRects = $derived(
  store.selectedIds
    .map((id) => {
      const node = findNode(store.document, id);
      if (!node) return null;
      const offset = store.getAncestorOffsetMm(id);
      const rect = resolveNodeRectPx(node, offset);
      if (!rect) return null;

      const rotation = (node as any).rotation ?? 0;

      return { id, ...rect, rotation };
    })
    .filter(Boolean) as {
    id: string;
    x: number;
    y: number;
    w: number;
    h: number;
    rotation: number;
  }[],
);

// ── Drag State ───────────────────────────────────────────────
let isDragging = $state(false);
let dragHandle = $state<string | null>(null);
let dragNodeId = $state<string | null>(null);
let dragStartX = 0;
let dragStartY = 0;
let dragOrigX = 0;
let dragOrigY = 0;
let dragOrigW = 0;
let dragOrigH = 0;
let dragOrigPositions = new Map<string, { x: number; y: number }>();
let dragOtherBounds: BoundingBox[] = [];
let activeSnapLines = $state<SnapLine[]>([]);

// ── Rotation State ───────────────────────────────────────────
let isRotating = $state(false);
let rotateNodeId = $state<string | null>(null);
let rotateCenterX = 0;
let rotateCenterY = 0;
let rotateStartAngle = 0;
let rotateOrigAngle = 0;

// ── Rubber Band State ────────────────────────────────────────
let isRubberBanding = $state(false);
let rubberBandStartX = $state(0);
let rubberBandStartY = $state(0);
let rubberBandEndX = $state(0);
let rubberBandEndY = $state(0);

// ── Table Column Resize State ────────────────────────────────
let resizingColIdx = $state<number | null>(null);
let resizingColLabel = $state<string>("");

const selectedTableInfo = $derived.by(() => {
  if (selectionRects.length !== 1) return null;
  const rect = selectionRects[0]!;
  const node = findNode(store.document, rect.id) as any;
  if (!node || node.type !== "Table" || node.locked) return null;
  const props = node.props || {};
  const allCols: any[] = Array.isArray(props.columns) ? props.columns : [];
  const isRtl = (props.direction || props.style?.direction || "rtl") === "rtl";
  const dividers = computeTableColumnDividers(
    allCols,
    rect.x,
    rect.w,
    isRtl,
    vp.dpi,
    vp.zoom,
  );
  if (dividers.length === 0) return null;

  return { node, rect, allCols, dividers };
});

function startColResize(
  e: MouseEvent,
  divIdx: number,
  info: NonNullable<typeof selectedTableInfo>,
) {
  e.preventDefault();
  e.stopPropagation();
  const div = info.dividers[divIdx];
  if (!div) return;

  const startClientX = e.clientX;
  const tableWidthPx = info.rect.w;

  resizingColIdx = divIdx;
  resizingColLabel = `${div.rightPct.toFixed(1)}% | ${div.leftPct.toFixed(1)}%`;

  const onMove = (ev: MouseEvent) => {
    const result = applyColumnResizeDelta(
      info.allCols,
      div,
      ev.clientX - startClientX,
      tableWidthPx,
    );
    resizingColLabel = `${result.leftPct.toFixed(1)}% | ${result.rightPct.toFixed(1)}%`;
    store.updateNodeProps(info.node.id, {
      props: { ...(info.node.props || {}), columns: result.columns },
    } as any);
  };

  const onUp = () => {
    resizingColIdx = null;
    resizingColLabel = "";
    window.removeEventListener("mousemove", onMove);
    window.removeEventListener("mouseup", onUp);
  };

  window.addEventListener("mousemove", onMove);
  window.addEventListener("mouseup", onUp);
}

const rubberBandRect = $derived.by(() => {
  if (!isRubberBanding) return null;
  const x = Math.min(rubberBandStartX, rubberBandEndX);
  const y = Math.min(rubberBandStartY, rubberBandEndY);
  const w = Math.abs(rubberBandEndX - rubberBandStartX);
  const h = Math.abs(rubberBandEndY - rubberBandStartY);
  return { x, y, w, h };
});

// ── Drag Handlers ────────────────────────────────────────────

function startDrag(e: MouseEvent, nodeId: string, handle: string) {
  e.stopPropagation();
  e.preventDefault();
  isDragging = true;
  dragHandle = handle;
  dragNodeId = nodeId;
  store.beginLiveMove(
    handle === "move"
      ? m.shared_ui_move_elements()
      : m.shared_ui_resize_elements(),
  );
  dragStartX = e.clientX;
  dragStartY = e.clientY;

  const rect = selectionRects.find((r) => r.id === nodeId);
  if (rect) {
    dragOrigX = rect.x;
    dragOrigY = rect.y;
    dragOrigW = rect.w;
    dragOrigH = rect.h;

    // If resizing a Frame whose stored bounds don't match its visual union bounds,
    // sync the Frame's position/size to match the union bounds before scaling.
    if (handle !== "move") {
      const targetNode = findNode(store.document, nodeId);
      if (targetNode?.type === "Frame") {
        const pos =
          (targetNode as any).position ?? (targetNode as any).props?.position;
        const offset = store.getAncestorOffsetMm(nodeId);
        const rectXMm = pxToMm(rect.x, vp.dpi, vp.zoom) - offset.x;
        const rectYMm = pxToMm(rect.y, vp.dpi, vp.zoom) - offset.y;
        const rectWMm = pxToMm(rect.w, vp.dpi, vp.zoom);
        const rectHMm = pxToMm(rect.h, vp.dpi, vp.zoom);
        const curW = Number(pos?.width) || 0;
        const curH = Number(pos?.height) || 0;
        const curX = Number(pos?.x) || 0;
        const curY = Number(pos?.y) || 0;
        if (
          Math.abs(curW - rectWMm) > 0.2 ||
          Math.abs(curH - rectHMm) > 0.2 ||
          Math.abs(curX - rectXMm) > 0.2 ||
          Math.abs(curY - rectYMm) > 0.2
        ) {
          const dxMm = curX - rectXMm;
          const dyMm = curY - rectYMm;
          if (
            (Math.abs(dxMm) > 0.2 || Math.abs(dyMm) > 0.2) &&
            Array.isArray((targetNode as any).children)
          ) {
            store.moveNodes(
              (targetNode as any).children.map((c: any) => {
                const cp = c.position ?? c.props?.position ?? {};
                return {
                  id: c.id,
                  x: (Number(cp.x) || 0) + dxMm,
                  y: (Number(cp.y) || 0) + dyMm,
                };
              }),
            );
            store.moveNodes([{ id: nodeId, x: rectXMm, y: rectYMm }]);
          }
          store.updateNodeProps(nodeId, {
            position: {
              ...pos,
              x: rectXMm,
              y: rectYMm,
              width: rectWMm,
              height: rectHMm,
            },
          } as any);
        }
      }
    }
  }

  dragOrigPositions.clear();
  for (const id of store.selectedIds) {
    const node = findNode(store.document, id);
    if (!node || node.locked) continue;
    const position = (node as any).position ?? (node as any).props?.position;
    if (position) {
      dragOrigPositions.set(id, {
        x: position.x ?? 0,
        y: position.y ?? 0,
      });
    }
  }
  dragOtherBounds = collectOtherNodeBounds(new Set(store.selectedIds));

  window.addEventListener("mousemove", onDragMove);
  window.addEventListener("mouseup", onDragEnd);
  window.addEventListener("blur", onDragEnd);
}

function onDragMove(e: MouseEvent) {
  if (!isDragging || !dragNodeId) return;
  const dx = e.clientX - dragStartX;
  const dy = e.clientY - dragStartY;

  if (dragHandle === "move") {
    const rawX = pxToMm(dragOrigX + dx, vp.dpi, vp.zoom);
    const rawY = pxToMm(dragOrigY + dy, vp.dpi, vp.zoom);
    const rawW = pxToMm(dragOrigW, vp.dpi, vp.zoom);
    const rawH = pxToMm(dragOrigH, vp.dpi, vp.zoom);

    const draggedOrigX = pxToMm(dragOrigX, vp.dpi, vp.zoom);
    const draggedOrigY = pxToMm(dragOrigY, vp.dpi, vp.zoom);

    let finalX = Math.round(rawX * 10) / 10;
    let finalY = Math.round(rawY * 10) / 10;

    if (store.snapEnabled && !e.altKey) {
      const pageSetup = store.document.meta.pageSetup;
      const pageBounds: BoundingBox = {
        x: pageSetup.margins.left,
        y: pageSetup.margins.top,
        width:
          getPageW(pageSetup) -
          pageSetup.margins.left -
          pageSetup.margins.right,
        height:
          getPageH(pageSetup) -
          pageSetup.margins.top -
          pageSetup.margins.bottom,
      };
      const thresholdMm = Math.max(0.8, Math.min(4, 2.5 / vp.zoom));
      const gridMm = store.gridVisible ? store.gridSize : undefined;

      const snapResult = calcSmartSnap(
        { x: rawX, y: rawY, width: rawW, height: rawH },
        dragOtherBounds,
        pageBounds,
        thresholdMm,
        gridMm,
      );
      finalX = Math.round(snapResult.x * 10) / 10;
      finalY = Math.round(snapResult.y * 10) / 10;
      activeSnapLines = snapResult.snapLines;
    } else {
      activeSnapLines = [];
    }

    const deltaX = finalX - draggedOrigX;
    const deltaY = finalY - draggedOrigY;

    const dragOffset = store.getAncestorOffsetMm(dragNodeId);
    const updates = [];
    for (const id of store.selectedIds) {
      if (id === dragNodeId) {
        updates.push({
          id,
          x: Math.round((finalX - dragOffset.x) * 10) / 10,
          y: Math.round((finalY - dragOffset.y) * 10) / 10,
        });
      } else {
        const origPos = dragOrigPositions.get(id);
        if (origPos) {
          updates.push({
            id,
            x: Math.round((origPos.x + deltaX) * 10) / 10,
            y: Math.round((origPos.y + deltaY) * 10) / 10,
          });
        }
      }
    }
    store.moveNodes(updates);
  } else if (dragHandle) {
    let newW = dragOrigW;
    let newH = dragOrigH;
    let newX = dragOrigX;
    let newY = dragOrigY;

    if (dragHandle.includes("right")) newW = dragOrigW + dx;
    if (dragHandle.includes("left")) {
      newW = dragOrigW - dx;
      newX = dragOrigX + dx;
    }
    if (dragHandle.includes("bottom")) newH = dragOrigH + dy;
    if (dragHandle.includes("top")) {
      newH = dragOrigH - dy;
      newY = dragOrigY + dy;
    }

    // Shift key: constrain aspect ratio
    if (e.shiftKey && dragOrigW > 0 && dragOrigH > 0) {
      const ratio = dragOrigW / dragOrigH;
      if (Math.abs(dx) > Math.abs(dy)) {
        newH = newW / ratio;
      } else {
        newW = newH * ratio;
      }
    }

    let wMm = Math.max(5, Math.round(pxToMm(newW, vp.dpi, vp.zoom) * 10) / 10);
    let hMm = Math.max(5, Math.round(pxToMm(newH, vp.dpi, vp.zoom) * 10) / 10);
    let xMm = Math.round(pxToMm(newX, vp.dpi, vp.zoom) * 10) / 10;
    let yMm = Math.round(pxToMm(newY, vp.dpi, vp.zoom) * 10) / 10;

    if (store.snapEnabled && !e.altKey && !e.shiftKey) {
      const pageSetup = store.document.meta.pageSetup;
      const pageBounds: BoundingBox = {
        x: pageSetup.margins.left,
        y: pageSetup.margins.top,
        width:
          getPageW(pageSetup) -
          pageSetup.margins.left -
          pageSetup.margins.right,
        height:
          getPageH(pageSetup) -
          pageSetup.margins.top -
          pageSetup.margins.bottom,
      };
      const thresholdMm = Math.max(0.8, Math.min(4, 2.5 / vp.zoom));
      const gridMm = store.gridVisible ? store.gridSize : undefined;
      const snapped = calcSmartResizeSnap(
        { x: xMm, y: yMm, width: wMm, height: hMm },
        dragHandle,
        dragOtherBounds,
        pageBounds,
        thresholdMm,
        gridMm,
      );
      xMm = snapped.x;
      yMm = snapped.y;
      wMm = snapped.width;
      hMm = snapped.height;
      activeSnapLines = snapped.snapLines;
    } else {
      activeSnapLines = [];
    }

    store.resizeSelected(wMm, hMm);
    if (dragHandle.includes("left") || dragHandle.includes("top")) {
      const dragOffset = store.getAncestorOffsetMm(dragNodeId);
      store.moveNodes([
        {
          id: dragNodeId,
          x: Math.round((xMm - dragOffset.x) * 10) / 10,
          y: Math.round((yMm - dragOffset.y) * 10) / 10,
        },
      ]);
    }
  }
}

function onDragEnd() {
  // Check if the user dragged the element(s) onto another page in the vertical Canva stack
  if (
    dragHandle === "move" &&
    dragNodeId &&
    pageStrideMm > 0 &&
    store.pageCount > 1
  ) {
    const primary = findNode(store.document, dragNodeId);
    const primaryPos =
      (primary as any)?.props?.position ?? (primary as any)?.position;
    if (primaryPos) {
      const hMm =
        typeof primaryPos.height === "number" ? primaryPos.height : 12;
      const centerY = (primaryPos.y ?? 0) + hMm / 2;
      const absoluteY = store.activePageIndex * pageStrideMm + centerY;
      const targetPageIndex = Math.max(
        0,
        Math.min(store.pageCount - 1, Math.floor(absoluteY / pageStrideMm)),
      );
      if (targetPageIndex !== store.activePageIndex) {
        const yShift = (targetPageIndex - store.activePageIndex) * pageStrideMm;
        const updates: Array<{ id: string; x: number; y: number }> = [];
        for (const id of store.selectedIds) {
          const n = findNode(store.document, id);
          const p = (n as any)?.props?.position ?? (n as any)?.position;
          if (p) {
            const localY = Math.max(
              2,
              Math.min(
                pageHeightMm - 8,
                Math.round(((p.y ?? 0) - yShift) * 10) / 10,
              ),
            );
            updates.push({
              id,
              x: Math.round((p.x ?? 0) * 10) / 10,
              y: localY,
            });
          }
        }
        store.moveNodesToPage([...store.selectedIds], targetPageIndex, updates);
      }
    }
  }

  // Commit the drag as a single history entry
  store.commitLiveMove();
  isDragging = false;
  dragHandle = null;
  dragNodeId = null;
  activeSnapLines = [];
  window.removeEventListener("mousemove", onDragMove);
  window.removeEventListener("mouseup", onDragEnd);
  window.removeEventListener("blur", onDragEnd);
}

// ── Rotation Handlers ────────────────────────────────────────

function startRotation(
  e: MouseEvent,
  nodeId: string,
  rect: { x: number; y: number; w: number; h: number },
) {
  e.stopPropagation();
  e.preventDefault();
  isRotating = true;
  store.beginLiveMove(m.shared_ui_update_multiple_elements());
  rotateNodeId = nodeId;

  // Center of the element
  rotateCenterX = rect.x + rect.w / 2;
  rotateCenterY = rect.y + rect.h / 2;

  // Get current angle
  const node = findNode(store.document, nodeId);
  rotateOrigAngle = (node as any)?.rotation ?? 0;

  // Starting mouse angle
  const svgEl = (e.target as SVGElement).closest("svg");
  if (svgEl) {
    const svgRect = svgEl.getBoundingClientRect();
    const gEl = svgEl.querySelector("g.page-transform");
    const gRect = gEl?.getBoundingClientRect();
    const offsetX = gRect ? gRect.left - svgRect.left : 0;
    const offsetY = gRect ? gRect.top - svgRect.top : 0;
    const mouseX = e.clientX - svgRect.left - offsetX;
    const mouseY = e.clientY - svgRect.top - offsetY;
    rotateStartAngle =
      Math.atan2(mouseY - rotateCenterY, mouseX - rotateCenterX) *
      (180 / Math.PI);
  }

  window.addEventListener("mousemove", onRotateMove);
  window.addEventListener("mouseup", onRotateEnd);
  window.addEventListener("blur", onRotateEnd);
}

function onRotateMove(e: MouseEvent) {
  if (!isRotating || !rotateNodeId) return;

  const svgEl = document.querySelector(".selection-overlay")?.closest("svg");
  if (!svgEl) return;
  const svgRect = svgEl.getBoundingClientRect();
  const gEl = svgEl.querySelector("g.page-transform");
  const gRect = gEl?.getBoundingClientRect();
  const offsetX = gRect ? gRect.left - svgRect.left : 0;
  const offsetY = gRect ? gRect.top - svgRect.top : 0;
  const mouseX = e.clientX - svgRect.left - offsetX;
  const mouseY = e.clientY - svgRect.top - offsetY;

  const currentAngle =
    Math.atan2(mouseY - rotateCenterY, mouseX - rotateCenterX) *
    (180 / Math.PI);
  let delta = currentAngle - rotateStartAngle;
  let newAngle = rotateOrigAngle + delta;

  // Snap to 15° increments when shift is held
  if (e.shiftKey) {
    newAngle = Math.round(newAngle / 15) * 15;
  }

  // Normalize to 0-360
  newAngle = ((newAngle % 360) + 360) % 360;

  store.updateSelectedProps({ rotation: Math.round(newAngle * 10) / 10 });
}

function onRotateEnd() {
  store.commitLiveMove();
  isRotating = false;
  rotateNodeId = null;
  window.removeEventListener("mousemove", onRotateMove);
  window.removeEventListener("mouseup", onRotateEnd);
  window.removeEventListener("blur", onRotateEnd);
}

// ── Rubber Band Selection ────────────────────────────────────

export function startRubberBand(
  e: MouseEvent,
  canvasX: number,
  canvasY: number,
) {
  isRubberBanding = true;
  rubberBandStartX = canvasX;
  rubberBandStartY = canvasY;
  rubberBandEndX = canvasX;
  rubberBandEndY = canvasY;
  store.clearSelection();

  window.addEventListener("mousemove", onRubberBandMove);
  window.addEventListener("mouseup", onRubberBandEnd);
}

function onRubberBandMove(e: MouseEvent) {
  if (!isRubberBanding) return;
  const svgEl = document.querySelector(".selection-overlay")?.closest("svg");
  if (!svgEl) return;
  const svgRect = svgEl.getBoundingClientRect();
  const gEl = svgEl.querySelector("g.page-transform");
  const gRect = gEl?.getBoundingClientRect();
  const offsetX = gRect ? gRect.left - svgRect.left : 0;
  const offsetY = gRect ? gRect.top - svgRect.top : 0;
  rubberBandEndX = e.clientX - svgRect.left - offsetX;
  rubberBandEndY = e.clientY - svgRect.top - offsetY;
}

function onRubberBandEnd() {
  if (isRubberBanding && rubberBandRect) {
    // Find all nodes within the rubber band
    const rb = rubberBandRect;
    const page = store.activePage;
    if (page && rb.w > 4 && rb.h > 4) {
      const matchIds: string[] = [];
      for (const child of page.children) {
        if (!("position" in child) || !(child as any).position) continue;
        const pos = (child as any).position;
        const nx = mmToPx(pos.x ?? 0, vp.dpi, vp.zoom);
        const ny = mmToPx(pos.y ?? 0, vp.dpi, vp.zoom);
        const nw =
          typeof pos.width === "number"
            ? mmToPx(pos.width, vp.dpi, vp.zoom)
            : 50;
        const nh =
          typeof pos.height === "number"
            ? mmToPx(pos.height, vp.dpi, vp.zoom)
            : 20;

        // Check if element intersects with rubber band
        if (
          nx < rb.x + rb.w &&
          nx + nw > rb.x &&
          ny < rb.y + rb.h &&
          ny + nh > rb.y
        ) {
          matchIds.push(child.id);
        }
      }
      if (matchIds.length > 0) {
        for (const id of matchIds) {
          store.select(id, true); // additive selection
        }
      }
    }
  }

  isRubberBanding = false;
  window.removeEventListener("mousemove", onRubberBandMove);
  window.removeEventListener("mouseup", onRubberBandEnd);
}

// ── Helpers ──────────────────────────────────────────────────

function collectOtherNodeBounds(excludeIds: Set<string>): BoundingBox[] {
  const page = store.activePage;
  if (!page) return [];
  const bounds: BoundingBox[] = [];
  const pageSetup = store.document.meta.pageSetup;
  const pageWidth = getPageW(pageSetup);
  const pageHeight = getPageH(pageSetup);
  const pushChildBounds = (child: any, offsetX = 0, offsetY = 0) => {
    if (excludeIds.has(child.id)) return;
    const pos = child.position ?? child.props?.position;
    if (!pos) return;
    const width =
      typeof pos.width === "string" && pos.width.endsWith("%")
        ? (Number.parseFloat(pos.width) / 100) * pageWidth
        : Number(pos.width) || 50;
    const height =
      pos.height == null
        ? 20
        : typeof pos.height === "string" && pos.height.endsWith("%")
          ? (Number.parseFloat(pos.height) / 100) * pageHeight
          : Number(pos.height) || 20;
    bounds.push({
      x: (Number(pos.x) || 0) + offsetX,
      y: (Number(pos.y) || 0) + offsetY,
      width,
      height,
    });
  };

  for (const child of page.children) {
    if (
      store.activeGroupId &&
      child.id === store.activeGroupId &&
      "children" in child &&
      Array.isArray((child as any).children)
    ) {
      const gPos = (child as any).position ?? (child as any).props?.position;
      const gx = Number(gPos?.x) || 0;
      const gy = Number(gPos?.y) || 0;
      for (const grandChild of (child as any).children) {
        pushChildBounds(grandChild, gx, gy);
      }
      continue;
    }
    pushChildBounds(child, 0, 0);
  }
  return bounds;
}

function getPageW(setup: PageSetup): number {
  return getPageDimensions(
    setup.size,
    setup.orientation,
    setup.width,
    setup.height,
  ).width;
}

function getPageH(setup: PageSetup): number {
  return getPageDimensions(
    setup.size,
    setup.orientation,
    setup.width,
    setup.height,
  ).height;
}

// Handle positions for a rect
function getHandles(r: { x: number; y: number; w: number; h: number }) {
  const hs = HANDLE_SIZE / 2;
  return [
    { id: "top-left", cx: r.x - hs, cy: r.y - hs, cursor: "nwse-resize" },
    {
      id: "top-center",
      cx: r.x + r.w / 2 - hs,
      cy: r.y - hs,
      cursor: "ns-resize",
    },
    {
      id: "top-right",
      cx: r.x + r.w - hs,
      cy: r.y - hs,
      cursor: "nesw-resize",
    },
    {
      id: "middle-left",
      cx: r.x - hs,
      cy: r.y + r.h / 2 - hs,
      cursor: "ew-resize",
    },
    {
      id: "middle-right",
      cx: r.x + r.w - hs,
      cy: r.y + r.h / 2 - hs,
      cursor: "ew-resize",
    },
    {
      id: "bottom-left",
      cx: r.x - hs,
      cy: r.y + r.h - hs,
      cursor: "nesw-resize",
    },
    {
      id: "bottom-center",
      cx: r.x + r.w / 2 - hs,
      cy: r.y + r.h - hs,
      cursor: "ns-resize",
    },
    {
      id: "bottom-right",
      cx: r.x + r.w - hs,
      cy: r.y + r.h - hs,
      cursor: "nwse-resize",
    },
  ];
}
</script>

<g class="selection-overlay" pointer-events="all">
  {#each selectionRects as rect (rect.id)}
    <!-- Selection outline (dashed border) -->
    <rect
      x={rect.x}
      y={rect.y}
      width={rect.w}
      height={rect.h}
      fill="none"
      stroke="#3b82f6"
      stroke-width="1"
      stroke-dasharray="4,3"
      pointer-events="none"
    />

    <!-- Move area (the entire selected element) -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    {#if store.editingNodeId !== rect.id}
      <rect
        x={rect.x}
        y={rect.y}
        width={rect.w}
        height={rect.h}
        fill="transparent"
        class="cursor-move"
        onmousedown={(e) => startDrag(e, rect.id, "move")}
        ondblclick={(e) => {
          const node = findNode(store.document, rect.id);
          if (!node) return;
          if (
            node.type === "Frame" &&
            "children" in node &&
            Array.isArray((node as any).children) &&
            (node as any).children.length > 0
          ) {
            e.preventDefault();
            e.stopPropagation();
            const children = (node as any).children as any[];
            let targetChild = children[0];

            const svgEl = (e.currentTarget as SVGElement).closest("svg");
            const gEl = svgEl?.querySelector("g.page-transform");
            const baseRect = (gEl ?? svgEl)?.getBoundingClientRect();
            if (baseRect) {
              const localX = pxToMm(
                e.clientX - baseRect.left - rect.x,
                vp.dpi,
                vp.zoom,
              );
              const localY = pxToMm(
                e.clientY - baseRect.top - rect.y,
                vp.dpi,
                vp.zoom,
              );
              for (let i = children.length - 1; i >= 0; i--) {
                const c = children[i];
                const cp = c.position ?? c.props?.position;
                if (!cp) continue;
                const cx = Number(cp.x) || 0;
                const cy = Number(cp.y) || 0;
                const cw = Number(cp.width) || 50;
                const ch = Number(cp.height) || 20;
                if (
                  localX >= cx &&
                  localX <= cx + cw &&
                  localY >= cy &&
                  localY <= cy + ch
                ) {
                  targetChild = c;
                  break;
                }
              }
            }

            store.enterGroup(node.id);
            store.select(targetChild.id, false, true);
            return;
          }
          if (node.type === "Text" && store.editingNodeId !== rect.id) {
            e.preventDefault();
            store.editingNodeId = rect.id;
          }
        }}
      />
    {/if}

    <!-- Dimension label (above rotation handle) -->
    <text
      x={rect.x + rect.w / 2}
      y={rect.y - ROTATION_OFFSET - 6}
      text-anchor="middle"
      fill="#3b82f6"
      font-size="9"
      font-family="monospace"
      pointer-events="none"
    >
      {(pxToMm(rect.w, vp.dpi, vp.zoom)).toFixed(1)} × {(pxToMm(rect.h, vp.dpi, vp.zoom)).toFixed(1)}
    </text>

    <!-- Rotation handle -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <g class="rotation-handle-group" pointer-events="all">
      <!-- Connection line -->
      <line
        x1={rect.x + rect.w / 2}
        y1={rect.y}
        x2={rect.x + rect.w / 2}
        y2={rect.y - ROTATION_OFFSET}
        stroke="#3b82f6"
        stroke-width="1"
        stroke-dasharray="2,2"
        pointer-events="none"
      />
      <!-- Rotation circle -->
      <circle
        cx={rect.x + rect.w / 2}
        cy={rect.y - ROTATION_OFFSET}
        r="5"
        fill="white"
        stroke="#3b82f6"
        stroke-width="1.5"
        style="cursor: url('data:image/svg+xml;utf8,<svg xmlns=%22http://www.w3.org/2000/svg%22 width=%2224%22 height=%2224%22 viewBox=%220 0 24 24%22><path d=%22M21 12a9 9 0 1 1-9-9%22 fill=%22none%22 stroke=%22%233b82f6%22 stroke-width=%222%22/><path d=%22M12 3l3 3-3 3%22 fill=%22none%22 stroke=%22%233b82f6%22 stroke-width=%222%22/></svg>') 12 12, crosshair;"
        onmousedown={(e) => startRotation(e, rect.id, rect)}
      />
      {#if rect.rotation}
        <text
          x={rect.x + rect.w / 2 + 12}
          y={rect.y - ROTATION_OFFSET + 3}
          fill="#3b82f6"
          font-size="8"
          font-family="monospace"
          pointer-events="none"
        >
          {rect.rotation}°
        </text>
      {/if}
    </g>

    <!-- Resize handles -->
    {#each getHandles(rect) as handle (handle.id)}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <rect
        x={handle.cx}
        y={handle.cy}
        width={HANDLE_SIZE}
        height={HANDLE_SIZE}
        rx="1.5"
        fill="white"
        stroke="#3b82f6"
        stroke-width="1.5"
        class="cursor-{handle.cursor}"
        onmousedown={(e) => startDrag(e, rect.id, handle.id)}
      />
    {/each}
  {/each}

  <!-- Direct on-canvas Table Column Resize Handles -->
  {#if selectedTableInfo}
    {@const info = selectedTableInfo}
    {#each info.dividers as div, di (di)}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <g class="group cursor-col-resize" pointer-events="all">
        <line
          x1={div.x}
          y1={info.rect.y}
          x2={div.x}
          y2={info.rect.y + info.rect.h}
          stroke={resizingColIdx === di ? "#2563eb" : "transparent"}
          stroke-width={resizingColIdx === di ? 2 : 1}
          pointer-events="none"
        />
        <rect
          x={div.x - 4}
          y={info.rect.y}
          width="8"
          height={info.rect.h}
          fill="transparent"
          style="cursor: col-resize;"
          onmousedown={(e) => startColResize(e, di, info)}
        />
        <rect
          x={div.x - 2.5}
          y={info.rect.y + 4}
          width="5"
          height="14"
          rx="2.5"
          fill={resizingColIdx === di ? "#2563eb" : "#3b82f6"}
          stroke="white"
          stroke-width="1"
          opacity={resizingColIdx === di ? 1 : 0.75}
          style="cursor: col-resize;"
          onmousedown={(e) => startColResize(e, di, info)}
        />
      </g>
    {/each}
    {#if resizingColIdx !== null && info.dividers[resizingColIdx]}
      {@const activeDiv = info.dividers[resizingColIdx]!}
      <g transform="translate({activeDiv.x}, {info.rect.y - 22})" pointer-events="none">
        <rect x="-42" y="0" width="84" height="16" rx="4" fill="#1e293b" />
        <text x="0" y="8" text-anchor="middle" dominant-baseline="central" fill="white" font-size="9" font-family="monospace">
          {resizingColLabel}
        </text>
      </g>
    {/if}
  {/if}

  <!-- Rubber band selection rectangle -->
  {#if isRubberBanding && rubberBandRect}
    <rect
      x={rubberBandRect.x}
      y={rubberBandRect.y}
      width={rubberBandRect.w}
      height={rubberBandRect.h}
      fill="rgba(59, 130, 246, 0.08)"
      stroke="#3b82f6"
      stroke-width="1"
      stroke-dasharray="4,2"
      pointer-events="none"
    />
  {/if}

  <!-- Snap lines -->
  {#if isDragging && activeSnapLines.length > 0}
    <SnapLinesOverlay snapLines={activeSnapLines} viewport={vp} />
  {/if}
</g>
