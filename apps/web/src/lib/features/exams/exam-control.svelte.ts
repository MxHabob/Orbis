import {
  api,
  extractErrorMessage,
  type RecordGradeItemRequest,
} from "#lib/api";
import {
  gradePeriodOverride,
  isGradePeriodOverrideable,
} from "#lib/api/period-override";
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import { l } from "#lib/core/i18n";
import { buildExportFilename } from "#lib/shared/utils/export";
import { periodOverrides } from "#lib/shared/utils/period-override.svelte";
import {
  academicContext,
  authStore,
  effectiveContext,
  tabsStore,
} from "#lib/stores";
import { usePersistedPreference } from "#lib/core/preferences/persisted-state.svelte";
import { preferencesService } from "#lib/core/preferences/preferences.svelte";
import { confirmStore } from "#lib/stores/confirm.svelte";
import { orgContext } from "#lib/stores/org-context.svelte";
import { useUnsavedGuard } from "#lib/stores/unsaved-guard.svelte";
import type {
  GridRow,
  GridRowsChangeEvent,
  OrbisColumnDef,
  OrbisGrid,
} from "@orbis/svelte-grid";
import { toast } from "@orbis/ui";
import { onDestroy, tick, untrack } from "svelte";
import type ExcelJS from "exceljs";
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
} from "./section-grade-sheet";
import type {
  GradeWorkbookChange,
  GradeWorkbookInvalidCell,
  GradeWorkbookPlan,
} from "./grade-workbook";

export interface ExamControlOptions {
  readonly?: () => boolean;
}

