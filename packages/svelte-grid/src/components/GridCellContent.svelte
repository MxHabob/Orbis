<script lang="ts">
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@orbis/ui/dropdown-menu";
import { EllipsisHorizontal } from "@orbis/icons";
import { Badge } from "@orbis/ui/badge";
import { formatCell, interpretEditorKey, type EditMode } from "../engine";
import {
  editorInputType,
  getAvatarSrc,
  getBadgeVariant,
  getInitials,
  isActionColumn,
  isAvatarColumn,
  isBadgeColumn,
  isCheckboxColumn,
  isIndexColumn,
  splitRowActions,
} from "../engine/cell-display";
import {
  columnHeader,
  getCellValue,
  type ActionItem,
  type GridActionEvent,
  type GridRow,
  type OrbisColumnDef,
} from "../types";

export interface EditingState {
  row: number;
  col: number;
  draft: string;
  mode: EditMode;
  error?: string;
}

interface Props {
  row: GridRow;
  col: OrbisColumnDef;
  rowIndex: number;
  colId: string;
  rtl: boolean;
  readonly: boolean;
  isSelected: boolean;
  editing: EditingState | null;
  onAction?: (event: GridActionEvent) => void;
  onToggleRowSelection: (
    row: GridRow,
    index: number,
    event: GridActionEvent["originalEvent"],
  ) => void;
  onCommitOverlay: (
    rowIndex: number,
    col: OrbisColumnDef,
    value: unknown,
  ) => boolean;
  onCommitEdit: (
    moveRow?: number,
    moveCol?: number,
    stepMode?: "smart" | "arrow",
  ) => void;
  onCancelEdit: () => void;
  onEditorBlur: () => void;
  onDraftChange: (draft: string) => void;
  onToggleEditorMode: () => void;
}

let {
  row,
  col,
  rowIndex,
  colId,
  rtl,
  readonly,
  isSelected,
  editing,
  onAction,
  onToggleRowSelection,
  onCommitOverlay,
  onCommitEdit,
  onCancelEdit,
  onEditorBlur,
  onDraftChange,
  onToggleEditorMode,
}: Props = $props();

function runAction(action: ActionItem, event: MouseEvent) {
  event.stopPropagation();
  onAction?.({
    actionId: action.id,
    row,
    rowIndex,
    prop: colId,
    originalEvent: event,
  });
}

function focusEditor(node: HTMLElement) {
  node.focus({ preventScroll: true });
}

type IconKey =
  | "pencil"
  | "clipboard"
  | "trash"
  | "eye"
  | "download"
  | "refresh"
  | "archive"
  | "user"
  | "lock"
  | "check"
  | "building"
  | "shield"
  | "more";

function resolveActionIcon(action: ActionItem): IconKey | null {
  const icon = action.icon;
  const id = action.id;
  if (icon === "Pencil" || id === "edit") return "pencil";
  if (icon === "Clipboard" || id === "duplicate") return "clipboard";
  if (icon === "Trash2" || icon === "Trash" || id === "delete") return "trash";
  if (icon === "Eye" || id === "preview" || id === "view") return "eye";
  if (icon === "Download" || id === "download") return "download";
  if (icon === "Refresh" || id === "restore") return "refresh";
  if (icon === "ArchiveBox" || id === "archive") return "archive";
  if (
    icon === "User" ||
    icon === "UserCheck" ||
    icon === "UserBadgeCheck" ||
    id === "profile"
  ) {
    return "user";
  }
  if (icon === "Lock" || icon === "LockClosed" || id === "reset_password") {
    return "lock";
  }
  if (icon === "Check" || icon === "CheckCircle" || id === "set_active") {
    return "check";
  }
  if (
    icon === "Building" ||
    icon === "BuildingOffice" ||
    id === "set_on_leave"
  ) {
    return "building";
  }
  if (
    icon === "Shield" ||
    icon === "ShieldAlert" ||
    icon === "ShieldCheck" ||
    id === "set_suspended"
  ) {
    return "shield";
  }
  if (icon === "MoreHorizontal" || icon === "Ellipsis") return "more";
  if (!icon && action.label) return null;
  return "more";
}

