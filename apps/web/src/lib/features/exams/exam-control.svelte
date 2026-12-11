<script lang="ts">
import { useQueryClient } from "@tanstack/svelte-query";
import { api, queryKeys } from "$lib/api";
import { l } from "$lib/core/i18n";
import { openPrintDialog } from "$lib/stores/print.svelte";
import { academicContext } from "$lib/stores";
import { ControlGrid } from "../academics";
import { createSectionsQuery } from "../academics/queries";
import BulkGradeWorkbooks from "./components/bulk-grade-workbooks.svelte";
import {
  type PrintScopeOption,
  type UnifiedPrintConfig,
} from "$lib/shared/components/print-dialog.svelte";
import * as m from "$lib/paraglide/messages";
import { createExamControlState } from "./exam-control.svelte.ts";

let {
  orgId,
  bulk = false,
  hideClassFilter = false,
  hideStudentFilter = false,
  readonlyMode = false,
}: {
  orgId: string;
  bulk?: boolean;
  hideClassFilter?: boolean;
  hideStudentFilter?: boolean;
  readonlyMode?: boolean;
} = $props();

const ctrl = createExamControlState(() => orgId, {
  readonly: () => readonlyMode,
});

const queryClient = useQueryClient();
const printSections = createSectionsQuery(() => orgId);
let printOpening = $state(false);

const teacherUnifiedReport = $derived<UnifiedPrintConfig | undefined>(
  ctrl.sectionId && ctrl.periodId
    ? {
        reportCode: "rep.academic.teacher-manual-grade-sheet",
        scope: { kind: "section", section_id: ctrl.sectionId },
        parameters: {
          period_id: { type: "id", value: ctrl.periodId },
          ...(ctrl.studentId && ctrl.studentId !== "all"
            ? { roster_student_id: { type: "id", value: ctrl.studentId } }
            : {}),
        },
        filenameBase: m.export_filename_teacher_grade_sheet(),
        extraActions: [
          {
            id: "xlsx",
            label: m.academics_teacher_sheet_export_xlsx(),
            format: "xlsx",
          },
          {
            id: "zip-teacher",
            label: m.academics_teacher_sheet_zip_by_teacher(),
            format: "pdf",
            bundle: "zip",
            parameters: { group_by: { type: "text", value: "teacher" } },
            filenameBase: m.export_filename_teacher_grade_sheets(),
          },
          {
            id: "zip-section",
            label: m.academics_teacher_sheet_zip_by_section(),
            format: "pdf",
            bundle: "zip",
            parameters: { group_by: { type: "text", value: "section" } },
            filenameBase: m.export_filename_teacher_grade_sheets(),
          },
        ],
      }
    : undefined,
);

