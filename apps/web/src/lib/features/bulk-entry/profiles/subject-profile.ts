import type { OrbisColumnDef } from "@orbis/svelte-grid";
import { api, type CreateSubjectRequest } from "$lib/api";
import * as m from "$lib/paraglide/messages";
import type {
  BulkCellIssue,
  BulkChunkCommitResult,
  BulkImportProfile,
  BulkPreviewSummary,
  BulkReferenceData,
  ColumnDefinitionMetadata,
} from "../types";

export interface SubjectRowData {
  code: string;
  name_ar: string;
  name: string;
  subject_type?: string;
  credit_hours?: string;
  is_core?: boolean | string;
  is_elective?: boolean | string;
  is_lab_required?: boolean | string;
  description?: string;
}

export const subjectColumnMetadata: ColumnDefinitionMetadata[] = [
  {
    id: "code",
    headerEn: "Subject Code *",
    headerAr: "رمز المادة *",
    required: true,
    type: "text",
    example: "MATH101",
    descriptionEn: "Unique subject code",
    descriptionAr: "رمز فريد للمادة الدراسية",
  },
  {
    id: "name_ar",
    headerEn: "Arabic Name *",
    headerAr: "الاسم بالعربية *",
    required: true,
    type: "text",
    example: "الرياضيات",
    descriptionEn: "Subject name in Arabic",
    descriptionAr: "اسم المادة باللغة العربية",
  },
  {
    id: "name",
    headerEn: "English Name",
    headerAr: "الاسم بالإنجليزية",
    required: false,
    type: "text",
    example: "Mathematics",
    descriptionEn: "Subject name in English (defaults to Arabic name if empty)",
    descriptionAr:
      "اسم المادة باللغة الإنجليزية (يُستخدم الاسم العربي إن تُرك فارغاً)",
  },
  {
    id: "subject_type",
    headerEn: "Type",
    headerAr: "نوع المادة",
    required: false,
    type: "enum",
    allowedValues: ["mandatory", "elective", "practical", "theoretical"],
    example: "mandatory",
    descriptionEn: "mandatory, elective, practical, or theoretical",
    descriptionAr: "mandatory أو elective أو practical أو theoretical",
  },
  {
    id: "credit_hours",
    headerEn: "Credit Hours",
    headerAr: "الساعات المعتمدة",
    required: false,
    type: "number",
    example: "3",
    descriptionEn: "Optional credit hours",
    descriptionAr: "الساعات المعتمدة (اختياري)",
  },
  {
    id: "is_core",
    headerEn: "Core Subject",
    headerAr: "مادة أساسية",
    required: false,
    type: "boolean",
    allowedValues: ["true", "false"],
    example: "true",
    descriptionEn: "true or false",
    descriptionAr: "true أو false",
  },
  {
    id: "is_elective",
    headerEn: "Elective",
    headerAr: "اختيارية",
    required: false,
    type: "boolean",
    allowedValues: ["true", "false"],
    example: "false",
    descriptionEn: "true or false",
    descriptionAr: "true أو false",
  },
  {
    id: "is_lab_required",
    headerEn: "Lab Required",
    headerAr: "يتطلب معمل",
    required: false,
    type: "boolean",
    allowedValues: ["true", "false"],
    example: "false",
    descriptionEn: "true or false",
    descriptionAr: "true أو false",
  },
  {
    id: "description",
    headerEn: "Description",
    headerAr: "الوصف",
    required: false,
    type: "text",
    example: "",
    descriptionEn: "Optional subject notes",
    descriptionAr: "وصف أو ملاحظات اختيارية",
  },
];

export const subjectGridColumns: OrbisColumnDef[] = [
  {
    prop: "__idx",
    header: m.bulk_entry_grid_row_number(),
    size: 50,
    readonly: true,
  },
  { prop: "code", header: "code", size: 130, readonly: false },
  { prop: "name_ar", header: "name_ar", size: 190, readonly: false },
  { prop: "name", header: "name", size: 190, readonly: false },
  { prop: "subject_type", header: "subject_type", size: 130, readonly: false },
  { prop: "credit_hours", header: "credit_hours", size: 120, readonly: false },
  { prop: "is_core", header: "is_core", size: 110, readonly: false },
  { prop: "is_elective", header: "is_elective", size: 110, readonly: false },
  {
    prop: "is_lab_required",
    header: "is_lab_required",
    size: 110,
    readonly: false,
  },
  { prop: "description", header: "description", size: 220, readonly: false },
  {
    prop: "status",
    header: m.bulk_entry_grid_status(),
    size: 110,
    readonly: true,
  },
];

function parseOptionalBool(val: unknown): boolean | undefined {
  if (typeof val === "boolean") return val;
  const s = String(val ?? "")
    .trim()
    .toLowerCase();
  if (!s) return undefined;
  if (["true", "1", "yes", "y", "نعم"].includes(s)) return true;
  if (["false", "0", "no", "n", "لا"].includes(s)) return false;
  return undefined;
}