export function createExamControlState(
  getOrgId: () => string,
  options?: ExamControlOptions,
) {
  const prefScope = () => ({ userId: authStore.userId, orgId: getOrgId() });
  const savedSectionId = usePersistedPreference(
    "grades.selectedSectionId",
    prefScope,
    { fallback: () => academicContext.selectedSectionId || "" },
  );
  const savedPeriodId = usePersistedPreference(
    "grades.selectedPeriodId",
    prefScope,
    {
      fallback: () => {
        const examPeriod = preferencesService.get(
          "exams.selectedPeriodId",
          prefScope(),
        );
        if (examPeriod) return examPeriod;
        const available = academicContext.allPeriods.filter(isGradeEntryOpen);
        return available.length === 1 ? available[0]!.id : "";
      },
    },
  );
  const savedSubjectId = usePersistedPreference(
    "grades.selectedSubjectId",
    prefScope,
    { fallback: () => "all" },
  );
  const savedStudentId = usePersistedPreference(
    "grades.selectedStudentId",
    prefScope,
    { fallback: () => "all" },
  );

  const sectionId = $derived(savedSectionId.value || null);
  const periodId = $derived.by(() => {
    const candidate = savedPeriodId.value;
    const periods = academicContext.allPeriods;
    if (
      candidate &&
      periods.length &&
      !periods.some((item) => item.id === candidate)
    ) {
      const available = periods.filter(isGradeEntryOpen);
      return available.length === 1 ? available[0]!.id : null;
    }
    return candidate || null;
  });
  const subjectId = $derived(savedSubjectId.value || "all");
  const studentId = $derived(savedStudentId.value || "all");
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
  let stagedBySection = $state<Map<string, Map<string, GradeWorkbookChange>>>(
    new Map(),
  );
  let stagedInvalidCells = $state<Map<string, GradeWorkbookInvalidCell>>(
    new Map(),
  );
  let spotlightCellId = $state<string | null>(null);
  let invalidCursor = $state(-1);
  let pendingFocusTarget = $state<GradeWorkbookInvalidCell | null>(null);

  const activeTabId = tabsStore.activeTabId || "default";
  const DRAFT_PREFIX = `orbis.draft.grades.v1:${activeTabId}:`;

  function draftKey(targetSectionId: string, targetPeriodId: string): string {
    return `${DRAFT_PREFIX}${targetSectionId}:${targetPeriodId}`;
  }

  function clearDraftForScope(
    targetSectionId: string | null,
    targetPeriodId: string | null,
  ) {
    if (
      typeof sessionStorage === "undefined" ||
      !targetSectionId ||
      !targetPeriodId
    )
      return;
    try {
      sessionStorage.removeItem(draftKey(targetSectionId, targetPeriodId));
    } catch {
      // Ignore storage errors
    }
  }

  function clearDraftForTab() {
    if (typeof sessionStorage === "undefined") return;
    try {
      for (let i = sessionStorage.length - 1; i >= 0; i--) {
        const key = sessionStorage.key(i);
        if (key?.startsWith(DRAFT_PREFIX)) {
          sessionStorage.removeItem(key);
        }
      }
    } catch {
      // Ignore storage errors
    }
  }

  function persistDraftForRows(
    targetSectionId: string | null,
    targetPeriodId: string | null,
    currentRows: SheetRow[],
    sheetSubjects: SheetSubject[],
  ) {
    if (
      typeof sessionStorage === "undefined" ||
      !targetSectionId ||
      !targetPeriodId
    )
      return;
    const diffs: Record<string, Record<string, SheetScore>> = {};
    for (const row of currentRows) {
      for (const subject of sheetSubjects) {
        for (const component of subject.components) {
          if (component.historical) continue;
          const value =
            (row[component.field] as SheetScore | undefined) ?? null;
          const saved = savedScore(row.savedGrades[component.field]);
          if (value !== saved) {
            (diffs[row.student_id] ??= {})[component.field] = value;
          }
        }
      }
    }
    try {
      const key = draftKey(targetSectionId, targetPeriodId);
      if (Object.keys(diffs).length === 0) {
        sessionStorage.removeItem(key);
      } else {
        sessionStorage.setItem(key, JSON.stringify(diffs));
      }
    } catch {
      // Ignore storage quota errors
    }
  }

  function overlayDraftOnRows(
    targetSectionId: string,
    targetPeriodId: string,
    baseRows: SheetRow[],
    sheetSubjects: SheetSubject[],
  ): SheetRow[] {
    if (typeof sessionStorage === "undefined") return baseRows;
    let diffs: Record<string, Record<string, SheetScore>> | null = null;
    try {
      const raw = sessionStorage.getItem(
        draftKey(targetSectionId, targetPeriodId),
      );
      if (!raw) return baseRows;
      diffs = JSON.parse(raw) as Record<string, Record<string, SheetScore>>;
    } catch {
      return baseRows;
    }
    if (!diffs) return baseRows;
    return baseRows.map((row) => {
      const studentDiffs = diffs?.[row.student_id];
      if (!studentDiffs) return row;
      return withSheetTotals(
        { ...row, ...studentDiffs },
        sheetSubjects,
        academicContext.gradeScaleItems,
      );
    });
  }

  const unregisterDraftCleanup = tabsStore.registerDraftCleanup(
    activeTabId,
    clearDraftForTab,
  );
  onDestroy(() => unregisterDraftCleanup());

  function resetPendingEdits() {
    clearDraftForTab();
    stagedBySection = new Map();
    stagedInvalidCells = new Map();
    spotlightCellId = null;
    invalidCursor = -1;
    pendingFocusTarget = null;
    rows = rows.map((row) => {
      const reset: SheetRow = { ...row };
      for (const subject of subjects) {
        for (const component of subject.components) {
          if (component.historical) continue;
          reset[component.field] = savedScore(row.savedGrades[component.field]);
        }
      }
      return withSheetTotals(reset, subjects, academicContext.gradeScaleItems);
    });
  }

  const guard = useUnsavedGuard({
    title: m.common_unsaved_changes(),
    preserveDraftOnTabSwitch: true,
    onSave: async () => {
      await save();
      return !isDirty;
    },
    onDiscard: resetPendingEdits,
  });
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
  const hasPendingOverride = $derived(
    periodId
      ? periodOverrides.hasAnyPending(
          visibleSubjects.map((subject) =>
            gradePeriodOverride(periodId, subject.id),
          ),
        )
      : false,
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
            sectionId &&
            stagedInvalidCells.has(
              `${sectionId}:${row.student_id}:${component.field}`,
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
    for (const [sId, map] of stagedBySection) {
      if (sId === sectionId) continue;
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

  $effect(() => {
    const selectedSection = sectionId;
    const selectedPeriod = period ? periodId : null;
    untrack(() => {
      void refresh(selectedSection, selectedPeriod);
    });
  });

  function overlayStagedOnRows(
    targetSectionId: string,
    baseRows: SheetRow[],
    sheetSubjects: SheetSubject[],
  ): SheetRow[] {
    const sectionChanges = stagedBySection.get(targetSectionId);
    const sectionInvalid = new Map<string, Record<string, unknown>>();
    for (const invalid of stagedInvalidCells.values()) {
      if (invalid.sectionId !== targetSectionId) continue;
      const fields = sectionInvalid.get(invalid.studentId) ?? {};
      fields[invalid.field] = invalid.rawValue;
      sectionInvalid.set(invalid.studentId, fields);
    }
    return baseRows.map((row) => {
      const edits: Record<string, unknown> = {
        ...(sectionInvalid.get(row.student_id) ?? {}),
      };
      if (sectionChanges) {
        for (const change of sectionChanges.values()) {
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

  async function refresh(
    selectedSection = sectionId,
    selectedPeriod = periodId,
  ) {
    const version = ++loadVersion;
    subjects = [];
    rows = [];
    rosterPeriodId = null;
    scopeCanEnter = null;
    loadError = false;
    isLoading = Boolean(selectedSection && selectedPeriod);
    if (!selectedSection || !selectedPeriod) return;
    try {
      const periods = await api.listAcademicPeriods();
      const sheet = await loadClassGradeSheet(
        selectedSection,
        selectedPeriod,
        periods,
      );
      if (version !== loadVersion) return;
      subjects = sheet.subjects;
      rosterPeriodId = sheet.rosterPeriodId;
      scopeCanEnter = sheet.canEnter;
      const withDraft = overlayDraftOnRows(
        selectedSection,
        selectedPeriod,
        sheet.rows,
        sheet.subjects,
      );
      rows = overlayStagedOnRows(selectedSection, withDraft, sheet.subjects);
      if (
        pendingFocusTarget &&
        pendingFocusTarget.sectionId === selectedSection
      ) {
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
    if (!sectionId) return "";
    const studentKey = String(row.student_id);
    const colKey = String(column.id);
    const fullKey = `${sectionId}:${studentKey}:${colKey}`;
    if (stagedInvalidCells.has(fullKey)) {
      return spotlightCellId === fullKey
        ? "bg-destructive/30 text-destructive font-bold ring-2 ring-inset ring-destructive"
        : "bg-destructive/20 text-destructive font-semibold";
    }
    if (stagedBySection.get(sectionId)?.has(`${studentKey}:${colKey}`)) {
      return "bg-primary/15 font-semibold";
    }
    return "";
  }

  async function jumpToNextInvalid() {
    if (!invalidList.length) return;
    invalidCursor = (invalidCursor + 1) % invalidList.length;
    const target = invalidList[invalidCursor]!;
    spotlightCellId = target.id;
    if (sectionId !== target.sectionId) {
      pendingFocusTarget = target;
      savedSectionId.value = target.sectionId;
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
    const nextBySection = new Map<string, Map<string, GradeWorkbookChange>>();
    for (const change of [...plan.changes, ...plan.conflicts]) {
      const map = nextBySection.get(change.sectionId) ?? new Map();
      map.set(`${change.studentId}:${change.field}`, change);
      nextBySection.set(change.sectionId, map);
    }
    const nextInvalid = new Map(
      plan.invalidCells.map((item) => [item.id, item]),
    );
    stagedBySection = nextBySection;
    stagedInvalidCells = nextInvalid;
    spotlightCellId = null;
    invalidCursor = -1;
    pendingFocusTarget = null;

    const totalValid = plan.changes.length + plan.conflicts.length;
    if (!totalValid && !plan.invalidCells.length) {
      toast.warning(m.exams_workbook_no_changes());
      return;
    }

    if (
      sectionId &&
      plan.sheets.some((sheet) => sheet.sectionId === sectionId)
    ) {
      rows = overlayStagedOnRows(sectionId, rows, subjects);
    } else if (plan.sheets[0]) {
      savedSectionId.value = plan.sheets[0].sectionId;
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
        requireHold: false,
      }))
    )
      return;
    resetPendingEdits();
    await refresh();
  }

  function applyRows(event: GridRowsChangeEvent) {
    if (!canEdit || busy) return;
    const updated = new Map(
      event.changedRows.map((row) => [row.student_id, row as SheetRow]),
    );
    if (sectionId) {
      const nextInvalid = new Map(stagedInvalidCells);
      let invalidChanged = false;
      for (const changed of event.changedRows) {
        const sid = String(changed.student_id);
        for (const subject of subjects) {
          for (const component of subject.components) {
            const fullKey = `${sectionId}:${sid}:${component.field}`;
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
    persistDraftForRows(sectionId, periodId, rows, subjects);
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
    persistDraftForRows(sectionId, periodId, rows, subjects);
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
        clearDraftForTab();
        stagedBySection = new Map();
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
      if (
        !periodOverrides.handleError(getOrgId(), error, {
          draftPreserved: isDirty,
        })
      )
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
      !sectionId ||
      !period ||
      !rosterPeriodId ||
      !subjects.length ||
      !rows.length ||
      bulkBusy
    )
      return;
    const scope = {
      sectionId,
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
          api.getSection(scope.sectionId),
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
        [
          {
            ...scope,
            sectionName: (arabic && section.name_ar) || section.name,
          },
        ],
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

  async function stageClassWorkbook(workbook: ExcelJS.Workbook) {
    const activeSectionId = sectionId;
    const selectedPeriodId = periodId;
    if (!activeSectionId || !selectedPeriodId) return;
    const [periods, section, { reviewGradeWorkbook }] = await Promise.all([
      api.listAcademicPeriods(),
      api.getSection(activeSectionId),
      import("./grade-workbook"),
    ]);
    const plan = await reviewGradeWorkbook(
      workbook,
      { orgId: getOrgId(), periodId: selectedPeriodId },
      async (scopeId) => {
        if (scopeId !== activeSectionId)
          throw new Error(m.exams_workbook_use_bulk());
        return {
          ...(await loadClassGradeSheet(scopeId, selectedPeriodId, periods)),
          sectionId: scopeId,
          sectionName: (arabic && section.name_ar) || section.name,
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
      savedSubjectId.value = "all";
      savedStudentId.value = "all";
      toast.success(m.exams_workbook_staged({ count: plan.changes.length }));
    } else {
      toast.warning(m.exams_workbook_no_changes());
    }
  }

  async function importWorkbook(file: File | undefined) {
    if (!file || !canEdit || busy) return;
    isImporting = true;
    try {
      const [{ default: ExcelJS }, { isGradeWorkbook }] = await Promise.all([
        import("exceljs"),
        import("./grade-workbook"),
      ]);
      const workbook = new ExcelJS.Workbook();
      await workbook.xlsx.load(await file.arrayBuffer());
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
        { draftPreserved: isDirty },
      );
    }
  }

  return {
    get sectionId() {
      return sectionId;
    },
    set sectionId(value) {
      const next = value ?? "";
      if (next === savedSectionId.value) return;
      savedSectionId.value = next;
      academicContext.selectedSectionId = next;
      savedSubjectId.value = "all";
      savedStudentId.value = "all";
    },
    get periodId() {
      return periodId;
    },
    set periodId(value) {
      const next = value ?? "";
      if (next === savedPeriodId.value) return;
      savedPeriodId.value = next;
      if (next) {
        preferencesService.set("exams.selectedPeriodId", next, prefScope());
      }
      savedSubjectId.value = "all";
      savedStudentId.value = "all";
    },
    get subjectId() {
      return subjectId;
    },
    set subjectId(value) {
      savedSubjectId.value = value || "all";
    },
    get studentId() {
      return studentId;
    },
    set studentId(value) {
      savedStudentId.value = value || "all";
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
    get hasPendingOverride() {
      return hasPendingOverride;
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
