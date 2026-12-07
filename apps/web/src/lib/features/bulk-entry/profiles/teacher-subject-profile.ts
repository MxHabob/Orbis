import type { OrbisColumnDef } from "@orbis/svelte-grid";
import { api, extractErrorMessage } from "$lib/api";
import { listAllEmployees } from "$lib/features/employees/queries";
import { getLocale } from "$lib/paraglide/runtime";
import * as m from "$lib/paraglide/messages";
import type {
  BulkCellIssue,
  BulkImportProfile,
  BulkPreviewSummary,
  BulkReferenceData,
  ColumnDefinitionMetadata,
  ReferenceItem,
} from "../types";

export interface TeacherSubjectRowData {
  rowNumber?: number;
  class_code: string;
  academic_period_code?: string;
  subject_code: string;
  teacher_code?: string;
  assistant_teacher_code?: string;
  substitute_teacher_code?: string;
  weekly_hours?: number | string;
  is_active?: boolean | string;
  [key: string]: unknown;
}

const UNASSIGN_TOKENS = new Set([
  "unassigned",
  "none",
  "null",
  "-",
  "غير مسند",
  "بدون معلم",
]);

const TRUE_TOKENS = new Set(["true", "1", "yes", "y", "نعم", "صح", "نشط"]);
const FALSE_TOKENS = new Set(["false", "0", "no", "n", "لا", "غير نشط"]);

export const teacherSubjectColumnMetadata: ColumnDefinitionMetadata[] = [
  {
    id: "class_code",
    headerAr: "رمز الصف أو معرفه*",
    headerEn: "Class Code or ID*",
    required: true,
    type: "reference",
    referenceSource: "classes",
    descriptionAr:
      "استخدم الرمز أو الاسم أو المعرّف المطابق في ورقة البيانات المرجعية.",
    descriptionEn:
      "Use the matching code, name, or ID from the Reference Data sheet.",
    example: "",
  },
  {
    id: "academic_period_code",
    headerAr: "رمز الفترة الأكاديمية (اختياري)",
    headerEn: "Academic Period Code (Optional)",
    required: false,
    type: "reference",
    referenceSource: "academicPeriods",
    descriptionAr: "يُستنتج تلقائياً من فترة الصف إذا تُرك فارغاً.",
    descriptionEn:
      "Inferred from the class period automatically if left blank.",
    example: "",
  },
  {
    id: "subject_code",
    headerAr: "رمز المادة أو معرفها*",
    headerEn: "Subject Code or ID*",
    required: true,
    type: "reference",
    referenceSource: "subjects",
    descriptionAr:
      "استخدم رمز المادة أو اسمها أو معرفها من ورقة البيانات المرجعية.",
    descriptionEn:
      "Use the subject code, name, or ID from the Reference Data sheet.",
    example: "",
  },
  {
    id: "teacher_code",
    headerAr: "المعلم الأساسي (اختياري / اتركه فارغاً لإلغاء الإسناد)",
    headerEn: "Primary Teacher (Optional / Blank to Unassign)",
    required: false,
    type: "reference",
    referenceSource: "teachers",
    descriptionAr:
      "الرقم الوظيفي أو الاسم أو المعرّف؛ اتركه فارغاً لإلغاء الإسناد.",
    descriptionEn:
      "Teacher employee number, name, or ID; leave blank to leave/set unassigned.",
    example: "",
  },
  {
    id: "assistant_teacher_code",
    headerAr: "المعلم المساعد (اختياري)",
    headerEn: "Assistant Teacher (Optional)",
    required: false,
    type: "reference",
    referenceSource: "teachers",
    descriptionAr: "الرقم الوظيفي أو الاسم للمعلم المساعد إن وُجد.",
    descriptionEn: "Optional assistant teacher employee number or name.",
    example: "",
  },
  {
    id: "substitute_teacher_code",
    headerAr: "المعلم البديل (اختياري)",
    headerEn: "Substitute Teacher (Optional)",
    required: false,
    type: "reference",
    referenceSource: "teachers",
    descriptionAr: "الرقم الوظيفي أو الاسم للمعلم البديل إن وُجد.",
    descriptionEn: "Optional substitute teacher employee number or name.",
    example: "",
  },
  {
    id: "weekly_hours",
    headerAr: "الحصص الأسبوعية",
    headerEn: "Weekly Hours",
    required: false,
    type: "integer",
    descriptionAr:
      "عدد صحيح من 0 إلى 60، أو اتركه فارغاً للإبقاء على القيمة الحالية.",
    descriptionEn:
      "Whole number from 0 to 60, or blank to preserve existing value.",
    example: "",
  },
  {
    id: "is_active",
    headerAr: "نشط (نعم/لا)",
    headerEn: "Active (Yes/No)",
    required: false,
    type: "boolean",
    descriptionAr: "اتركه فارغاً للتفعيل التلقائي أو أدخل نعم/لا.",
    descriptionEn: "Leave blank to activate or enter yes/no (true/false).",
    example: "",
  },
];

