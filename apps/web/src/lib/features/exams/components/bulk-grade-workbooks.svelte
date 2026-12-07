<script lang="ts">
import { ArrowUpTray, ChevronDown, Download, Search } from "@orbis/icons";
import * as m from "$lib/paraglide/messages";
import type { AcademicPeriodDto } from "$lib/api";
import { LoadingIndicator } from "@orbis/ui";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Checkbox } from "@orbis/ui/checkbox";
import { Input } from "@orbis/ui/input";
import { Popover, PopoverContent, PopoverTrigger } from "@orbis/ui/popover";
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
} = $props();

const state = createBulkWorkbookState({
  getOrgId: () => orgId,
  getPeriod: () => period,
  getCurrentSectionId: () => currentSectionId,
  getBlocked: () => blocked,
  getCanEdit: () => canEdit,
  onBusyChange: (value) => onBusyChange(value),
  onStageWorkbook: (plan, fileName) => onStageWorkbook(plan, fileName),
});

let fileInput: HTMLInputElement;

function onFileChange(event: Event) {
  const input = event.currentTarget as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  void state.importFile(file);
}
</script>

<input bind:this={fileInput} type="file" accept=".xlsx" class="hidden" onchange={onFileChange} />

{#if state.busy}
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
<div class="inline-flex items-center">
  <Button
    size="sm"
    variant="outline"
    class="rounded-e-none border-e-0"
    disabled={blocked || state.busy || !state.selectedIds.length}
    onclick={state.exportSections}
  >
    <Download class="size-3.5" />
    {m.common_action_export()}
    {#if state.selectedIds.length}
      <Badge variant="secondary" class="ms-1 h-4 px-1 text-[10px]">
        {state.selectedIds.length}
      </Badge>
    {/if}
  </Button>
  <Popover bind:open={state.sectionsPopoverOpen}>
    <PopoverTrigger>
      {#snippet child({ props })}
        <Button
          {...props}
          size="sm"
          variant="outline"
          class="rounded-s-none px-2"
          disabled={blocked || state.busy}
          aria-label={m.exams_workbook_select_sections({ count: state.selectedIds.length })}
        >
          <ChevronDown class="size-3.5" />
        </Button>
      {/snippet}
    </PopoverTrigger>
    <PopoverContent class="w-72 p-2" align="end">
      <Input
        bind:value={state.filter}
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
          disabled={blocked || state.busy || !state.filtered.length}
          onclick={state.selectVisible}
        >
          {m.exams_workbook_select_visible()}
        </Button>
        <Button
          variant="ghost"
          size="sm"
          class="h-7 px-2 text-xs"
          disabled={blocked || state.busy || !state.selectedIds.length}
          onclick={state.clearSelection}
        >
          {m.operations_ui_clear_selection()}
        </Button>
      </div>
      <div class="max-h-48 space-y-0.5 overflow-y-auto">
        {#each state.filtered as section (section.id)}
          <label class="flex cursor-pointer items-center gap-2 rounded px-2 py-1.5 text-xs hover:bg-accent">
            <Checkbox
              checked={state.selectedIds.includes(section.id)}
              disabled={blocked || state.busy}
              onCheckedChange={() => state.toggle(section.id)}
            />
            <span class="truncate">{state.label(section)}</span>
            <span class="ms-auto text-[11px] text-muted-foreground">{section.code}</span>
          </label>
        {:else}
          <p class="px-2 py-1 text-xs text-muted-foreground">
            {state.classesLoading ? m.common_loading() : m.common_control_no_data()}
          </p>
        {/each}
      </div>
      {#if state.classesError}
        <Button variant="ghost" size="sm" class="mt-1 h-7 w-full text-xs" onclick={state.refetchClasses}>
          {m.common_action_retry()}
        </Button>
      {/if}
    </PopoverContent>
  </Popover>
</div>
<Button size="sm" variant="outline" disabled={blocked || state.busy || !canEdit} onclick={() => fileInput?.click()}>
  <ArrowUpTray class="size-3.5" />
  {m.common_action_import()}
</Button>
