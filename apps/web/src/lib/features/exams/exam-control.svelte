<script lang="ts">
import { academicContext } from "$lib/stores";
import { ControlGrid } from "../academics";
import BulkGradeWorkbooks from "./components/bulk-grade-workbooks.svelte";
import { createExamControlState } from "./exam-control.svelte.ts";

let {
  orgId,
  bulk = false,
  fixedClassId,
  fixedStudentId,
  hideClassFilter = false,
  hideStudentFilter = false,
  readonlyMode = false,
}: {
  orgId: string;
  bulk?: boolean;
  fixedClassId?: string | null;
  fixedStudentId?: string | null;
  hideClassFilter?: boolean;
  hideStudentFilter?: boolean;
  readonlyMode?: boolean;
} = $props();

const state = createExamControlState(() => orgId, {
  fixedClassId: () => fixedClassId,
  fixedStudentId: () => fixedStudentId,
  readonly: () => readonlyMode,
});
let importInput: HTMLInputElement;

function onFileChange(event: Event) {
  const input = event.currentTarget as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  void state.importWorkbook(file);
}
</script>

<ControlGrid
  bind:classId={state.classId}
  bind:periodId={state.periodId}
  bind:subjectId={state.subjectId}
  bind:studentId={state.studentId}
  bind:gridRef={state.gridRef}
  cellStyle={state.cellStyle}
  periods={academicContext.allPeriods}
  period={state.period}
  subjects={state.subjects}
  rows={state.rows}
  visibleRows={state.visibleRows}
  columns={state.columns}
  isLoading={state.isLoading}
  loadError={state.loadError}
  canEdit={state.canEdit}
  entryOpen={state.entryOpen}
  isDirty={state.isDirty}
  busy={state.busy || state.bulkBusy}
  isSaving={state.isSaving}
  isExporting={state.isExporting}
  isImporting={state.isImporting}
  isCalculating={state.isCalculating}
  onRefresh={state.reload}
  onSave={state.save}
  onRowsChange={state.applyRows}
  onCalculate={state.calculateRankings}
  onExport={state.exportWorkbook}
  onImport={() => importInput?.click()}
  onRequestOverride={state.canRequestOverride ? state.requestGradeOverride : undefined}
  {hideClassFilter}
  {hideStudentFilter}
  {readonlyMode}
>
  {#snippet children()}
    {#if (bulk || state.classId) && state.period}
      {#key orgId + ":" + state.period.id}
        <BulkGradeWorkbooks
          {orgId}
          period={state.period}
          currentClassId={state.classId}
          blocked={state.busy || state.isExporting}
          canEdit={state.canWriteGrades}
          invalidCount={state.invalidCount}
          invalidCurrent={state.invalidCurrent}
          onBusyChange={(value) => (state.bulkBusy = value)}
          onStageWorkbook={state.stageImportedWorkbook}
          onJumpToInvalid={state.jumpToNextInvalid}
        />
      {/key}
    {/if}
  {/snippet}
</ControlGrid>
<input bind:this={importInput} type="file" accept=".xlsx,.xls" class="hidden" onchange={onFileChange} />
