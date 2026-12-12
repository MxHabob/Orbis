// ═══════════════════════════════════════════════════════════════
// @docforge/core — Reusable Table Layout, Alignment & Preset Engine
//
// Pure, framework-agnostic table geometry, RTL/LTR alignment,
// interactive column resize math, and style presets.
// Mirrors `docforge-engine` Rust layout rules 1:1.
// ═══════════════════════════════════════════════════════════════

import { mmToPx } from "../canvas/mm-px-transform";
import { DEFAULT_FONT_FAMILY } from "../fonts";
import type { TableColumn, TableNode } from "../model";

export const PT_TO_MM = 0.3527777778;

export interface TableColumnEntry<T extends TableColumn = TableColumn> {
  col: T;
  origIdx: number;
}

export interface TableColumnPosition<T extends TableColumn = TableColumn> {
  x: number;
  width: number;
  col: T;
  origIdx: number;
}

export interface TableColumnDivider {
  x: number;
  leftOrigIdx: number;
  rightOrigIdx: number;
  leftPct: number;
  rightPct: number;
}

export interface ResolvedCellAlignment {
  textAlign: "left" | "center" | "right";
  justifyContent: "flex-start" | "center" | "flex-end";
}

export interface TableRowMetrics {
  headerH: number;
  rowH: number;
  totalsH: number;
  numRows: number;
  padding: number;
  headerFontSize: number;
  fontSize: number;
}

export type TableStylePresetId = "official" | "modern" | "minimal" | "striped";

export interface TableStylePreset {
  id: TableStylePresetId;
  style: NonNullable<TableNode["props"]["style"]>;
}

export const TABLE_STYLE_PRESETS: Record<TableStylePresetId, TableStylePreset> =
  {
    official: {
      id: "official",
      style: {
        headerBgColor: "#e5e5e5",
        headerTextColor: "#111111",
        rowBgColor: "#ffffff",
        altRowBgColor: "#ffffff",
        borderColor: "#222222",
        borderWidth: 0.5,
        textColor: "#111111",
        headerFontWeight: "bold",
        fontFamily: DEFAULT_FONT_FAMILY,
      },
    },
    modern: {
      id: "modern",
      style: {
        headerBgColor: "#1e3a8a",
        headerTextColor: "#ffffff",
        rowBgColor: "#ffffff",
        altRowBgColor: "#f8fafc",
        borderColor: "#cbd5e1",
        borderWidth: 0.6,
        textColor: "#0f172a",
        headerFontWeight: "bold",
        fontFamily: DEFAULT_FONT_FAMILY,
      },
    },
    minimal: {
      id: "minimal",
      style: {
        headerBgColor: "#f1f5f9",
        headerTextColor: "#0f172a",
        rowBgColor: "#ffffff",
        altRowBgColor: "#ffffff",
        borderColor: "#e2e8f0",
        borderWidth: 0.5,
        textColor: "#334155",
        headerFontWeight: "bold",
        fontFamily: DEFAULT_FONT_FAMILY,
      },
    },
    striped: {
      id: "striped",
      style: {
        headerBgColor: "#0f172a",
        headerTextColor: "#ffffff",
        rowBgColor: "#ffffff",
        altRowBgColor: "#f1f5f9",
        borderColor: "#cbd5e1",
        borderWidth: 0.5,
        textColor: "#1e293b",
        headerFontWeight: "bold",
        fontFamily: DEFAULT_FONT_FAMILY,
      },
    },
  };

export function getTableStylePreset(
  presetId: TableStylePresetId,
): NonNullable<TableNode["props"]["style"]> {
  return { ...TABLE_STYLE_PRESETS[presetId].style };
}

/**
 * Resolves visible column widths in pixels for a given table box width.
 * Supports `%`, `mm`, numeric mm, and `auto` columns, scaling proportionally
 * so total width always fits `tableWidthPx`.
 */
