import { describe, expect, it } from "bun:test";
import { createBulkValidationContext } from "../engine/duplicate-index";
import type { BulkReferenceData } from "../types";
import { subjectImportProfile } from "./subject-profile";

function makeRefData(
  subjects: BulkReferenceData["subjects"] = [],
): BulkReferenceData {
  return {
    classes: [],
    teachers: [],
    sections: [],
    levels: [],
    subjects,
    feeTemplates: [],
    discountTemplates: [],
    userGroups: [],
    assessmentSchemes: [],
    academicPeriods: [],
    enums: {
      genders: [],
      studyModes: [],
      employeeTypes: [],
      employmentTypes: [],
      bloodTypes: [],
      relationships: [],
    },
    existingSectionSubjectAssignments: [],
  };
}

describe("subjectImportProfile", () => {
  it("validates required code and name and rejects invalid credit_hours", () => {
    const rows = [
      { code: "", name_ar: "", name: "", credit_hours: "-2" },
      {
        code: "MATH101",
        name_ar: "الرياضيات",
        name: "Mathematics",
        credit_hours: "3",
      },
    ];
    const ctx = createBulkValidationContext("subjects", rows);
    const refData = makeRefData([]);

    const issues0 = subjectImportProfile.validateRow(
      rows[0],
      rows,
      0,
      refData,
      ctx,
    );
    expect(issues0.some((i) => i.columnId === "code")).toBe(true);
    expect(issues0.some((i) => i.columnId === "name_ar")).toBe(true);
    expect(issues0.some((i) => i.columnId === "credit_hours")).toBe(true);

    const issues1 = subjectImportProfile.validateRow(
      rows[1],
      rows,
      1,
      refData,
      ctx,
    );
    expect(issues1).toHaveLength(0);
  });

  it("rejects duplicate subject codes in DB and within the same file", () => {
    const rows = [
      { code: "PHYS101", name_ar: "الفيزياء", name: "Physics" },
      { code: "PHYS101", name_ar: "فيزياء 2", name: "Physics 2" },
      { code: "CHEM101", name_ar: "الكيمياء", name: "Chemistry" },
    ];
    const ctx = createBulkValidationContext("subjects", rows);
    const refData = makeRefData([
      { id: "sub-1", code: "CHEM101", name: "Chemistry", nameAr: "الكيمياء" },
    ]);

    const dupInFile0 = subjectImportProfile.validateRow(
      rows[0],
      rows,
      0,
      refData,
      ctx,
    );
    const dupInFile1 = subjectImportProfile.validateRow(
      rows[1],
      rows,
      1,
      refData,
      ctx,
    );
    const dupInDb = subjectImportProfile.validateRow(
      rows[2],
      rows,
      2,
      refData,
      ctx,
    );

    expect(dupInFile0.some((i) => i.columnId === "code")).toBe(true);
    expect(dupInFile1.some((i) => i.columnId === "code")).toBe(true);
    expect(dupInDb.some((i) => i.columnId === "code")).toBe(true);
  });
});
