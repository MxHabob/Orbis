import * as XLSX from "xlsx-js-style";
import type { RecordGradeItemRequest } from "$lib/api";
import * as m from "$lib/paraglide/messages";
import { excelStyles, setCellStyle } from "$lib/shared/utils/excel-styles";
import {
  gradeStatus,
  makeGradeItem,
  parseSheetScore,
  savedScore,
  type SheetComponent,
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
) {
  const workbook = XLSX.utils.book_new();
  workbook.Workbook = { Views: [{ RTL: context.arabic }] };
  const manifest = [[manifestVersion, context.orgId, context.periodId]];
  for (const scope of scopes) {
    const name = safeSheetName(scope.sectionName, workbook.SheetNames.length);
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
    const merges: XLSX.Range[] = [];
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
    // Start the heading at the first visible (# / student name) column.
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
    const sheet = XLSX.utils.aoa_to_sheet([...headers, ...values]);
    const maxNameLen = scope.rows.reduce(
      (max, row) => Math.max(max, studentText(row, context.arabic).length),
      18,
    );
    sheet["!rows"] = [
      { hpt: 30 },
      { hpt: 24 },
      { hpt: 24 },
      { hpt: 20 },
      { hidden: true },
      ...values.map(() => ({ hpt: 20 })),
    ];
    sheet["!cols"] = [
      { wch: 6 },
      { wch: Math.max(30, Math.min(48, maxNameLen + 6)) },
      { wch: 18 },
      { hidden: true },
      { hidden: true },
      { hidden: true },
      ...layout.map((column) => ({
        wch: Math.max(13, Math.min(22, column.label.length + 5)),
      })),
    ];
    sheet["!merges"] = merges;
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
        const range = XLSX.utils.encode_range({
          s: { r, c: start },
          e: { r, c: end - 1 },
        });
        const subtotal = values[index]?.[end];
        sheet[XLSX.utils.encode_cell({ r, c: end })] = {
          t: typeof subtotal === "number" ? "n" : "s",
          v: typeof subtotal === "number" ? subtotal : "",
          f:
            "IF(COUNT(" +
            range +
            ")+COUNTIF(" +
            range +
            ' ,"absent")+COUNTIF(' +
            range +
            ',"\u063a")=0,"",SUM(' +
            range +
            "))",
        };
      }
      start = end + 1;
    }
    if (subtotalColumns.length) {
      for (let index = 0; index < values.length; index++) {
        const r = firstStudentRow + index;
        const cells = subtotalColumns
          .map((c) => XLSX.utils.encode_cell({ r, c }))
          .join(",");
        const total = scope.rows[index]?.total;
        sheet[XLSX.utils.encode_cell({ r, c: col })] = {
          t: typeof total === "number" ? "n" : "s",
          v: typeof total === "number" ? total : "",
          f: "IF(COUNT(" + cells + ')=0,"",SUM(' + cells + "))",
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
    XLSX.utils.book_append_sheet(workbook, sheet, name);
    manifest.push([
      name,
      scope.sectionId,
      scope.rosterPeriodId,
      schemaOf(scope.subjects),
    ]);
  }
  const guide = XLSX.utils.aoa_to_sheet([
    [m.exams_workbook_guide()],
    [m.exams_workbook_guide_scores()],
    [m.exams_workbook_guide_scope()],
  ]);
  guide["!cols"] = [{ wch: 100 }];
  guide["!rows"] = [{ hpt: 28 }, { hpt: 24 }, { hpt: 24 }];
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
  XLSX.utils.book_append_sheet(workbook, guide, m.exams_workbook_guide());
  XLSX.utils.book_append_sheet(
    workbook,
    XLSX.utils.aoa_to_sheet(manifest),
    manifestName,
  );
  workbook.Workbook.Sheets = workbook.SheetNames.map((sheetName) => ({
    name: sheetName,
    Hidden: sheetName === manifestName ? 2 : 0,
  }));
  return workbook;
}

export function isGradeWorkbook(workbook: XLSX.WorkBook) {
  return Boolean(workbook.Sheets[manifestName]);
}

export async function downloadGradeWorkbook(
  workbook: XLSX.WorkBook,
  filename: string,
) {
  const { saveExportedFile } = await import("$lib/shared/utils/download");
  const bytes = new Uint8Array(
    XLSX.write(workbook, { bookType: "xlsx", type: "array" }),
  );
  return saveExportedFile({
    data: bytes,
    filename,
    mimeType:
      "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    filterName: "Excel",
    extensions: ["xlsx"],
  });
}

function readManifest(
  workbook: XLSX.WorkBook,
  context: GradeWorkbookContext,
): SheetManifest[] {
  const manifest = workbook.Sheets[manifestName];
  if (!manifest) throw new Error(m.exams_workbook_template_required());
  const [[version, orgId, periodId] = [], ...entries] =
    XLSX.utils.sheet_to_json<string[]>(manifest, {
      header: 1,
      raw: false,
      blankrows: false,
    });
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
      !workbook.Sheets[name]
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
  workbook: XLSX.WorkBook,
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
            : ` · ${XLSX.utils.encode_cell({ r: row, c: col })}`;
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
    const sheet = workbook.Sheets[entry.name]!;
    const data = XLSX.utils.sheet_to_json<unknown[]>(sheet, {
      header: 1,
      raw: true,
      defval: "",
      range: 0,
    });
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