async function openDocumentPrint() {
  const sectionId = ctrl.sectionId;
  const report = teacherUnifiedReport;
  if (!sectionId || !report || printOpening) return;

  const subjects = ctrl.subjects.filter((subject) => subject.isActive);
  const selected = subjects.find((subject) => subject.id === ctrl.subjectId);
  const subjectsByTeacher = new Map<string, typeof subjects>();
  for (const subject of subjects) {
    if (!subject.instructorId) continue;
    const assignments = subjectsByTeacher.get(subject.instructorId) ?? [];
    assignments.push(subject);
    subjectsByTeacher.set(subject.instructorId, assignments);
  }
  const scope = { kind: "section" as const, section_id: sectionId };
  const scopes: PrintScopeOption[] = selected
    ? [
        {
          id: "offering",
          category: "subject",
          label: l(selected.name_ar, selected.name) || selected.name,
          scope,
          unifiedParameters: {
            section_subject_id: { type: "id", value: selected.id },
          },
          xlsxBundle: "auto",
        },
      ]
    : [];
  printOpening = true;
  try {
    const teachers = await Promise.allSettled(
      [...subjectsByTeacher.keys()].map((id) =>
        queryClient.ensureQueryData({
          queryKey: queryKeys.employee.detail(id),
          queryFn: () => api.getEmployee(id),
          staleTime: 60_000,
        }),
      ),
    );
    [...subjectsByTeacher].forEach(([id, assignments], index) => {
      const result = teachers[index];
      const teacher = result?.status === "fulfilled" ? result.value : undefined;
      const name =
        l(teacher?.full_name_ar, teacher?.full_name) ||
        assignments
          .map((subject) => l(subject.name_ar, subject.name) || subject.name)
          .join(" / ");
      scopes.push({
        id,
        category: "teacher",
        label: m.academics_teacher_sheet_teacher_in_section({ name }),
        scope,
        unifiedParameters: { teacher_id: { type: "id", value: id } },
        xlsxBundle: assignments.length > 1 ? "zip" : "auto",
      });
    });

    if (
      ctrl.sectionId !== sectionId ||
      ctrl.periodId !== report.parameters?.period_id?.value
    )
      return;
    openPrintDialog("academic", [sectionId], undefined, {
      documentType: "GRADE_SHEET",
      sourceKey: "academic.teacher_manual_grade_sheet",
      defaultTemplateCode: "academic.teacher-manual-grade-sheet",
      scopes,
      sectionSelection: {
        initialSectionId: sectionId,
        xlsxBundle: "zip",
        options: (printSections.data ?? [])
          .filter((section) => section.is_active)
          .map((section) => ({
            id: section.id,
            label: l(section.name_ar, section.name) || section.name,
            xlsxBundle:
              section.id === sectionId && subjects.length <= 1 ? "auto" : "zip",
          })),
      },
      unifiedReport: report,
    });
  } finally {
    printOpening = false;
  }
}
</script>

<ControlGrid
  bind:sectionId={ctrl.sectionId}
  bind:periodId={ctrl.periodId}
  bind:subjectId={ctrl.subjectId}
  bind:studentId={ctrl.studentId}
  bind:gridRef={ctrl.gridRef}
  cellStyle={ctrl.cellStyle}
  periods={academicContext.allPeriods}
  period={ctrl.period}
  subjects={ctrl.subjects}
  rows={ctrl.rows}
  visibleRows={ctrl.visibleRows}
  columns={ctrl.columns}
  isLoading={ctrl.isLoading}
  loadError={ctrl.loadError}
  canEdit={ctrl.canEdit}
  entryOpen={ctrl.entryOpen}
  isDirty={ctrl.isDirty}
  busy={ctrl.busy || ctrl.bulkBusy || printOpening}
  isSaving={ctrl.isSaving}
  onRefresh={ctrl.reload}
  onSave={ctrl.save}
  onRowsChange={ctrl.applyRows}
  onRequestOverride={ctrl.canRequestOverride ? ctrl.requestGradeOverride : undefined}
  hasPendingOverride={ctrl.hasPendingOverride}
  {hideClassFilter}
  {hideStudentFilter}
  {readonlyMode}
>
  {#snippet children({ hasSheet, canCalculate })}
    {#if (bulk || ctrl.sectionId) && ctrl.period}
      {#key orgId + ":" + ctrl.period.id}
        <BulkGradeWorkbooks
          {orgId}
          period={ctrl.period}
          currentSectionId={ctrl.sectionId}
          blocked={ctrl.busy || ctrl.isExporting || printOpening}
          canEdit={ctrl.canWriteGrades}
          invalidCount={ctrl.invalidCount}
          invalidCurrent={ctrl.invalidCurrent}
          onPrint={hasSheet ? openDocumentPrint : undefined}
          onRefresh={hasSheet ? ctrl.reload : undefined}
          onCalculate={canCalculate ? ctrl.calculateRankings : undefined}
          isDirty={ctrl.isDirty}
          onBusyChange={(value) => (ctrl.bulkBusy = value)}
          onStageWorkbook={ctrl.stageImportedWorkbook}
          onJumpToInvalid={ctrl.jumpToNextInvalid}
        />
      {/key}
    {/if}
  {/snippet}
</ControlGrid>
