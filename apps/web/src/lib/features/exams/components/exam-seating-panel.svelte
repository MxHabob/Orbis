<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { getLocale } from "$lib/paraglide/runtime";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Switch } from "@orbis/ui/switch";
import { FormField, LoadingIndicator } from "@orbis/ui";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import {
  Sheet,
  SheetContent,
  SheetFooter,
  SheetHeader,
  SheetTitle,
} from "@orbis/ui/sheet";
import {
  OrbisGrid,
  selectionColumn,
  type GridActionEvent,
  type GridRow,
  type OrbisColumnDef,
} from "@orbis/svelte-grid";
import { Lock, Plus, Trash } from "@orbis/icons";
import SplitActionMenu, {
  type SplitActionItem,
} from "$lib/shared/components/split-action-menu.svelte";
import EmptyState from "$lib/shared/components/empty-state.svelte";
import type { StudentDto } from "$lib/api";
import type {
  SeatingDistributionMode,
  SeatingFillMode,
} from "$lib/features/exams/seating-distribution";

interface ExamHallOption {
  id: string;
  name: string;
  capacity: number;
  remaining: number;
}

let {
  seatingRows,
  waitingRows,
  students,
  activeExamHalls,
  hasSchedules,
  canManageSeating,
  isScheduleUnlocked,
  isNumbersUnlocked,
  isGeneratingSeating,
  isAssigningSeating,
  isGenerateOpen = $bindable(false),
  onAssignManual,
  onGenerate,
  onDeleteSelected,
}: {
  seatingRows: GridRow[];
  waitingRows: GridRow[];
  students: StudentDto[];
  activeExamHalls: ExamHallOption[];
  hasSchedules: boolean;
  canManageSeating: boolean;
  isScheduleUnlocked: boolean;
  isNumbersUnlocked: boolean;
  isGeneratingSeating: boolean;
  isAssigningSeating: boolean;
  isGenerateOpen?: boolean;
  onAssignManual: (payload: {
    studentId: string;
    seatingNumber: string;
    roomId: string | null;
  }) => Promise<boolean>;
  onGenerate: (options: {
    prefix: string;
    startNumber: number;
    roomIds: string[];
    distMode: SeatingDistributionMode;
    batchSize: number;
    fillMode: SeatingFillMode;
  }) => Promise<boolean>;
  onDeleteSelected: (ids: string[]) => Promise<boolean>;
} = $props();

const isArabic = $derived(getLocale() === "ar");

let viewMode = $state<"issued" | "waiting">("issued");
let selectedIdSet = $state<Set<string>>(new Set());

// Manual assign sheet
let isAssignOpen = $state(false);
let assignStudentId = $state("");
let assignRoomId = $state("");
let assignNumber = $state("");

// Smart generate sheet
let generatePrefix = $state("SIT-");
let generateStartNumber = $state("1");
let generateDistMode = $state<SeatingDistributionMode>("mixed_batch");
let generateBatchSize = $state("10");
let generateFillMode = $state<SeatingFillMode>("balanced");
let selectedHallIds = $state<Set<string>>(new Set());

$effect(() => {
  if (isGenerateOpen) {
    selectedHallIds = new Set(activeExamHalls.map((h) => h.id));
    generateStartNumber = String(seatingRows.length + 1);
  }
});

const studentMap = $derived(new Map(students.map((s) => [s.id, s])));
const hallMap = $derived(new Map(activeExamHalls.map((h) => [h.id, h])));
const selectedRemainingCapacity = $derived(
  activeExamHalls
    .filter((h) => selectedHallIds.has(h.id))
    .reduce((sum, h) => sum + h.remaining, 0),
);

const seatingColumns: OrbisColumnDef[] = $derived([
  ...(canManageSeating && isScheduleUnlocked ? [selectionColumn()] : []),
  { prop: "row_num", name: "#", size: 56, readonly: true },
  {
    prop: "seating_number",
    name: m.common_exams_detail_seating(),
    size: 160,
    readonly: true,
  },
  {
    prop: "student_name",
    name: m.exams_col_student(),
    size: 240,
    readonly: true,
  },
  { prop: "room", name: m.exams_col_room(), size: 160, readonly: true },
]);

const waitingColumns: OrbisColumnDef[] = $derived([
  { prop: "row_num", name: "#", size: 56, readonly: true },
  {
    prop: "student_number",
    name: m.exams_student_number_header(),
    size: 140,
    readonly: true,
  },
  {
    prop: "student_name",
    name: m.exams_col_student(),
    size: 240,
    readonly: true,
  },
  { prop: "section", name: m.exams_col_section(), size: 180, readonly: true },
]);

