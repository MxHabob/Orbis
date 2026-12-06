import {
  downloadBlob,
  saveExportedFile,
  type RevealDownloadedLocation,
} from "./download";
import { getLocale } from "$lib/paraglide/runtime";

/**
 * Data export utilities for tables and reports.
 * Provides unified, styled Excel (.xlsx) export plus legacy CSV/JSON helpers.
 */

export interface ExportColumn<T = any> {
  header: string;
  accessor: (item: T) => string | number | null | undefined;
  align?: "left" | "center" | "right";
  width?: number;
}

export interface ExportExcelOptions {
  title?: string;
  sheetName?: string;
  includeRowNumber?: boolean;
  dateStamp?: string;
}

/**
 * Builds a clean, OS-safe, human-readable filename from descriptive segments.
 */
export function buildExportFilename(
  parts: Array<string | null | undefined>,
  extension?: string,
): string {
  const cleaned = parts
    .map((part) =>
      String(part ?? "")
        .trim()
        .replace(/[\\/:*?"<>|\u0000-\u001f]+/g, "-")
        .replace(/\s+/g, "-")
        .replace(/-+/g, "-")
        .replace(/^-|-$/g, ""),
    )
    .filter(Boolean)
    .join("-");
  const base = cleaned || "orbis-export";
  return extension ? `${base}.${extension.replace(/^\./, "")}` : base;
}

/**
 * Exports data array to a styled, RTL-aware Orbis Excel (.xlsx) workbook.
 */
export async function exportToExcel<T>(
  filename: string,
  data: T[],
  columns: ExportColumn<T>[],
  options: ExportExcelOptions = {},
): Promise<boolean> {
  if (!data || data.length === 0) return false;

  const {
    title,
    sheetName = "Data",
    includeRowNumber = true,
    dateStamp = new Date().toISOString().slice(0, 10),
  } = options;
  const arabic = getLocale() === "ar";

  const [XLSX, { excelStyles, setCellStyle }] = await Promise.all([
    import("xlsx-js-style"),
    import("./excel-styles"),
  ]);

  const effectiveColumns: ExportColumn<T>[] = includeRowNumber
    ? [
        {
          header: "#",
          accessor: () => "",
          align: "center",
          width: 6,
        },
        ...columns,
      ]
    : columns;

  const headers = effectiveColumns.map((col) => col.header);
  const aoa: unknown[][] = [];
  const headerRowIndex = title ? 1 : 0;

  if (title) {
    aoa.push([title]);
  }
  aoa.push(headers);

  for (let i = 0; i < data.length; i++) {
    const item = data[i]!;
    const rowValues: unknown[] = new Array(effectiveColumns.length);
    for (let c = 0; c < effectiveColumns.length; c++) {
      rowValues[c] =
        includeRowNumber && c === 0
          ? i + 1
          : (effectiveColumns[c]!.accessor(item) ?? "");
    }
    aoa.push(rowValues);
  }

  const wb = XLSX.utils.book_new();
  wb.Workbook = { Views: [{ RTL: arabic }] };
  const ws = XLSX.utils.aoa_to_sheet(aoa);

  if (title && headers.length > 1) {
    ws["!merges"] = [{ s: { r: 0, c: 0 }, e: { r: 0, c: headers.length - 1 } }];
  }

  ws["!cols"] = effectiveColumns.map((col, c) => {
    if (col.width) return { wch: col.width };
    let maxLen = col.header.length;
    const sampleLimit = Math.min(data.length, 200);
    for (let r = 0; r < sampleLimit; r++) {
      const val = aoa[headerRowIndex + 1 + r]?.[c];
      if (val != null) {
        const len = String(val).length;
        if (len > maxLen) maxLen = len;
      }
    }
    return { wch: Math.min(42, Math.max(12, maxLen + 5)) };
  });

  const headerRef = XLSX.utils.encode_range({
    s: { r: headerRowIndex, c: 0 },
    e: { r: headerRowIndex + data.length, c: headers.length - 1 },
  });
  ws["!autofilter"] = { ref: headerRef };
  ws["!rows"] = [
    ...(title ? [{ hpt: 28 }] : []),
    { hpt: 26 },
    ...new Array(data.length).fill({ hpt: 20 }),
  ];

  if (title) {
    const bannerStyle = excelStyles.titleBanner(arabic);
    for (let c = 0; c < headers.length; c++) {
      setCellStyle(ws, 0, c, bannerStyle);
    }
  }

  const headerStyle = excelStyles.tableHeader(arabic);
  for (let c = 0; c < headers.length; c++) {
    setCellStyle(ws, headerRowIndex, c, headerStyle);
  }

  const defaultAlign: "right" | "left" = arabic ? "right" : "left";
  const evenDefault = excelStyles.dataCell(0, { align: defaultAlign, arabic });
  const oddDefault = excelStyles.dataCell(1, { align: defaultAlign, arabic });
  const evenCenter = excelStyles.dataCell(0, { align: "center", arabic });
  const oddCenter = excelStyles.dataCell(1, { align: "center", arabic });

  for (let r = 0; r < data.length; r++) {
    const excelRow = headerRowIndex + 1 + r;
    const isEven = r % 2 === 0;
    for (let c = 0; c < effectiveColumns.length; c++) {
      const align = effectiveColumns[c]!.align;
      const style =
        align === "center"
          ? isEven
            ? evenCenter
            : oddCenter
          : isEven
            ? evenDefault
            : oddDefault;
      setCellStyle(ws, excelRow, c, style);
    }
  }

  const safeSheet =
    sheetName
      .replace(/[\\/?*\[\]:']/g, " ")
      .trim()
      .slice(0, 31) || "Data";
  XLSX.utils.book_append_sheet(wb, ws, safeSheet);

  const bytes = new Uint8Array(
    XLSX.write(wb, { bookType: "xlsx", type: "array" }),
  );
  return saveExportedFile({
    data: bytes,
    filename: `${filename}_${dateStamp}.xlsx`,
    mimeType:
      "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    extensions: ["xlsx"],
  });
}

/**
 * Exports data array to a CSV file and triggers a browser/desktop download.
 *
 * @param filename - Base filename without extension
 * @param data - Array of records to export
 * @param columns - Column definitions with headers and accessor functions
 */
export function exportToCsv<T>(
  filename: string,
  data: T[],
  columns: ExportColumn<T>[],
  dateStamp = new Date().toISOString().slice(0, 10),
): RevealDownloadedLocation | null {
  if (!data || data.length === 0) return null;

  const escapeCell = (val: string | number | null | undefined): string => {
    if (val === null || val === undefined) return '""';
    const str = String(val).replace(/"/g, '""');
    return `"${str}"`;
  };

  const headerRow = columns.map((col) => escapeCell(col.header)).join(",");
  const dataRows = data.map((row) =>
    columns.map((col) => escapeCell(col.accessor(row))).join(","),
  );

  // Prepend UTF-8 BOM (\uFEFF) to ensure Excel opens Arabic characters correctly
  const csvContent = "\uFEFF" + [headerRow, ...dataRows].join("\r\n");
  const blob = new Blob([csvContent], { type: "text/csv;charset=utf-8;" });
  return downloadBlob(blob, `${filename}_${dateStamp}.csv`);
}

/**
 * Exports data array to a JSON file and triggers a download.
 */
export function exportToJson<T>(
  filename: string,
  data: T[],
): RevealDownloadedLocation | null {
  if (!data || data.length === 0) return null;

  const jsonContent = JSON.stringify(data, null, 2);
  const blob = new Blob([jsonContent], {
    type: "application/json;charset=utf-8;",
  });
  return downloadBlob(
    blob,
    `${filename}_${new Date().toISOString().slice(0, 10)}.json`,
  );
}
