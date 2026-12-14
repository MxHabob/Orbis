<script lang="ts">
import { useQueryClient } from "@tanstack/svelte-query";
import * as m from "$lib/paraglide/messages";
import { getLocale } from "$lib/paraglide/runtime";
import { formatDate } from "$lib/core/i18n";
import { TimetableGrid, toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import {
  OrbisGrid,
  selectionColumn,
  type GridActionEvent,
  type OrbisColumnDef,
} from "@orbis/svelte-grid";
import {
  Calendar,
  Check,
  Clipboard,
  ClockRotateRight,
  Plus,
  Trash,
} from "@orbis/icons";
import {
  api,
  extractErrorMessage,
  queryKeys,
  type ClassDto,
  type ExamScheduleDto,
  type ExamSessionDto,
  type SectionSubjectDto,
  type SubjectDto,
} from "$lib/api";
import SectionSelect from "$lib/features/academics/components/section-select.svelte";
import SplitActionMenu, {
  type SplitActionItem,
} from "$lib/shared/components/split-action-menu.svelte";

let {
  orgId,
  session,
  schedules,
  sections,
  sectionSubjects,
  subjects,
  canEdit,
  canActivate = canEdit,
  onBulkAdd,
  onInspectSchedule,
}: {
  orgId: string;
  session: ExamSessionDto;
  schedules: ExamScheduleDto[];
  sections: ClassDto[];
  sectionSubjects: SectionSubjectDto[];
  subjects: SubjectDto[];
  canEdit: boolean;
  canActivate?: boolean;
  onBulkAdd: () => void;
  onInspectSchedule?: (scheduleId: string) => void;
} = $props();

const queryClient = useQueryClient();
const isArabic = $derived(getLocale() === "ar");

let viewMode = $state<"studio" | "timeline" | "table">("studio");
let selectedSectionId = $state<string>("");
let selectedScheduleIdSet = $state<Set<string>>(new Set());
let isUpdatingStatus = $state(false);

const sectionSubjectMap = $derived(
  new Map(sectionSubjects.map((ss) => [ss.id, ss])),
);
const subjectMap = $derived(new Map(subjects.map((s) => [s.id, s])));
const sectionMap = $derived(new Map(sections.map((s) => [s.id, s])));

function displayName(
  item: { name?: string | null; name_ar?: string | null } | undefined,
  fallback = "—",
): string {
  if (!item) return fallback;
  return isArabic
    ? item.name_ar || item.name || fallback
    : item.name || fallback;
}

const filteredSchedules = $derived.by(() => {
  if (!selectedSectionId || selectedSectionId === "all") return schedules;
  return schedules.filter((s) => {
    const ss = sectionSubjectMap.get(s.section_subject_id ?? "");
    return ss?.section_id === selectedSectionId;
  });
});

// Timeline helpers (matching academic-calendar.svelte)
function toUtcDay(dateStr: string): number {
  const t = new Date(`${dateStr}T00:00:00Z`).getTime();
  return Number.isNaN(t) ? 0 : t;
}

function getTimelinePosition(examDate: string): {
  leftPct: number;
  widthPct: number;
} {
  const start = toUtcDay(session.start_date);
  const end = toUtcDay(session.end_date);
  const day = toUtcDay(examDate);
  const span = Math.max(end - start, 86_400_000);
  const offset = Math.max(0, Math.min(day - start, span));
  const leftPct = Math.round((offset / span) * 90);
  return { leftPct, widthPct: 10 };
}

const groupedByDate = $derived.by(() => {
  const map = new Map<string, ExamScheduleDto[]>();
  for (const s of filteredSchedules) {
    const list = map.get(s.exam_date) ?? [];
    list.push(s);
    map.set(s.exam_date, list);
  }
  return [...map.entries()].sort((a, b) => a[0].localeCompare(b[0]));
});

// TimetableGrid data
const uniqueDates = $derived(groupedByDate.map(([date]) => date));
const dateIndexMap = $derived(
  new Map(uniqueDates.map((date, index) => [date, index])),
);

const gridWeekdays = $derived(
  uniqueDates.map((date, index) => ({
    value: index + 1,
    day: index + 1,
    label: formatDate(date),
  })),
);

const uniqueTimeRanges = $derived.by(() => {
  const byKey = new Map<
    string,
    { key: string; start_time: string; end_time: string }
  >();
  for (const s of filteredSchedules) {
    const key = `${s.start_time}-${s.end_time}`;
    if (!byKey.has(key)) {
      byKey.set(key, {
        key,
        start_time: s.start_time,
        end_time: s.end_time,
      });
    }
  }
  return [...byKey.values()].sort((a, b) =>
    a.start_time.localeCompare(b.start_time),
  );
});

const gridTimeSlots = $derived.by(() => {
  const slots: Array<{
    id: string;
    slot_index: number;
    day_of_week: number;
    start_time: string;
    end_time: string;
    name: string;
    is_break: boolean;
  }> = [];
  for (let dayIdx = 0; dayIdx < uniqueDates.length; dayIdx += 1) {
    const dayValue = dayIdx + 1;
    for (let rangeIdx = 0; rangeIdx < uniqueTimeRanges.length; rangeIdx += 1) {
      const range = uniqueTimeRanges[rangeIdx];
      slots.push({
        id: `${dayValue}:${range.key}`,
        slot_index: rangeIdx + 1,
        day_of_week: dayValue,
        start_time: range.start_time,
        end_time: range.end_time,
        name: `${range.start_time.slice(0, 5)} – ${range.end_time.slice(0, 5)}`,
        is_break: false,
      });
    }
  }
  return slots;
});

const studioLessons = $derived.by(() =>
  filteredSchedules.map((s) => {
    const ss = sectionSubjectMap.get(s.section_subject_id ?? "");
    const dayValue = (dateIndexMap.get(s.exam_date) ?? 0) + 1;
    return {
      id: s.id,
      time_slot_id: `${dayValue}:${s.start_time}-${s.end_time}`,
      day_of_week: dayValue,
      section_subject_id: s.section_subject_id,
      subject_id: ss?.subject_id ?? "",
      section_id: ss?.section_id ?? "",
      teacher_id: null,
      room_id: null,
      is_draft: session.status === "draft",
    };
  }),
);

function getSubjectName(subjectId: string): string {
  return displayName(subjectMap.get(subjectId), m.exams_col_subject());
}

function getClassName(sectionId: string): string {
  return displayName(sectionMap.get(sectionId), m.exams_col_section());
}

function getTeacherName(): string {
  return "";
}

function getRoomName(): string {
  return "";
}

const PALETTE = [
  "#3b82f6",
  "#10b981",
  "#8b5cf6",
  "#f59e0b",
  "#ef4444",
  "#06b6d4",
  "#ec4899",
];

function getSubjectColor(subjectId: string): string {
  let hash = 0;
  for (let i = 0; i < subjectId.length; i++) {
    hash = (hash * 31 + subjectId.charCodeAt(i)) | 0;
  }
  return PALETTE[Math.abs(hash) % PALETTE.length];
}

// Table rows
const tableRows = $derived.by(() =>
  filteredSchedules.map((s) => {
    const ss = sectionSubjectMap.get(s.section_subject_id ?? "");
    const sub = ss ? subjectMap.get(ss.subject_id) : undefined;
    const sec = ss ? sectionMap.get(ss.section_id) : undefined;
    return {
      id: s.id,
      subject: displayName(sub),
      section: displayName(sec),
      exam_date: formatDate(s.exam_date),
      time: `${s.start_time} – ${s.end_time}`,
    };
  }),
);

const tableColumns: OrbisColumnDef[] = $derived([
  ...(canEdit ? [selectionColumn()] : []),
  { prop: "subject", name: m.exams_col_subject(), size: 240, readonly: true },
  { prop: "section", name: m.exams_col_section(), size: 180, readonly: true },
  { prop: "exam_date", name: m.exams_col_date(), size: 150, readonly: true },
  { prop: "time", name: m.exams_col_time(), size: 160, readonly: true },
]);

function handleTableAction(event: GridActionEvent) {
  if (event.actionId === "dblclick" && event.row?.id && onInspectSchedule) {
    onInspectSchedule(String(event.row.id));
    return;
  }
  if (event.actionId === "toggle-select") {
    const next = new Set(selectedScheduleIdSet);
    const id = String(event.row.id);
    if (event.selected) next.add(id);
    else next.delete(id);
    selectedScheduleIdSet = next;
  } else if (event.actionId === "select-all") {
    selectedScheduleIdSet = event.selected
      ? new Set(event.selectedIds ?? [])
      : new Set();
  }
}

async function handleDeleteSchedule(scheduleId: string) {
  try {
    await api.deleteExamSchedule(scheduleId);
    await queryClient.invalidateQueries({
      queryKey: queryKeys.exam.schedules(session.id),
    });
    toast.success(m.common_alert_deleted_successfully());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}

async function handleDeleteSelected() {
  if (selectedScheduleIdSet.size === 0) return;
  try {
    for (const id of selectedScheduleIdSet) {
      await api.deleteExamSchedule(id);
    }
    selectedScheduleIdSet = new Set();
    await queryClient.invalidateQueries({
      queryKey: queryKeys.exam.schedules(session.id),
    });
    toast.success(m.common_alert_deleted_successfully());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}

async function handleApproveDraft() {
  isUpdatingStatus = true;
  try {
    await api.updateExamSession(session.id, { status: "scheduled" });
    await queryClient.invalidateQueries({
      queryKey: queryKeys.exam.session(session.id),
    });
    toast.success(m.common_grades_save_success());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isUpdatingStatus = false;
  }
}

const scheduleSplitActions = $derived.by<SplitActionItem[]>(() => {
  const items: SplitActionItem[] = [
    {
      id: "bulk-add",
      label: m.exams_action_bulk_add(),
      icon: Plus,
      onSelect: onBulkAdd,
    },
  ];
  if (selectedScheduleIdSet.size > 0) {
    items.push({
      id: "delete-selected",
      label: `${m.common_action_delete()} (${selectedScheduleIdSet.size})`,
      icon: Trash,
      destructive: true,
      separatorBefore: true,
      onSelect: handleDeleteSelected,
    });
  }
  return items;
});
</script>

<section class="flex min-h-0 min-w-0 flex-1 flex-col gap-3 overflow-hidden">
  <!-- Studio Header Bar -->
  <div class="flex shrink-0 items-center justify-between gap-2 overflow-x-auto scrollbar-hide">
    <div class="flex shrink-0 items-center gap-2">
      <div class="flex shrink-0 items-center rounded-md border border-border/80 bg-card p-0.5">
        <Button
          variant={viewMode === "studio" ? "secondary" : "ghost"}
          size="xs"
          class="h-7 shrink-0 gap-1 whitespace-nowrap px-2.5 text-xs"
          onclick={() => (viewMode = "studio")}
        >
          <Calendar class="size-3" />
          {m.common_exams_detail_schedule()}
        </Button>
        <Button
          variant={viewMode === "timeline" ? "secondary" : "ghost"}
          size="xs"
          class="h-7 shrink-0 whitespace-nowrap px-2.5 text-xs"
          onclick={() => (viewMode = "timeline")}
        >
          {m.exams_timeline_title()}
        </Button>
        <Button
          variant={viewMode === "table" ? "secondary" : "ghost"}
          size="xs"
          class="h-7 shrink-0 gap-1 whitespace-nowrap px-2.5 text-xs"
          onclick={() => (viewMode = "table")}
        >
          <Clipboard class="size-3" />
          {m.common_exams_detail_subjects()}
        </Button>
      </div>

      {#if sections.length > 0}
        <SectionSelect
          {orgId}
          items={sections}
          value={selectedSectionId || null}
          placeholder={m.exams_bulk_subjects_all_sections()}
          allOptionLabel={m.exams_bulk_subjects_all_sections()}
          size="sm"
          showAllOption
          class="h-8 w-40 shrink-0 bg-card text-xs sm:w-48"
          onchange={(val) =>
            (selectedSectionId = !val || val === "all" ? "" : val)}
        />
      {/if}
    </div>

    <div class="flex shrink-0 items-center gap-2">
      {#if canEdit}
        <Button
          variant="lime"
          size="sm"
          class="h-8 shrink-0 gap-1.5 whitespace-nowrap text-xs"
          onclick={onBulkAdd}
        >
          <Plus size={13} />
          <span>{m.exams_bulk_subjects_title()}</span>
        </Button>
      {/if}
      {#if canEdit && selectedScheduleIdSet.size > 0}
        <Button
          variant="destructive"
          size="sm"
          class="h-8 shrink-0 gap-1.5 whitespace-nowrap text-xs"
          onclick={handleDeleteSelected}
        >
          <Trash size={13} />
          <span>{m.common_action_delete()} ({selectedScheduleIdSet.size})</span>
        </Button>
      {/if}
    </div>
  </div>

  {#if filteredSchedules.length === 0}
    <div class="flex flex-1 flex-col items-center justify-center gap-3 rounded-md border border-dashed border-border/70 bg-card/40 px-6 py-12 text-center">
      <ClockRotateRight size={20} class="text-muted-foreground" />
      <p class="text-xs text-muted-foreground">
        {m.exams_schedules_empty()}
      </p>
      {#if canEdit}
        <Button variant="lime" size="sm" class="h-8 gap-1.5 px-3 text-xs font-semibold" onclick={onBulkAdd}>
          <Plus size={13} />
          {m.exams_bulk_subjects_title()}
        </Button>
      {/if}
    </div>
  {:else if viewMode === "timeline"}
    <div class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-md border border-border/80 bg-card">
      <!-- Timeline Ruler -->
      <div class="flex shrink-0 items-center justify-between border-b border-border/60 bg-muted/30 px-4 py-2 font-sans tabular-nums text-[11px] text-muted-foreground">
        <span>{formatDate(session.start_date)}</span>
        <span class="font-medium text-foreground">
          {m.exams_count_schedules({ count: filteredSchedules.length })}
        </span>
        <span>{formatDate(session.end_date)}</span>
      </div>

      <!-- Timeline Rows (Flat grouped rows with dividers, no nested cards) -->
      <div class="flex-1 divide-y divide-border/50 overflow-y-auto">
        {#each groupedByDate as [examDate, dayItems] (examDate)}
          {@const pos = getTimelinePosition(examDate)}
          <div class="flex flex-col gap-2.5 px-4 py-3">
            <div class="flex flex-wrap items-center justify-between gap-2">
              <span class="text-xs font-semibold text-foreground">
                {formatDate(examDate)}
              </span>
              <span class="font-mono text-[11px] text-muted-foreground">
                {dayItems.length} {m.common_exams_detail_subjects()}
              </span>
            </div>

            <div class="relative h-2 w-full overflow-hidden rounded-full bg-muted/50">
              <div
                class="absolute top-0 h-full rounded-full bg-primary/80"
                style="inset-inline-start: {pos.leftPct}%; width: {pos.widthPct}%;"
              ></div>
            </div>

            <div class="flex flex-wrap gap-1.5">
              {#each dayItems as item (item.id)}
                {@const ss = sectionSubjectMap.get(item.section_subject_id ?? "")}
                {@const sub = ss ? subjectMap.get(ss.subject_id) : undefined}
                {@const sec = ss ? sectionMap.get(ss.section_id) : undefined}
                <button
                  type="button"
                  onclick={() => onInspectSchedule?.(item.id)}
                  class="inline-flex items-center gap-1.5 rounded-md border border-border/60 bg-background px-2.5 py-1 text-xs transition-colors hover:border-primary/50"
                >
                  <span
                    class="h-2 w-2 shrink-0 rounded-full"
                    style="background-color: {getSubjectColor(ss?.subject_id ?? item.id)}"
                  ></span>
                  <span class="font-medium text-foreground">{displayName(sub)}</span>
                  {#if sec}
                    <span class="text-muted-foreground">· {displayName(sec)}</span>
                  {/if}
                  <span class="font-mono text-[11px] text-muted-foreground">
                    {item.start_time}–{item.end_time}
                  </span>
                </button>
              {/each}
            </div>
          </div>
        {/each}
      </div>
    </div>
  {:else if viewMode === "studio"}
    <div class="min-h-0 flex-1 overflow-auto rounded-md border border-border/80 bg-card">
      <TimetableGrid
        timeSlots={gridTimeSlots}
        weekdays={gridWeekdays}
        lessons={studioLessons}
        previewDraft={session.status === "draft"}
        mode="exam"
        viewMode="exam"
        locale={getLocale()}
        {getSubjectName}
        {getTeacherName}
        {getClassName}
        {getRoomName}
        {getSubjectColor}
        onCellClick={canEdit ? () => onBulkAdd() : undefined}
        onDeleteLesson={canEdit ? handleDeleteSchedule : undefined}
        onLessonClick={onInspectSchedule
          ? (lesson) => lesson?.id && onInspectSchedule(String(lesson.id))
          : undefined}
      />
    </div>
  {:else}
    <div class="min-h-[360px] flex-1 overflow-hidden rounded-md border border-border/80 bg-card">
      <OrbisGrid
        columns={tableColumns}
        source={tableRows}
        rowIdKey="id"
        height="100%"
        rowSize={36}
        headerRowSize={34}
        rtl={isArabic}
        readonly
        fixedRows
        selectedRowIds={selectedScheduleIdSet}
        toolbar={false}
        onaction={handleTableAction}
      />
    </div>
  {/if}
</section>
