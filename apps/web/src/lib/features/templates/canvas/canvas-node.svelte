<script lang="ts">
import { untrack } from "svelte";
import * as m from "#lib/paraglide/messages";
import CanvasNode from "./canvas-node.svelte";
/**
 * CanvasNode — Recursive node renderer for the SVG canvas.
 * Renders each node type (Text, Image, Shape, Frame, Barcode, QR, etc.)
 * at canonical 1:1 scale (zoom = 1). Zoom scaling is applied atomically on
 * the GPU compositor layer by CanvasRoot, so zooming triggers ZERO node
 * re-renders and ZERO <foreignObject> size glitches.
 */
import type { TemplateNode } from "@docforge/core";
import {
  computeTableColumnPositions,
  computeTableRowMetrics,
  expandDynamicSlotsForCanvas,
  resolveCellAlignment,
  resolveSupportedFontFamily,
} from "@docforge/core";
import { mmToPx } from "@docforge/core/canvas";
import type { EditorStore } from "../stores/editor-store.svelte";
import { resolveTemplateColor } from "../template-brand";
import { resolveDocumentUrl } from "#lib/features/documents/queries";

let {
  node,
  store,
  pageSizePx,
  dpi = 96,
}: {
  node: TemplateNode;
  store: EditorStore;
  pageSizePx: { width: number; height: number };
  dpi?: number;
} = $props();

const isSelected = $derived(store.selectedIds.includes(node.id));
const isVisible = $derived(node.visible !== false);
const opacity = $derived(node.opacity ?? 1);

// Position calculation (mm → canonical 1:1 px at `dpi`)
const pos = $derived(getNodePosition());
const x = $derived(pos.x);
const y = $derived(pos.y);
const w = $derived(pos.w);
const h = $derived(pos.h);

function getNodePosition() {
  const position =
    "props" in node && node.props && "position" in node.props
      ? (node.props as any).position
      : (node as any).position;
  if (!position) {
    return { x: 0, y: 0, w: pageSizePx.width, h: mmToPx(20, dpi, 1) };
  }

  const px = mmToPx(position.x ?? 0, dpi, 1);
  const py = mmToPx(position.y ?? 0, dpi, 1);

  let pw: number;
  if (typeof position.width === "string" && position.width.endsWith("%")) {
    pw = (parseFloat(position.width) / 100) * pageSizePx.width;
  } else {
    pw = mmToPx(Number(position.width) || 50, dpi, 1);
  }

  let ph: number;
  if (position.height == null) {
    ph = mmToPx(20, dpi, 1); // auto-height default
  } else if (
    typeof position.height === "string" &&
    position.height.endsWith("%")
  ) {
    ph = (parseFloat(position.height) / 100) * pageSizePx.height;
  } else {
    ph = mmToPx(Number(position.height) || 20, dpi, 1);
  }

  return { x: px, y: py, w: pw, h: ph };
}

// Click handler → select this node
function handleClick(e: MouseEvent) {
  e.stopPropagation();
  if (isEditing) return;
  store.select(node.id, e.ctrlKey || e.metaKey, e.altKey);
}

// ── Inline Text Editing ──────────────────────────────────────
const isEditing = $derived(store.editingNodeId === node.id);
const nodeProps = $derived("props" in node ? (node as any).props || {} : {});
let editEl: HTMLTextAreaElement | undefined = $state();
let editDraft = $state("");

$effect(() => {
  if (isEditing) {
    editDraft = untrack(() => nodeProps.content ?? "");
  }
});

function focusEditable(element: HTMLTextAreaElement) {
  element.focus();
  element.select();
}

function handleDoubleClick(e: MouseEvent) {
  const enclosingGroupId = store.getEnclosingGroupId(node.id);
  if (enclosingGroupId && store.activeGroupId !== enclosingGroupId) {
    e.stopPropagation();
    store.enterGroup(enclosingGroupId);
    store.select(node.id, false, true);
    return;
  }
  if (
    node.type === "Frame" &&
    "children" in node &&
    (node as any).children?.length > 0
  ) {
    e.stopPropagation();
    store.enterGroup(node.id);
    store.select((node as any).children[0].id, false, true);
    return;
  }
  if (node.type !== "Text") return;
  e.stopPropagation();
  if (isEditing) return;
  e.preventDefault();
  editDraft = nodeProps.content ?? "";
  store.editingNodeId = node.id;
}