export function resolveTableColumnWidths(
  visibleCols: readonly TableColumn[],
  tableWidthPx: number,
  dpi = 96,
  zoom = 1,
): number[] {
  if (visibleCols.length === 0) return [];
  const rawWidths: number[] = [];
  let remainingW = tableWidthPx;
  let autoCount = 0;

  for (const col of visibleCols) {
    const wVal = col.width;
    if (typeof wVal === "string" && wVal.endsWith("%")) {
      const cw = (parseFloat(wVal) / 100) * tableWidthPx;
      rawWidths.push(cw);
      remainingW -= cw;
    } else if (typeof wVal === "string" && wVal.endsWith("mm")) {
      const cw = mmToPx(parseFloat(wVal), dpi, zoom);
      rawWidths.push(cw);
      remainingW -= cw;
    } else if (typeof wVal === "number") {
      const cw = mmToPx(wVal, dpi, zoom);
      rawWidths.push(cw);
      remainingW -= cw;
    } else {
      rawWidths.push(-1);
      autoCount++;
    }
  }

  const autoW = autoCount > 0 ? Math.max(remainingW / autoCount, 12) : 0;
  let widths = rawWidths.map((v) => (v === -1 ? autoW : v));
  const sumW = widths.reduce((a, b) => a + b, 0);
  if (sumW > 0 && Math.abs(sumW - tableWidthPx) > 0.5) {
    const scale = tableWidthPx / sumW;
    widths = widths.map((v) => v * scale);
  }
  return widths;
}

/**
 * Computes each visible column's X offset and pixel width, respecting RTL/LTR order.
 */
export function computeTableColumnPositions<T extends TableColumn>(
  allCols: readonly T[],
  tableWidthPx: number,
  isRtl: boolean,
  dpi = 96,
  zoom = 1,
): TableColumnPosition<T>[] {
  const visibleEntries: TableColumnEntry<T>[] = allCols
    .map((col, origIdx) => ({ col, origIdx }))
    .filter((item) => item.col?.isVisible !== false);

  if (visibleEntries.length === 0) return [];

  const widths = resolveTableColumnWidths(
    visibleEntries.map((e) => e.col),
    tableWidthPx,
    dpi,
    zoom,
  );

  const positions: TableColumnPosition<T>[] = [];
  if (isRtl) {
    let currentX = tableWidthPx;
    for (let i = 0; i < visibleEntries.length; i++) {
      const entry = visibleEntries[i]!;
      const cw = widths[i]!;
      currentX -= cw;
      positions.push({
        x: currentX,
        width: cw,
        col: entry.col,
        origIdx: entry.origIdx,
      });
    }
  } else {
    let currentX = 0;
    for (let i = 0; i < visibleEntries.length; i++) {
      const entry = visibleEntries[i]!;
      const cw = widths[i]!;
      positions.push({
        x: currentX,
        width: cw,
        col: entry.col,
        origIdx: entry.origIdx,
      });
      currentX += cw;
    }
  }
  return positions;
}

/**
 * Computes interactive divider positions between adjacent visible columns
 * for direct on-canvas column resizing.
 */
export function computeTableColumnDividers(
  allCols: readonly TableColumn[],
  tableX: number,
  tableWidthPx: number,
  isRtl: boolean,
  dpi = 96,
  zoom = 1,
): TableColumnDivider[] {
  const visibleEntries = allCols
    .map((col, origIdx) => ({ col, origIdx }))
    .filter((item) => item.col?.isVisible !== false);

  if (visibleEntries.length < 2 || tableWidthPx <= 0) return [];

  const widths = resolveTableColumnWidths(
    visibleEntries.map((e) => e.col),
    tableWidthPx,
    dpi,
    zoom,
  );

  const dividers: TableColumnDivider[] = [];
  if (isRtl) {
    let cursorX = tableX + tableWidthPx;
    for (let i = 0; i < visibleEntries.length - 1; i++) {
      cursorX -= widths[i]!;
      dividers.push({
        x: cursorX,
        leftOrigIdx: visibleEntries[i + 1]!.origIdx,
        rightOrigIdx: visibleEntries[i]!.origIdx,
        leftPct: (widths[i + 1]! / tableWidthPx) * 100,
        rightPct: (widths[i]! / tableWidthPx) * 100,
      });
    }
  } else {
    let cursorX = tableX;
    for (let i = 0; i < visibleEntries.length - 1; i++) {
      cursorX += widths[i]!;
      dividers.push({
        x: cursorX,
        leftOrigIdx: visibleEntries[i]!.origIdx,
        rightOrigIdx: visibleEntries[i + 1]!.origIdx,
        leftPct: (widths[i]! / tableWidthPx) * 100,
        rightPct: (widths[i + 1]! / tableWidthPx) * 100,
      });
    }
  }
  return dividers;
}

