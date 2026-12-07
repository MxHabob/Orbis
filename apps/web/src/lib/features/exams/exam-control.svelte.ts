import { onMount, tick, untrack } from "svelte";
import type * as XLSX from "xlsx";
import * as m from "$lib/paraglide/messages";
import { getLocale } from "$lib/paraglide/runtime";
import {
  api,
  extractErrorMessage,
  type RecordGradeItemRequest,
} from "$lib/api";
import {
  gradePeriodOverride,
  isGradePeriodOverrideable,
} from "$lib/api/period-override";
import { periodOverrides } from "$lib/shared/utils/period-override.svelte";
import { buildExportFilename } from "$lib/shared/utils/export";
import {
  academicContext,
  authStore,
  effectiveContext,
  uiStore,
} from "$lib/stores";
import { useUnsavedGuard } from "$lib/stores/unsaved-guard.svelte";
import { confirmStore } from "$lib/stores/confirm.svelte";
import { orgContext } from "$lib/stores/org-context.svelte";
import { toast } from "@orbis/ui";
import type {
  GridRow,
  GridRowsChangeEvent,
  OrbisColumnDef,
  OrbisGrid,
} from "@orbis/svelte-grid";
import {
  buildGradeGridColumns,
  isGradeEntryOpen,
  loadClassGradeSheet,
  makeGradeItem,
  parseSheetScore,
  savedScore,
  withSheetTotals,
  type SheetComponent,
  type SheetRow,
  type SheetScore,
  type SheetSubject,
} from "./class-grade-sheet";
import type {
  GradeWorkbookChange,
  GradeWorkbookInvalidCell,
  GradeWorkbookPlan,
} from "./grade-workbook";

export interface ExamControlOptions {
  fixedClassId?: () => string | null | undefined;
  fixedStudentId?: () => string | null | undefined;
  readonly?: () => boolean;
}