const Cell = $derived(col.cell);
const rawValue = $derived(getCellValue(row, col));
</script>

{#if editing}
  {#if col.options?.length}
    <select
      class="orbis-editor"
      class:invalid={Boolean(editing.error)}
      use:focusEditor
      value={editing.draft}
      aria-invalid={Boolean(editing.error)}
      title={editing.error}
      onchange={(e) => onDraftChange((e.currentTarget as HTMLSelectElement).value)}
      onblur={onEditorBlur}
      onkeydown={(e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          onCommitEdit(e.shiftKey ? -1 : 1, 0);
        } else if (e.key === "Tab") {
          e.preventDefault();
          onCommitEdit(0, e.shiftKey ? -1 : 1);
        } else if (e.key === "Escape") {
          e.preventDefault();
          onCancelEdit();
        }
        e.stopPropagation();
      }}
    >
      {#each col.options as opt (String(opt.value))}
        <option value={String(opt.value)}>{opt.label}</option>
      {/each}
    </select>
  {:else}
    <input
      class="orbis-editor"
      class:invalid={Boolean(editing.error)}
      type={editorInputType(col)}
      use:focusEditor
      value={editing.draft}
      aria-invalid={Boolean(editing.error)}
      title={editing.error}
      oninput={(e) => onDraftChange((e.currentTarget as HTMLInputElement).value)}
      onblur={onEditorBlur}
      onkeydown={(e) => {
        const cmd = interpretEditorKey(e, editing.mode, rtl);
        if (cmd.preventDefault) e.preventDefault();
        if (cmd.action === "commit" || cmd.action === "tab") {
          onCommitEdit(cmd.rowDelta, cmd.colDelta, cmd.stepMode);
        } else if (cmd.action === "cancel") {
          onCancelEdit();
        } else if (cmd.action === "toggleMode") {
          onToggleEditorMode();
        }
        e.stopPropagation();
      }}
    />
  {/if}
{:else if Cell}
  <Cell {row} column={{ ...col, id: colId }} />
{:else if isIndexColumn(col)}
  <span class="orbis-index-text">{rawValue ?? rowIndex + 1}</span>
{:else if isCheckboxColumn(col)}
  {@const isChecked =
    colId === "__selected"
      ? isSelected
      : rawValue === true || rawValue === 1 || rawValue === "true"}
  <input
    type="checkbox"
    class="orbis-grid-checkbox"
    checked={isChecked}
    disabled={colId !== "__selected" && (readonly || col.readonly)}
    aria-label={colId === "__selected"
      ? rtl
        ? "تحديد الصف"
        : "Select row"
      : columnHeader(col)}
    onclick={(event) => {
      event.preventDefault();
      if (colId === "__selected") {
        onToggleRowSelection(row, rowIndex, event);
      } else {
        onCommitOverlay(rowIndex, col, !isChecked);
      }
    }}
  />
{:else if isAvatarColumn(col)}
  {@const val = String(rawValue ?? "")}
  {@const src = getAvatarSrc(row)}
  <div class="orbis-avatar-cell">
    <div class="orbis-avatar-circle">
      <span class="orbis-avatar-fallback">{getInitials(val)}</span>
      {#if src}
        <img
          {src}
          alt={val}
          decoding="async"
          class="orbis-avatar-img"
          onerror={(event) => {
            const image = event.currentTarget;
            if (image instanceof HTMLImageElement) image.hidden = true;
          }}
        />
      {/if}
    </div>
    <span class="orbis-avatar-text">{val}</span>
  </div>
{:else if isBadgeColumn(col, row)}
  {@const formatted = formatCell(row, col, rtl ? "ar" : "en")}
  <Badge variant={getBadgeVariant(rawValue)} class="orbis-grid-badge">
    {formatted || "—"}
  </Badge>
{:else if isActionColumn(col)}
  {@const actions = splitRowActions((col.meta?.items as ActionItem[]) ?? [], row)}
  <div class="orbis-actions-group">
    {#each actions.inline as action (action.id)}
        {@const iconKind = resolveActionIcon(action)}
        <button
          type="button"
          class="orbis-action-btn orbis-action-{action.variant || 'ghost'} {iconKind === null && action.label ? 'orbis-action-labeled' : ''}"
          disabled={action.disabled?.(row)}
          title={action.label || action.id}
          aria-label={action.label || action.id}
          onclick={(event) => runAction(action, event)}
        >
          {#if iconKind === null}
            <span>{action.label}</span>
          {:else if iconKind === "pencil"}
            <svg class="orbis-action-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M17 3a2.85 2.83 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5Z" /></svg>
          {:else if iconKind === "clipboard"}
            <svg class="orbis-action-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect width="14" height="14" x="8" y="8" rx="2" /><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2" /></svg>
          {:else if iconKind === "trash"}
            <svg class="orbis-action-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 6h18m-2 0v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6m3 0V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2" /></svg>
          {:else if iconKind === "eye"}
            <svg class="orbis-action-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M2 12s3-7 10-7 10 7 10 7-3 7-10 7-10-7-10-7Z" /><circle cx="12" cy="12" r="3" /></svg>
          {:else if iconKind === "download"}
            <svg class="orbis-action-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" /><path d="m7 10 5 5 5-5" /><path d="M12 15V3" /></svg>
          {:else if iconKind === "refresh"}
            <svg class="orbis-action-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M20 7v5h-5" /><path d="M4 17v-5h5" /><path d="M5.64 9A8 8 0 0 1 19 7l1 5" /><path d="M4 12l1 5a8 8 0 0 0 13.36-2" /></svg>
          {:else if iconKind === "archive"}
            <svg class="orbis-action-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect width="20" height="5" x="2" y="3" rx="1" /><path d="M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8" /><path d="M10 12h4" /></svg>
          {:else if iconKind === "user"}
            <svg class="orbis-action-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2" /><circle cx="12" cy="7" r="4" /></svg>
          {:else if iconKind === "lock"}
            <svg class="orbis-action-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect width="18" height="11" x="3" y="11" rx="2" ry="2" /><path d="M7 11V7a5 5 0 0 1 10 0v4" /></svg>
          {:else if iconKind === "check"}
            <svg class="orbis-action-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M22 11.08V12a10 10 0 1 1-5.93-9.14" /><path d="m9 11 3 3L22 4" /></svg>
          {:else if iconKind === "building"}
            <svg class="orbis-action-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M6 22V4a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v18Z" /><path d="M6 12H4a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2h2" /><path d="M18 9h2a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-2" /><path d="M10 6h4" /><path d="M10 10h4" /><path d="M10 14h4" /><path d="M10 18h4" /></svg>
          {:else if iconKind === "shield"}
            <svg class="orbis-action-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z" /></svg>
          {:else}
            <svg class="orbis-action-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="1" /><circle cx="19" cy="12" r="1" /><circle cx="5" cy="12" r="1" /></svg>
          {/if}
        </button>
    {/each}
    {#if actions.overflow.length}
      <DropdownMenu dir={rtl ? "rtl" : "ltr"}>
        <DropdownMenuTrigger class="orbis-action-btn" aria-label={rtl ? "المزيد من إجراءات الصف" : "More row actions"}>
          <EllipsisHorizontal size={16} aria-hidden="true" />
        </DropdownMenuTrigger>
        <DropdownMenuContent preventScroll={false} align="end" class="w-max min-w-36">
          {#each actions.overflow as action (action.id)}
            <DropdownMenuItem variant={action.variant === "destructive" ? "destructive" : "default"}
              disabled={action.disabled?.(row)} onclick={(event) => runAction(action, event)}>
              {action.label || action.id}
            </DropdownMenuItem>
          {/each}
        </DropdownMenuContent>
      </DropdownMenu>
    {/if}
  </div>
{:else if Array.isArray(rawValue)}
  <div class="orbis-tags-group">
    {#each rawValue as item, index (index)}
      <Badge variant="outline" class="orbis-grid-badge">
        {typeof item === "object" && item
          ? (item as Record<string, unknown>).name ||
            (item as Record<string, unknown>).label ||
            JSON.stringify(item)
          : String(item)}
      </Badge>
    {/each}
  </div>
{:else}
  <span class="orbis-text">{formatCell(row, col, rtl ? "ar" : "en")}</span>
{/if}
