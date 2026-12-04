<!--
  @component AssignmentList
  Responsive, high-performance assignment table (desktop) and card list (mobile).
  Uses shared SearchableSelect directly with pre-loaded items to avoid per-row query overhead.
-->
<script lang="ts">
import type { SectionSubjectDto } from "$lib/api";
import { l } from "$lib/core/i18n";
import * as m from "$lib/paraglide/messages";
import SearchableSelect from "$lib/shared/components/searchable-select.svelte";
import { EllipsisVertical, Eye, EyeSlash, Pencil, Trash } from "@orbis/icons";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Checkbox } from "@orbis/ui/checkbox";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@orbis/ui/dropdown-menu";
import { Input } from "@orbis/ui/input";
import {
  Root as Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@orbis/ui/table";
import {
  getTeacherDisplayName,
  getTeacherSubtitle,
} from "./teacher-select.svelte";

interface SchemeOption {
  id: string;
  name?: string;
  name_ar?: string | null;
}

interface SubjectMeta {
  code?: string | null;
  color?: string | null;
}

let {
  assignments,
  teachers,
  schemes,
  selectedIds,
  allVisibleSelected,
  scheduledCountByAssignment,
  getClassName,
  getSubjectName,
  getSubjectMeta,
  getTeacherName,
  onToggleAll,
  onToggleOne,
  onTeacherChange,
  onSchemeChange,
  onQuotaChange,
  onEdit,
  onToggleActive,
  onDelete,
}: {
  assignments: SectionSubjectDto[];
  teachers: any[];
  schemes: SchemeOption[];
  selectedIds: Set<string>;
  allVisibleSelected: boolean;
  scheduledCountByAssignment: Map<string, number>;
  getClassName: (sectionId: string) => string;
  getSubjectName: (subjectId: string) => string;
  getSubjectMeta: (subjectId: string) => SubjectMeta | undefined;
  getTeacherName: (teacherId?: string | null) => string;
  onToggleAll: () => void;
  onToggleOne: (id: string) => void;
  onTeacherChange: (item: SectionSubjectDto, val: string | null) => void;
  onSchemeChange: (item: SectionSubjectDto, val: string) => void;
  onQuotaChange: (item: SectionSubjectDto, val: string) => void;
  onEdit: (item: SectionSubjectDto) => void;
  onToggleActive: (item: SectionSubjectDto) => void;
  onDelete: (item: SectionSubjectDto) => void;
} = $props();

const schemeItems = $derived([
  {
    id: "__default__",
    name: m.common_cs_assessment_default(),
    name_ar: m.common_cs_assessment_default(),
  },
  ...schemes,
]);

function getSchemeLabel(scheme: SchemeOption): string {
  return l(scheme.name_ar, scheme.name) || scheme.id;
}
</script>

<div class="@container w-full min-w-0">
<!-- Desktop Table -->
<div class="hidden shrink-0 overflow-x-auto rounded-md border border-border/60 bg-card @min-[48rem]:block">
  <Table>
    <TableHeader class="bg-muted/40">
      <TableRow>
        <TableHead class="w-10 text-center">
          <Checkbox
            checked={allVisibleSelected}
            onCheckedChange={onToggleAll}
            aria-label={m.academics_studio_selected_count({
              count: assignments.length,
            })}
          />
        </TableHead>
        <TableHead class="text-start">{m.academics_studio_class()}</TableHead>
        <TableHead class="text-start">{m.academics_studio_subject()}</TableHead>
        <TableHead class="min-w-[230px] text-start">{m.academics_studio_assigned_teacher()}</TableHead>
        <TableHead class="min-w-[180px] text-start">{m.academics_studio_scheme()}</TableHead>
        <TableHead class="text-center">{m.academics_studio_weekly_hours()}</TableHead>
        <TableHead class="text-end">{m.academics_studio_actions()}</TableHead>
      </TableRow>
    </TableHeader>
    <TableBody>
      {#each assignments as item (item.id)}
        {@const subjectMeta = getSubjectMeta(item.subject_id)}
        {@const scheduled = scheduledCountByAssignment.get(item.id) ?? 0}
        {@const quota = Number(item.weekly_hours) || 0}
        <TableRow
          class={!item.is_active ? "opacity-60" : ""}
          style="content-visibility: auto; contain-intrinsic-size: 54px;"
        >
          <TableCell class="text-center">
            <Checkbox
              checked={selectedIds.has(item.id)}
              onCheckedChange={() => onToggleOne(item.id)}
              aria-label={getSubjectName(item.subject_id)}
            />
          </TableCell>

          <TableCell class="font-medium">
            <div class="flex flex-wrap items-center gap-1.5">
              <span>{getClassName(item.section_id)}</span>
              {#if !item.is_active}
                <Badge variant="outline" class="text-[10px]">
                  {m.academics_studio_filter_inactive()}
                </Badge>
              {/if}
            </div>
          </TableCell>

          <TableCell>
            <div class="flex items-center gap-2">
              <span
                class="h-2.5 w-2.5 shrink-0 rounded-full"
                style:background-color={subjectMeta?.color || "hsl(var(--primary))"}
              ></span>
              <div class="min-w-0">
                <div class="truncate font-semibold text-foreground">
                  {getSubjectName(item.subject_id)}
                </div>
                {#if subjectMeta?.code}
                  <span class="font-mono text-[10px] text-muted-foreground">
                    {subjectMeta.code}
                  </span>
                {/if}
              </div>
            </div>
          </TableCell>

          <TableCell>
            <SearchableSelect
              items={teachers}
              value={item.instructor_id ?? null}
              size="sm"
              placeholder={m.academics_studio_unassigned()}
              searchPlaceholder={m.shared_ui_search_by_name_or_employee_number()}
              emptyText={m.common_cs_form_no_teachers()}
              allowClear
              quickClear
              clearLabel={m.academics_studio_unassign_teacher()}
              getItemValue={(t) => String(t?.id ?? "")}
              getItemLabel={getTeacherDisplayName}
              getItemSubtitle={getTeacherSubtitle}
              onchange={(val) => onTeacherChange(item, val)}
            />
            {#if item.assistant_instructor_id || item.substitute_instructor_id}
              <div class="mt-1 flex flex-wrap gap-1">
                {#if item.assistant_instructor_id}
                  <Badge
                    variant="outline"
                    class="text-[10px] font-normal text-muted-foreground"
                  >
                    {m.academics_studio_assistant_teacher()}: {getTeacherName(item.assistant_instructor_id)}
                  </Badge>
                {/if}
                {#if item.substitute_instructor_id}
                  <Badge
                    variant="outline"
                    class="text-[10px] font-normal text-muted-foreground"
                  >
                    {m.academics_studio_substitute_teacher()}: {getTeacherName(item.substitute_instructor_id)}
                  </Badge>
                {/if}
              </div>
            {/if}
          </TableCell>

          <TableCell>
            <SearchableSelect
              items={schemeItems}
              value={item.scheme_id ?? "__default__"}
              size="sm"
              placeholder={m.common_cs_assessment_default()}
              getItemValue={(s) => s.id}
              getItemLabel={getSchemeLabel}
              onchange={(val) => onSchemeChange(item, val ?? "__default__")}
            />
          </TableCell>

          <TableCell>
            <div class="flex items-center gap-2">
              <Input
                type="number"
                min={0}
                max={60}
                class="h-8 w-16 font-mono text-xs"
                value={String(quota)}
                aria-label={m.academics_studio_weekly_hours()}
                onchange={(event) =>
                  onQuotaChange(
                    item,
                    (event.currentTarget as HTMLInputElement).value,
                  )
                }
              />
              <Badge
                variant={scheduled === quota ? "default" : "secondary"}
                class="font-mono text-[10px]"
                title={m.academics_studio_scheduled_hours()}
              >
                {scheduled}/{quota}
              </Badge>
            </div>
          </TableCell>

          <TableCell class="text-end">
            <div class="inline-flex items-center gap-0.5">
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label={m.common_action_edit()}
                onclick={() => onEdit(item)}
              >
                <Pencil size={13} />
              </Button>
              <DropdownMenu>
                <DropdownMenuTrigger>
                  {#snippet child({ props })}
                    <Button {...props} variant="ghost" size="icon-sm" aria-label={m.academics_studio_actions()}>
                      <EllipsisVertical size={13} />
                    </Button>
                  {/snippet}
                </DropdownMenuTrigger>
                <DropdownMenuContent align="end" class="text-start">
                  <DropdownMenuItem onclick={() => onToggleActive(item)}>
                    {#if item.is_active}
                      <EyeSlash size={14} class="me-2" />
                      {m.academics_studio_deactivate()}
                    {:else}
                      <Eye size={14} class="me-2" />
                      {m.academics_studio_activate()}
                    {/if}
                  </DropdownMenuItem>
                  <DropdownMenuSeparator />
                  <DropdownMenuItem
                    class="text-destructive focus:text-destructive"
                    onclick={() => onDelete(item)}
                  >
                    <Trash size={14} class="me-2" />
                    {m.academics_studio_delete_assignment()}
                  </DropdownMenuItem>
                </DropdownMenuContent>
              </DropdownMenu>
            </div>
          </TableCell>
        </TableRow>
      {/each}
    </TableBody>
  </Table>
</div>

<!-- Mobile Cards -->
<div class="space-y-3 @min-[48rem]:hidden">
  {#each assignments as item (item.id)}
    {@const subjectMeta = getSubjectMeta(item.subject_id)}
    {@const scheduled = scheduledCountByAssignment.get(item.id) ?? 0}
    {@const quota = Number(item.weekly_hours) || 0}
    <div
      class="space-y-3 rounded-lg border border-border bg-card p-3.5 {!item.is_active ? 'opacity-65' : ''}"
      style="content-visibility: auto; contain-intrinsic-size: 210px;"
    >
      <div class="flex items-start justify-between gap-2">
        <div class="flex min-w-0 items-start gap-2.5">
          <Checkbox
            class="mt-1"
            checked={selectedIds.has(item.id)}
            onCheckedChange={() => onToggleOne(item.id)}
            aria-label={getSubjectName(item.subject_id)}
          />
          <div class="min-w-0">
            <div class="flex flex-wrap items-center gap-1.5">
              <span
                class="h-2.5 w-2.5 shrink-0 rounded-full"
                style:background-color={subjectMeta?.color || "hsl(var(--primary))"}
              ></span>
              <span class="font-semibold text-foreground text-sm">
                {getSubjectName(item.subject_id)}
              </span>
              {#if !item.is_active}
                <Badge variant="outline" class="text-[10px]">
                  {m.academics_studio_filter_inactive()}
                </Badge>
              {/if}
            </div>
            <p class="mt-0.5 text-xs text-muted-foreground">
              {getClassName(item.section_id)}
              {#if subjectMeta?.code}
                · <span class="font-mono">{subjectMeta.code}</span>
              {/if}
            </p>
          </div>
        </div>
        <Badge
          variant={scheduled === quota ? "default" : "secondary"}
          class="shrink-0 font-mono text-[10px]"
        >
          {scheduled}/{quota}
        </Badge>
      </div>

      <div class="space-y-2">
        <SearchableSelect
          items={teachers}
          value={item.instructor_id ?? null}
          size="sm"
          placeholder={m.academics_studio_unassigned()}
          searchPlaceholder={m.shared_ui_search_by_name_or_employee_number()}
          emptyText={m.common_cs_form_no_teachers()}
          allowClear
          quickClear
          clearLabel={m.academics_studio_unassign_teacher()}
          getItemValue={(t) => String(t?.id ?? "")}
          getItemLabel={getTeacherDisplayName}
          getItemSubtitle={getTeacherSubtitle}
          onchange={(val) => onTeacherChange(item, val)}
        />

        <div class="flex items-center gap-2">
          <div class="min-w-0 flex-1">
            <SearchableSelect
              items={schemeItems}
              value={item.scheme_id ?? "__default__"}
              size="sm"
              placeholder={m.common_cs_assessment_default()}
              getItemValue={(s) => s.id}
              getItemLabel={getSchemeLabel}
              onchange={(val) => onSchemeChange(item, val ?? "__default__")}
            />
          </div>
          <Input
            type="number"
            min={0}
            max={60}
            class="h-8 w-16 font-mono text-xs"
            value={String(quota)}
            aria-label={m.academics_studio_weekly_hours()}
            onchange={(event) =>
              onQuotaChange(
                item,
                (event.currentTarget as HTMLInputElement).value,
              )
            }
          />
        </div>
      </div>

      <div class="flex items-center justify-end gap-1 border-t border-border/60 pt-2">
        <Button
          variant="outline"
          size="sm"
          class="min-h-9 gap-1 text-xs"
          onclick={() => onEdit(item)}
        >
          <Pencil size={13} />
          {m.common_action_edit()}
        </Button>
        <Button
          variant="ghost"
          size="sm"
          class="min-h-9 gap-1 text-xs"
          onclick={() => onToggleActive(item)}
        >
          {#if item.is_active}
            <EyeSlash size={13} />
            {m.academics_studio_deactivate()}
          {:else}
            <Eye size={13} />
            {m.academics_studio_activate()}
          {/if}
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          class="min-h-9 min-w-9 text-destructive"
          aria-label={m.academics_studio_delete_assignment()}
          onclick={() => onDelete(item)}
        >
          <Trash size={14} />
        </Button>
      </div>
    </div>
  {/each}
</div>
</div>