export function createExamControlState(
  getOrgId: () => string,
  options?: ExamControlOptions,
) {
  let classId = $state<string | null>(null);
  let periodId = $state<string | null>(null);
  let subjectId = $state<string | null>("all");
  let studentId = $state<string | null>("all");
  let subjects = $state.raw<SheetSubject[]>([]);
  let rows = $state.raw<SheetRow[]>([]);
  let isLoading = $state(false);
  let loadError = $state(false);
  let isSaving = $state(false);
  let isImporting = $state(false);
  let isExporting = $state(false);
  let isCalculating = $state(false);
  let loadVersion = 0;
  let rosterPeriodId = $state<string | null>(null);
  let scopeCanEnter = $state<boolean | null>(null);
  let bulkBusy = $state(false);
  let gridRef = $state<ReturnType<typeof OrbisGrid> | null>(null);
  let stagedByClass = $state<Map<string, Map<string, GradeWorkbookChange>>>(
    new Map(),
  );
  let stagedInvalidCells = $state<Map<string, GradeWorkbookInvalidCell>>(
    new Map(),
  );
  let spotlightCellId = $state<string | null>(null);
  let invalidCursor = $state(-1);
  let pendingFocusTarget = $state<GradeWorkbookInvalidCell | null>(null);

  const guard = useUnsavedGuard({ title: m.common_unsaved_changes() });
  const invalidList = $derived(Array.from(stagedInvalidCells.values()));
  const period = $derived(
    academicContext.allPeriods.find((item) => item.id === periodId),
  );
  const entryOpen = $derived(scopeCanEnter ?? isGradeEntryOpen(period));
  const canWriteGrades = $derived(
    effectiveContext.hasPermission("grade:write") &&
      !academicContext.isReadOnly,
  );
  const isReadonlyMode = $derived(Boolean(options?.readonly?.()));
  const canEdit = $derived(!isReadonlyMode && entryOpen && canWriteGrades);
  const arabic = $derived(getLocale() === "ar");

  const visibleSubjects = $derived(
    subjects.filter(
      (subject) =>
        subject.components.length > 0 &&
        (!subjectId || subjectId === "all" || subject.id === subjectId),
    ),
  );

  const canRequestOverride = $derived(
    canWriteGrades &&
      effectiveContext.hasPermission("workflow:write") &&
      isGradePeriodOverrideable(period) &&
      visibleSubjects.length > 0,
  );

  const visibleRows = $derived(
    !studentId || studentId === "all"
      ? rows
      : rows.filter((row) => row.student_id === studentId),
  );

  const pendingChanges = $derived.by(() => {
    const upserts: RecordGradeItemRequest[] = [];
    const deleteIds: string[] = [];
    if (!periodId) return { upserts, deleteIds };
    for (const row of rows) {
      for (const subject of subjects) {
        for (const component of subject.components) {
          if (component.historical) continue;
          const value = row[component.field] as SheetScore | undefined;
          if (
            classId &&
            stagedInvalidCells.has(
              `${classId}:${row.student_id}:${component.field}`,
            )
          ) {
            continue;
          }
          const saved = row.savedGrades[component.field];
          if (value == null) {
            if (saved?.id) deleteIds.push(saved.id);
            continue;
          }
          if (value === savedScore(saved)) continue;
          upserts.push(makeGradeItem(periodId, subject, component, row, value));
        }
      }
    }
    return { upserts, deleteIds };
  });

  const otherStagedItems = $derived.by(() => {
    const items: RecordGradeItemRequest[] = [];
    for (const [cId, map] of stagedByClass) {
      if (cId === classId) continue;
      for (const change of map.values()) {
        items.push(change.item);
      }
    }
    return items;
  });

  const busy = $derived(isSaving || isImporting || isCalculating);
  const isDirty = $derived(
    pendingChanges.upserts.length > 0 ||
      pendingChanges.deleteIds.length > 0 ||
      otherStagedItems.length > 0,
  );

  $effect(() => guard.setDirty(isDirty));

  function validateScore(
    raw: unknown,
    row: SheetRow,
    component: SheetComponent,
  ) {
    const saved = row.savedGrades[component.field];
    const value = parseSheetScore(raw, component.max_score);
    if (saved && !saved.component_code && !saved.component_id)
      return m.exams_grade_sheet_historical();
    if (value === undefined)
      return m.exams_grade_sheet_score_range({ max: component.max_score });
    return { ok: true, value };
  }

  const columns = $derived(
    buildGradeGridColumns(visibleSubjects, {
      arabic,
      validate: canEdit ? validateScore : undefined,
      showTotals: !subjectId || subjectId === "all",
      showGrade: academicContext.gradeScaleItems.length > 0,
    }),
  );

  onMount(() => {
    const scope = { userId: authStore.userId, organizationId: getOrgId() };
    classId =
      options?.fixedClassId?.() ||
      uiStore.getPreference(
        scope,
        "grades.selectedClassId",
        "",
        (value): value is string => typeof value === "string",
      ) ||
      academicContext.selectedClassId ||
      null;
    periodId =
      uiStore.getPreference(
        scope,
        "exams.selectedPeriodId",
        "",
        (value): value is string => typeof value === "string",
      ) || null;
  });

  $effect(() => {
    const fixedClass = options?.fixedClassId?.();
    if (fixedClass && classId !== fixedClass) {
      classId = fixedClass;
    }
  });

  $effect(() => {
    const periods = academicContext.allPeriods;
    if (
      periodId &&
      periods.length &&
      !periods.some((item) => item.id === periodId)
    )
      periodId = null;
    if (!periodId) {
      const available = periods.filter(isGradeEntryOpen);
      if (available.length === 1) periodId = available[0]!.id;
    }
  });

  $effect(() => {
    const selectedClass = options?.fixedClassId?.() || classId;
    const fixedStudent = options?.fixedStudentId?.();
    const selectedPeriod = periodId;
    const hasPeriod = Boolean(period);
    const scope = getOrgId();
    untrack(() => {
      if (!options?.fixedClassId) {
        academicContext.selectedClassId = selectedClass ?? "";
        uiStore.setPreference(
          { userId: authStore.userId, organizationId: scope },
          "grades.selectedClassId",
          selectedClass ?? "",
        );
      }
      if (hasPeriod && selectedPeriod) {
        uiStore.setPreference(
          { userId: authStore.userId, organizationId: scope },
          "exams.selectedPeriodId",
          selectedPeriod,
        );
      }
      subjectId = "all";
      studentId = fixedStudent || "all";
      void refresh(selectedClass, hasPeriod ? selectedPeriod : null);
    });
  });

  function overlayStagedOnRows(
    targetClassId: string,
    baseRows: SheetRow[],
    sheetSubjects: SheetSubject[],
  ): SheetRow[] {
    const classChanges = stagedByClass.get(targetClassId);
    const classInvalid = new Map<string, Record<string, unknown>>();
    for (const invalid of stagedInvalidCells.values()) {
      if (invalid.classId !== targetClassId) continue;
      const fields = classInvalid.get(invalid.studentId) ?? {};
      fields[invalid.field] = invalid.rawValue;
      classInvalid.set(invalid.studentId, fields);
    }
    return baseRows.map((row) => {
      const edits: Record<string, unknown> = {
        ...(classInvalid.get(row.student_id) ?? {}),
      };
      if (classChanges) {
        for (const change of classChanges.values()) {
          if (change.studentId === row.student_id) {
            edits[change.field] = change.after;
          }
        }
      }
      return withSheetTotals(
        Object.keys(edits).length ? { ...row, ...edits } : row,
        sheetSubjects,
        academicContext.gradeScaleItems,
      );
    });
  }

  async function refresh(selectedClass = classId, selectedPeriod = periodId) {
    const version = ++loadVersion;
    subjects = [];
    rows = [];
    rosterPeriodId = null;
    scopeCanEnter = null;
    loadError = false;
    isLoading = Boolean(selectedClass && selectedPeriod);
    if (!selectedClass || !selectedPeriod) return;
    try {
      const periods = await api.listAcademicPeriods();
      const sheet = await loadClassGradeSheet(
        selectedClass,
        selectedPeriod,
        periods,
      );
      if (version !== loadVersion) return;
      subjects = sheet.subjects;
      rosterPeriodId = sheet.rosterPeriodId;
      scopeCanEnter = sheet.canEnter;
      rows = overlayStagedOnRows(selectedClass, sheet.rows, sheet.subjects);
      if (pendingFocusTarget && pendingFocusTarget.classId === selectedClass) {
        const target = pendingFocusTarget;
        pendingFocusTarget = null;
        await tick();
        gridRef?.focusCell(target.studentId, target.field);
      }
    } catch (error) {
      if (version !== loadVersion) return;
      loadError = true;
      toast.error(extractErrorMessage(error));
    } finally {
      if (version === loadVersion) isLoading = false;
    }
  }

  function cellStyle(row: GridRow, column: OrbisColumnDef) {
    if (!classId) return "";
    const studentKey = String(row.student_id);
    const colKey = String(column.id);
    const fullKey = `${classId}:${studentKey}:${colKey}`;
    if (stagedInvalidCells.has(fullKey)) {
      return spotlightCellId === fullKey
        ? "bg-destructive/30 text-destructive font-bold ring-2 ring-inset ring-destructive"
        : "bg-destructive/20 text-destructive font-semibold";
    }
    if (stagedByClass.get(classId)?.has(`${studentKey}:${colKey}`)) {
      return "bg-primary/15 font-semibold";
    }
    return "";
  }

  async function jumpToNextInvalid() {
    if (!invalidList.length) return;
    invalidCursor = (invalidCursor + 1) % invalidList.length;
    const target = invalidList[invalidCursor]!;
    spotlightCellId = target.id;
    if (classId !== target.classId) {
      pendingFocusTarget = target;
      classId = target.classId;
      return;
    }
    await tick();
    gridRef?.focusCell(target.studentId, target.field);
  }

  async function stageImportedWorkbook(plan: GradeWorkbookPlan) {
    if (plan.errors.length) {
      toast.error(plan.errors[0]);
      return;
    }
    const nextByClass = new Map<string, Map<string, GradeWorkbookChange>>();
    for (const change of [...plan.changes, ...plan.conflicts]) {
      const map = nextByClass.get(change.classId) ?? new Map();
      map.set(`${change.studentId}:${change.field}`, change);
      nextByClass.set(change.classId, map);
    }
    const nextInvalid = new Map(
      plan.invalidCells.map((item) => [item.id, item]),
    );
    stagedByClass = nextByClass;
    stagedInvalidCells = nextInvalid;
    spotlightCellId = null;
    invalidCursor = -1;
    pendingFocusTarget = null;

    const totalValid = plan.changes.length + plan.conflicts.length;
    if (!totalValid && !plan.invalidCells.length) {
      toast.warning(m.exams_workbook_no_changes());
      return;
    }

    if (classId && plan.sheets.some((sheet) => sheet.classId === classId)) {
      rows = overlayStagedOnRows(classId, rows, subjects);
    } else if (plan.sheets[0]) {
      classId = plan.sheets[0].classId;
    }

    if (plan.invalidCells.length) {
      await tick();
      await jumpToNextInvalid();
    } else if (totalValid) {
      toast.success(m.exams_workbook_staged({ count: totalValid }));
    }
  }

  async function reload() {
    if (
      isDirty &&
      !(await confirmStore.prompt({
        title: m.common_unsaved_changes(),
        description: m.exams_grade_sheet_discard_prompt(),
        confirmText: m.exams_grade_sheet_discard(),
        cancelText: m.common_action_cancel(),
        variant: "destructive",
      }))
    )
      return;
    stagedByClass = new Map();
    stagedInvalidCells = new Map();
    spotlightCellId = null;
    invalidCursor = -1;
    pendingFocusTarget = null;
    await refresh();
  }

  function applyRows(event: GridRowsChangeEvent) {
    if (!canEdit || busy) return;
    const updated = new Map(
      event.changedRows.map((row) => [row.student_id, row as SheetRow]),
    );
    if (classId) {
      const nextInvalid = new Map(stagedInvalidCells);
      let invalidChanged = false;
      for (const changed of event.changedRows) {
        const sid = String(changed.student_id);
        for (const subject of subjects) {
          for (const component of subject.components) {
            const fullKey = `${classId}:${sid}:${component.field}`;
            if (nextInvalid.has(fullKey)) {
              const parsed = parseSheetScore(
                changed[component.field],
                component.max_score,
              );
              if (parsed !== undefined) {
                nextInvalid.delete(fullKey);
                invalidChanged = true;
                if (spotlightCellId === fullKey) spotlightCellId = null;
              }
            }
          }
        }
      }
      if (invalidChanged) stagedInvalidCells = nextInvalid;
    }
    rows = rows.map((row) => {
      const changed = updated.get(row.student_id);
      if (!changed) return row;
      return withSheetTotals(
        { ...changed },
        subjects,
        academicContext.gradeScaleItems,
      );
    });
  }

  function isGradeNotFoundError(error: unknown): boolean {
    const status = (error as { status?: number })?.status;
    if (status === 404) return true;
    return extractErrorMessage(error).toLowerCase().includes("not found");
  }

  function syncSavedRows(
    recordedGrades: Map<string, SheetRow["savedGrades"][string]>,
    deletedSet: Set<string>,
  ) {
    if (!recordedGrades.size && !deletedSet.size) return;
    rows = rows.map((row) => {
      const next: SheetRow = { ...row, savedGrades: { ...row.savedGrades } };
      for (const subject of subjects) {
        for (const component of subject.components) {
          const saved = next.savedGrades[component.field];
          if (saved?.id && deletedSet.has(saved.id)) {
            delete next.savedGrades[component.field];
            next[component.field] = null;
          }
          const grade = recordedGrades.get(
            `${row.student_id}:${subject.id}:${component.code}`,
          );
          if (!grade) continue;
          next[component.field] = savedScore(grade);
          next.savedGrades[component.field] = grade;
        }
      }
      return withSheetTotals(next, subjects, academicContext.gradeScaleItems);
    });
  }

  async function save() {
    const { upserts, deleteIds } = pendingChanges;
    const extraItems = otherStagedItems;
    if (
      !canEdit ||
      busy ||
      (upserts.length === 0 &&
        deleteIds.length === 0 &&
        extraItems.length === 0)
    )
      return;
    isSaving = true;
    const recordedGrades = new Map<string, SheetRow["savedGrades"][string]>();
    const deletedSet = new Set<string>();
    let bulkCount = 0;
    let recordedCount = 0;
    try {
      if (upserts.length > 0) {
        const result = await api.batchRecordGrades({ items: upserts });
        recordedCount = result.count;
        for (const grade of result.grades) {
          recordedGrades.set(
            `${grade.student_id}:${grade.section_subject_id}:${grade.component_code}`,
            grade,
          );
        }
      }
      if (extraItems.length > 0) {
        const bulkResult = await api.bulkRecordGrades({ items: extraItems });
        bulkCount = bulkResult.count;
        stagedByClass = new Map();
      }
      for (const id of deleteIds) {
        try {
          await api.deleteGrade(id);
          deletedSet.add(id);
        } catch (error) {
          if (isGradeNotFoundError(error)) {
            deletedSet.add(id);
          } else {
            throw error;
          }
        }
      }
      syncSavedRows(recordedGrades, deletedSet);
      const totalSaved = recordedCount + bulkCount + deletedSet.size;
      toast.success(
        m.common_control_save_success({ total: String(totalSaved) }),
      );
    } catch (error) {
      syncSavedRows(recordedGrades, deletedSet);
      if (!periodOverrides.handleError(getOrgId(), error))
        toast.error(extractErrorMessage(error));
    } finally {
      isSaving = false;
    }
  }

  async function calculateRankings() {
    if (!canEdit || busy || isDirty || !rows.length) return;
    const field =
      subjectId && subjectId !== "all" ? `total_${subjectId}` : "total";
    const ranked = rows.filter((row) => row[field] != null);
    if (!ranked.length) return;
    isCalculating = true;
    try {
      await api.calculateRankings({
        items: ranked.map((row) => ({
          id: row.student_id,
          score: String(row[field]),
        })),
      });
      toast.success(m.exams_control_rankings_calculated());
    } catch (error) {
      toast.error(extractErrorMessage(error));
    } finally {
      isCalculating = false;
    }
  }

  async function exportWorkbook() {
    if (
      !classId ||
      !period ||
      !rosterPeriodId ||
      !subjects.length ||
      !rows.length ||
      bulkBusy
    )
      return;
    const scope = {
      classId,
      rosterPeriodId,
      rows,
      subjects,
      canEnter: canEdit,
    };
    const selectedPeriod = period;
    isExporting = true;
    try {
      const [section, { buildGradeWorkbook, downloadGradeWorkbook }] =
        await Promise.all([
          api.getSection(scope.classId),
          import("./grade-workbook"),
        ]);
      const workbook = buildGradeWorkbook(
        {
          orgId: getOrgId(),
          periodId: selectedPeriod.id,
          orgName: orgContext.displayName,
          periodLabel:
            (arabic && selectedPeriod.name_ar) || selectedPeriod.name,
          yearLabel: arabic
            ? academicContext.yearLabelAr
            : academicContext.yearLabel,
          arabic,
        },
        [{ ...scope, className: (arabic && section.name_ar) || section.name }],
      );
      await downloadGradeWorkbook(
        workbook,
        buildExportFilename(
          [
            m.export_filename_grades_workbook(),
            (arabic && section.name_ar) || section.name,
            (arabic && period.name_ar) || period.name,
            new Date().toISOString().slice(0, 10),
          ],
          "xlsx",
        ),
      );
    } catch (error) {
      toast.error(extractErrorMessage(error));
    } finally {
      isExporting = false;
    }
  }

  async function stageClassWorkbook(workbook: XLSX.WorkBook) {
    const sectionId = classId;
    const selectedPeriodId = periodId;
    if (!sectionId || !selectedPeriodId) return;
    const [periods, section, { reviewGradeWorkbook }] = await Promise.all([
      api.listAcademicPeriods(),
      api.getSection(sectionId),
      import("./grade-workbook"),
    ]);
    const plan = await reviewGradeWorkbook(
      workbook,
      { orgId: getOrgId(), periodId: selectedPeriodId },
      async (scopeId) => {
        if (scopeId !== sectionId) throw new Error(m.exams_workbook_use_bulk());
        return {
          ...(await loadClassGradeSheet(scopeId, selectedPeriodId, periods)),
          classId: scopeId,
          className: (arabic && section.name_ar) || section.name,
        };
      },
      arabic,
    );
    if (plan.errors.length) {
      toast.error(plan.errors[0]);
      return;
    }
    if (plan.conflicts.length) {
      toast.error(m.exams_workbook_grade_changed());
      return;
    }
    const byId = new Map(rows.map((row) => [row.student_id, row]));
    const byStudent = new Map<string, Record<string, SheetScore>>();
    for (const change of plan.changes) {
      const row = byId.get(change.studentId);
      const saved = row?.savedGrades[change.field];
      const current = row?.[change.field] ?? null;
      if (
        !row ||
        (saved?.updated_at ?? null) !== change.revision ||
        (current !== savedScore(saved) && current !== change.after)
      ) {
        toast.error(m.exams_workbook_grade_changed());
        return;
      }
      const edits = byStudent.get(change.studentId) ?? {};
      edits[change.field] = change.after;
      byStudent.set(change.studentId, edits);
    }
    rows = rows.map((row) => {
      const edits = byStudent.get(row.student_id);
      return edits
        ? withSheetTotals(
            { ...row, ...edits },
            subjects,
            academicContext.gradeScaleItems,
          )
        : row;
    });
    if (plan.changes.length) {
      subjectId = "all";
      studentId = "all";
      toast.success(m.exams_workbook_staged({ count: plan.changes.length }));
    } else {
      toast.warning(m.exams_workbook_no_changes());
    }
  }

  async function importWorkbook(file: File | undefined) {
    if (!file || !canEdit || busy) return;
    isImporting = true;
    try {
      const [XLSX, { isGradeWorkbook }] = await Promise.all([
        import("xlsx"),
        import("./grade-workbook"),
      ]);
      const workbook = XLSX.read(await file.arrayBuffer(), { type: "array" });
      if (isGradeWorkbook(workbook)) {
        await stageClassWorkbook(workbook);
        return;
      }
      throw new Error(m.exams_workbook_invalid_template());
    } catch (error) {
      toast.error(extractErrorMessage(error));
    } finally {
      isImporting = false;
    }
  }

  function requestGradeOverride() {
    const activePeriodId = periodId;
    if (activePeriodId) {
      periodOverrides.open(
        getOrgId(),
        visibleSubjects.map((subject) =>
          gradePeriodOverride(activePeriodId, subject.id),
        ),
      );
    }
  }

  return {
    get classId() {
      return classId;
    },
    set classId(value) {
      classId = value;
    },
    get periodId() {
      return periodId;
    },
    set periodId(value) {
      periodId = value;
    },
    get subjectId() {
      return subjectId;
    },
    set subjectId(value) {
      subjectId = value;
    },
    get studentId() {
      return studentId;
    },
    set studentId(value) {
      studentId = value;
    },
    get gridRef() {
      return gridRef;
    },
    set gridRef(value) {
      gridRef = value;
    },
    get bulkBusy() {
      return bulkBusy;
    },
    set bulkBusy(value) {
      bulkBusy = value;
    },
    get period() {
      return period;
    },
    get subjects() {
      return subjects;
    },
    get rows() {
      return rows;
    },
    get visibleRows() {
      return visibleRows;
    },
    get columns() {
      return columns;
    },
    get isLoading() {
      return isLoading;
    },
    get loadError() {
      return loadError;
    },
    get canEdit() {
      return canEdit;
    },
    get canWriteGrades() {
      return canWriteGrades;
    },
    get entryOpen() {
      return entryOpen;
    },
    get isDirty() {
      return isDirty;
    },
    get busy() {
      return busy;
    },
    get isSaving() {
      return isSaving;
    },
    get isExporting() {
      return isExporting;
    },
    get isImporting() {
      return isImporting;
    },
    get isCalculating() {
      return isCalculating;
    },
    get canRequestOverride() {
      return canRequestOverride;
    },
    get invalidCount() {
      return invalidList.length;
    },
    get invalidCurrent() {
      return invalidCursor >= 0 && invalidCursor < invalidList.length
        ? invalidCursor + 1
        : 1;
    },
    cellStyle,
    reload,
    save,
    applyRows,
    calculateRankings,
    exportWorkbook,
    importWorkbook,
    stageImportedWorkbook,
    jumpToNextInvalid,
    requestGradeOverride,
  };
}
