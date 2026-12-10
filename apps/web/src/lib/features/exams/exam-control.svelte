<script lang="ts">
import { openPrintDialog } from "$lib/stores/print.svelte";
import { academicContext } from "$lib/stores";
import { ControlGrid } from "../academics";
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
let importInput: HTMLInputElement;

const selectedOffering = $derived(
  ctrl.subjects.find((subject) => subject.id === ctrl.subjectId),
);

const teacherScopes = $derived<PrintScopeOption[]>(
  ctrl.sectionId && ctrl.periodId
    ? [
        ...(ctrl.subjectId && ctrl.subjectId !== "all"
          ? [
              {
                id: "subject",
                label:
                  ctrl.subjects.find((s) => s.id === ctrl.subjectId)?.name ??
                  m.academics_teacher_sheet(),
                scope: { kind: "section" as const, section_id: ctrl.sectionId },
              },
            ]
          : []),
        {
          id: "section",
          label: m.academics_teacher_sheet_zip_by_section(),
          scope: { kind: "section" as const, section_id: ctrl.sectionId },
        },
        {
          id: "org-teacher",
          label: m.academics_teacher_sheet_zip_by_teacher(),
          scope: { kind: "organization" as const },
        },
      ]
    : [],
);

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
          ...(selectedOffering
            ? {
                subject_id: { type: "id", value: selectedOffering.subjectId },
                ...(selectedOffering.instructorId
                  ? {
                      teacher_id: {
                        type: "id",
                        value: selectedOffering.instructorId,
                      },
                    }
                  : {}),
              }
            : {}),
        },
        filenameBase: m.export_filename_teacher_grade_sheet(),
        extraActions: [
          {
            id: "xlsx",
            label: m.academics_teacher_sheet_export_xlsx(),
            format: "xlsx",
            bundle: ctrl.subjectId && ctrl.subjectId !== "all" ? "auto" : "zip",
          },
          {
            id: "zip-teacher",
            label: m.academics_teacher_sheet_zip_by_teacher(),
            format: "pdf",
            bundle: "zip",
            scope: { kind: "organization" },
            parameters: { group_by: { type: "text", value: "teacher" } },
            filenameBase: m.export_filename_teacher_grade_sheets(),
          },
          {
            id: "zip-section",
            label: m.academics_teacher_sheet_zip_by_section(),
            format: "pdf",
            bundle: "zip",
            scope: { kind: "organization" },
            parameters: { group_by: { type: "text", value: "section" } },
            filenameBase: m.export_filename_teacher_grade_sheets(),
          },
        ],
      }
    : undefined,
);

function onFileChange(event: Event) {
  const input = event.currentTarget as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  void ctrl.importWorkbook(file);
}

function openDocumentPrint() {
  if (!ctrl.sectionId || !teacherUnifiedReport) return;
  openPrintDialog("academic", [ctrl.sectionId], undefined, {
    documentType: "GRADE_SHEET",
    sourceKey: "academic.teacher_manual_grade_sheet",
    defaultTemplateCode: "academic.teacher-manual-grade-sheet",
    scopes: teacherScopes,
    unifiedReport: teacherUnifiedReport,
  });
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
  busy={ctrl.busy || ctrl.bulkBusy}
  isSaving={ctrl.isSaving}
  isExporting={ctrl.isExporting}
  isImporting={ctrl.isImporting}
  isCalculating={ctrl.isCalculating}
  onRefresh={ctrl.reload}
  onSave={ctrl.save}
  onRowsChange={ctrl.applyRows}
  onCalculate={ctrl.calculateRankings}
  onExport={ctrl.exportWorkbook}
  onOpenTeacherPrintDialog={openDocumentPrint}
  onImport={() => importInput?.click()}
  onRequestOverride={ctrl.canRequestOverride ? ctrl.requestGradeOverride : undefined}
  hasPendingOverride={ctrl.hasPendingOverride}
  {hideClassFilter}
  {hideStudentFilter}
  {readonlyMode}
>
  {#snippet children()}
    {#if (bulk || ctrl.sectionId) && ctrl.period}
      {#key orgId + ":" + ctrl.period.id}
        <BulkGradeWorkbooks
          {orgId}
          period={ctrl.period}
          currentSectionId={ctrl.sectionId}
          blocked={ctrl.busy || ctrl.isExporting}
          canEdit={ctrl.canWriteGrades}
          invalidCount={ctrl.invalidCount}
          invalidCurrent={ctrl.invalidCurrent}
          onBusyChange={(value) => (ctrl.bulkBusy = value)}
          onStageWorkbook={ctrl.stageImportedWorkbook}
          onJumpToInvalid={ctrl.jumpToNextInvalid}
        />
      {/key}
    {/if}
  {/snippet}
</ControlGrid>
<input bind:this={importInput} type="file" accept=".xlsx,.xls" class="hidden" onchange={onFileChange} />
