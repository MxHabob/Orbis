import { describe, expect, test } from "bun:test";
import type { BulkReferenceData } from "../types";
import { revalidateCellChange } from "../engine/revalidator";
import { validateAllRows } from "../engine/validator";
import {
  teacherSubjectImportProfile,
  type TeacherSubjectRowData,
} from "./teacher-subject-profile";

function makeRefData(): BulkReferenceData {
  return {
    sections: [],
    levels: [],
    feeTemplates: [],
    discountTemplates: [],
    userGroups: [],
    assessmentSchemes: [],
    enums: {
      genders: [],
      studyModes: [],
      employeeTypes: [],
      employmentTypes: [],
      bloodTypes: [],
      relationships: [],
    },
    academicPeriods: [
      {
        id: "period-1",
        code: "T1",
        name: "Term 1",
        nameAr: "الفصل الأول",
      },
      {
        id: "period-2",
        code: "T2",
        name: "Term 2",
        nameAr: "الفصل الثاني",
      },
    ],
    classes: [
      {
        id: "class-1",
        code: "G1-A",
        name: "Grade 1 - A",
        nameAr: "الأول أ",
        meta: { periodId: "period-1" },
      },
      {
        id: "class-2",
        code: "G2-A",
        name: "Grade 2 - A",
        nameAr: "الثاني أ",
        meta: { periodId: "period-1" },
      },
    ],
    subjects: [
      { id: "subj-math", code: "MATH", name: "Math", nameAr: "الرياضيات" },
      { id: "subj-sci", code: "SCI", name: "Science", nameAr: "العلوم" },
    ],
    teachers: [
      { id: "t-1", code: "EMP-01", name: "Ali", nameAr: "علي" },
      { id: "t-2", code: "EMP-02", name: "Sara", nameAr: "سارة" },
    ],
    existingSectionSubjectAssignments: [
      {
        id: "ss-existing-1",
        sectionId: "class-1",
        subjectId: "subj-math",
        periodId: "period-1",
        teacherId: "t-1",
        weeklyHours: 4,
        isActive: true,
      },
    ],
  };
}