/**
 * Applies a horizontal drag delta (in px) to a pair of adjacent columns,
 * returning an updated columns array with `%` widths rounded to 0.1%.
 */
export function applyColumnResizeDelta<T extends TableColumn>(
  allCols: readonly T[],
  divider: Pick<
    TableColumnDivider,
    "leftOrigIdx" | "rightOrigIdx" | "leftPct" | "rightPct"
  >,
  deltaPx: number,
  tableWidthPx: number,
  minPctCap = 4,
): { columns: T[]; leftPct: number; rightPct: number } {
  const dxPct = tableWidthPx > 0 ? (deltaPx / tableWidthPx) * 100 : 0;
  const totalPairPct = divider.leftPct + divider.rightPct;
  const minPct = Math.min(minPctCap, totalPairPct / 2);

  const newLeft = Math.max(
    minPct,
    Math.min(totalPairPct - minPct, divider.leftPct + dxPct),
  );
  const newRight = totalPairPct - newLeft;

  const roundedLeft = Math.round(newLeft * 10) / 10;
  const roundedRight = Math.round(newRight * 10) / 10;

  const columns = allCols.map((col, idx) => {
    if (idx === divider.leftOrigIdx) {
      return { ...col, width: `${roundedLeft}%` };
    }
    if (idx === divider.rightOrigIdx) {
      return { ...col, width: `${roundedRight}%` };
    }
    return col;
  });

  return { columns, leftPct: newLeft, rightPct: newRight };
}

/**
 * Distributes widths equally across all visible columns as `%` values.
 */
export function distributeColumnWidthsEqual<T extends TableColumn>(
  allCols: readonly T[],
): T[] {
  const visibleCount = allCols.filter((c) => c.isVisible !== false).length;
  if (visibleCount === 0) return [...allCols];
  const each = Math.round((100 / visibleCount) * 10) / 10;
  return allCols.map((c) =>
    c.isVisible === false ? c : { ...c, width: `${each}%` },
  );
}

/**
 * Summarizes fixed percentage total and auto-sized column count.
 */
export function summarizeColumnWidths(allCols: readonly TableColumn[]): {
  fixedPct: number;
  autoCount: number;
} {
  let fixedPct = 0;
  let autoCount = 0;
  for (const c of allCols) {
    if (c.isVisible === false) continue;
    if (typeof c.width === "string" && c.width.trim().endsWith("%")) {
      fixedPct += parseFloat(c.width) || 0;
    } else if (!c.width || c.width === "auto") {
      autoCount += 1;
    }
  }
  return { fixedPct: Math.round(fixedPct * 10) / 10, autoCount };
}

/**
 * Resolves cell horizontal alignment (`start`, `end`, `left`, `right`, `center`)
 * to physical CSS `textAlign` and flexbox `justifyContent`, respecting RTL/LTR.
 */
export function resolveCellAlignment(
  rawAlign: string | undefined,
  isRtl: boolean,
  fallback = "center",
): ResolvedCellAlignment {
  const a = (rawAlign || fallback).toLowerCase();
  let textAlign: "left" | "center" | "right";
  if (a === "center") {
    textAlign = "center";
  } else if (a === "left") {
    textAlign = "left";
  } else if (a === "right") {
    textAlign = "right";
  } else if (a === "end") {
    textAlign = isRtl ? "left" : "right";
  } else {
    textAlign = isRtl ? "right" : "left";
  }

  const justifyContent: "flex-start" | "center" | "flex-end" =
    textAlign === "center"
      ? "center"
      : textAlign === "right"
        ? isRtl
          ? "flex-start"
          : "flex-end"
        : isRtl
          ? "flex-end"
          : "flex-start";

  return { textAlign, justifyContent };
}

/**
 * Computes canonical 1:1 pixel row/header/font/padding metrics for a table,
 * matching the Rust `docforge-engine` layout rules.
 */