export const teacherSubjectGridColumns: OrbisColumnDef[] = [
  {
    id: "__idx",
    header: m.bulk_entry_grid_row_number(),
    width: 50,
    pin: "left",
    readonly: true,
  },
  {
    id: "status",
    header: m.bulk_entry_grid_status(),
    width: 120,
    pin: "left",
    type: "badge",
    readonly: true,
  },
  {
    id: "class_code",
    header: teacherSubjectColumnMetadata[0]!.headerAr,
    width: 190,
  },
  {
    id: "academic_period_code",
    header: teacherSubjectColumnMetadata[1]!.headerAr,
    width: 210,
  },
  {
    id: "subject_code",
    header: teacherSubjectColumnMetadata[2]!.headerAr,
    width: 190,
  },
  {
    id: "teacher_code",
    header: teacherSubjectColumnMetadata[3]!.headerAr,
    width: 220,
  },
  {
    id: "assistant_teacher_code",
    header: teacherSubjectColumnMetadata[4]!.headerAr,
    width: 190,
  },
  {
    id: "substitute_teacher_code",
    header: teacherSubjectColumnMetadata[5]!.headerAr,
    width: 190,
  },
  {
    id: "weekly_hours",
    header: teacherSubjectColumnMetadata[6]!.headerAr,
    width: 130,
    type: "integer",
  },
  {
    id: "is_active",
    header: teacherSubjectColumnMetadata[7]!.headerAr,
    width: 110,
    type: "boolean",
  },
];

function isUnassignValue(value: unknown): boolean {
  const normalized = String(value ?? "")
    .trim()
    .toLocaleLowerCase();
  return !normalized || UNASSIGN_TOKENS.has(normalized);
}

function parseOptionalBoolean(value: unknown): boolean | undefined | "invalid" {
  if (typeof value === "boolean") return value;
  const normalized = String(value ?? "")
    .trim()
    .toLocaleLowerCase();
  if (!normalized) return undefined;
  if (TRUE_TOKENS.has(normalized)) return true;
  if (FALSE_TOKENS.has(normalized)) return false;
  return "invalid";
}

function resolvePeriodForRow(
  row: TeacherSubjectRowData,
  refData: BulkReferenceData,
): ReferenceItem | undefined {
  const explicitPeriod = resolveUnique(
    refData.academicPeriods,
    row.academic_period_code,
  );
  if (explicitPeriod) return explicitPeriod;
  if (String(row.academic_period_code ?? "").trim()) return undefined;
  const classItem = resolveUnique(refData.classes, row.class_code);
  const classPeriodId = classItem?.meta?.periodId;
  if (!classPeriodId) return undefined;
  return refData.academicPeriods.find(
    (period) => period.id === String(classPeriodId),
  );
}

export const teacherSubjectImportProfile: BulkImportProfile<
  TeacherSubjectRowData,
  { assignmentsToCreate: number; assignmentsToUpdate: number }
