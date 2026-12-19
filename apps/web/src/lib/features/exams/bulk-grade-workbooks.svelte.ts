import type ExcelJS from "exceljs";
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import {
  api,
  extractErrorMessage,
  type AcademicPeriodDto,
  type SectionDto,
} from "#lib/api";
import { academicContext } from "#lib/stores";
import { orgContext } from "#lib/stores/org-context.svelte";
import { buildExportFilename } from "#lib/shared/utils/export";
import { toast } from "@orbis/ui";
import { createClassesQuery } from "../academics/queries";
import {
  loadClassGradeSheet,
  loadGradeSheetReferences,
  withSheetTotals,
} from "./section-grade-sheet";
import type { GradeWorkbookPlan } from "./grade-workbook";

export function createBulkWorkbookState(options: {
  getOrgId: () => string;
  getPeriod: () => AcademicPeriodDto;
  getCurrentSectionId: () => string | null | undefined;
  getBlocked: () => boolean;
  getCanEdit: () => boolean;
  onBusyChange: (busy: boolean) => void;
  onStageWorkbook: (
    plan: GradeWorkbookPlan,
    fileName: string,
  ) => void | Promise<void>;
}) {
  const classes = createClassesQuery(options.getOrgId);
  const arabic = $derived(getLocale() === "ar");
  const label = (item: SectionDto | AcademicPeriodDto) =>
    (arabic && item.name_ar) || item.name;
  const sectionLabel = (section: SectionDto) =>
    [label(section), section.code].filter(Boolean).join(" / ");

  let selectedIds = $state<string[]>([]);
  let lastAutoSectionId = "";
  let filter = $state("");
  let busy = $state(false);
  let sectionsPopoverOpen = $state(false);

  $effect(() => {
    const currentSectionId = options.getCurrentSectionId();
    if (currentSectionId && currentSectionId !== lastAutoSectionId) {
      selectedIds = Array.from(new Set([...selectedIds, currentSectionId]));
      lastAutoSectionId = currentSectionId;
    }
  });

  const filtered = $derived(
    (classes.data ?? []).filter(
      (section) =>
        section.is_active &&
        sectionLabel(section)
          .toLocaleLowerCase()
          .includes(filter.trim().toLocaleLowerCase()),
    ),
  );

  function toggle(id: string) {
    selectedIds = selectedIds.includes(id)
      ? selectedIds.filter((item) => item !== id)
      : [...selectedIds, id];
  }

  function selectVisible() {
    selectedIds = Array.from(
      new Set([...selectedIds, ...filtered.map((item) => item.id)]),
    );
  }

  function clearSelection() {
    selectedIds = [];
  }

  function setBusy(value: boolean) {
    busy = value;
    options.onBusyChange(value);
  }

  async function exportSections() {
    if (options.getBlocked() || busy || !selectedIds.length) return;
    const period = options.getPeriod();
    const orgId = options.getOrgId();
    setBusy(true);
    try {
      const context = { orgId, periodId: period.id };
      const [periods, references] = await Promise.all([
        api.listAcademicPeriods(),
        loadGradeSheetReferences(),
      ]);
      const scopes = [];
      const empty: string[] = [];
      for (const sectionId of selectedIds) {
        const section = classes.data?.find((item) => item.id === sectionId);
        if (!section) continue;
        const scope = await loadClassGradeSheet(
          sectionId,
          period.id,
          periods,
          references,
        );
        if (
          !scope.rows.length ||
          !scope.subjects.some((subject) => subject.components.length)
        ) {
          empty.push(sectionLabel(section));
          continue;
        }
        scopes.push({
          ...scope,
          sectionId,
          sectionName: sectionLabel(section),
          rows: scope.rows.map((row) =>
            withSheetTotals(row, scope.subjects, []),
          ),
        });
      }
      if (empty.length || !scopes.length) {
        toast.warning(
          m.exams_workbook_empty_sections({
            sections: empty.join(m.common_list_separator()),
          }),
        );
        if (!scopes.length) return;
      }
      const { buildGradeWorkbook, downloadGradeWorkbook } = await import(
        "./grade-workbook"
      );
      const workbook = buildGradeWorkbook(
        {
          ...context,
          orgName: orgContext.displayName,
          periodLabel: label(period),
          yearLabel: arabic
            ? academicContext.yearLabelAr
            : academicContext.yearLabel,
          arabic,
        },
        scopes,
      );
      await downloadGradeWorkbook(
        workbook,
        buildExportFilename(
          [
            m.export_filename_grades_workbook(),
            label(period),
            new Date().toISOString().slice(0, 10),
          ],
          "xlsx",
        ),
      );
    } catch (error) {
      toast.error(extractErrorMessage(error));
    } finally {
      setBusy(false);
    }
  }

  async function createPlan(workbook: ExcelJS.Workbook) {
    const period = options.getPeriod();
    const orgId = options.getOrgId();
    const [periods, availableSections, references, { reviewGradeWorkbook }] =
      await Promise.all([
        api.listAcademicPeriods(),
        api.listSections(),
        loadGradeSheetReferences(),
        import("./grade-workbook"),
      ]);
    const sections = new Map(availableSections.map((item) => [item.id, item]));
    return reviewGradeWorkbook(
      workbook,
      { orgId, periodId: period.id },
      async (sectionId) => {
        const section = sections.get(sectionId);
        if (!section) throw new Error(m.exams_grade_sheet_file_context());
        const scope = await loadClassGradeSheet(
          sectionId,
          period.id,
          periods,
          references,
        );
        return { ...scope, sectionId, sectionName: sectionLabel(section) };
      },
      arabic,
    );
  }

  async function importFile(file: File | undefined) {
    if (!file || options.getBlocked() || busy || !options.getCanEdit()) return;
    setBusy(true);
    try {
      const { default: ExcelJS } = await import("exceljs");
      const workbook = new ExcelJS.Workbook();
      await workbook.xlsx.load(await file.arrayBuffer());
      const review = await createPlan(workbook);
      if (review.changes.length + review.conflicts.length > 50_000) {
        review.errors.push(m.exams_workbook_too_many_changes());
      }
      await options.onStageWorkbook(review, file.name);
    } catch (error) {
      toast.error(extractErrorMessage(error));
    } finally {
      setBusy(false);
    }
  }

  return {
    get classesLoading() {
      return classes.isLoading;
    },
    get classesError() {
      return classes.isError;
    },
    refetchClasses: () => classes.refetch(),
    get selectedIds() {
      return selectedIds;
    },
    get filtered() {
      return filtered;
    },
    get filter() {
      return filter;
    },
    set filter(value) {
      filter = value;
    },
    get busy() {
      return busy;
    },
    get sectionsPopoverOpen() {
      return sectionsPopoverOpen;
    },
    set sectionsPopoverOpen(value) {
      sectionsPopoverOpen = value;
    },
    label,
    toggle,
    selectVisible,
    clearSelection,
    exportSections,
    importFile,
  };
}
