<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { getLocale } from "$lib/paraglide/runtime";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import {
  OrbisGrid,
  selectionColumn,
  type GridActionEvent,
  type GridRow,
  type OrbisColumnDef,
} from "@orbis/svelte-grid";
import { Plus, Trash } from "@orbis/icons";
import SplitActionMenu, {
  type SplitActionItem,
} from "$lib/shared/components/split-action-menu.svelte";
import EmptyState from "$lib/shared/components/empty-state.svelte";
import ExamScheduleSelect from "$lib/features/exams/components/exam-schedule-select.svelte";
import type {
  ExamScheduleDto,
  SectionDto,
  SectionSubjectDto,
  SubjectDto,
} from "$lib/api";

let {
  schedules,
  sectionSubjects = [],
  subjects = [],
  sections = [],
  selectedScheduleId = $bindable(""),
  proctorRows,
  canManageProctors,
  scheduleLabel,
  onOpenAssign,
  onDeleteSelected,
}: {
  schedules: ExamScheduleDto[];
  sectionSubjects?: SectionSubjectDto[];
  subjects?: SubjectDto[];
  sections?: SectionDto[];
  selectedScheduleId: string;
  proctorRows: GridRow[];
  canManageProctors: boolean;
  scheduleLabel: (schedule: ExamScheduleDto) => string;
  onOpenAssign: () => void;
  onDeleteSelected: (ids: string[]) => Promise<boolean>;
} = $props();

const isArabic = $derived(getLocale() === "ar");
let selectedIdSet = $state<Set<string>>(new Set());

const columns: OrbisColumnDef[] = $derived([
  ...(canManageProctors ? [selectionColumn()] : []),
  ...(!selectedScheduleId
    ? [
        {
          prop: "schedule_name",
          name: m.common_exams_detail_schedule(),
          size: 210,
          readonly: true,
        },
      ]
    : []),
  {
    prop: "proctor_name",
    name: m.academics_exams_proctor(),
    size: 240,
    readonly: true,
  },
  { prop: "room", name: m.exams_col_room(), size: 160, readonly: true },
  { prop: "role", name: m.exams_col_role(), size: 120, readonly: true },
]);

const splitActions = $derived.by<SplitActionItem[]>(() => {
  if (selectedIdSet.size === 0) return [];
  return [
    {
      id: "delete-proctor",
      label: `${m.common_action_delete()} (${selectedIdSet.size})`,
      icon: Trash,
      destructive: true,
      onSelect: async () => {
        const ok = await onDeleteSelected([...selectedIdSet]);
        if (ok) selectedIdSet = new Set();
      },
    },
  ];
});

function handleGridAction(event: GridActionEvent) {
  if (event.actionId === "toggle-select") {
    const next = new Set(selectedIdSet);
    const id = String(event.row.id);
    if (event.selected) next.add(id);
    else next.delete(id);
    selectedIdSet = next;
  } else if (event.actionId === "select-all") {
    selectedIdSet = event.selected
      ? new Set(event.selectedIds ?? [])
      : new Set();
  }
}
</script>

<section class="flex min-h-0 flex-1 flex-col gap-3 overflow-hidden">
  <div class="flex shrink-0 flex-wrap items-center justify-between gap-2">
    <div class="flex flex-wrap items-center gap-2">
      <h2 class="text-sm font-medium text-foreground">
        {m.common_exams_stat_proctors()}
      </h2>
      <Badge variant="outline" class="tabular-nums">
        {proctorRows.length}
      </Badge>
      {#if schedules.length > 0}
        <div class="w-72">
          <ExamScheduleSelect
            {schedules}
            {sectionSubjects}
            {subjects}
            {sections}
            bind:value={selectedScheduleId}
            includeAllOption
            placeholder={m.exams_secret_select_schedule()}
          />
        </div>
      {/if}
    </div>

    {#if canManageProctors}
      {#if splitActions.length > 0}
        <SplitActionMenu
          label={m.exams_action_assign()}
          menuLabel={m.operations_ui_actions()}
          icon={Plus}
          variant="lime"
          size="sm"
          disabled={schedules.length === 0}
          actions={splitActions}
          onprimary={onOpenAssign}
        />
      {:else}
        <Button
          variant="lime"
          size="sm"
          onclick={onOpenAssign}
          disabled={schedules.length === 0}
        >
          <Plus class="size-3.5" />
          {m.exams_action_assign()}
        </Button>
      {/if}
    {/if}
  </div>

  <div class="min-h-0 flex-1 overflow-hidden rounded-md border border-border/80 bg-card">
    {#if proctorRows.length === 0}
      <EmptyState
        title={m.common_dt_empty()}
        description={m.common_exams_stat_proctors()}
        actionLabel={canManageProctors && schedules.length > 0 ? m.exams_action_assign() : ""}
        onaction={canManageProctors && schedules.length > 0 ? onOpenAssign : undefined}
      />
    {:else}
      <OrbisGrid
        {columns}
        source={proctorRows}
        rowIdKey="id"
        height="100%"
        rowSize={36}
        headerRowSize={34}
        rtl={isArabic}
        readonly
        fixedRows
        selectedRowIds={selectedIdSet}
        toolbar={false}
        onaction={handleGridAction}
      />
    {/if}
  </div>
</section>
