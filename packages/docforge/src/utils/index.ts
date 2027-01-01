export {
  containsArabic,
  detectDirection,
  formatArabicNumber,
  toArabicNumerals,
  toArabicOrdinal,
  toWesternNumerals,
} from "./arabic";
export { darken, hexToRgb, lighten, rgbToHex, withOpacity } from "./color";
export { generateNodeId, generateUUID, resetIdCounter } from "./id-generator";
export {
  mmToPt,
  mmToPx,
  ptToMm,
  ptToPx,
  pxToMm,
  pxToPt,
} from "./mm-conversion";
export {
  getPageDimensions,
  getPrintableArea,
  PAGE_SIZES,
  SHEET_SIZES,
  isSheetSize,
  type PageDimensions,
} from "./page-sizes";
export {
  applyStyleToSelection,
  mergeAdjacentRuns,
  normalizeTextRuns,
  runsToPlainText,
  syncRunsWithContent,
  type TextSpanStylePatch,
} from "./rich-text";