describe("teacherSubjectImportProfile", () => {
  test("allows optional teacher_code, academic_period_code, unassign tokens, and valid weekly_hours", () => {
    const refData = makeRefData();
    const row: TeacherSubjectRowData = {
      class_code: "G1-A",
      subject_code: "SCI",
      teacher_code: "",
    };

    expect(
      teacherSubjectImportProfile.validateCell(
        "academic_period_code",
        "",
        row,
        refData,
      ),
    ).toBeNull();
    expect(
      teacherSubjectImportProfile.validateCell(
        "teacher_code",
        "",
        row,
        refData,
      ),
    ).toBeNull();
    expect(
      teacherSubjectImportProfile.validateCell(
        "teacher_code",
        "غير مسند",
        row,
        refData,
      ),
    ).toBeNull();
    expect(
      teacherSubjectImportProfile.validateCell(
        "weekly_hours",
        "5",
        row,
        refData,
      ),
    ).toBeNull();
    expect(
      teacherSubjectImportProfile.validateCell(
        "is_active",
        "نعم",
        row,
        refData,
      ),
    ).toBeNull();

    expect(
      teacherSubjectImportProfile.validateCell(
        "teacher_code",
        "UNKNOWN-99",
        row,
        refData,
      )?.severity,
    ).toBe("BLOCKING_ERROR");
    expect(
      teacherSubjectImportProfile.validateCell(
        "weekly_hours",
        "75",
        row,
        refData,
      )?.severity,
    ).toBe("BLOCKING_ERROR");
    expect(
      teacherSubjectImportProfile.validateCell(
        "is_active",
        "maybe",
        row,
        refData,
      )?.severity,
    ).toBe("BLOCKING_ERROR");
  });

  test("infers period from class and treats existing DB assignment as non-blocking update warning", async () => {
    const refData = makeRefData();
    const rows: TeacherSubjectRowData[] = [
      // Updates existing (class-1, subj-math, period-1) with inferred period
      {
        rowNumber: 1,
        class_code: "G1-A",
        subject_code: "MATH",
        teacher_code: "EMP-02",
        weekly_hours: 6,
      },
      // Creates new (class-2, subj-sci, period-1) unassigned
      {
        rowNumber: 2,
        class_code: "G2-A",
        academic_period_code: "T1",
        subject_code: "SCI",
        teacher_code: "unassigned",
      },
    ];

    const row1Issues = teacherSubjectImportProfile.validateRow(
      rows[0]!,
      rows,
      0,
      refData,
    );
    expect(row1Issues).toHaveLength(1);
    expect(row1Issues[0]?.severity).toBe("WARNING");

    const row2Issues = teacherSubjectImportProfile.validateRow(
      rows[1]!,
      rows,
      1,
      refData,
    );
    expect(row2Issues).toHaveLength(0);

    const preview = await teacherSubjectImportProfile.generatePreview(
      rows,
      refData,
    );
    expect(preview.totalRows).toBe(2);
    expect(preview.validRowsCount).toBe(2);
    expect(preview.errorRowsCount).toBe(0);
    expect(preview.warningRowsCount).toBe(1);
    expect(preview.details).toEqual({
      assignmentsToCreate: 1,
      assignmentsToUpdate: 1,
    });
  });

  test("blocks period mismatch and in-file duplicates even when period is omitted on one row", async () => {
    const refData = makeRefData();
    const rows: TeacherSubjectRowData[] = [
      {
        rowNumber: 1,
        class_code: "G1-A",
        academic_period_code: "",
        subject_code: "SCI",
        teacher_code: "EMP-01",
      },
      {
        rowNumber: 2,
        class_code: "G1-A",
        academic_period_code: "T1",
        subject_code: "SCI",
        teacher_code: "EMP-02",
      },
      {
        rowNumber: 3,
        class_code: "G2-A",
        academic_period_code: "T2",
        subject_code: "MATH",
        teacher_code: "EMP-01",
      },
    ];

    expect(
      teacherSubjectImportProfile
        .validateRow(rows[0]!, rows, 0, refData)
        .some((i) => i.severity === "BLOCKING_ERROR"),
    ).toBe(true);
    expect(
      teacherSubjectImportProfile
        .validateRow(rows[2]!, rows, 2, refData)
        .some(
          (i) =>
            i.severity === "BLOCKING_ERROR" &&
            i.columnId === "academic_period_code",
        ),
    ).toBe(true);

    const preview = await teacherSubjectImportProfile.generatePreview(
      rows,
      refData,
    );
    expect(preview.errorRowsCount).toBe(3);

    // Revalidating row 2 after switching subject_code from SCI -> MATH clears in-file duplicate
    const rowStates = rows.map((row, idx) => ({
      rowNumber: row.rowNumber ?? idx + 1,
      status: "valid" as const,
      data: { ...row },
      errors: new Map<string, string>(),
      warnings: new Map<string, string>(),
      info: new Map<string, string>(),
    }));
    const validated = validateAllRows(
      rowStates,
      teacherSubjectImportProfile,
      refData,
    );
    expect(validated.errorCount).toBe(3);

    const reval = revalidateCellChange(
      rowStates,
      { rowIndex: 1, columnId: "subject_code", newValue: "MATH" },
      teacherSubjectImportProfile,
      refData,
    );
    expect(reval.errorCount).toBe(1); // Only row 3's period mismatch remains
    expect(reval.warningCount).toBe(1); // Row 2 now updates existing MATH assignment
    expect(reval.updatedRows[0]?.errors.size).toBe(0);
    expect(reval.updatedRows[1]?.warnings.get("subject_code")).toBeTruthy();
  });
});
