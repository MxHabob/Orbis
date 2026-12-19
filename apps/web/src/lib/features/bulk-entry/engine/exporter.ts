import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import { downloadSpreadsheet } from "./workbook-download";
import { getActiveImportColumns } from "./template-columns";
import { getBulkEntryColumnHeader } from "../localization";
import type {
  BulkImportProfile,
  BulkReferenceData,
  BulkRowState,
} from "../types";

export interface ExportDatasetOptions {
  profile: BulkImportProfile<any, any>;
  rows: BulkRowState[];
  filenamePrefix?: string;
  format?: "xlsx" | "csv";
  registrationFields?: BulkReferenceData["registrationFields"];
}

function escapeCsvCell(val: unknown): string {
  if (val === null || val === undefined) return '""';
  return `"${String(val).replace(/"/g, '""')}"`;
}

export async function exportCorrectedDataset(options: ExportDatasetOptions) {
  const {
    profile,
    rows,
    filenamePrefix = "Orbis_Corrected_Data",
    format = "xlsx",
    registrationFields,
  } = options;

  const arabic = getLocale() === "ar";
  const columns = getActiveImportColumns(profile, registrationFields);
  const headers = columns.map((col) =>
    getBulkEntryColumnHeader(
      profile.id,
      col.id,
      arabic ? col.headerAr : col.headerEn,
      false,
    ),
  );
  headers.push(m.bulk_entry_export_validation_status());

  const aoaData: unknown[][] = [headers];

  for (const r of rows) {
    const rowLine = columns.map((col) => r.data[col.id] ?? "");
    let statusText = m.bulk_entry_export_status_valid();
    if (r.status === "failed") {
      statusText = m.bulk_entry_export_status_error({
        details: r.commitError ?? "",
      });
    } else if (r.status === "error") {
      const errMsgs = Array.from(r.errors.entries())
        .map(([k, v]) => `${k}: ${v}`)
        .join("; ");
      statusText = m.bulk_entry_export_status_error({ details: errMsgs });
    } else if (r.status === "warning") {
      const warnMsgs = Array.from(r.warnings.entries())
        .map(([k, v]) => `${k}: ${v}`)
        .join("; ");
      statusText = m.bulk_entry_export_status_warning({ details: warnMsgs });
    }
    rowLine.push(statusText);
    aoaData.push(rowLine);
  }

  if (format === "csv") {
    const csvText =
      "\uFEFF" +
      aoaData.map((line) => line.map(escapeCsvCell).join(",")).join("\r\n");
    const bytes = new TextEncoder().encode(csvText).buffer;
    return downloadSpreadsheet(bytes, filenamePrefix + ".csv", "csv");
  }

  const [{ default: ExcelJS }, { excelStyles, setCellStyle }] =
    await Promise.all([
      import("exceljs"),
      import("#lib/shared/utils/excel-styles"),
    ]);

  const wb = new ExcelJS.Workbook();
  const ws = wb.addWorksheet(m.bulk_entry_export_sheet(), {
    views: [{ rightToLeft: arabic }],
  });
  for (const row of aoaData) {
    ws.addRow(row);
  }
  ws.columns = headers.map((header, index) => ({
    width:
      index === headers.length - 1
        ? 56
        : Math.min(36, Math.max(18, header.length + 6)),
  }));
  ws.autoFilter = {
    from: { row: 1, column: 1 },
    to: { row: aoaData.length, column: headers.length },
  };
  ws.getRow(1).height = 27;
  for (let c = 0; c < headers.length; c++) {
    setCellStyle(ws, 0, c, excelStyles.tableHeader(arabic));
  }
  for (let r = 0; r < rows.length; r++) {
    ws.getRow(r + 2).height = 20;
    for (let c = 0; c < headers.length; c++) {
      setCellStyle(
        ws,
        r + 1,
        c,
        excelStyles.dataCell(r, {
          align: arabic ? "right" : "left",
          arabic,
        }),
      );
    }
  }

  const rawBytes = await wb.xlsx.writeBuffer();
  return downloadSpreadsheet(rawBytes, filenamePrefix + ".xlsx", "xlsx");
}