function validateSubjectCell(
  colId: string,
  value: unknown,
  row: SubjectRowData,
  refData: BulkReferenceData,
): BulkCellIssue | null {
  const str = String(value ?? "").trim();
  if (colId === "code") {
    if (!str) {
      return {
        severity: "BLOCKING_ERROR",
        columnId: "code",
        message: m.bulk_entry_required_field_missing({ field: "code" }),
      };
    }
    const existingMatch = refData.subjects?.find(
      (s) => (s.code ?? "").trim().toLowerCase() === str.toLowerCase(),
    );
    if (existingMatch) {
      return {
        severity: "BLOCKING_ERROR",
        columnId: "code",
        message: m.bulk_entry_duplicate_code({ code: str }),
      };
    }
  }
  if (colId === "name_ar" && !str && !String(row.name ?? "").trim()) {
    return {
      severity: "BLOCKING_ERROR",
      columnId: "name_ar",
      message: m.bulk_entry_required_field_missing({ field: "name_ar" }),
    };
  }
  if (colId === "credit_hours" && str) {
    const num = Number(str);
    if (!Number.isFinite(num) || num < 0) {
      return {
        severity: "BLOCKING_ERROR",
        columnId: "credit_hours",
        message: m.bulk_entry_invalid_number({ field: "credit_hours" }),
      };
    }
  }
  return null;
}

export const subjectImportProfile: BulkImportProfile<
  SubjectRowData,
  { subjectsToCreate: number }
> = {
  id: "subjects",
  displayName: {
    ar: "المواد الدراسية",
    en: "Academic Subjects",
  },
  description: {
    ar: "إضافة واستيراد المواد الدراسية جماعياً مع التحقق من عدم تكرار الرموز",
    en: "Bulk import academic subjects with duplicate code validation",
  },
  templateVersion: "ORBIS-TPL-SUBJECTS-2026.1",
  columnMetadata: subjectColumnMetadata,
  gridColumns: subjectGridColumns,

  async buildReferenceData(): Promise<BulkReferenceData> {
    const existing = await api.listSubjects();
    return {
      classes: [],
      teachers: [],
      sections: [],
      levels: [],
      subjects: existing.map((s) => ({
        id: s.id,
        code: s.code,
        name: s.name,
        nameAr: s.name_ar ?? s.name,
      })),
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
  },

  validateCell: validateSubjectCell,

  validateRow(row, allRows, rowIndex, refData, context): BulkCellIssue[] {
    const issues: BulkCellIssue[] = [];
    for (const colId of ["code", "name_ar", "credit_hours"] as const) {
      const issue = validateSubjectCell(
        colId,
        row[colId as keyof SubjectRowData],
        row,
        refData,
      );
      if (issue) issues.push(issue);
    }

    const code = String(row.code ?? "").trim();
    if (code) {
      const dupMap = context?.duplicateIndexes.get("code");
      const pair = dupMap?.get(code.toLowerCase());
      if (pair && (pair[0] !== rowIndex || pair[1] !== undefined)) {
        issues.push({
          severity: "BLOCKING_ERROR",
          columnId: "code",
          message: m.bulk_entry_duplicate_in_file({ value: code }),
        });
      }
    }
    void allRows;
    return issues;
  },

  async generatePreview(
    rows: SubjectRowData[],
  ): Promise<BulkPreviewSummary<{ subjectsToCreate: number }>> {
    return {
      totalRows: rows.length,
      validRowsCount: rows.length,
      errorRowsCount: 0,
      warningRowsCount: 0,
      details: { subjectsToCreate: rows.length },
    };
  },

  async commitChunk(rows: SubjectRowData[]): Promise<BulkChunkCommitResult> {
    const rowErrors: Array<{ rowNumber: number; reason: string }> = [];

    for (let idx = 0; idx < rows.length; idx += 1) {
      const data = rows[idx];
      const code = String(data.code ?? "").trim();
      const nameAr = String(data.name_ar ?? "").trim();
      const name = String(data.name ?? "").trim() || nameAr;
      const req: CreateSubjectRequest = {
        code,
        name,
        name_ar: nameAr || name,
        subject_type: String(data.subject_type ?? "").trim() || undefined,
        credit_hours: String(data.credit_hours ?? "").trim() || undefined,
        is_core: parseOptionalBool(data.is_core) ?? true,
        is_elective: parseOptionalBool(data.is_elective) ?? false,
        is_lab_required: parseOptionalBool(data.is_lab_required) ?? false,
        description: String(data.description ?? "").trim() || undefined,
      };
      try {
        await api.createSubject(req);
      } catch (err) {
        rowErrors.push({
          rowNumber: idx + 1,
          reason: err instanceof Error ? err.message : String(err),
        });
      }
    }

    return {
      success: rowErrors.length === 0,
      rowErrors: rowErrors.length > 0 ? rowErrors : undefined,
    };
  },
};
