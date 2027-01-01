// ═══════════════════════════════════════════════════════════════
// @docforge/core — Public API
//
// Standalone document template engine.
// Zero external dependencies. Zero Orbis dependencies.
//
// Usage:
//   import { createDocument, createNode, evaluateExpression } from "@docforge/core";
//   import type { TemplateDocument, TextNode } from "@docforge/core/model";
// ═══════════════════════════════════════════════════════════════

// ── Canvas Utilities ──────────────────────────────────────────
export * from "./canvas";
export type {
  DataFieldSchema,
  DataFilter,
  DataResolver,
  FilterCondition,
  OrgVars,
  SystemVars,
} from "./data";
// ── Data Binding ─────────────────────────────────────────────
export { createFullContext } from "./data";
// ── Editor State ─────────────────────────────────────────────
export { EditorState } from "./editor";

export type { DataContext, FormatterFn, Token } from "./expression";
// ── Expression Engine ────────────────────────────────────────
export {
  evaluateCondition,
  evaluateExpression,
  extractVariableRefs,
  getAvailableFormatters,
  getFormatter,
  parseExpression,
  registerFormatter,
  resolvePath,
} from "./expression";
// ── Model Types ──────────────────────────────────────────────
export type {
  AssetReference,
  AssetType,
  BarcodeFormat,
  BarcodeNode,
  BaseNode,
  ComponentRefNode,
  ConditionalNode,
  DocumentMeta,
  FooterNode,
  FrameNode,
  GridNode,
  HeaderNode,
  ImageNode,
  NodeType,
  Orientation,
  PageBreakNode,
  PageNode,
  PageSetup,
  PageSize,
  Position,
  PositionMode,
  QRCodeNode,
  RepeaterNode,
  SeparatorNode,
  ShapeNode,
  SpacerNode,
  Spacing,
  StyleDefinition,
  TableCell,
  TableColumn,
  TableColumnOverride,
  TableNode,
  TableRow,
  TemplateDocument,
  TemplateNode,
  TextNode,
  TextSpan,
  ThemeDefinition,
  VariableDefinition,
  VariableType,
  WatermarkNode,
} from "./model";
export {
  DOCUMENT_SCHEMA_VERSION,
  getPages,
  getPrimaryPage,
  hasPosition,
  isContainerNode,
  isContentNode,
} from "./model";
export type {
  FillOrder,
  MultiUpConfig,
  MultiUpLayout,
  SheetSize,
  SlotPosition,
} from "./multi-up";
// ── Multi-Up Layout ──────────────────────────────────────────
export {
  computeMultiUpLayout,
  computeTotalSheets,
  createDefaultMultiUpConfig,
  layoutLabel,
  layoutLabelAr,
  suggestLayouts,
} from "./multi-up";
// ── Operations ───────────────────────────────────────────────
export {
  addNode,
  cloneNode,
  createDocument,
  createNode,
  findNode,
  findNodePath,
  moveNode,
  removeNode,
  updateNodeProps,
  walkNodes,
} from "./operations";
export type { DataSchema, DataSchemaProperty } from "./schema";
// ── Schema Validation ────────────────────────────────────────
export { validateBindings } from "./schema";
export type { DocumentDiff } from "./serialization";
// ── Serialization ────────────────────────────────────────────
export {
  deserializeDocument,
  diffDocuments,
  serializeDocument,
} from "./serialization";

export type { PageDimensions } from "./utils";
// ── Utilities ────────────────────────────────────────────────
export {
  containsArabic,
  darken,
  detectDirection,
  formatArabicNumber,
  generateNodeId,
  generateUUID,
  applyStyleToSelection,
  getPageDimensions,
  getPrintableArea,
  hexToRgb,
  lighten,
  mergeAdjacentRuns,
  mmToPt,
  mmToPx,
  normalizeTextRuns,
  PAGE_SIZES,
  SHEET_SIZES,
  isSheetSize,
  ptToMm,
  ptToPx,
  pxToMm,
  pxToPt,
  rgbToHex,
  runsToPlainText,
  syncRunsWithContent,
  toArabicNumerals,
  toArabicOrdinal,
  toWesternNumerals,
  withOpacity,
  type TextSpanStylePatch,
} from "./utils";
export type { ValidationIssue, ValidationResult } from "./validation";
// ── Validation ───────────────────────────────────────────────
export { validateDocument } from "./validation";

// ── Supported Engine Fonts ───────────────────────────────────
export {
  DEFAULT_FONT_FAMILY,
  resolveSupportedFontFamily,
  SUPPORTED_FONT_FAMILIES,
} from "./fonts";
export type { SupportedFontOption } from "./fonts";

// ── Table Layout, Resize & Presets ───────────────────────────
export {
  applyColumnResizeDelta,
  computeTableColumnDividers,
  computeTableColumnPositions,
  computeTableRowMetrics,
  createDynamicSlotColumn,
  distributeColumnWidthsEqual,
  expandDynamicSlotsForCanvas,
  getTableStylePreset,
  PT_TO_MM,
  resolveCellAlignment,
  resolveTableColumnWidths,
  summarizeColumnWidths,
  TABLE_STYLE_PRESETS,
} from "./table";
export type {
  ExpandedCanvasColumn,
  ResolvedCellAlignment,
  TableColumnDivider,
  TableColumnEntry,
  TableColumnPosition,
  TableRowMetrics,
  TableStylePreset,
  TableStylePresetId,
} from "./table";
