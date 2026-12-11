<script lang="ts">
import { ArrowUpTray, Download, Printer, Refresh, Search } from "@orbis/icons";
import * as m from "$lib/paraglide/messages";
import type { AcademicPeriodDto } from "$lib/api";
import { LoadingIndicator } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Checkbox } from "@orbis/ui/checkbox";
import { Input } from "@orbis/ui/input";
import { Popover, PopoverContent } from "@orbis/ui/popover";
import SplitActionMenu, {
  type SplitActionMenuItem,
} from "$lib/shared/components/split-action-menu.svelte";
import type { GradeWorkbookPlan } from "../grade-workbook";
import { createBulkWorkbookState } from "../bulk-grade-workbooks.svelte.ts";

let {
  orgId,
  period,
  currentSectionId,
  blocked,
  canEdit,
  invalidCount = 0,
  invalidCurrent = 1,
  onBusyChange,
  onStageWorkbook,
  onJumpToInvalid,
  onPrint,
  onRefresh,
  onCalculate,
  isDirty = false,
}: {
  orgId: string;
  period: AcademicPeriodDto;
  currentSectionId?: string | null;
  blocked: boolean;
  canEdit: boolean;
  invalidCount?: number;
  invalidCurrent?: number;
  onBusyChange: (busy: boolean) => void;
  onStageWorkbook: (
    plan: GradeWorkbookPlan,
    fileName: string,
  ) => void | Promise<void>;
  onJumpToInvalid?: () => void;
  onPrint?: () => void;
  onRefresh?: () => void;
  onCalculate?: () => void;
  isDirty?: boolean;
} = $props();

const workbook = createBulkWorkbookState({
  getOrgId: () => orgId,
  getPeriod: () => period,
  getCurrentSectionId: () => currentSectionId,
  getBlocked: () => blocked,
  getCanEdit: () => canEdit,
  onBusyChange: (value) => onBusyChange(value),
  onStageWorkbook: (plan, fileName) => onStageWorkbook(plan, fileName),
});

let fileInput: HTMLInputElement;

let actionAnchor = $state<HTMLDivElement | null>(null);
const actionBusy = $derived(blocked || workbook.busy);
const actions = $derived<SplitActionMenuItem[]>([
  {
    id: "export",
    label: m.common_action_export(),
    icon: Download,
    items: [
      {
        id: "sections",
        label: m.exams_workbook_select_sections({
          count: workbook.selectedIds.length,
        }),
        onSelect: openSectionPicker,
      },
      {
        id: "download",
        label: m.academics_teacher_sheet_export_xlsx(),
        icon: Download,
        disabled: !workbook.selectedIds.length,
        onSelect: exportSelectedSections,
      },
    ],
  },
  ...(canEdit
    ? [
        {
          id: "import",
          label: m.common_action_import(),
          icon: ArrowUpTray,
          onSelect: () => fileInput?.click(),
        },
      ]
    : []),
  ...(onRefresh
    ? [
        {
          id: "refresh",
          label: isDirty
            ? m.exams_grade_sheet_discard()
            : m.common_control_refresh(),
          icon: Refresh,
          destructive: isDirty,
          separatorBefore: true,
          onSelect: onRefresh,
        },
      ]
    : []),
  ...(onCalculate
    ? [
        {
          id: "calculate",
          label: m.common_control_calculate_ranking(),
          disabled: isDirty,
          onSelect: onCalculate,
        },
      ]
    : []),
]);
function openSectionPicker() {
  workbook.sectionsPopoverOpen = true;
}

function exportSelectedSections() {
  workbook.sectionsPopoverOpen = false;
  void workbook.exportSections();
}

function onFileChange(event: Event) {
  const input = event.currentTarget as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  void workbook.importFile(file);
}
</script>

<input bind:this={fileInput} type="file" accept=".xlsx" class="hidden" onchange={onFileChange} />

{#if workbook.busy}
  <LoadingIndicator size={14} />
{/if}
{#if invalidCount > 0 && onJumpToInvalid}
  <Button
    size="sm"
    variant="outline"
    class="border-destructive/40 bg-destructive/10 text-destructive hover:bg-destructive/20"
    onclick={onJumpToInvalid}
  >
    <Search class="size-3.5" />
    {m.exams_workbook_jump_to_invalid({
      current: String(invalidCurrent),
      total: String(invalidCount),
    })}
  </Button>
{/if}
<div bind:this={actionAnchor} class="inline-flex items-center">
  <SplitActionMenu
    variant="outline"
    label={onPrint ? m.shared_ui_print() : m.common_action_export()}
    menuLabel={m.operations_ui_actions()}
    icon={onPrint ? Printer : Download}
    {actions}
    disabled={actionBusy}
    onprimary={onPrint ?? openSectionPicker}
  />
  <Popover bind:open={workbook.sectionsPopoverOpen}>
    <PopoverContent customAnchor={actionAnchor} class="w-72 p-2" align="end">
      <Input
        bind:value={workbook.filter}
        type="search"
        aria-label={m.common_control_select_class()}
        placeholder={m.common_control_select_class()}
        class="mb-2 h-8 text-xs"
      />
      <div class="mb-1 flex flex-wrap items-center justify-between gap-1">
        <Button
          variant="ghost"
          size="sm"
          class="h-7 px-2 text-xs"
          disabled={blocked || workbook.busy || !workbook.filtered.length}
          onclick={workbook.selectVisible}
        >
          {m.exams_workbook_select_visible()}
        </Button>
        <Button
          variant="ghost"
          size="sm"
          class="h-7 px-2 text-xs"
          disabled={blocked || workbook.busy || !workbook.selectedIds.length}
          onclick={workbook.clearSelection}
        >
          {m.operations_ui_clear_selection()}
        </Button>
      </div>
      <div class="max-h-48 space-y-0.5 overflow-y-auto">
        {#each workbook.filtered as section (section.id)}
          <label class="flex cursor-pointer items-center gap-2 rounded px-2 py-1.5 text-xs hover:bg-accent">
            <Checkbox
              checked={workbook.selectedIds.includes(section.id)}
              disabled={blocked || workbook.busy}
              onCheckedChange={() => workbook.toggle(section.id)}
            />
            <span class="truncate">{workbook.label(section)}</span>
            <span class="ms-auto text-[11px] text-muted-foreground">{section.code}</span>
          </label>
        {:else}
          <p class="px-2 py-1 text-xs text-muted-foreground">
            {workbook.classesLoading ? m.common_loading() : m.common_control_no_data()}
          </p>
        {/each}
      </div>
      {#if workbook.classesError}
        <Button variant="ghost" size="sm" class="mt-1 h-7 w-full text-xs" onclick={workbook.refetchClasses}>
          {m.common_action_retry()}
        </Button>
      {/if}
      <div class="mt-2 flex justify-end border-t pt-2">
        <Button size="sm" disabled={actionBusy || !workbook.selectedIds.length} onclick={exportSelectedSections}>
          <Download class="size-3.5" />
          {m.academics_teacher_sheet_export_xlsx()}
        </Button>
      </div>
    </PopoverContent>
  </Popover>
</div>