export function computeTableRowMetrics(
  style:
    | (NonNullable<TableNode["props"]["style"]> & { headerHeight?: number })
    | undefined,
  tableHeightPx: number,
  showHeader: boolean,
  showTotals: boolean,
  dpi = 96,
  zoom = 1,
): TableRowMetrics {
  const headerFontSizePt = Number(style?.headerFontSize ?? 9);
  const fontSizePt = Number(style?.fontSize ?? 8.5);
  const paddingPt = Number(style?.padding ?? 3.5);
  const headerHPt = style?.headerHeight
    ? Number(style.headerHeight)
    : Math.max(headerFontSizePt * 1.35 + paddingPt * 2, 22);
  const rowHPt = Number(style?.rowHeight ?? 20);

  const headerH = showHeader ? mmToPx(headerHPt * PT_TO_MM, dpi, zoom) : 0;
  const rowH = mmToPx(rowHPt * PT_TO_MM, dpi, zoom);
  const totalsH = showTotals ? rowH : 0;

  const availableH = Math.max(0, tableHeightPx - headerH - totalsH);
  const numRows = Math.max(
    1,
    Math.min(12, Math.floor(availableH / Math.max(rowH, 4))),
  );

  return {
    headerH,
    rowH,
    totalsH,
    numRows,
    padding: mmToPx(paddingPt * PT_TO_MM, dpi, zoom),
    headerFontSize: mmToPx(headerFontSizePt * PT_TO_MM, dpi, zoom),
    fontSize: mmToPx(fontSizePt * PT_TO_MM, dpi, zoom),
  };
}

export interface ExpandedCanvasColumn extends TableColumn {
  isDynamicSlotPlaceholder?: boolean;
  slotOrigIdx?: number;
}

/**
 * Expands any `kind: "dynamic-slot"` columns into `previewCount` generic
 * placeholder columns for design-time canvas rendering.
 * Contains zero hardcoded domain names — works for any institution or report type.
 */
export function expandDynamicSlotsForCanvas(
  columns: readonly TableColumn[],
  isRtl = true,
): ExpandedCanvasColumn[] {
  const result: ExpandedCanvasColumn[] = [];

  columns.forEach((col, origIdx) => {
    if (col.kind !== "dynamic-slot") {
      result.push({
        ...col,
        isDynamicSlotPlaceholder: false,
        slotOrigIdx: origIdx,
      });
      return;
    }
    if (col.isVisible === false) return;

    const count = Math.max(1, Math.min(12, Math.round(col.previewCount ?? 3)));
    let sliceWidth: number | string | undefined;
    if (typeof col.width === "string" && col.width.trim().endsWith("%")) {
      const totalPct = parseFloat(col.width);
      if (Number.isFinite(totalPct) && totalPct > 0) {
        sliceWidth = `${Math.round((totalPct / count) * 100) / 100}%`;
      }
    } else if (
      typeof col.width === "string" &&
      col.width.trim().endsWith("mm")
    ) {
      const totalMm = parseFloat(col.width);
      if (Number.isFinite(totalMm) && totalMm > 0) {
        sliceWidth = `${Math.round((totalMm / count) * 100) / 100}mm`;
      }
    } else if (typeof col.width === "number" && col.width > 0) {
      sliceWidth = Math.round((col.width / count) * 100) / 100;
    }

    for (let i = 0; i < count; i++) {
      const n = i + 1;
      result.push({
        kind: "static",
        header: `Col ${n}`,
        headerAr: isRtl ? `عمود ${n}` : `Col ${n}`,
        field: "",
        width: sliceWidth,
        alignment: col.alignment ?? "center",
        headerAlignment: col.headerAlignment ?? "center",
        fontWeight: col.fontWeight,
        textColor: col.textColor,
        isVisible: true,
        isDynamicSlotPlaceholder: true,
        slotOrigIdx: origIdx,
      });
    }
  });

  return result;
}

/**
 * Ensures a `dynamic-slot` column exists when `columnsSource` is enabled.
 */
export function createDynamicSlotColumn(
  overrides: Partial<TableColumn> = {},
): TableColumn {
  return {
    kind: "dynamic-slot",
    previewCount: 4,
    header: "Dynamic Columns",
    headerAr: "أعمدة ديناميكية",
    field: "$dynamic",
    width: "35%",
    alignment: "center",
    headerAlignment: "center",
    isVisible: true,
    ...overrides,
  };
}
