import ExcelJS from "exceljs";
import type { RecordGradeItemRequest } from "#lib/api";
import * as m from "#lib/paraglide/messages";
import {
  encodeCellRef,
  excelStyles,
  setCellStyle,
  unwrapExcelCellValue,
} from "#lib/shared/utils/excel-styles";
import {
  gradeStatus,
  makeGradeItem,
  parseSheetScore,
  savedScore,
  type SheetRow,
  type SheetScore,
  type SheetSubject,
} from "./section-grade-sheet";

const manifestName = "_Orbis";
const manifestVersion = "grade-workbook-2";
const fieldRow = 4;
const firstStudentRow = 5;
const identityFields = [
  "row_number",
  "student_name",
  "student_number",
  "student_id",
  "enrollment_id",
  "baseline",
];

interface GradeWorkbookContext {
  orgId: string;
  periodId: string;
}

export interface GradeWorkbookSheet {
  sectionId: string;
  sectionName: string;
  rosterPeriodId: string;
  rows: SheetRow[];
  subjects: SheetSubject[];
  canEnter: boolean;
}

export interface GradeWorkbookChange {
  id: string;
  sectionId: string;
  sectionName: string;
  studentId: string;
  student: string;
  subject: string;
  component: string;
  field: string;
  before: SheetScore;
  after: Exclude<SheetScore, null>;
  revision: string | null;
  item: RecordGradeItemRequest;
  isNew: boolean;
}

export interface GradeWorkbookInvalidCell {
  id: string;
  sectionId: string;
  studentId: string;
  field: string;
  rawValue: string | number;
  message: string;
}

export interface GradeWorkbookPlan {
  sheets: GradeWorkbookSheet[];
  changes: GradeWorkbookChange[];
  conflicts: GradeWorkbookChange[];
  invalidCells: GradeWorkbookInvalidCell[];
  errors: string[];
}

interface SheetManifest {
  name: string;
  sectionId: string;
  rosterPeriodId: string;
  schema: string;
}

function headerText(
  item: { name: string; name_ar?: string | null },
  arabic: boolean,
) {
  return (arabic && item.name_ar) || item.name;
}

function studentText(row: SheetRow, arabic: boolean) {
  return arabic ? row.student_name_ar : row.student_name;
}

function componentColumns(subjects: SheetSubject[]) {
  return subjects.flatMap((subject) =>
    subject.components.map((component) => ({ subject, component })),
  );
}

function schemaOf(subjects: SheetSubject[]) {
  return JSON.stringify(
    componentColumns(subjects)
      .map(({ subject, component }) => [
        component.field,
        subject.schemeId ?? "",
        subject.schemeRevision ?? "",
        component.max_score,
        Boolean(component.historical),
      ])
      .sort(([left], [right]) =>
        String(left).localeCompare(String(right), "en"),
      ),
  );
}

function fieldsInSnapshotOrder(subjects: SheetSubject[]) {
  return componentColumns(subjects)
    .map(({ component }) => component.field)
    .sort();
}

function canonicalScore(value: SheetScore | undefined): SheetScore {
  if (value === gradeStatus.absent()) return "absent";
  if (value === gradeStatus.excused()) return "excused";
  if (value === gradeStatus.exempt()) return "exempt";
  return value ?? null;
}