> = {
  id: "teacher-subjects",
  displayName: {
    ar: "إسناد المعلمين والمواد",
    en: "Teacher & Subject Assignments",
  },
  description: {
    ar: "إسناد وتحديث وإلغاء إسناد المعلمين والمواد للصفوف والفترات مع التحقق من التكرار والأعباء",
    en: "Create, update, reassign, or unassign teachers and weekly hours for classes and periods with duplicate and validation checks",
  },
  templateVersion: "ORBIS-TPL-TEACHER-SUBJECT-2026.2",
  columnMetadata: teacherSubjectColumnMetadata,
  gridColumns: teacherSubjectGridColumns,

  async buildReferenceData(): Promise<BulkReferenceData> {
    const [
      classesResponse,
      subjectsResponse,
      periodsResponse,
      teachersResponse,
      allAssignments,
    ] = await Promise.all([
      api.listSections(),
      api.listSubjects(),
      api.listAcademicPeriods(),
      listAllEmployees({ employee_type: "teacher", status: "active" }),
      api.listSectionSubjects(),
    ]);

    const teachers = teachersResponse.items.filter(
      (employee) => employee.status === "active",
    );

    const classes = classesResponse
      .filter((item) => item.is_active)
      .map((item) => {
        const period = periodsResponse.find(
          (candidate) => candidate.id === item.period_id,
        );
        const periodName =
          getLocale() === "ar"
            ? period?.name_ar || period?.name || ""
            : period?.name || period?.name_ar || "";
        const details = [item.level, item.division, periodName]
          .filter(Boolean)
          .join(" · ");
        return {
          id: item.id,
          code: item.code || item.id,
          name: item.name,
          nameAr: item.name_ar || item.name,
          meta: {
            periodId: item.period_id,
            level: item.level,
            division: item.division || "",
            details,
          },
        };
      });
    const subjects = subjectsResponse
      .filter((item) => item.is_active)
      .map((item) => ({
        id: item.id,
        code: item.code || item.id,
        name: item.name,
        nameAr: item.name_ar || item.name,
      }));
    const academicPeriods = periodsResponse.map((item) => ({
      id: item.id,
      code: item.code || item.id,
      name: item.name,
      nameAr: item.name_ar || item.name,
    }));
    const teacherReferences = teachers.map((item) => ({
      id: item.id,
      code: item.employee_number || item.id,
      name: item.full_name || item.employee_number,
      nameAr: item.full_name_ar || item.full_name || item.employee_number,
      meta: { employeeNumber: item.employee_number },
    }));

    const existingSectionSubjectAssignments = allAssignments.map(
      (assignment) => ({
        id: assignment.id,
        sectionId: assignment.section_id,
        subjectId: assignment.subject_id,
        periodId: assignment.period_id,
        teacherId: assignment.instructor_id ?? "",
        assistantTeacherId: assignment.assistant_instructor_id ?? undefined,
        substituteTeacherId: assignment.substitute_instructor_id ?? undefined,
        weeklyHours: assignment.weekly_hours ?? null,
        isActive: assignment.is_active,
      }),
    );

    return {
      classes,
      teachers: teacherReferences,
      sections: [],
      levels: [],
      subjects,
      feeTemplates: [],
      discountTemplates: [],
      userGroups: [],
      assessmentSchemes: [],
      academicPeriods,
      enums: {
        genders: [],
        studyModes: [],
        employeeTypes: [],
        employmentTypes: [],
        bloodTypes: [],
        relationships: [],
      },
      existingSectionSubjectAssignments,
    };
  },

  validateCell(
    colId: string,
    value: unknown,
    _row: TeacherSubjectRowData,
    refData: BulkReferenceData,
  ): BulkCellIssue | null {
    const text = String(value ?? "").trim();
    if ((colId === "class_code" || colId === "subject_code") && !text) {
      return issue(
        colId,
        message("هذا الحقل مطلوب.", "This field is required."),
      );
    }

    if (
      (colId === "teacher_code" ||
        colId === "assistant_teacher_code" ||
        colId === "substitute_teacher_code") &&
      isUnassignValue(value)
    ) {
      return null;
    }

    const refSource = referenceSourceForField(colId);
    if (text && refSource && !resolveUnique(refData[refSource], text)) {
      return issue(
        colId,
        message(
          "القيمة غير موجودة أو غير فريدة في البيانات المرجعية.",
          "This value is missing or ambiguous in the Reference Data sheet.",
        ),
      );
    }

    if (colId === "weekly_hours" && text) {
      const hours = Number(text);
      if (!Number.isInteger(hours) || hours < 0 || hours > 60) {
        return issue(
          colId,
          message(
            "أدخل عدداً صحيحاً بين 0 و60 للحصص الأسبوعية.",
            "Enter a whole number between 0 and 60 for weekly hours.",
          ),
        );
      }
    }

    if (colId === "is_active" && text) {
      if (parseOptionalBoolean(value) === "invalid") {
        return issue(
          colId,
          message(
            "أدخل قيمة صحيحة مثل نعم أو لا.",
            "Enter a valid boolean value such as yes/no or true/false.",
          ),
        );
      }
    }

    return null;
  },

  validateRow(
    row: TeacherSubjectRowData,
    allRows: TeacherSubjectRowData[],
    rowIndex: number,
    refData: BulkReferenceData,
  ): BulkCellIssue[] {
    const issues: BulkCellIssue[] = [];
    const classItem = resolveUnique(refData.classes, row.class_code);
    const periodItem = resolvePeriodForRow(row, refData);
    const subjectItem = resolveUnique(refData.subjects, row.subject_code);

    if (
      classItem &&
      periodItem &&
      classItem.meta?.periodId &&
      classItem.meta.periodId !== periodItem.id
    ) {
      issues.push(
        issue(
          "academic_period_code",
          message(
            "الفترة الأكاديمية المحددة لا تطابق الفترة المرتبطة بالصف.",
            "The selected academic period does not match the class period.",
          ),
        ),
      );
    }

    if (classItem && periodItem && subjectItem) {
      const key = assignmentKey(classItem.id, subjectItem.id, periodItem.id);
      const duplicateRow = allRows.findIndex((other, index) => {
        if (index === rowIndex) return false;
        const otherClass = resolveUnique(refData.classes, other.class_code);
        const otherPeriod = resolvePeriodForRow(other, refData);
        const otherSubject = resolveUnique(
          refData.subjects,
          other.subject_code,
        );
        return (
          otherClass &&
          otherPeriod &&
          otherSubject &&
          assignmentKey(otherClass.id, otherSubject.id, otherPeriod.id) === key
        );
      });
      if (duplicateRow !== -1) {
        issues.push(
          issue(
            "subject_code",
            message(
              `هذا الإسناد مكرر في الصف ${allRows[duplicateRow]?.rowNumber ?? duplicateRow + 1} من الملف.`,
              `This assignment is duplicated in file row ${allRows[duplicateRow]?.rowNumber ?? duplicateRow + 1}.`,
            ),
          ),
        );
      } else if (
        refData.existingSectionSubjectAssignments.some(
          (item) =>
            assignmentKey(item.sectionId, item.subjectId, item.periodId) ===
            key,
        )
      ) {
        issues.push(
          warning(
            "subject_code",
            message(
              "سيتم تحديث الإسناد القائم لهذا الصف والمادة.",
              "Existing assignment will be updated for this class and subject.",
            ),
          ),
        );
      }
    }

    return issues;
  },

  async generatePreview(
    rows: TeacherSubjectRowData[],
    refData: BulkReferenceData,
  ): Promise<
    BulkPreviewSummary<{
      assignmentsToCreate: number;
      assignmentsToUpdate: number;
    }>
  > {
    let validRowsCount = 0;
    let errorRowsCount = 0;
    let warningRowsCount = 0;
    let assignmentsToCreate = 0;
    let assignmentsToUpdate = 0;

    for (let index = 0; index < rows.length; index++) {
      const row = rows[index]!;
      const invalidCell = teacherSubjectColumnMetadata.some(
        (column) =>
          this.validateCell(column.id, row[column.id], row, refData)
            ?.severity === "BLOCKING_ERROR",
      );
      const rowIssues = this.validateRow(row, rows, index, refData);
      const hasBlocking = rowIssues.some(
        (i) => i.severity === "BLOCKING_ERROR",
      );
      const hasWarning = rowIssues.some((i) => i.severity === "WARNING");

      if (invalidCell || hasBlocking) {
        errorRowsCount++;
      } else {
        validRowsCount++;
        if (hasWarning) {
          warningRowsCount++;
          assignmentsToUpdate++;
        } else {
          assignmentsToCreate++;
        }
      }
    }
    return {
      totalRows: rows.length,
      validRowsCount,
      errorRowsCount,
      warningRowsCount,
      details: { assignmentsToCreate, assignmentsToUpdate },
    };
  },

  async commitChunk(rows, _orgId, refData, onProgress) {
    const rowErrors: Array<{ rowNumber: number; reason: string }> = [];
    const seenInChunk = new Set<string>();
    const pendingOps: Array<{
      rowNumber: number;
      existingId?: string;
      sectionId: string;
      subjectId: string;
      periodId: string;
      teacherId: string | null;
      assistantTeacherId: string | null | undefined;
      substituteTeacherId: string | null | undefined;
      weeklyHours?: number;
      isActive?: boolean;
    }> = [];

    for (let index = 0; index < rows.length; index++) {
      const row = rows[index]!;
      const classItem = resolveUnique(refData.classes, row.class_code);
      const periodItem = resolvePeriodForRow(row, refData);
      const subjectItem = resolveUnique(refData.subjects, row.subject_code);
      const rowNumber = row.rowNumber || index + 1;

      const teacherId = isUnassignValue(row.teacher_code)
        ? null
        : resolveUnique(refData.teachers, row.teacher_code)?.id;
      if (!isUnassignValue(row.teacher_code) && !teacherId) {
        rowErrors.push({
          rowNumber,
          reason: message(
            "تعذر مطابقة المعلم الأساسي. تحقق من الاسم أو الرقم الوظيفي.",
            "Primary teacher reference could not be resolved.",
          ),
        });
        continue;
      }

      const assistantProvided =
        row.assistant_teacher_code !== undefined &&
        String(row.assistant_teacher_code).trim() !== "";
      const assistantTeacherId = isUnassignValue(row.assistant_teacher_code)
        ? assistantProvided
          ? null
          : undefined
        : resolveUnique(refData.teachers, row.assistant_teacher_code)?.id;
      if (
        assistantProvided &&
        !isUnassignValue(row.assistant_teacher_code) &&
        !assistantTeacherId
      ) {
        rowErrors.push({
          rowNumber,
          reason: message(
            "تعذر مطابقة المعلم المساعد. تحقق من الاسم أو الرقم الوظيفي.",
            "Assistant teacher reference could not be resolved.",
          ),
        });
        continue;
      }

      const substituteProvided =
        row.substitute_teacher_code !== undefined &&
        String(row.substitute_teacher_code).trim() !== "";
      const substituteTeacherId = isUnassignValue(row.substitute_teacher_code)
        ? substituteProvided
          ? null
          : undefined
        : resolveUnique(refData.teachers, row.substitute_teacher_code)?.id;
      if (
        substituteProvided &&
        !isUnassignValue(row.substitute_teacher_code) &&
        !substituteTeacherId
      ) {
        rowErrors.push({
          rowNumber,
          reason: message(
            "تعذر مطابقة المعلم البديل. تحقق من الاسم أو الرقم الوظيفي.",
            "Substitute teacher reference could not be resolved.",
          ),
        });
        continue;
      }

      if (!classItem || !periodItem || !subjectItem) {
        rowErrors.push({
          rowNumber,
          reason: message(
            "تعذر مطابقة الصف أو المادة أو الفترة الأكاديمية.",
            "Class, period, or subject reference could not be resolved.",
          ),
        });
        continue;
      }

      if (
        classItem.meta?.periodId &&
        classItem.meta.periodId !== periodItem.id
      ) {
        rowErrors.push({
          rowNumber,
          reason: message(
            "الفترة الأكاديمية المحددة لا تطابق الفترة المرتبطة بالصف.",
            "The selected academic period does not match the class period.",
          ),
        });
        continue;
      }

      const key = assignmentKey(classItem.id, subjectItem.id, periodItem.id);
      if (seenInChunk.has(key)) {
        rowErrors.push({
          rowNumber,
          reason: message(
            "هذا الإسناد مكرر في الملف.",
            "Duplicate assignment row in file.",
          ),
        });
        continue;
      }
      seenInChunk.add(key);

      const existing = refData.existingSectionSubjectAssignments.find(
        (item) =>
          assignmentKey(item.sectionId, item.subjectId, item.periodId) === key,
      );

      const weeklyHoursText = String(row.weekly_hours ?? "").trim();
      const parsedActive = parseOptionalBoolean(row.is_active);
      if (parsedActive === "invalid") {
        rowErrors.push({
          rowNumber,
          reason: message(
            "قيمة التفعيل غير صالحة.",
            "Invalid is_active boolean value.",
          ),
        });
        continue;
      }

      pendingOps.push({
        rowNumber,
        existingId: existing?.id,
        sectionId: classItem.id,
        subjectId: subjectItem.id,
        periodId: periodItem.id,
        teacherId: teacherId ?? null,
        assistantTeacherId,
        substituteTeacherId,
        weeklyHours: weeklyHoursText ? Number(weeklyHoursText) : undefined,
        isActive: parsedActive,
      });
    }

    let processedAssignments = 0;
    let failedAssignments = 0;
    onProgress?.({
      totalChunks: 1,
      currentChunk: 1,
      chunkSize: rows.length,
      totalRows: rows.length,
      processedRows: 0,
      committedRows: 0,
      failedRows: 0,
      isFinished: false,
      hasErrors: false,
    });

    for (let offset = 0; offset < pendingOps.length; offset += 20) {
      const batch = pendingOps.slice(offset, offset + 20);
      const results = await Promise.all(
        batch.map(async (op) => {
          try {
            if (op.existingId) {
              const updated = await api.updateSectionSubject(op.existingId, {
                instructor_id: op.teacherId,
                ...(op.assistantTeacherId !== undefined
                  ? { assistant_instructor_id: op.assistantTeacherId }
                  : {}),
                ...(op.substituteTeacherId !== undefined
                  ? { substitute_instructor_id: op.substituteTeacherId }
                  : {}),
                ...(op.weeklyHours !== undefined
                  ? { weekly_hours: op.weeklyHours }
                  : {}),
                is_active: op.isActive ?? true,
              });
              const idx = refData.existingSectionSubjectAssignments.findIndex(
                (item) => item.id === op.existingId,
              );
              if (idx >= 0) {
                refData.existingSectionSubjectAssignments[idx] = {
                  id: updated.id,
                  sectionId: updated.section_id,
                  subjectId: updated.subject_id,
                  periodId: updated.period_id,
                  teacherId: updated.instructor_id ?? "",
                  assistantTeacherId:
                    updated.assistant_instructor_id ?? undefined,
                  substituteTeacherId:
                    updated.substitute_instructor_id ?? undefined,
                  weeklyHours: updated.weekly_hours ?? null,
                  isActive: updated.is_active,
                };
              }
            } else {
              const created = await api.assignSectionSubject({
                section_id: op.sectionId,
                subject_id: op.subjectId,
                period_id: op.periodId,
                instructor_id: op.teacherId,
                assistant_instructor_id: op.assistantTeacherId ?? null,
                substitute_instructor_id: op.substituteTeacherId ?? null,
                weekly_hours: op.weeklyHours,
              });
              refData.existingSectionSubjectAssignments.push({
                id: created.id,
                sectionId: created.section_id,
                subjectId: created.subject_id,
                periodId: created.period_id,
                teacherId: created.instructor_id ?? "",
                assistantTeacherId:
                  created.assistant_instructor_id ?? undefined,
                substituteTeacherId:
                  created.substitute_instructor_id ?? undefined,
                weeklyHours: created.weekly_hours ?? null,
                isActive: created.is_active,
              });
            }
            return null;
          } catch (error) {
            return {
              rowNumber: op.rowNumber,
              reason: extractErrorMessage(error),
            };
          }
        }),
      );
      const batchErrors = results.filter(
        (result): result is { rowNumber: number; reason: string } =>
          result !== null,
      );
      rowErrors.push(...batchErrors);
      processedAssignments += batch.length;
      failedAssignments += batchErrors.length;
      onProgress?.({
        totalChunks: 1,
        currentChunk: 1,
        chunkSize: rows.length,
        totalRows: rows.length,
        processedRows: processedAssignments,
        committedRows: processedAssignments - failedAssignments,
        failedRows: failedAssignments,
        isFinished: offset + 20 >= pendingOps.length,
        hasErrors: failedAssignments > 0,
      });
    }

    return {
      success: true,
      rowErrors: rowErrors.length ? rowErrors : undefined,
    };
  },
};

