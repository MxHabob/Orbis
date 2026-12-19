import { expect, test } from "bun:test";
import ExcelJS from "exceljs";
import type { GradeDto } from "#lib/api";
import {
  buildGradeWorkbook,
  reviewGradeWorkbook,
  type GradeWorkbookSheet,
} from "./grade-workbook";
import { gradeStatus, parseSheetScore } from "./section-grade-sheet";

const context = {
  orgId: "org-a",
  periodId: "month-1",
  orgName: "School",
  periodLabel: "Month 1",
  arabic: false,
};
const field = "exam_math:written";
const component = {
  field,
  code: "written",
  name: "Written",
  max_score: 20,
  sort_order: 1,
};

function scope(id: string, score?: number): GradeWorkbookSheet {
  const grade =
    score === undefined
      ? undefined
      : ({
          score: String(score),
          component_code: "written",
          updated_at: "revision-1",
        } as GradeDto);
  return {
    sectionId: id,
    sectionName: "Section " + id,
    rosterPeriodId: "term-1",
    canEnter: true,
    subjects: [
      {
        id: "math",
        subjectId: "math-subject",
        name: "Math",
        schemeId: "scheme",
        schemeRevision: "1",
        components: [component],
      },
    ],
    rows: [
      {
        student_id: "student-" + id,
        student_number: "SN-" + id,
        student_name: "Student",
        student_name_ar: "Student",
        enrollment_id: "enrollment-" + id,
        savedGrades: { [field]: grade },
        [field]: score,
      },
    ],
  };
}

test("Arabic attendance labels remain accepted regardless of the app language", () => {
  expect(parseSheetScore("غ", 20)).toBe(gradeStatus.absent());
  expect(parseSheetScore("معذور", 20)).toBe(gradeStatus.excused());
  expect(parseSheetScore("بعذر", 20)).toBe(gradeStatus.excused());
  expect(parseSheetScore("معفى", 20)).toBe(gradeStatus.exempt());
});

test("each section round-trips with its own enrollment, and blank cells leave grades untouched", async () => {
  const first = scope("A", 12);
  const second = scope("B");
  const workbook = buildGradeWorkbook(context, [first, second]);
  workbook.worksheets[0]!.getCell("G6").value = "";
  workbook.worksheets[1]!.getCell("G6").value = 0;

  const buffer = await workbook.xlsx.writeBuffer();
  const decoded = new ExcelJS.Workbook();
  await decoded.xlsx.load(buffer);

  const result = await reviewGradeWorkbook(
    decoded,
    context,
    async (id) => (id === "A" ? first : second),
    false,
  );

  expect(decoded.worksheets.at(-1)?.state).toBe("veryHidden");
  const firstSheet = decoded.worksheets[0]!;
  expect(firstSheet.getCell("A3").value).toBe("#");
  expect(firstSheet.getCell("A6").value).toBe(1);
  expect(firstSheet.getCell("G4").value).toBe(20);
  expect(result.errors).toEqual([]);
  expect(
    result.sheets.map((sheet) => [
      sheet.sectionId,
      sheet.rows[0]?.student_name,
    ]),
  ).toEqual([
    ["A", "Student"],
    ["B", "Student"],
  ]);
  expect(
    result.changes.map(({ item }) => [
      item.student_id,
      item.enrollment_id,
      item.period_id,
      item.score,
    ]),
  ).toEqual([["student-B", "enrollment-B", "month-1", "0"]]);
});

test("one workbook imports every subject and assessment component using student number", async () => {
  const current = scope("A", 12);
  current.subjects[0]!.components.push({
    field: "exam_math:oral",
    code: "oral",
    name: "Oral",
    max_score: 10,
    sort_order: 2,
  });
  current.subjects.push({
    id: "science",
    subjectId: "science-subject",
    name: "Science",
    schemeId: "scheme",
    schemeRevision: "1",
    components: [
      {
        field: "exam_science:lab",
        code: "lab",
        name: "Lab",
        max_score: 10,
        sort_order: 1,
      },
    ],
  });
  const workbook = buildGradeWorkbook(context, [current]);
  const sheet = workbook.worksheets[0]!;
  sheet.getCell("G6").value = 15;
  sheet.getCell("H6").value = 7;
  sheet.getCell("J6").value = 9;
  const reviewed = await reviewGradeWorkbook(
    workbook,
    context,
    async () => current,
    false,
  );
  expect(reviewed.errors).toEqual([]);
  expect(
    reviewed.changes.map(({ item }) => [
      item.student_id,
      item.section_subject_id,
      item.component_code,
      item.score,
    ]),
  ).toEqual([
    ["student-A", "math", "oral", "7"],
    ["student-A", "math", "written", "15"],
    ["student-A", "science", "lab", "9"],
  ]);

  sheet.getCell("C6").value = "SN-OTHER";
  const wrongStudent = await reviewGradeWorkbook(
    workbook,
    context,
    async () => current,
    false,
  );
  expect(wrongStudent.changes).toEqual([]);
  expect(wrongStudent.errors).toHaveLength(1);
});

test("review keeps closed-period edits available for a request and rejects stale data", async () => {
  const original = scope("A", 12);
  const workbook = buildGradeWorkbook(context, [original]);
  workbook.worksheets[0]!.getCell("G6").value = 15;

  const closed = await reviewGradeWorkbook(
    workbook,
    context,
    async () => ({ ...original, canEnter: false }),
    false,
  );
  expect(closed.sheets[0]?.canEnter).toBe(false);
  expect(closed.changes.map(({ item }) => item.score)).toEqual(["15"]);
  expect(closed.errors).toEqual([]);

  const schemaResult = await reviewGradeWorkbook(
    workbook,
    context,
    async () => ({
      ...original,
      subjects: [{ ...original.subjects[0]!, schemeRevision: "2" }],
    }),
    false,
  );
  expect(schemaResult.changes).toEqual([]);
  expect(schemaResult.errors).toHaveLength(1);

  const staleResult = await reviewGradeWorkbook(
    workbook,
    context,
    async () => scope("A", 13),
    false,
  );
  expect(staleResult.changes).toEqual([]);
  expect(staleResult.conflicts).toHaveLength(1);
  expect(staleResult.errors).toEqual([]);

  await expect(
    reviewGradeWorkbook(
      workbook,
      { ...context, periodId: "month-2" },
      async () => original,
      false,
    ),
  ).rejects.toThrow();
});
