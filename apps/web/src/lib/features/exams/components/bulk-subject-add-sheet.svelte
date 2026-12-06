<script lang="ts">
import { createQuery } from "@tanstack/svelte-query";
import { Button } from "@orbis/ui/button";
import { Label } from "@orbis/ui/label";
import ClassSelect from "$lib/features/academics/components/class-select.svelte";
import {
  OrbisGrid,
  selectionColumn,
  type GridActionEvent,
  type GridRowsChangeEvent,
  type OrbisColumnDef,
} from "@orbis/svelte-grid";
import { Sheet, SheetContent, SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import { toast } from "@orbis/ui";
import { api, extractErrorMessage } from "$lib/api";
import { getLocale } from "$lib/paraglide/runtime";
import * as m from "$lib/paraglide/messages";
import {
  validateBulkExamSchedules,
  type BulkExamScheduleRow,
  type BulkExamScheduleError,
} from "../bulk-exam-schedules";

let {
  open = $bindable(false),
  orgId,
  sessionId,
  periodId,
  examStartDate,
  examEndDate,
  onSuccess,
}: {
  open: boolean;
  orgId: string;
  sessionId: string;
  periodId: string;
  examStartDate: string;
  examEndDate: string;
  onSuccess: () => void;
} = $props();

let sectionFilter = $state("");
let entries = $state<Record<string, BulkExamScheduleRow>>({});
let isSaving = $state(false);
let saveError = $state("");
const ar = $derived(getLocale() === "ar");

const sectionsQuery = createQuery(() => ({
  queryKey: ["exam-bulk-sections", orgId, periodId],
  queryFn: () => api.listSections(),
  enabled: open && !!orgId && !!periodId,
}));
const subjectsQuery = createQuery(() => ({
  queryKey: ["exam-bulk-subjects", orgId],
  queryFn: () => api.listSubjects(),
  enabled: open && !!orgId,
}));
const offeringsQuery = createQuery(() => ({
  queryKey: ["exam-bulk-offerings", orgId, periodId],
  queryFn: () => api.listSectionSubjects(undefined, periodId),
  enabled: open && !!orgId && !!periodId,
}));
const schedulesQuery = createQuery(() => ({
  queryKey: ["exam-bulk-schedules", orgId, sessionId],
  queryFn: () => api.listExamSchedules(sessionId),
  enabled: open && !!orgId && !!sessionId,
}));

const sectionById = $derived(
  new Map(
    (sectionsQuery.data ?? []).map((section) => [String(section.id), section]),
  ),
);
const subjectById = $derived(
  new Map(
    (subjectsQuery.data ?? []).map((subject) => [String(subject.id), subject]),
  ),
);
const sectionByOffering = $derived(
  new Map(
    (offeringsQuery.data ?? []).map((offering) => [
      String(offering.id),
      String(offering.section_id),
    ]),
  ),
);
const existing = $derived(
  (schedulesQuery.data ?? []).map(
    ({ section_subject_id, exam_date, start_time, end_time }) => ({
      section_subject_id: String(section_subject_id),
      exam_date,
      start_time,
      end_time,
    }),
  ),
);
const scheduledIds = $derived(
  new Set(existing.map((row) => row.section_subject_id)),
);
const options = $derived(
  (offeringsQuery.data ?? []).filter(
    (offering) =>
      offering.is_active &&
      offering.status === "active" &&
      sectionById.get(String(offering.section_id))?.is_active &&
      subjectById.get(String(offering.subject_id))?.is_active &&
      !scheduledIds.has(String(offering.id)),
  ),
);
const visibleOptions = $derived(
  options.filter(
    (offering) =>
      !sectionFilter || String(offering.section_id) === sectionFilter,
  ),
);
const selectedRows = $derived(Object.values(entries));
const selectedIds = $derived(new Set(Object.keys(entries)));
const errors = $derived(
  validateBulkExamSchedules(
    selectedRows,
    sectionByOffering,
    existing,
    examStartDate,
    examEndDate,
  ),
);
const gridRows = $derived(
  visibleOptions.map((offering) => {
    const id = String(offering.id);
    const section = sectionById.get(String(offering.section_id));
    const subject = subjectById.get(String(offering.subject_id));
    const row = entries[id];
    return {
      id,
      subject_name:
        (ar ? subject?.name_ar : subject?.name) || subject?.name || "—",
      section_name:
        (ar ? section?.name_ar : section?.name) || section?.name || "—",
      exam_date: row?.exam_date || examStartDate,
      start_time: row?.start_time || "08:00",
      end_time: row?.end_time || "10:00",
      error_display: errors[id] ? errorText(errors[id]) : "",
    };
  }),
);
const columns = $derived<OrbisColumnDef[]>([
  { ...selectionColumn(), pin: "colPinStart" },
  {
    id: "subject_name",
    prop: "subject_name",
    header: m.exams_bulk_subjects_col_subject(),
    width: 190,
    readonly: true,
    sort: true,
  },
  {
    id: "section_name",
    prop: "section_name",
    header: m.exams_bulk_subjects_col_section(),
    width: 170,
    readonly: true,
    sort: true,
  },
  {
    id: "exam_date",
    prop: "exam_date",
    header: m.exams_bulk_subjects_col_date(),
    type: "date",
    width: 145,
    validate: (value) =>
      (typeof value === "string" &&
        value >= examStartDate &&
        value <= examEndDate) ||
      m.exams_bulk_subjects_err_date(),
  },
  {
    id: "start_time",
    prop: "start_time",
    header: m.exams_bulk_subjects_col_from(),
    width: 100,
    validate: (value) =>
      (typeof value === "string" && /^([01]\d|2[0-3]):[0-5]\d$/.test(value)) ||
      m.exams_bulk_subjects_time_hint(),
  },
  {
    id: "end_time",
    prop: "end_time",
    header: m.exams_bulk_subjects_col_to(),
    width: 100,
    validate: (value) =>
      (typeof value === "string" && /^([01]\d|2[0-3]):[0-5]\d$/.test(value)) ||
      m.exams_bulk_subjects_time_hint(),
  },
  {
    id: "error_display",
    prop: "error_display",
    header: m.exams_bulk_subjects_col_review(),
    width: 225,
    readonly: true,
    cellClass: "text-destructive text-xs",
  },
]);
const isLoading = $derived(
  sectionsQuery.isLoading ||
    subjectsQuery.isLoading ||
    offeringsQuery.isLoading ||
    schedulesQuery.isLoading,
);
const loadError = $derived(
  sectionsQuery.error ||
    subjectsQuery.error ||
    offeringsQuery.error ||
    schedulesQuery.error,
);

function errorText(code: BulkExamScheduleError) {
  const map: Record<BulkExamScheduleError, string> = {
    offering: m.exams_bulk_subjects_err_unassigned(),
    date: m.exams_bulk_subjects_err_date(),
    time: m.exams_bulk_subjects_err_time(),
    duplicate: m.exams_bulk_subjects_err_duplicate(),
    overlap: m.exams_bulk_subjects_err_conflict(),
  };
  return map[code];
}

function suggestedRow(
  id: string,
  chosen: Record<string, BulkExamScheduleRow>,
): BulkExamScheduleRow {
  const fallback = {
    section_subject_id: id,
    exam_date: examStartDate,
    start_time: "08:00",
    end_time: "10:00",
  };
  const sectionId = sectionByOffering.get(id);
  const occupied = [...existing, ...Object.values(chosen)].filter(
    (row) => sectionByOffering.get(row.section_subject_id) === sectionId,
  );
  const start = new Date(`${examStartDate}T00:00:00Z`);
  const end = new Date(`${examEndDate}T00:00:00Z`);
  if (Number.isNaN(start.getTime()) || Number.isNaN(end.getTime()))
    return fallback;
  for (
    let day = new Date(start), days = 0;
    day <= end && days < 366;
    day.setUTCDate(day.getUTCDate() + 1), days++
  ) {
    const exam_date = day.toISOString().slice(0, 10);
    for (let hour = 8; hour <= 18; hour += 2) {
      const candidate = {
        section_subject_id: id,
        exam_date,
        start_time: `${String(hour).padStart(2, "0")}:00`,
        end_time: `${String(hour + 2).padStart(2, "0")}:00`,
      };
      if (
        !occupied.some(
          (row) =>
            row.exam_date === exam_date &&
            candidate.start_time < row.end_time &&
            row.start_time < candidate.end_time,
        )
      )
        return candidate;
    }
  }
  return fallback;
}

function toggle(id: string, selected: boolean) {
  const next = { ...entries };
  if (!selected) delete next[id];
  else if (!next[id] && Object.keys(next).length < 500) {
    next[id] = suggestedRow(id, next);
  }
  entries = next;
  saveError = "";
}

function selectMany(ids: string[], selected: boolean) {
  const next = { ...entries };
  for (const id of ids) {
    if (!selected) delete next[id];
    else if (!next[id] && Object.keys(next).length < 500)
      next[id] = suggestedRow(id, next);
  }
  entries = next;
  saveError = "";
}

function handleGridAction(event: GridActionEvent) {
  if (isSaving) return;
  if (event.actionId === "toggle-select")
    toggle(String(event.row.id), !!event.selected);
  if (event.actionId === "select-all")
    selectMany(event.selectedIds ?? [], !!event.selected);
}

function handleRowsChange(event: GridRowsChangeEvent) {
  if (isSaving) return;
  if (event.action !== "edit" && event.action !== "paste") return;
  const next = { ...entries };
  for (const row of event.changedRows) {
    const id = String(row.id ?? "");
    if (
      !sectionByOffering.has(id) ||
      (!next[id] && Object.keys(next).length >= 500)
    )
      continue;
    next[id] = {
      section_subject_id: id,
      exam_date: String(row.exam_date ?? ""),
      start_time: String(row.start_time ?? ""),
      end_time: String(row.end_time ?? ""),
    };
  }
  entries = next;
  saveError = "";
}

async function submit() {
  if (
    !selectedRows.length ||
    Object.keys(errors).length ||
    isSaving ||
    isLoading ||
    loadError
  )
    return;
  isSaving = true;
  saveError = "";
  try {
    await api.scheduleExamsBulk({
      exam_session_id: sessionId,
      items: selectedRows,
    });
    toast.success(
      m.exams_bulk_subjects_added_toast({ count: selectedRows.length }),
    );
    entries = {};
    open = false;
    onSuccess();
  } catch (error) {
    saveError = extractErrorMessage(error);
    await schedulesQuery.refetch();
  } finally {
    isSaving = false;
  }
}
</script>

<Sheet bind:open onOpenChange={(value) => { if (!value) { entries = {}; sectionFilter = ""; saveError = ""; } }}>
  <SheetContent contentClass="data-[side=end]:sm:!max-w-4xl" class="flex h-full flex-col overflow-hidden p-0">
    <SheetHeader class="shrink-0 border-b border-border/40 px-6 py-4 text-start">
      <SheetTitle>{m.exams_bulk_subjects_title()}</SheetTitle>
      <p class="text-xs text-muted-foreground">{m.exams_bulk_subjects_desc()}</p>
    </SheetHeader>

    <div class="flex-1 space-y-4 overflow-y-auto p-6">
      {#if loadError}
        <div class="flex items-center justify-between gap-3 rounded-md border border-destructive/30 p-3 text-sm text-destructive">
          <span>{extractErrorMessage(loadError)}</span>
          <Button variant="outline" size="sm" onclick={() => { sectionsQuery.refetch(); subjectsQuery.refetch(); offeringsQuery.refetch(); schedulesQuery.refetch(); }}>{m.onboarding_retry()}</Button>
        </div>
      {:else if isLoading}
        <p class="text-sm text-muted-foreground">{m.exams_bulk_subjects_loading()}</p>
      {:else}
        <div class="flex flex-wrap items-center gap-2">
          <Label for="bulk-exam-section" class="text-sm font-medium">{m.exams_bulk_subjects_col_section()}</Label>
          <ClassSelect
            {orgId}
            id="bulk-exam-section"
            items={[...sectionById.values()].filter((section) => section.is_active)}
            showAllOption
            allOptionLabel={m.exams_bulk_subjects_all_sections()}
            value={sectionFilter || null}
            onchange={(v) => (sectionFilter = v ?? "")}
            class="min-w-48"
          />
          <Button variant="ghost" size="sm" onclick={() => entries = {}} disabled={!selectedRows.length || isSaving}>{m.exams_bulk_subjects_clear_selection()}</Button>
          <span class="ms-auto text-xs text-muted-foreground">{m.exams_bulk_subjects_selected_count({ count: selectedRows.length })}</span>
        </div>

        <p class="text-xs text-muted-foreground">{m.exams_bulk_subjects_hint()}</p>

        {#if visibleOptions.length === 0}
          <p class="rounded-md border border-dashed p-8 text-center text-sm text-muted-foreground">{m.exams_bulk_subjects_none_available()}</p>
        {:else}
          <div class="h-[min(60dvh,42rem)] min-h-72 overflow-hidden rounded-md border border-border">
            <OrbisGrid
              {columns}
              source={gridRows}
              rowIdKey="id"
              selectedRowIds={selectedIds}
              onaction={handleGridAction}
              onrowschange={handleRowsChange}
              clientQuery
              headerSort
              fixedRows
              rtl={ar}
              readonly={isSaving}
              emptyTitle={m.exams_bulk_subjects_empty()}
            />
          </div>
        {/if}
      {/if}
      {#if saveError}<p role="alert" class="text-sm text-destructive">{saveError}</p>{/if}
    </div>

    <div class="flex shrink-0 items-center justify-end gap-2 border-t border-border/40 bg-background px-6 py-4">
      <Button variant="outline" size="sm" onclick={() => open = false} disabled={isSaving}>{m.common_action_cancel()}</Button>
      <Button size="sm" onclick={submit} disabled={isSaving || isLoading || !!loadError || !selectedRows.length || !!Object.keys(errors).length}>
        {isSaving ? m.common_saving() : m.exams_bulk_subjects_add_count({ count: selectedRows.length })}
      </Button>
    </div>
  </SheetContent>
</Sheet>