function safeSheetName(name: string, index: number) {
  const prefix = String(index + 1) + " - ";
  return (prefix + name.replace(/[\\/?*\[\]:']/g, " ").trim()).slice(0, 31);
}

export function buildGradeWorkbook(
  context: GradeWorkbookContext & {
    orgName: string;
    periodLabel: string;
    yearLabel?: string;
    arabic: boolean;
  },
  scopes: GradeWorkbookSheet[],
): ExcelJS.Workbook {
  const workbook = new ExcelJS.Workbook();
  const manifest = [[manifestVersion, context.orgId, context.periodId]];
  for (const scope of scopes) {
    const name = safeSheetName(scope.sectionName, workbook.worksheets.length);
    const subjects = scope.subjects.filter(
      (subject) => subject.components.length,
    );
    const layout = subjects.flatMap((subject) => [
      ...subject.components.map((component) => ({
        key: component.field,
        label: headerText(component, context.arabic),
        maximum: component.max_score,
      })),
      {
        key: `total_${subject.id}`,
        label: m.common_grades_col_total(),
        maximum: subject.components.reduce(
          (total, component) => total + component.max_score,
          0,
        ),
      },
    ]);
    const groupLabels = identityFields.map(() => "");
    const merges: Array<{
      s: { r: number; c: number };
      e: { r: number; c: number };
    }> = [];
    let col = identityFields.length;
    const subtotalColumns: number[] = [];
    for (const subject of subjects) {
      groupLabels[col] = headerText(subject, context.arabic);
      merges.push({
        s: { r: 1, c: col },
        e: { r: 1, c: col + subject.components.length },
      });
      subtotalColumns.push(col + subject.components.length);
      col += subject.components.length + 1;
    }
    if (subtotalColumns.length) {
      layout.push({
        key: "total",
        label: m.exams_grade_sheet_grand_total(),
        maximum: subjects.reduce(
          (sum, subject) =>
            sum +
            subject.components.reduce(
              (maximum, component) => maximum + component.max_score,
              0,
            ),
          0,
        ),
      });
    }
    merges.push({ s: { r: 0, c: 0 }, e: { r: 0, c: Math.max(4, col) } });
    merges.push({ s: { r: 1, c: 0 }, e: { r: 1, c: 2 } });
    merges.push({ s: { r: 2, c: 0 }, e: { r: 3, c: 0 } });
    merges.push({ s: { r: 2, c: 1 }, e: { r: 3, c: 1 } });
    merges.push({ s: { r: 2, c: 2 }, e: { r: 3, c: 2 } });

    const snapshotFields = fieldsInSnapshotOrder(scope.subjects);
    const headers = [
      [
        [
          context.orgName,
          scope.sectionName,
          context.yearLabel,
          context.periodLabel,
        ]
          .filter(Boolean)
          .join(" / "),
      ],
      groupLabels,
      [
        "#",
        m.common_word_student(),
        m.exams_student_number_header(),
        "",
        "",
        "",
        ...layout.map((column) => column.label),
      ],
      ["", "", "", "", "", "", ...layout.map((column) => column.maximum)],
      [...identityFields, ...layout.map((column) => column.key)],
    ];
    const values = scope.rows.map((row, index) => [
      index + 1,
      studentText(row, context.arabic),
      row.student_number,
      row.student_id,
      row.enrollment_id ?? "",
      JSON.stringify(
        snapshotFields.map((field) => {
          const grade = row.savedGrades[field];
          return [canonicalScore(savedScore(grade)), grade?.updated_at ?? null];
        }),
      ),
      ...layout.map((column) => row[column.key] ?? ""),
    ]);

    const sheet = workbook.addWorksheet(name, {
      views: [{ rightToLeft: context.arabic }],
    });
    for (const row of headers) {
      sheet.addRow(row);
    }
    for (const row of values) {
      sheet.addRow(row);
    }

    const maxNameLen = scope.rows.reduce(
      (max, row) => Math.max(max, studentText(row, context.arabic).length),
      18,
    );
    sheet.getRow(1).height = 30;
    sheet.getRow(2).height = 24;
    sheet.getRow(3).height = 24;
    sheet.getRow(4).height = 20;
    sheet.getRow(5).hidden = true;
    for (let i = 0; i < values.length; i++) {
      sheet.getRow(firstStudentRow + 1 + i).height = 20;
    }

    sheet.columns = [
      { width: 6 },
      { width: Math.max(30, Math.min(48, maxNameLen + 6)) },
      { width: 18 },
      { hidden: true },
      { hidden: true },
      { hidden: true },
      ...layout.map((column) => ({
        width: Math.max(13, Math.min(22, column.label.length + 5)),
      })),
    ];

    for (const merge of merges) {
      sheet.mergeCells(
        merge.s.r + 1,
        merge.s.c + 1,
        merge.e.r + 1,
        merge.e.c + 1,
      );
    }

    const lastCol = subtotalColumns.length ? col : Math.max(1, col - 1);
    const subtotalSet = new Set(subtotalColumns);
    const grandTotalCol = subtotalColumns.length ? col : -1;

    // Style title banner (row 0)
    for (let c = 0; c <= lastCol; c++) {
      if (c >= 3 && c < identityFields.length) continue;
      setCellStyle(sheet, 0, c, excelStyles.titleBanner(context.arabic));
    }
    // Style identity columns in rows 1..3
    for (const c of [0, 1, 2]) {
      setCellStyle(sheet, 1, c, excelStyles.identityHeader(context.arabic));
      setCellStyle(sheet, 2, c, excelStyles.identityHeader(context.arabic));
      setCellStyle(sheet, 3, c, excelStyles.identityHeader(context.arabic));
    }
    // Style subject group headers (row 1)
    let groupCol = identityFields.length;
    subjects.forEach((subject, subjectIdx) => {
      const groupEnd = groupCol + subject.components.length;
      for (let c = groupCol; c <= groupEnd; c++) {
        setCellStyle(
          sheet,
          1,
          c,
          excelStyles.subjectGroup(subjectIdx, context.arabic),
        );
      }
      groupCol = groupEnd + 1;
    });
    if (grandTotalCol >= 0) {
      setCellStyle(
        sheet,
        1,
        grandTotalCol,
        excelStyles.componentHeader("grandTotal", context.arabic),
      );
    }
    // Style component headers (row 2) & max scores (row 3)
    for (let offset = 0; offset < layout.length; offset++) {
      const c = identityFields.length + offset;
      const variant =
        c === grandTotalCol
          ? "grandTotal"
          : subtotalSet.has(c)
            ? "subtotal"
            : "component";
      setCellStyle(
        sheet,
        2,
        c,
        excelStyles.componentHeader(variant, context.arabic),
      );
      setCellStyle(sheet, 3, c, excelStyles.maxScoreCell(variant));
    }
    let start = identityFields.length;
    for (const subject of subjects) {
      const end = start + subject.components.length;
      for (let index = 0; index < values.length; index++) {
        const r = firstStudentRow + index;
        const range = `${encodeCellRef(r, start)}:${encodeCellRef(r, end - 1)}`;
        const subtotal = values[index]?.[end];
        sheet.getCell(r + 1, end + 1).value = {
          formula:
            "IF(COUNT(" +
            range +
            ")+COUNTIF(" +
            range +
            ' ,"absent")+COUNTIF(' +
            range +
            ',"\u063a")=0,"",SUM(' +
            range +
            "))",
          result: typeof subtotal === "number" ? subtotal : undefined,
        };
      }
      start = end + 1;
    }
    if (subtotalColumns.length) {
      for (let index = 0; index < values.length; index++) {
        const r = firstStudentRow + index;
        const cells = subtotalColumns.map((c) => encodeCellRef(r, c)).join(",");
        const total = scope.rows[index]?.total;
        sheet.getCell(r + 1, col + 1).value = {
          formula: "IF(COUNT(" + cells + ')=0,"",SUM(' + cells + "))",
          result: typeof total === "number" ? total : undefined,
        };
      }
    }
    // Style student data rows (zebra striping, borders, alignment, and total highlights)
    for (let index = 0; index < values.length; index++) {
      const r = firstStudentRow + index;
      setCellStyle(
        sheet,
        r,
        0,
        excelStyles.dataCell(index, {
          align: "center",
          arabic: context.arabic,
        }),
      );
      setCellStyle(
        sheet,
        r,
        1,
        excelStyles.dataCell(index, {
          align: context.arabic ? "right" : "left",
          arabic: context.arabic,
        }),
      );
      setCellStyle(
        sheet,
        r,
        2,
        excelStyles.dataCell(index, {
          align: "center",
          arabic: context.arabic,
        }),
      );
      for (let offset = 0; offset < layout.length; offset++) {
        const c = identityFields.length + offset;
        const variant =
          c === grandTotalCol
            ? "grandTotal"
            : subtotalSet.has(c)
              ? "subtotal"
              : "default";
        setCellStyle(
          sheet,
          r,
          c,
          excelStyles.dataCell(index, {
            align: "center",
            bold: variant !== "default",
            variant,
            arabic: context.arabic,
          }),
        );
      }
    }

    manifest.push([
      name,
      scope.sectionId,
      scope.rosterPeriodId,
      schemaOf(scope.subjects),
    ]);
  }

  const guide = workbook.addWorksheet(m.exams_workbook_guide(), {
    views: [{ rightToLeft: context.arabic }],
  });
  guide.addRow([m.exams_workbook_guide()]);
  guide.addRow([m.exams_workbook_guide_scores()]);
  guide.addRow([m.exams_workbook_guide_scope()]);
  guide.columns = [{ width: 100 }];
  guide.getRow(1).height = 28;
  guide.getRow(2).height = 24;
  guide.getRow(3).height = 24;
  setCellStyle(guide, 0, 0, excelStyles.titleBanner(context.arabic));
  setCellStyle(
    guide,
    1,
    0,
    excelStyles.dataCell(0, {
      align: context.arabic ? "right" : "left",
      arabic: context.arabic,
      wrapText: true,
    }),
  );
  setCellStyle(
    guide,
    2,
    0,
    excelStyles.dataCell(1, {
      align: context.arabic ? "right" : "left",
      arabic: context.arabic,
      wrapText: true,
    }),
  );

  const manifestSheet = workbook.addWorksheet(manifestName, {
    state: "veryHidden",
  });
  for (const row of manifest) {
    manifestSheet.addRow(row);
  }
  return workbook;
}

export function isGradeWorkbook(workbook: ExcelJS.Workbook) {
  return Boolean(workbook.getWorksheet(manifestName));
}

export async function downloadGradeWorkbook(
  workbook: ExcelJS.Workbook,
  filename: string,
) {
  const { saveExportedFile } = await import("#lib/shared/utils/download");
  const buffer = await workbook.xlsx.writeBuffer();
  const bytes = new Uint8Array(buffer);
  return saveExportedFile({
    data: bytes,
    filename,
    mimeType:
      "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    filterName: "Excel",
    extensions: ["xlsx"],
  });
}

function sheetToAoA(sheet: ExcelJS.Worksheet): unknown[][] {
  const rows: unknown[][] = [];
  const maxRow = sheet.rowCount;
  const maxCol = sheet.columnCount;
  for (let r = 1; r <= maxRow; r++) {
    const row = sheet.getRow(r);
    const values: unknown[] = new Array(maxCol);
    for (let c = 1; c <= maxCol; c++) {
      const val = unwrapExcelCellValue(row.getCell(c).value);
      values[c - 1] = val ?? "";
    }
    rows.push(values);
  }
  return rows;
}

function readManifest(
  workbook: ExcelJS.Workbook,
  context: GradeWorkbookContext,
): SheetManifest[] {
  const manifest = workbook.getWorksheet(manifestName);
  if (!manifest) throw new Error(m.exams_workbook_template_required());
  const rawRows = sheetToAoA(manifest).filter((row) =>
    row.some((cell) => String(cell ?? "").trim() !== ""),
  );
  const [[version, orgId, periodId] = [], ...entries] = rawRows.map((row) =>
    row.map((cell) => String(cell ?? "")),
  );
  if (
    version !== manifestVersion ||
    orgId !== context.orgId ||
    periodId !== context.periodId ||
    !entries.length
  ) {
    throw new Error(m.exams_grade_sheet_file_context());
  }
  const sectionIds = new Set<string>();
  const names = new Set<string>();
  return entries.map(([name, sectionId, rosterPeriodId, schema]) => {
    if (
      !name ||
      !sectionId ||
      !rosterPeriodId ||
      !schema ||
      names.has(name) ||
      sectionIds.has(sectionId) ||
      !workbook.getWorksheet(name)
    ) {
      throw new Error(m.exams_grade_sheet_file_context());
    }
    names.add(name);
    sectionIds.add(sectionId);
    return { name, sectionId, rosterPeriodId, schema };
  });
}

function readSnapshot(value: unknown): [SheetScore, string | null][] | null {
  try {
    const parsed: unknown = JSON.parse(String(value));
    if (
      !Array.isArray(parsed) ||
      parsed.some(
        (entry) =>
          !Array.isArray(entry) ||
          entry.length !== 2 ||
          ![null, "number", "string"].includes(
            entry[0] === null ? null : typeof entry[0],
          ) ||
          (entry[1] !== null && typeof entry[1] !== "string"),
      )
    )
      return null;
    return parsed;
  } catch {
    return null;
  }
}

export async function reviewGradeWorkbook(
  workbook: ExcelJS.Workbook,
  context: GradeWorkbookContext,
  loadSheet: (sectionId: string) => Promise<GradeWorkbookSheet>,
  arabic: boolean,
): Promise<GradeWorkbookPlan> {
  const plan: GradeWorkbookPlan = {
    sheets: [],
    changes: [],
    conflicts: [],
    invalidCells: [],
    errors: [],
  };
  for (const entry of readManifest(workbook, context)) {
    const scope = await loadSheet(entry.sectionId);
    plan.sheets.push(scope);
    const addError = (message: string, row?: number, col?: number) => {
      const address =
        row === undefined
          ? ""
          : col === undefined
            ? ` · ${row + 1}`
            : ` · ${encodeCellRef(row, col)}`;
      plan.errors.push(`${scope.sectionName}${address} — ${message}`);
    };
    if (
      entry.rosterPeriodId !== scope.rosterPeriodId ||
      entry.schema !== schemaOf(scope.subjects)
    ) {
      addError(m.exams_workbook_schema_changed());
      continue;
    }
    const fields = fieldsInSnapshotOrder(scope.subjects);
    const sheet = workbook.getWorksheet(entry.name)!;
    const data = sheetToAoA(sheet);
    const keys = (data[fieldRow] ?? []).map(String);
    const indexByKey = new Map<string, number>();
    for (const [index, key] of keys.entries()) {
      if (!key) continue;
      if (indexByKey.has(key)) {
        addError(m.exams_workbook_schema_changed());
        break;
      }
      indexByKey.set(key, index);
    }
    if (indexByKey.size !== keys.filter(Boolean).length) continue;
    if (![...identityFields, ...fields].every((key) => indexByKey.has(key))) {
      addError(m.exams_workbook_schema_changed());
      continue;
    }
    const students = new Map(
      scope.rows.map((row) => [row.student_number, row]),
    );
    if (students.size !== scope.rows.length) {
      addError(m.exams_workbook_student_changed());
      continue;
    }
    const components = new Map(
      componentColumns(scope.subjects).map((item) => [
        item.component.field,
        item,
      ]),
    );
    const seen = new Set<string>();
    for (let index = firstStudentRow; index < data.length; index++) {
      const cells = data[index] ?? [];
      if (cells.every((cell) => !String(cell ?? "").trim())) continue;
      const studentNumber = String(
        cells[indexByKey.get("student_number")!] ?? "",
      ).trim();
      const row = students.get(studentNumber);
      const fileEnrollmentId = String(
        cells[indexByKey.get("enrollment_id")!] ?? "",
      );
      if (
        !row ||
        seen.has(studentNumber) ||
        String(cells[indexByKey.get("student_id")!] ?? "") !== row.student_id ||
        (fileEnrollmentId !== (row.enrollment_id ?? "") &&
          !(fileEnrollmentId === "" && Boolean(row.enrollment_id)))
      ) {
        addError(m.exams_workbook_student_changed(), index);
        continue;
      }
      seen.add(studentNumber);
      const studentId = row.student_id;
      const snapshot = readSnapshot(cells[indexByKey.get("baseline")!]);
      if (!snapshot || snapshot.length !== fields.length) {
        addError(m.exams_workbook_template_required(), index);
        continue;
      }
      for (const [snapshotIndex, field] of fields.entries()) {
        const col = indexByKey.get(field)!;
        const raw = cells[col];
        if (raw == null || String(raw).trim() === "") continue;
        const { subject, component } = components.get(field)!;
        const value = parseSheetScore(raw, component.max_score);
        if (value == null) {
          plan.invalidCells.push({
            id: `${scope.sectionId}:${studentId}:${field}`,
            sectionId: scope.sectionId,
            studentId,
            field,
            rawValue: typeof raw === "number" ? raw : String(raw),
            message: m.exams_grade_sheet_score_range({
              max: component.max_score,
            }),
          });
          continue;
        }
        const saved = row.savedGrades[field];
        const before = savedScore(saved);
        const [original, revision] = snapshot[snapshotIndex]!;
        if (canonicalScore(value) === original || value === before) continue;
        if (
          component.historical ||
          (saved && !saved.component_code && !saved.component_id)
        ) {
          addError(m.exams_grade_sheet_historical(), index, col);
          continue;
        }
        if (!row.enrollment_id) {
          addError(m.exams_workbook_missing_enrollment(), index, col);
          continue;
        }
        const change: GradeWorkbookChange = {
          id: `${scope.sectionId}:${studentId}:${field}`,
          sectionId: scope.sectionId,
          sectionName: scope.sectionName,
          studentId,
          student: studentText(row, arabic),
          subject: headerText(subject, arabic),
          component: headerText(component, arabic),
          field,
          before,
          after: value,
          revision,
          item: makeGradeItem(context.periodId, subject, component, row, value),
          isNew: !saved,
        };
        if (
          canonicalScore(before) !== original ||
          (saved?.updated_at ?? null) !== revision
        ) {
          plan.conflicts.push(change);
          continue;
        }
        plan.changes.push(change);
      }
    }
  }
  return plan;
}