const splitActions = $derived.by<SplitActionItem[]>(() => {
  const items: SplitActionItem[] = [
    {
      id: "assign-seating",
      label: m.exams_action_assign(),
      icon: Plus,
      disabled: !isNumbersUnlocked,
      onSelect: () => {
        assignStudentId = "";
        assignRoomId = "";
        assignNumber = "";
        isAssignOpen = true;
      },
    },
  ];
  if (selectedIdSet.size > 0 && isScheduleUnlocked) {
    items.push({
      id: "delete-seating",
      label: `${m.common_action_delete()} (${selectedIdSet.size})`,
      icon: Trash,
      destructive: true,
      separatorBefore: true,
      onSelect: async () => {
        const ok = await onDeleteSelected([...selectedIdSet]);
        if (ok) selectedIdSet = new Set();
      },
    });
  }
  return items;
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

function toggleHall(hallId: string, checked: boolean) {
  const next = new Set(selectedHallIds);
  if (checked) next.add(hallId);
  else next.delete(hallId);
  selectedHallIds = next;
}

async function submitAssign(event: SubmitEvent) {
  event.preventDefault();
  if (!assignStudentId || !assignNumber.trim()) return;
  const ok = await onAssignManual({
    studentId: assignStudentId,
    seatingNumber: assignNumber,
    roomId: assignRoomId || null,
  });
  if (ok) isAssignOpen = false;
}

async function submitGenerate(event: SubmitEvent) {
  event.preventDefault();
  const startNum = Number.parseInt(generateStartNumber, 10);
  const batchNum = Number.parseInt(generateBatchSize, 10);
  const ok = await onGenerate({
    prefix: generatePrefix,
    startNumber: Number.isFinite(startNum) && startNum > 0 ? startNum : 1,
    roomIds: [...selectedHallIds],
    distMode: generateDistMode,
    batchSize: Number.isFinite(batchNum) && batchNum > 0 ? batchNum : 10,
    fillMode: generateFillMode,
  });
  if (ok) isGenerateOpen = false;
}
</script>

<section class="flex min-h-0 flex-1 flex-col gap-3 overflow-hidden">
  <div class="flex shrink-0 flex-wrap items-center justify-between gap-2">
    <div class="flex items-center rounded-md border border-border/80 bg-card p-0.5">
      <Button
        variant={viewMode === "issued" ? "secondary" : "ghost"}
        size="xs"
        class="h-7 gap-1.5 px-2.5 text-xs"
        onclick={() => (viewMode = "issued")}
      >
        <span>{m.exams_seating_issued_title()}</span>
        <Badge variant="outline" class="px-1.5 py-0 text-[10px] tabular-nums">
          {seatingRows.length}
        </Badge>
      </Button>
      <Button
        variant={viewMode === "waiting" ? "secondary" : "ghost"}
        size="xs"
        class="h-7 gap-1.5 px-2.5 text-xs"
        onclick={() => (viewMode = "waiting")}
      >
        <span>{m.exams_seating_waiting_tab()}</span>
        <Badge variant="outline" class="px-1.5 py-0 text-[10px] tabular-nums">
          {waitingRows.length}
        </Badge>
      </Button>
    </div>

    {#if canManageSeating && isNumbersUnlocked}
      <SplitActionMenu
        label={m.common_exams_actions_generate_seating()}
        menuLabel={m.operations_ui_actions()}
        variant="lime"
        size="sm"
        disabled={isGeneratingSeating}
        actions={splitActions}
        onprimary={() => (isGenerateOpen = true)}
      />
    {/if}
  </div>

  {#if !isNumbersUnlocked}
    <div class="flex shrink-0 items-center gap-2 rounded-md border border-border/70 bg-muted/40 px-3 py-2 text-xs text-muted-foreground">
      <Lock size={14} class="shrink-0" />
      <span>{m.exams_lock_numbers_notice()}</span>
    </div>
  {/if}

  <div class="min-h-0 flex-1 overflow-hidden rounded-md border border-border/80 bg-card">
    {#if viewMode === "waiting"}
      {#if waitingRows.length === 0}
        <EmptyState
          title={seatingRows.length > 0 ? m.exams_seating_all_seated() : m.exams_seating_candidates_title()}
          description={hasSchedules ? m.exams_seating_empty_no_enrollments() : m.exams_seating_empty_no_schedules()}
        />
      {:else}
        <OrbisGrid
          columns={waitingColumns}
          source={waitingRows}
          rowIdKey="id"
          height="100%"
          rowSize={36}
          headerRowSize={34}
          rtl={isArabic}
          readonly
          fixedRows
          toolbar={false}
        />
      {/if}
    {:else if seatingRows.length === 0}
      <EmptyState
        title={m.exams_seating_empty()}
        description={m.exams_seating_candidates_title()}
        actionLabel={canManageSeating && isNumbersUnlocked ? m.common_exams_actions_generate_seating() : ""}
        onaction={canManageSeating && isNumbersUnlocked ? () => (isGenerateOpen = true) : undefined}
      />
    {:else}
      <OrbisGrid
        columns={seatingColumns}
        source={seatingRows}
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

<!-- Manual Seating Assignment Sheet -->
<Sheet bind:open={isAssignOpen}>
  <SheetContent
    contentClass="data-[side=end]:sm:!max-w-md"
    class="flex h-full flex-col overflow-hidden p-0 text-start select-none"
  >
    <SheetHeader class="shrink-0 border-b border-border px-5 py-4">
      <SheetTitle class="text-sm font-semibold text-foreground">
        {m.exams_action_assign()} — {m.common_exams_detail_seating()}
      </SheetTitle>
    </SheetHeader>
    <form onsubmit={submitAssign} class="flex flex-1 flex-col overflow-hidden">
      <div class="flex flex-1 flex-col gap-4 overflow-y-auto p-5">
        <FormField id="seating-student" label={m.exams_col_student()} required>
          {#snippet children()}
            <Select type="single" bind:value={assignStudentId}>
              <SelectTrigger id="seating-student" class="h-9 w-full text-xs">
                {assignStudentId
                  ? (() => {
                      const st = studentMap.get(assignStudentId);
                      const fullNameAr = (st as { full_name_ar?: string | null } | undefined)?.full_name_ar;
                      return st ? (isArabic ? fullNameAr || st.full_name : st.full_name) : assignStudentId;
                    })()
                  : m.exams_col_student()}
              </SelectTrigger>
              <SelectContent>
                {#each students as st (st.id)}
                  {@const fullNameAr = (st as { full_name_ar?: string | null }).full_name_ar}
                  <SelectItem value={st.id}>
                    {isArabic ? fullNameAr || st.full_name : st.full_name}
                  </SelectItem>
                {/each}
              </SelectContent>
            </Select>
          {/snippet}
        </FormField>

        <FormField id="seating-room" label={m.exams_col_room()}>
          {#snippet children()}
            <Select type="single" bind:value={assignRoomId}>
              <SelectTrigger id="seating-room" class="h-9 w-full text-xs">
                {assignRoomId
                  ? (hallMap.get(assignRoomId)?.name ?? assignRoomId)
                  : m.exams_col_room()}
              </SelectTrigger>
              <SelectContent>
                {#each activeExamHalls as hall (hall.id)}
                  <SelectItem value={hall.id}>{hall.name}</SelectItem>
                {/each}
              </SelectContent>
            </Select>
          {/snippet}
        </FormField>

        <FormField id="seating-number-input" label={m.common_exams_detail_seating()} required>
          {#snippet children()}
            <Input
              id="seating-number-input"
              bind:value={assignNumber}
              placeholder="SIT-1001"
              class="h-9 text-xs"
              required
            />
          {/snippet}
        </FormField>
      </div>

      <SheetFooter class="shrink-0 flex-row items-center justify-end gap-2 border-t border-border px-5 py-3.5">
        <Button type="button" variant="ghost" size="sm" onclick={() => (isAssignOpen = false)}>
          {m.common_action_cancel()}
        </Button>
        <Button
          type="submit"
          size="sm"
          disabled={isAssigningSeating || !assignStudentId || !assignNumber.trim()}
        >
          {#if isAssigningSeating}<LoadingIndicator size={12} />{/if}
          {m.common_action_save()}
        </Button>
      </SheetFooter>
    </form>
  </SheetContent>
</Sheet>

<!-- Smart Seating Generation Sheet -->
<Sheet bind:open={isGenerateOpen}>
  <SheetContent
    contentClass="data-[side=end]:sm:!max-w-md"
    class="flex h-full flex-col overflow-hidden p-0 text-start select-none"
  >
    <SheetHeader class="shrink-0 border-b border-border px-5 py-4">
      <SheetTitle class="text-sm font-semibold text-foreground">
        {m.exams_seating_generate_sheet_title()}
      </SheetTitle>
    </SheetHeader>
    <form onsubmit={submitGenerate} class="flex flex-1 flex-col overflow-hidden">
      <div class="flex flex-1 flex-col gap-4 overflow-y-auto p-5">
        <div class="grid grid-cols-2 gap-3">
          <FormField id="generate-seating-prefix" label={m.exams_seating_prefix_label()}>
            {#snippet children()}
              <Input
                id="generate-seating-prefix"
                bind:value={generatePrefix}
                placeholder="SIT-"
                class="h-9 text-xs"
              />
            {/snippet}
          </FormField>
          <FormField id="generate-seating-start" label={m.exams_seating_start_number_label()}>
            {#snippet children()}
              <Input
                id="generate-seating-start"
                type="number"
                min={1}
                bind:value={generateStartNumber}
                class="h-9 text-xs"
              />
            {/snippet}
          </FormField>
        </div>

        <div class="grid grid-cols-2 gap-3">
          <FormField id="generate-seating-dist" label={m.exams_seating_dist_mode_label()}>
            {#snippet children()}
              <Select
                type="single"
                value={generateDistMode}
                onValueChange={(v) => {
                  if (v === "interleaved" || v === "mixed_batch" || v === "sequential") {
                    generateDistMode = v;
                  }
                }}
              >
                <SelectTrigger id="generate-seating-dist" class="h-9 w-full text-xs">
                  <span class="truncate">
                    {generateDistMode === "interleaved"
                      ? m.exams_seating_dist_interleaved()
                      : generateDistMode === "mixed_batch"
                        ? m.exams_seating_dist_mixed_batch()
                        : m.exams_seating_dist_sequential()}
                  </span>
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="mixed_batch">{m.exams_seating_dist_mixed_batch()}</SelectItem>
                  <SelectItem value="interleaved">{m.exams_seating_dist_interleaved()}</SelectItem>
                  <SelectItem value="sequential">{m.exams_seating_dist_sequential()}</SelectItem>
                </SelectContent>
              </Select>
            {/snippet}
          </FormField>

          <FormField id="generate-seating-fill" label={m.exams_seating_fill_mode_label()}>
            {#snippet children()}
              <Select
                type="single"
                value={generateFillMode}
                onValueChange={(v) => {
                  if (v === "balanced" || v === "sequential") {
                    generateFillMode = v;
                  }
                }}
              >
                <SelectTrigger id="generate-seating-fill" class="h-9 w-full text-xs">
                  <span class="truncate">
                    {generateFillMode === "balanced"
                      ? m.exams_seating_fill_balanced()
                      : m.exams_seating_fill_sequential()}
                  </span>
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="balanced">{m.exams_seating_fill_balanced()}</SelectItem>
                  <SelectItem value="sequential">{m.exams_seating_fill_sequential()}</SelectItem>
                </SelectContent>
              </Select>
            {/snippet}
          </FormField>
        </div>

        {#if generateDistMode === "mixed_batch"}
          <FormField id="generate-seating-batch" label={m.exams_seating_batch_size_label()}>
            {#snippet children()}
              <Input
                id="generate-seating-batch"
                type="number"
                min={1}
                max={200}
                bind:value={generateBatchSize}
                class="h-9 text-xs"
              />
            {/snippet}
          </FormField>
        {/if}

        <div class="flex flex-col gap-2 border-t border-border/60 pt-4">
          <div class="flex items-center justify-between gap-2 text-xs">
            <span class="font-medium text-foreground">{m.exams_seating_select_halls_label()}</span>
            <span class="text-muted-foreground tabular-nums">
              {m.exams_seating_capacity_summary({
                capacity: selectedRemainingCapacity,
                waiting: waitingRows.length,
              })}
            </span>
          </div>

          {#if activeExamHalls.length === 0}
            <p class="py-3 text-xs text-muted-foreground">
              {m.operations_ui_proctor_no_exam_halls()}
            </p>
          {:else}
            <div class="flex flex-col divide-y divide-border/50">
              {#each activeExamHalls as hall (hall.id)}
                <label class="flex cursor-pointer items-center justify-between gap-3 py-2.5 text-xs">
                  <div class="min-w-0">
                    <p class="truncate font-medium text-foreground">{hall.name}</p>
                    <p class="font-mono text-[11px] text-muted-foreground tabular-nums">
                      {m.academic_calendar_remaining()} {hall.remaining} / {hall.capacity}
                    </p>
                  </div>
                  <Switch
                    checked={selectedHallIds.has(hall.id)}
                    onCheckedChange={(checked) => toggleHall(hall.id, checked)}
                  />
                </label>
              {/each}
            </div>
          {/if}
        </div>
      </div>

      <SheetFooter class="shrink-0 flex-row items-center justify-end gap-2 border-t border-border px-5 py-3.5">
        <Button type="button" variant="ghost" size="sm" onclick={() => (isGenerateOpen = false)}>
          {m.common_action_cancel()}
        </Button>
        <Button
          type="submit"
          variant="lime"
          size="sm"
          disabled={isGeneratingSeating || waitingRows.length === 0}
        >
          {#if isGeneratingSeating}<LoadingIndicator size={12} />{/if}
          {m.common_exams_actions_generate_seating()}
        </Button>
      </SheetFooter>
    </form>
  </SheetContent>
</Sheet>
