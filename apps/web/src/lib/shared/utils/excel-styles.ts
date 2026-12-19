import type ExcelJS from "exceljs";

export type CellStyle = Partial<ExcelJS.Style>;

const BORDER_COLOR = { argb: "FFCBD5E1" };
const HEADER_BORDER_COLOR = { argb: "FF64748B" };

export const thinBorder: Partial<ExcelJS.Borders> = {
  top: { style: "thin", color: BORDER_COLOR },
  bottom: { style: "thin", color: BORDER_COLOR },
  left: { style: "thin", color: BORDER_COLOR },
  right: { style: "thin", color: BORDER_COLOR },
};

export const headerBorder: Partial<ExcelJS.Borders> = {
  top: { style: "thin", color: HEADER_BORDER_COLOR },
  bottom: { style: "medium", color: HEADER_BORDER_COLOR },
  left: { style: "thin", color: HEADER_BORDER_COLOR },
  right: { style: "thin", color: HEADER_BORDER_COLOR },
};

export const excelStyles = {
  titleBanner: (_arabic: boolean): CellStyle => ({
    font: { name: "Arial", size: 13, bold: true, color: { argb: "FFFFFFFF" } },
    fill: {
      type: "pattern",
      pattern: "solid",
      fgColor: { argb: "FF1E3A5F" },
    },
    alignment: {
      horizontal: "center",
      vertical: "middle",
    },
  }),

  subjectGroup: (index: number, _arabic: boolean): CellStyle => ({
    font: { name: "Arial", size: 11, bold: true, color: { argb: "FF102A43" } },
    fill: {
      type: "pattern",
      pattern: "solid",
      fgColor: { argb: index % 2 === 0 ? "FFDCE7F5" : "FFE8EEF5" },
    },
    alignment: {
      horizontal: "center",
      vertical: "middle",
    },
    border: thinBorder,
  }),

  identityHeader: (_arabic: boolean): CellStyle => ({
    font: { name: "Arial", size: 11, bold: true, color: { argb: "FFFFFFFF" } },
    fill: {
      type: "pattern",
      pattern: "solid",
      fgColor: { argb: "FF2B4C7E" },
    },
    alignment: {
      horizontal: "center",
      vertical: "middle",
    },
    border: headerBorder,
  }),

  componentHeader: (
    variant: "component" | "subtotal" | "grandTotal",
    _arabic: boolean,
  ): CellStyle => {
    const fg =
      variant === "grandTotal"
        ? "FFD1FAE5"
        : variant === "subtotal"
          ? "FFDBEAFE"
          : "FFE2E8F0";
    const color = variant === "grandTotal" ? "FF065F46" : "FF102A43";
    return {
      font: { name: "Arial", size: 10, bold: true, color: { argb: color } },
      fill: { type: "pattern", pattern: "solid", fgColor: { argb: fg } },
      alignment: {
        horizontal: "center",
        vertical: "middle",
        wrapText: true,
      },
      border: thinBorder,
    };
  },

  maxScoreCell: (
    variant: "component" | "subtotal" | "grandTotal",
  ): CellStyle => {
    const fg =
      variant === "grandTotal"
        ? "FFA7F3D0"
        : variant === "subtotal"
          ? "FFBFDBFE"
          : "FFFEF3C7";
    const color =
      variant === "grandTotal"
        ? "FF065F46"
        : variant === "subtotal"
          ? "FF1E3A8A"
          : "FF78350F";
    return {
      font: { name: "Arial", size: 10, bold: true, color: { argb: color } },
      fill: { type: "pattern", pattern: "solid", fgColor: { argb: fg } },
      alignment: { horizontal: "center", vertical: "middle" },
      border: headerBorder,
    };
  },

  dataCell: (
    rowIndex: number,
    options?: {
      align?: "left" | "center" | "right";
      bold?: boolean;
      variant?: "default" | "subtotal" | "grandTotal";
      arabic?: boolean;
      wrapText?: boolean;
    },
  ): CellStyle => {
    const variant = options?.variant ?? "default";
    const fg =
      variant === "grandTotal"
        ? "FFECFDF5"
        : variant === "subtotal"
          ? "FFF0F9FF"
          : rowIndex % 2 === 1
            ? "FFF8FAFC"
            : "FFFFFFFF";
    const textColor = variant === "grandTotal" ? "FF065F46" : "FF0F172A";
    return {
      font: {
        name: "Arial",
        size: 10,
        bold: options?.bold ?? false,
        color: { argb: textColor },
      },
      fill: { type: "pattern", pattern: "solid", fgColor: { argb: fg } },
      alignment: {
        horizontal: options?.align ?? "center",
        vertical: "middle",
        wrapText: options?.wrapText ?? false,
      },
      border: thinBorder,
    };
  },

  tableHeader: (_arabic: boolean): CellStyle => ({
    font: { name: "Arial", size: 11, bold: true, color: { argb: "FFFFFFFF" } },
    fill: {
      type: "pattern",
      pattern: "solid",
      fgColor: { argb: "FF1E3A5F" },
    },
    alignment: {
      horizontal: "center",
      vertical: "middle",
      wrapText: true,
    },
    border: headerBorder,
  }),
};

/**
 * Applies a style to a 0-indexed (r, c) cell on an ExcelJS Worksheet.
 */
export function setCellStyle(
  sheet: ExcelJS.Worksheet,
  r: number,
  c: number,
  style: CellStyle,
) {
  const cell = sheet.getCell(r + 1, c + 1);
  if (style.font) cell.font = style.font;
  if (style.fill) cell.fill = style.fill;
  if (style.alignment) cell.alignment = style.alignment;
  if (style.border) cell.border = style.border;
  if (style.numFmt) cell.numFmt = style.numFmt;
}

export function columnIndexToName(index: number): string {
  let n = index;
  let name = "";
  while (n >= 0) {
    name = String.fromCharCode((n % 26) + 65) + name;
    n = Math.floor(n / 26) - 1;
  }
  return name;
}

export function encodeCellRef(r: number, c: number): string {
  return `${columnIndexToName(c)}${r + 1}`;
}

export function unwrapExcelCellValue(
  value: ExcelJS.CellValue,
): string | number | boolean | Date | null {
  if (value === null || value === undefined) return null;
  if (
    typeof value === "string" ||
    typeof value === "number" ||
    typeof value === "boolean" ||
    value instanceof Date
  ) {
    return value;
  }
  if (typeof value === "object") {
    if ("result" in value) {
      return unwrapExcelCellValue((value.result as ExcelJS.CellValue) ?? null);
    }
    if ("richText" in value && Array.isArray(value.richText)) {
      return value.richText.map((part) => part.text).join("");
    }
    if ("text" in value && typeof value.text === "string") {
      return value.text;
    }
    if ("error" in value) {
      return null;
    }
  }
  return String(value);
}
