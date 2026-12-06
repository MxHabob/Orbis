import type * as XLSX from "xlsx-js-style";

export type CellStyle = Record<string, unknown>;

const BORDER_COLOR = { rgb: "CBD5E1" };
const HEADER_BORDER_COLOR = { rgb: "64748B" };

export const thinBorder = {
  top: { style: "thin", color: BORDER_COLOR },
  bottom: { style: "thin", color: BORDER_COLOR },
  left: { style: "thin", color: BORDER_COLOR },
  right: { style: "thin", color: BORDER_COLOR },
};

export const headerBorder = {
  top: { style: "thin", color: HEADER_BORDER_COLOR },
  bottom: { style: "medium", color: HEADER_BORDER_COLOR },
  left: { style: "thin", color: HEADER_BORDER_COLOR },
  right: { style: "thin", color: HEADER_BORDER_COLOR },
};

export const excelStyles = {
  titleBanner: (arabic: boolean): CellStyle => ({
    font: { name: "Arial", sz: 13, bold: true, color: { rgb: "FFFFFF" } },
    fill: { fgColor: { rgb: "1E3A5F" } },
    alignment: {
      horizontal: "center",
      vertical: "center",
      readingOrder: arabic ? 2 : 1,
    },
  }),

  subjectGroup: (index: number, arabic: boolean): CellStyle => ({
    font: { name: "Arial", sz: 11, bold: true, color: { rgb: "102A43" } },
    fill: { fgColor: { rgb: index % 2 === 0 ? "DCE7F5" : "E8EEF5" } },
    alignment: {
      horizontal: "center",
      vertical: "center",
      readingOrder: arabic ? 2 : 1,
    },
    border: thinBorder,
  }),

  identityHeader: (arabic: boolean): CellStyle => ({
    font: { name: "Arial", sz: 11, bold: true, color: { rgb: "FFFFFF" } },
    fill: { fgColor: { rgb: "2B4C7E" } },
    alignment: {
      horizontal: "center",
      vertical: "center",
      readingOrder: arabic ? 2 : 1,
    },
    border: headerBorder,
  }),

  componentHeader: (
    variant: "component" | "subtotal" | "grandTotal",
    arabic: boolean,
  ): CellStyle => {
    const fg =
      variant === "grandTotal"
        ? "D1FAE5"
        : variant === "subtotal"
          ? "DBEAFE"
          : "E2E8F0";
    const color = variant === "grandTotal" ? "065F46" : "102A43";
    return {
      font: { name: "Arial", sz: 10, bold: true, color: { rgb: color } },
      fill: { fgColor: { rgb: fg } },
      alignment: {
        horizontal: "center",
        vertical: "center",
        wrapText: true,
        readingOrder: arabic ? 2 : 1,
      },
      border: thinBorder,
    };
  },

  maxScoreCell: (
    variant: "component" | "subtotal" | "grandTotal",
  ): CellStyle => {
    const fg =
      variant === "grandTotal"
        ? "A7F3D0"
        : variant === "subtotal"
          ? "BFDBFE"
          : "FEF3C7";
    const color =
      variant === "grandTotal"
        ? "065F46"
        : variant === "subtotal"
          ? "1E3A8A"
          : "78350F";
    return {
      font: { name: "Arial", sz: 10, bold: true, color: { rgb: color } },
      fill: { fgColor: { rgb: fg } },
      alignment: { horizontal: "center", vertical: "center" },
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
        ? "ECFDF5"
        : variant === "subtotal"
          ? "F0F9FF"
          : rowIndex % 2 === 1
            ? "F8FAFC"
            : "FFFFFF";
    const textColor = variant === "grandTotal" ? "065F46" : "0F172A";
    return {
      font: {
        name: "Arial",
        sz: 10,
        bold: options?.bold ?? false,
        color: { rgb: textColor },
      },
      fill: { fgColor: { rgb: fg } },
      alignment: {
        horizontal: options?.align ?? "center",
        vertical: "center",
        wrapText: options?.wrapText ?? false,
        readingOrder: options?.arabic ? 2 : 1,
      },
      border: thinBorder,
    };
  },

  tableHeader: (arabic: boolean): CellStyle => ({
    font: { name: "Arial", sz: 11, bold: true, color: { rgb: "FFFFFF" } },
    fill: { fgColor: { rgb: "1E3A5F" } },
    alignment: {
      horizontal: "center",
      vertical: "center",
      wrapText: true,
      readingOrder: arabic ? 2 : 1,
    },
    border: headerBorder,
  }),
};

export function setCellStyle(
  sheet: XLSX.WorkSheet,
  r: number,
  c: number,
  style: CellStyle,
) {
  const ref = `${columnIndexToName(c)}${r + 1}`;
  if (!sheet[ref]) {
    sheet[ref] = { t: "s", v: "" };
  }
  sheet[ref].s = style;
}

function columnIndexToName(index: number): string {
  let n = index;
  let name = "";
  while (n >= 0) {
    name = String.fromCharCode((n % 26) + 65) + name;
    n = Math.floor(n / 26) - 1;
  }
  return name;
}
