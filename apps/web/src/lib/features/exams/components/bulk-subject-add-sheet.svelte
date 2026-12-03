<script lang="ts">
  import { createQuery } from "@tanstack/svelte-query";
  import { Button } from "@orbis/ui/button";
  import { OrbisGrid, selectionColumn, type GridActionEvent, type GridRowsChangeEvent, type OrbisColumnDef } from "@orbis/svelte-grid";
  import { Sheet, SheetContent, SheetHeader, SheetTitle } from "@orbis/ui/sheet";
  import { toast } from "@orbis/ui";
  import { api, extractErrorMessage } from "$lib/api";
  import { getLocale } from "$lib/paraglide/runtime";
  import { validateBulkExamSchedules, type BulkExamScheduleRow, type BulkExamScheduleError } from "../bulk-exam-schedules";

  let {
    open = $bindable(false), orgId, sessionId, periodId, examStartDate, examEndDate, onSuccess,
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

  const sectionById = $derived(new Map((sectionsQuery.data ?? []).map((section) => [String(section.id), section])));
  const subjectById = $derived(new Map((subjectsQuery.data ?? []).map((subject) => [String(subject.id), subject])));
  const sectionByOffering = $derived(new Map((offeringsQuery.data ?? []).map((offering) => [String(offering.id), String(offering.section_id)])));
  const existing = $derived((schedulesQuery.data ?? []).map(({ section_subject_id, exam_date, start_time, end_time }) => ({
    section_subject_id: String(section_subject_id), exam_date, start_time, end_time,
  })));
  const scheduledIds = $derived(new Set(existing.map((row) => row.section_subject_id)));
  const options = $derived((offeringsQuery.data ?? []).filter((offering) =>
    offering.is_active && offering.status === "active" &&
    sectionById.get(String(offering.section_id))?.is_active &&
    subjectById.get(String(offering.subject_id))?.is_active &&
    !scheduledIds.has(String(offering.id)),
  ));
  const visibleOptions = $derived(options.filter((offering) => !sectionFilter || String(offering.section_id) === sectionFilter));
  const selectedRows = $derived(Object.values(entries));
  const selectedIds = $derived(new Set(Object.keys(entries)));
  const errors = $derived(validateBulkExamSchedules(selectedRows, sectionByOffering, existing, examStartDate, examEndDate));
  const gridRows = $derived(visibleOptions.map((offering) => {
    const id = String(offering.id);
    const section = sectionById.get(String(offering.section_id));
    const subject = subjectById.get(String(offering.subject_id));
    const row = entries[id];
    return {
      id,
      subject_name: (ar ? subject?.name_ar : subject?.name) || subject?.name || "—",
      section_name: (ar ? section?.name_ar : section?.name) || section?.name || "—",
      exam_date: row?.exam_date || examStartDate,
      start_time: row?.start_time || "08:00",
      end_time: row?.end_time || "10:00",
      error_display: errors[id] ? errorText(errors[id]) : "",
    };
  }));
  const columns = $derived<OrbisColumnDef[]>([
    { ...selectionColumn(), pin: "colPinStart" },
    { id: "subject_name", prop: "subject_name", header: ar ? "المادة" : "Subject", width: 190, readonly: true, sort: true },
    { id: "section_name", prop: "section_name", header: ar ? "الشعبة" : "Section", width: 170, readonly: true, sort: true },
    { id: "exam_date", prop: "exam_date", header: ar ? "تاريخ الاختبار" : "Exam date", type: "date", width: 145,
      validate: (value) => typeof value === "string" && value >= examStartDate && value <= examEndDate || (ar ? "التاريخ خارج نطاق الدورة" : "Date outside session") },
    { id: "start_time", prop: "start_time", header: ar ? "من" : "From", width: 100,
      validate: (value) => typeof value === "string" && /^([01]\d|2[0-3]):[0-5]\d$/.test(value) || (ar ? "صيغة الوقت HH:MM" : "Use HH:MM") },
    { id: "end_time", prop: "end_time", header: ar ? "إلى" : "To", width: 100,
      validate: (value) => typeof value === "string" && /^([01]\d|2[0-3]):[0-5]\d$/.test(value) || (ar ? "صيغة الوقت HH:MM" : "Use HH:MM") },
    { id: "error_display", prop: "error_display", header: ar ? "المراجعة" : "Review", width: 225, readonly: true, cellClass: "text-destructive text-xs" },
  ]);
  const isLoading = $derived(sectionsQuery.isLoading || subjectsQuery.isLoading || offeringsQuery.isLoading || schedulesQuery.isLoading);
  const loadError = $derived(sectionsQuery.error || subjectsQuery.error || offeringsQuery.error || schedulesQuery.error);

  function errorText(code: BulkExamScheduleError) {
    const arabic = {
      offering: "المادة غير مرتبطة بشعبة في هذه الفترة",
      date: "التاريخ خارج نطاق الدورة أو غير صالح",
      time: "وقت البداية والنهاية غير صالح",
      duplicate: "المادة مجدولة مسبقًا في الدورة",
      overlap: "يوجد اختبار آخر للشعبة في الوقت نفسه",
    };
    const english = {
      offering: "Offering is not in this period",
      date: "Date is invalid or outside this session",
      time: "Start and end times are invalid",
      duplicate: "Offering is already scheduled",
      overlap: "Another exam overlaps for this section",
    };
    return (ar ? arabic : english)[code];
  }

  function suggestedRow(id: string, chosen: Record<string, BulkExamScheduleRow>): BulkExamScheduleRow {
    const fallback = { section_subject_id: id, exam_date: examStartDate, start_time: "08:00", end_time: "10:00" };
    const sectionId = sectionByOffering.get(id);
    const occupied = [...existing, ...Object.values(chosen)].filter((row) => sectionByOffering.get(row.section_subject_id) === sectionId);
    const start = new Date(`${examStartDate}T00:00:00Z`);
    const end = new Date(`${examEndDate}T00:00:00Z`);
    if (Number.isNaN(start.getTime()) || Number.isNaN(end.getTime())) return fallback;
    for (let day = new Date(start), days = 0; day <= end && days < 366; day.setUTCDate(day.getUTCDate() + 1), days++) {
      const exam_date = day.toISOString().slice(0, 10);
      for (let hour = 8; hour <= 18; hour += 2) {
        const candidate = {
          section_subject_id: id, exam_date,
          start_time: `${String(hour).padStart(2, "0")}:00`,
          end_time: `${String(hour + 2).padStart(2, "0")}:00`,
        };
        if (!occupied.some((row) => row.exam_date === exam_date && candidate.start_time < row.end_time && row.start_time < candidate.end_time)) return candidate;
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
      else if (!next[id] && Object.keys(next).length < 500) next[id] = suggestedRow(id, next);
    }
    entries = next;
    saveError = "";
  }

  function handleGridAction(event: GridActionEvent) {
    if (isSaving) return;
    if (event.actionId === "toggle-select") toggle(String(event.row.id), !!event.selected);
    if (event.actionId === "select-all") selectMany(event.selectedIds ?? [], !!event.selected);
  }

  function handleRowsChange(event: GridRowsChangeEvent) {
    if (isSaving) return;
    if (event.action !== "edit" && event.action !== "paste") return;
    const next = { ...entries };
    for (const row of event.changedRows) {
      const id = String(row.id ?? "");
      if (!sectionByOffering.has(id) || (!next[id] && Object.keys(next).length >= 500)) continue;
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
    if (!selectedRows.length || Object.keys(errors).length || isSaving || isLoading || loadError) return;
    isSaving = true;
    saveError = "";
    try {
      await api.scheduleExamsBulk({ exam_session_id: sessionId, items: selectedRows });
      toast.success(ar ? `تمت إضافة ${selectedRows.length} مواد إلى الدورة` : `Scheduled ${selectedRows.length} subjects`);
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
      <SheetTitle>{ar ? "إضافة مواد الدورة جماعيًا" : "Add session subjects in bulk"}</SheetTitle>
      <p class="text-xs text-muted-foreground">{ar ? "اختر المواد المرتبطة بشعب الفترة، ثم حدد موعد كل اختبار. تُحفظ جميع الاختبارات معًا." : "Select offerings in this period and set each exam time. All exams are saved together."}</p>
    </SheetHeader>

    <div class="flex-1 space-y-4 overflow-y-auto p-6">
      {#if loadError}
        <div class="flex items-center justify-between gap-3 rounded-md border border-destructive/30 p-3 text-sm text-destructive">
          <span>{extractErrorMessage(loadError)}</span>
          <Button variant="outline" size="sm" onclick={() => { sectionsQuery.refetch(); subjectsQuery.refetch(); offeringsQuery.refetch(); schedulesQuery.refetch(); }}>{ar ? "إعادة المحاولة" : "Retry"}</Button>
        </div>
      {:else if isLoading}
        <p class="text-sm text-muted-foreground">{ar ? "جار تحميل المواد…" : "Loading subjects…"}</p>
      {:else}
        <div class="flex flex-wrap items-center gap-2">
          <label for="bulk-exam-section" class="text-sm font-medium">{ar ? "الشعبة" : "Section"}</label>
          <select id="bulk-exam-section" class="h-9 min-w-48 rounded-md border border-border bg-background px-3 text-sm" bind:value={sectionFilter}>
            <option value="">{ar ? "كل الشعب" : "All sections"}</option>
            {#each [...sectionById.values()].filter((section) => section.is_active) as section (section.id)}
              <option value={section.id}>{(ar ? section.name_ar : section.name) || section.name}</option>
            {/each}
          </select>
          <Button variant="ghost" size="sm" onclick={() => entries = {}} disabled={!selectedRows.length || isSaving}>{ar ? "مسح الاختيار" : "Clear"}</Button>
          <span class="ms-auto text-xs text-muted-foreground">{ar ? `المحدد: ${selectedRows.length} / 500` : `Selected: ${selectedRows.length} / 500`}</span>
        </div>

        <p class="text-xs text-muted-foreground">{ar ? "حدد الصفوف من الجدول؛ يقترح النظام مواعيد متاحة. عدّل التاريخ والوقت مباشرة داخل الخلايا، ويمكنك البحث والفرز ولصق قيم متعددة." : "Select rows in the table for suggested times. Edit dates and times in cells, search, sort, or paste multiple values."}</p>

        {#if visibleOptions.length === 0}
          <p class="rounded-md border border-dashed p-8 text-center text-sm text-muted-foreground">{ar ? "لا توجد مواد متاحة للإضافة. تحقق من إسناد مواد شعب هذه الفترة أو من المواد المجدولة سابقًا." : "No available offerings. Check period assignments or existing schedules."}</p>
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
              emptyTitle={ar ? "لا توجد مواد" : "No subjects"}
            />
          </div>
        {/if}
      {/if}
      {#if saveError}<p role="alert" class="text-sm text-destructive">{saveError}</p>{/if}
    </div>

    <div class="flex shrink-0 items-center justify-end gap-2 border-t border-border/40 bg-background px-6 py-4">
      <Button variant="outline" size="sm" onclick={() => open = false} disabled={isSaving}>{ar ? "إلغاء" : "Cancel"}</Button>
      <Button size="sm" onclick={submit} disabled={isSaving || isLoading || !!loadError || !selectedRows.length || !!Object.keys(errors).length}>
        {isSaving ? (ar ? "جار الحفظ…" : "Saving…") : (ar ? `إضافة ${selectedRows.length} مواد` : `Add ${selectedRows.length} subjects`)}
      </Button>
    </div>
  </SheetContent>
</Sheet>