function commitEdit() {
  if (!isEditing) return;
  if (editDraft !== (nodeProps.content ?? "")) {
    store.updateNodeProps(node.id, {
      props: { ...nodeProps, content: editDraft },
    });
  }
  store.editingNodeId = null;
}

function handleEditKeydown(e: KeyboardEvent) {
  if (e.key === "Escape") {
    e.preventDefault();
    editDraft = nodeProps.content ?? "";
    store.editingNodeId = null;
  } else if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
    e.preventDefault();
    commitEdit();
  }
  // Stop propagation to prevent canvas shortcuts
  e.stopPropagation();
}

// Parse text content into segments: literal text and variable expressions
type ContentSegment =
  | { type: "text"; value: string }
  | { type: "variable"; key: string };
function parseContentSegments(content: string): ContentSegment[] {
  const segments: ContentSegment[] = [];
  const regex = /\{\{([^}]+)\}\}/g;
  let lastIndex = 0;
  let match;
  while ((match = regex.exec(content)) !== null) {
    if (match.index > lastIndex) {
      segments.push({
        type: "text",
        value: content.slice(lastIndex, match.index),
      });
    }
    segments.push({ type: "variable", key: match[1]!.trim() });
    lastIndex = regex.lastIndex;
  }
  if (lastIndex < content.length) {
    segments.push({ type: "text", value: content.slice(lastIndex) });
  }
  return segments;
}

const textSegments = $derived(
  node.type === "Text" && nodeProps.content
    ? parseContentSegments(nodeProps.content)
    : [],
);

// ── Table Layout Derivation (canonical 1:1 px via @docforge/core) ───
const tableLayout = $derived.by(() => {
  if (node.type !== "Table") return null;
  const rawCols = (nodeProps.columns as any[]) || [];
  const hasDynamicColumns = Boolean(nodeProps.columnsSource);
  const style = nodeProps.style || {};
  const isRtl = (nodeProps.direction || style.direction || "rtl") === "rtl";
  const effectiveCols = expandDynamicSlotsForCanvas(rawCols, isRtl);
  const colPositions = computeTableColumnPositions(
    effectiveCols,
    w,
    isRtl,
    dpi,
    1,
  );
  if (colPositions.length === 0) return null;

  const showHeader = nodeProps.showHeader !== false;
  const showTotals =
    nodeProps.showTotals === true ||
    colPositions.some((cp) => (cp.col as any).total);
  const showGrid = nodeProps.showGrid !== false;
  const showBorder = nodeProps.showBorder !== false;

  const metrics = computeTableRowMetrics(
    style,
    h,
    showHeader,
    showTotals,
    dpi,
    1,
  );

  return {
    cols: colPositions.map((cp) => cp.col),
    colPositions,
    isRtl,
    hasDynamicColumns,
    columnsSource: nodeProps.columnsSource as string | undefined,
    showHeader,
    showTotals,
    showGrid,
    showBorder,
    headerH: metrics.headerH,
    rowH: metrics.rowH,
    totalsH: metrics.totalsH,
    numRows: metrics.numRows,
    headerBgColor: resolveTemplateColor(style.headerBgColor || "#0f172a"),
    headerTextColor: resolveTemplateColor(style.headerTextColor || "#ffffff"),
    rowBgColor: resolveTemplateColor(style.rowBgColor || "#ffffff"),
    alternateRowBgColor: resolveTemplateColor(
      style.altRowBgColor || style.alternateRowBgColor || "#f8fafc",
    ),
    borderColor: resolveTemplateColor(style.borderColor || "#cbd5e1"),
    borderWidth: style.borderWidth ?? 0.75,
    headerFontSize: metrics.headerFontSize,
    headerFontWeight: style.headerFontWeight || "bold",
    fontSize: metrics.fontSize,
    fontWeight: style.fontWeight || "normal",
    textColor: resolveTemplateColor(style.textColor || "#1e293b"),
    fontFamily: resolveSupportedFontFamily(style.fontFamily),
    padding: metrics.padding,
  };
});