function resolveUnique(items: ReferenceItem[], value: unknown) {
  const needle = String(value ?? "")
    .trim()
    .toLocaleLowerCase();
  if (!needle) return undefined;
  const matches = items.filter((item) =>
    [item.id, item.code, item.name, item.nameAr]
      .filter((candidate): candidate is string => Boolean(candidate))
      .some((candidate) => candidate.trim().toLocaleLowerCase() === needle),
  );
  return matches.length === 1 ? matches[0] : undefined;
}

function referenceSourceForField(
  field: string,
): "classes" | "academicPeriods" | "subjects" | "teachers" | undefined {
  switch (field) {
    case "class_code":
      return "classes";
    case "academic_period_code":
      return "academicPeriods";
    case "subject_code":
      return "subjects";
    case "teacher_code":
    case "assistant_teacher_code":
    case "substitute_teacher_code":
      return "teachers";
    default:
      return undefined;
  }
}

function assignmentKey(sectionId: string, subjectId: string, periodId: string) {
  return `${sectionId}:${subjectId}:${periodId}`;
}

function issue(columnId: string, text: string): BulkCellIssue {
  return { severity: "BLOCKING_ERROR", columnId, message: text };
}

function warning(columnId: string, text: string): BulkCellIssue {
  return { severity: "WARNING", columnId, message: text };
}

function message(ar: string, en: string) {
  return getLocale() === "ar" ? ar : en;
}