function getCellDisplayText(
  col: any,
  rowIdx: number,
  runtimeRows?: any[],
): string {
  if (col.isDynamicSlotPlaceholder) return "—";
  const field = col.field || col.key || "";
  if (runtimeRows && runtimeRows[rowIdx]) {
    const val = runtimeRows[rowIdx][field];
    return val != null ? String(val) : "";
  }
  const f = field.toLowerCase();
  if (f === "seq" || f === "index" || f === "#") return String(rowIdx + 1);
  if (!field) return "—";
  return `{{${field}}}`;
}

function getTotalDisplayText(col: any): string {
  const totalType = col.totalType || col.total;
  if (totalType && totalType !== "none") {
    if (totalType === "label")
      return (
        col.totalLabel ||
        col.total_label ||
        col.headerAr ||
        m.template_inspector_total_label()
      );
    return `Σ (${totalType})`;
  }
  if (col.totalLabel || col.total_label)
    return col.totalLabel || col.total_label;
  return "—";
}
</script>

{#if isVisible}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <g
    data-node-id={node.id}
    data-node-type={node.type}
    opacity={opacity}
    transform="translate({x}, {y}){node.rotation ? ` rotate(${node.rotation} ${w/2} ${h/2})` : ''}"
    onclick={handleClick}
    ondblclick={handleDoubleClick}
    class="cursor-pointer"
    style="outline: none;"
  >
    {#if node.type === "Text"}
      <!-- Text Node -->
      <foreignObject width={w} height={h} class="overflow-visible">
        {#if isEditing}
          <!-- Inline edit mode -->
          <textarea
            xmlns="http://www.w3.org/1999/xhtml"
            bind:this={editEl}
            bind:value={editDraft}
            use:focusEditable
            onblur={commitEdit}
            onkeydown={handleEditKeydown}
            style="
              width: {w}px;
              height: {h}px;
              font-size: {mmToPx((nodeProps.fontSize ?? 12) * 0.352778, dpi, 1)}px;
              font-family: '{resolveSupportedFontFamily(nodeProps.fontFamily)}', 'Noto Sans Arabic', sans-serif;
              font-weight: {nodeProps.fontWeight === 'bold' ? 700 : nodeProps.fontWeight === 'light' ? 300 : nodeProps.fontWeight || 400};
              font-style: {nodeProps.fontStyle || 'normal'};
              text-decoration: {nodeProps.textDecoration || 'none'};
              color: {resolveTemplateColor(nodeProps.color || '#000000')};
              text-align: {nodeProps.textAlign || 'start'};
              direction: {nodeProps.direction === 'auto' ? 'inherit' : nodeProps.direction || 'inherit'};
              line-height: {nodeProps.lineHeight || 1.4};
              letter-spacing: {nodeProps.letterSpacing || 0}px;
              text-transform: {nodeProps.textTransform || 'none'};
              white-space: pre-wrap;
              overflow-wrap: break-word;
              resize: none;
              border: none;
              padding: 0;
              margin: 0;
              outline: 2px solid #3b82f6;
              outline-offset: 1px;
              border-radius: 2px;
              background: {nodeProps.backgroundColor || 'transparent'};
              caret-color: {resolveTemplateColor(nodeProps.color || '#000000')};
              cursor: text;
              box-sizing: border-box;
            "
          ></textarea>
        {:else}
          <!-- Display mode -->
          <div
            xmlns="http://www.w3.org/1999/xhtml"
            style="
              width: {w}px;
              height: {h}px;
              font-size: {mmToPx((nodeProps.fontSize ?? 12) * 0.352778, dpi, 1)}px;
              font-family: '{resolveSupportedFontFamily(nodeProps.fontFamily)}', 'Noto Sans Arabic', sans-serif;
              font-weight: {nodeProps.fontWeight === 'bold' ? 700 : nodeProps.fontWeight === 'light' ? 300 : nodeProps.fontWeight || 400};
              font-style: {nodeProps.fontStyle || 'normal'};
              text-decoration: {nodeProps.textDecoration || 'none'};
              color: {resolveTemplateColor(nodeProps.color || '#000000')};
              text-align: {nodeProps.textAlign || 'start'};
              direction: {nodeProps.direction === 'auto' ? 'inherit' : nodeProps.direction || 'inherit'};
              line-height: {nodeProps.lineHeight || 1.4};
              letter-spacing: {nodeProps.letterSpacing || 0}px;
              text-transform: {nodeProps.textTransform || 'none'};
              background: {nodeProps.backgroundColor || 'transparent'};
              display: {nodeProps.maxLines ? '-webkit-box' : 'flex'};
              flex-direction: column;
              justify-content: {nodeProps.verticalAlign === 'center' ? 'center' : nodeProps.verticalAlign === 'bottom' ? 'flex-end' : 'flex-start'};
              overflow: {nodeProps.overflow === 'visible' ? 'visible' : 'hidden'};
              -webkit-line-clamp: {nodeProps.maxLines || 'unset'};
              -webkit-box-orient: vertical;
              word-wrap: break-word;
              white-space: pre-wrap;
              padding: 0;
              margin: 0;
            "
          >
            <span style="display: inline;">{#each textSegments as seg, i (i)}{#if seg.type === "variable"}<span style="background: #dbeafe; color: #1d4ed8; border-radius: 3px; padding: 0 3px; font-size: 0.85em; font-weight: 600; white-space: nowrap;">{`{{${seg.key}}}`}</span>{:else}{seg.value}{/if}{/each}{#if textSegments.length === 0}{nodeProps.content || ""}{/if}</span>
          </div>
        {/if}
      </foreignObject>

    {:else if node.type === "Image"}
      <!-- Image Node -->
      {@const expression = nodeProps.expression || (nodeProps.src?.startsWith("{{") ? nodeProps.src : "")}
      {@const currentSrc = nodeProps.src && !nodeProps.src.startsWith("{{") ? nodeProps.src : nodeProps.fallbackSrc}
      {#if currentSrc}
        {#await resolveDocumentUrl(currentSrc, nodeProps.assetRef) then resolvedSrc}
          <image
            href={resolvedSrc}
            width={w}
            height={h}
            preserveAspectRatio={nodeProps.fit === "cover" ? "xMidYMid slice" : nodeProps.fit === "fill" ? "none" : "xMidYMid meet"}
          />
          {#if nodeProps.borderWidth > 0}
            <rect
              width={w}
              height={h}
              rx={mmToPx(nodeProps.borderRadius ?? 0, dpi, 1)}
              fill="none"
              stroke={nodeProps.borderColor || "#000000"}
              stroke-width={nodeProps.borderWidth}
            />
          {/if}
        {:catch error}
          {@const _imageError = console.error("Failed to load template image:", error)}
          <rect width={w} height={h} fill="#f1f5f9" stroke="#cbd5e1" stroke-width="1" stroke-dasharray="4,2" rx="2" />
        {/await}
      {:else}
        <!-- Image placeholder -->
        <rect width={w} height={h} fill="#f1f5f9" stroke="#cbd5e1" stroke-width="1" stroke-dasharray="4,2" rx="2" />
        <text x={w/2} y={h/2} text-anchor="middle" dominant-baseline="central" fill="#94a3b8" font-size="10">{expression || "📷"}</text>
      {/if}

    {:else if node.type === "Shape"}
      <!-- Shape Node -->
      {@const shapeType = nodeProps.shapeType || nodeProps.shape}
      {@const fill = resolveTemplateColor(nodeProps.fill || nodeProps.fillColor || "transparent")}
      {@const stroke = resolveTemplateColor(nodeProps.stroke || nodeProps.strokeColor || "#000")}
      {#if shapeType === "circle" || shapeType === "ellipse"}
        <ellipse
          cx={w / 2}
          cy={h / 2}
          rx={w / 2}
          ry={h / 2}
          fill={fill}
          stroke={stroke}
          stroke-width={nodeProps.strokeWidth || 1}
        />
      {:else if shapeType === "line"}
        <line x1="0" y1={h / 2} x2={w} y2={h / 2} stroke={stroke} stroke-width={nodeProps.strokeWidth || 1} />
      {:else}
        <rect
          width={w}
          height={h}
          rx={mmToPx(shapeType === "rounded-rect" ? (nodeProps.borderRadius ?? 4) : (nodeProps.borderRadius ?? 0), dpi, 1)}
          fill={fill}
          stroke={stroke}
          stroke-width={nodeProps.strokeWidth || 1}
        />
      {/if}

    {:else if node.type === "Separator"}
      <!-- Separator -->
      {#if nodeProps.direction === "vertical"}
        <line x1={w / 2} y1="0" x2={w / 2} y2={h} stroke={resolveTemplateColor(nodeProps.color || "#d1d5db")} stroke-width={nodeProps.thickness || 0.5} />
      {:else}
        <line x1="0" y1={h / 2} x2={w} y2={h / 2} stroke={resolveTemplateColor(nodeProps.color || "#d1d5db")} stroke-width={nodeProps.thickness || 0.5} />
      {/if}

    {:else if node.type === "Spacer"}
      <!-- Spacer (invisible but selectable) -->
      <rect width={w} height={h} fill="transparent" />

    {:else if node.type === "Barcode"}
      <!-- Barcode placeholder -->
      <rect width={w} height={h} fill="white" stroke="#e2e8f0" stroke-width="1" rx="2" />
      <g transform="translate(4, 2)">
        {#each Array(12) as _, i (i)}
          <rect x={i * ((w - 8) / 12)} y="0" width={((w - 8) / 12) * 0.6} height={h - 10} fill="#000" />
        {/each}
      </g>
      <text x={w / 2} y={h - 2} text-anchor="middle" fill="#374151" font-size="7" font-family="monospace">
        {nodeProps.data || "BARCODE"}
      </text>

    {:else if node.type === "QRCode"}
      <!-- QR Code placeholder -->
      <rect width={w} height={h} fill="white" stroke="#e2e8f0" stroke-width="1" rx="2" />
      <rect x={w * 0.15} y={h * 0.15} width={w * 0.7} height={h * 0.7} fill="#1a1a2e" rx="2" />
      <rect x={w * 0.2} y={h * 0.2} width={w * 0.15} height={h * 0.15} fill="white" rx="1" />
      <rect x={w * 0.65} y={h * 0.2} width={w * 0.15} height={h * 0.15} fill="white" rx="1" />
      <rect x={w * 0.2} y={h * 0.65} width={w * 0.15} height={h * 0.15} fill="white" rx="1" />

    {:else if node.type === "Table"}
      {#if tableLayout}
        {@const tbl = tableLayout}
        <!-- Table container background -->
        <rect width={w} height={h} fill={tbl.rowBgColor} />

        <!-- Header Row -->
        {#if tbl.showHeader}
          <rect x="0" y="0" width={w} height={tbl.headerH} fill={tbl.headerBgColor} />
          {#each tbl.colPositions as cp, i (cp.col.id || i)}
            {@const c = cp.col as any}
            {@const align = resolveCellAlignment(c.headerAlignment || c.alignment || c.align, tbl.isRtl, "center")}
            {#if c.isDynamicSlotPlaceholder}
              <rect x={cp.x} y="0" width={cp.width} height={tbl.headerH} fill="rgba(59, 130, 246, 0.08)" />
            {/if}
            <foreignObject x={cp.x} y="0" width={cp.width} height={tbl.headerH}>
              <div
                xmlns="http://www.w3.org/1999/xhtml"
                dir={tbl.isRtl ? "rtl" : "ltr"}
                style="width:100%;height:100%;display:flex;align-items:center;justify-content:{align.justifyContent};padding:0 {tbl.padding}px;overflow:hidden;box-sizing:border-box;"
              >
                <span
                  style="width:100%;text-align:{align.textAlign};color:{tbl.headerTextColor};font-size:{tbl.headerFontSize}px;font-weight:{tbl.headerFontWeight};font-family:'{tbl.fontFamily}','Noto Sans Arabic',sans-serif;line-height:1.2;white-space:pre-wrap;word-break:break-word;"
                >{c.headerAr || c.header || c.key || c.field}</span>
              </div>
            </foreignObject>
          {/each}
        {/if}

        <!-- Data Rows -->
        {#each Array(tbl.numRows) as _, ri (ri)}
          {@const rowY = tbl.headerH + ri * tbl.rowH}
          {#if ri % 2 === 1}
            <rect x="0" y={rowY} width={w} height={tbl.rowH} fill={tbl.alternateRowBgColor} />
          {/if}
          {#each tbl.colPositions as cp, i (cp.col.id || i)}
            {@const c = cp.col as any}
            {@const align = resolveCellAlignment(c.alignment || c.align, tbl.isRtl, tbl.isRtl ? "start" : "center")}
            <foreignObject x={cp.x} y={rowY} width={cp.width} height={tbl.rowH}>
              <div
                xmlns="http://www.w3.org/1999/xhtml"
                dir={tbl.isRtl ? "rtl" : "ltr"}
                style="width:100%;height:100%;display:flex;align-items:center;justify-content:{align.justifyContent};padding:0 {tbl.padding}px;overflow:hidden;box-sizing:border-box;"
              >
                <span
                  style="width:100%;text-align:{align.textAlign};color:{c.textColor || tbl.textColor};font-size:{tbl.fontSize}px;font-weight:{c.fontWeight || tbl.fontWeight};font-family:'{tbl.fontFamily}','Noto Sans Arabic',sans-serif;line-height:1.2;white-space:pre-wrap;word-break:break-word;"
                >{getCellDisplayText(c, ri, nodeProps.rows)}</span>
              </div>
            </foreignObject>
          {/each}
          {#if tbl.showGrid}
            <line x1="0" y1={rowY + tbl.rowH} x2={w} y2={rowY + tbl.rowH} stroke={tbl.borderColor} stroke-width={tbl.borderWidth} />
          {/if}
        {/each}

        <!-- Totals Row -->
        {#if tbl.showTotals}
          {@const totY = tbl.headerH + tbl.numRows * tbl.rowH}
          <rect x="0" y={totY} width={w} height={tbl.totalsH} fill="#f1f5f9" />
          {#each tbl.colPositions as cp, i (cp.col.id || i)}
            {@const c = cp.col as any}
            {@const align = resolveCellAlignment(c.alignment || c.align, tbl.isRtl, tbl.isRtl ? "start" : "center")}
            <foreignObject x={cp.x} y={totY} width={cp.width} height={tbl.totalsH}>
              <div
                xmlns="http://www.w3.org/1999/xhtml"
                dir={tbl.isRtl ? "rtl" : "ltr"}
                style="width:100%;height:100%;display:flex;align-items:center;justify-content:{align.justifyContent};padding:0 {tbl.padding}px;overflow:hidden;box-sizing:border-box;"
              >
                <span
                  style="width:100%;text-align:{align.textAlign};color:#0f172a;font-size:{tbl.fontSize}px;font-weight:bold;font-family:'{tbl.fontFamily}','Noto Sans Arabic',sans-serif;line-height:1.2;white-space:pre-wrap;word-break:break-word;"
                >{getTotalDisplayText(c)}</span>
              </div>
            </foreignObject>
          {/each}
          {#if tbl.showGrid}
            <line x1="0" y1={totY} x2={w} y2={totY} stroke={tbl.borderColor} stroke-width={tbl.borderWidth} />
          {/if}
        {/if}

        <!-- Vertical Grid Dividers -->
        {#if tbl.showGrid}
          {#each tbl.colPositions.slice(1) as cp, i (cp.col.id || i)}
            <line x1={cp.x} y1="0" x2={cp.x} y2={h} stroke={tbl.borderColor} stroke-width={tbl.borderWidth} />
          {/each}
        {/if}

        <!-- Outer Border -->
        {#if tbl.showBorder}
          <rect x="0" y="0" width={w} height={h} fill="none" stroke={tbl.borderColor} stroke-width={tbl.borderWidth} />
        {/if}

        <!-- Dynamic Columns Indicator Badge (editor hint) -->
        {#if tbl.hasDynamicColumns}
          <g transform="translate(6, {h - 20})" opacity="0.85">
            <rect x="0" y="0" width="118" height="16" rx="3" fill="#eff6ff" stroke="#3b82f6" stroke-width="0.75" stroke-dasharray="2 2" />
            <text x="59" y="8" text-anchor="middle" dominant-baseline="central" fill="#1d4ed8" font-size="8.5" font-weight="600" font-family="'Noto Sans Arabic', sans-serif">
              ⚡ {tbl.columnsSource}
            </text>
          </g>
        {/if}
      {:else}
        <!-- Fallback empty table placeholder -->
        <rect width={w} height={h} fill="white" stroke="#d1d5db" stroke-width="1" />
        <text x={w / 2} y={h / 2} text-anchor="middle" dominant-baseline="central" fill="#94a3b8" font-size="9">
          {m.template_inspector_empty_table_placeholder()}
        </text>
      {/if}

    {:else if node.type === "Frame" || node.type === "Grid" || node.type === "Repeater" || node.type === "Conditional" || node.type === "Header" || node.type === "Footer"}
      {@const frameBg = nodeProps.backgroundColor && nodeProps.backgroundColor !== "transparent" ? resolveTemplateColor(nodeProps.backgroundColor) : "transparent"}
      {@const frameBorder = nodeProps.borderColor && nodeProps.borderColor !== "transparent" ? resolveTemplateColor(nodeProps.borderColor) : ((nodeProps.borderWidth ?? 0) > 0 ? "#cbd5e1" : "transparent")}
      <!-- Container: render border then children -->
      <rect
        width={w}
        height={h}
        rx={mmToPx(nodeProps.borderRadius ?? 0, dpi, 1)}
        fill={frameBg}
        stroke={frameBorder}
        stroke-width={nodeProps.borderWidth || 0}
      />

      <!-- Render children recursively -->
      {#if "children" in node && Array.isArray((node as any).children)}
        {#each (node as any).children as child (child.id)}
          <CanvasNode node={child} {store} {pageSizePx} {dpi} />
        {/each}
      {/if}

    {:else if node.type === "PageBreak"}
      <line x1="0" y1="0" x2={w} y2="0" stroke="#f59e0b" stroke-width="1" stroke-dasharray="6,3" />
      <text x="4" y="10" fill="#b45309" font-size="8">{m.shared_ui_element_page_break()}</text>

    {:else if node.type === "Watermark"}
      <text
        x={w / 2}
        y={h / 2}
        text-anchor="middle"
        dominant-baseline="central"
        fill={nodeProps.color || "#64748b"}
        opacity={nodeProps.opacity ?? 0.15}
        font-size={mmToPx((nodeProps.fontSize || 48) * 0.352778, dpi, 1)}
        transform="rotate({nodeProps.rotation || -35} {w / 2} {h / 2})"
      >{nodeProps.text || "WATERMARK"}</text>

    {:else if node.type === "ComponentRef"}
      <rect width={w} height={h} fill="#eff6ff" stroke="#60a5fa" stroke-width="1" stroke-dasharray="4,2" />
      <text x={w / 2} y={h / 2} text-anchor="middle" dominant-baseline="central" fill="#2563eb" font-size="8">
        {nodeProps.componentId || "—"}
      </text>

    {:else}
      <!-- Unknown node type fallback -->
      <rect width={w} height={h} fill="#fef3c7" stroke="#f59e0b" stroke-width="1" stroke-dasharray="3,2" rx="2" />
      <text x={w / 2} y={h / 2} text-anchor="middle" dominant-baseline="central" fill="#92400e" font-size="9">
        {node.type}
      </text>
    {/if}
  </g>
{/if}
