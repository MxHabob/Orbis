import type { ActionItem } from "../types";
import type {
  FilterOperatorType,
  FilterValue,
  UniversalFilter,
} from "@orbis/ui/filter-builder";
import {
  columnId,
  getCellValue,
  type GridFilter,
  type GridRow,
  type OrbisColumnDef,
} from "../types";

export type GridBadgeVariant = "lime" | "destructive" | "secondary" | "outline";

const POSITIVE_BADGE_VALUES = new Set([
  "active",
  "present",
  "paid",
  "approved",
  "open",
  "success",
  "ناجح",
  "حاضر",
  "نشط",
  "مدفوع",
  "passing",
  "true",
  "1",
]);

const NEGATIVE_BADGE_VALUES = new Set([
  "inactive",
  "absent",
  "overdue",
  "failed",
  "closed",
  "locked",
  "withdrawn",
  "error",
  "راسب",
  "غائب",
  "غير نشط",
  "معلق",
  "false",
  "0",
]);

const WARNING_BADGE_VALUES = new Set([
  "pending",
  "late",
  "partial",
  "warning",
  "متأخر",
  "جزئي",
  "قيد الانتظار",
]);

const BADGE_COLUMN_IDS = new Set([
  "status",
  "payment_status",
  "attendance",
  "state",
  "role",
  "grade_letter",
]);

const AVATAR_COLUMN_IDS = new Set([
  "student_name",
  "full_name",
  "user",
  "user_name",
  "student",
  "teacher",
]);

/** Resolve semantic badge variant for status-like cell values. */
export function getBadgeVariant(val: unknown): GridBadgeVariant {
  const s = String(val ?? "")
    .toLowerCase()
    .trim();
  if (POSITIVE_BADGE_VALUES.has(s)) return "lime";
  if (NEGATIVE_BADGE_VALUES.has(s)) return "destructive";
  if (WARNING_BADGE_VALUES.has(s)) return "secondary";
  return "outline";
}

/** Extract up to two uppercase initials for avatar fallbacks. */
export function getInitials(name: string): string {
  if (!name) return "";
  const parts = name.trim().split(/\s+/);
  if (parts.length === 1) return parts[0]!.slice(0, 2).toUpperCase();
  const first = parts[0]?.slice(0, 1) || "";
  const last = parts[parts.length - 1]?.slice(0, 1) || "";
  return (first + last).toUpperCase();
}

/** Resolve avatar image URL from standard row properties. */
export function getAvatarSrc(row: GridRow): string {
  return String(
    row.avatar_url || row.avatar || row.photo_url || row.image || "",
  );
}

export function isIndexColumn(col: OrbisColumnDef): boolean {
  const id = columnId(col);
  return id === "__idx" || id === "__rowIndex";
}

export function isCheckboxColumn(col: OrbisColumnDef): boolean {
  const id = columnId(col);
  return (
    id === "__selected" || col.type === "boolean" || col.editor === "checkbox"
  );
}

export function isBadgeColumn(col: OrbisColumnDef, row?: GridRow): boolean {
  const id = columnId(col);
  if (col.type === "badge" || col.type === "status") return true;
  if (BADGE_COLUMN_IDS.has(id)) return true;
  if (row) {
    const val = getCellValue(row, col);
    if (typeof val === "string") {
      const normalized = val.toLowerCase().trim();
      return (
        POSITIVE_BADGE_VALUES.has(normalized) ||
        NEGATIVE_BADGE_VALUES.has(normalized) ||
        WARNING_BADGE_VALUES.has(normalized)
      );
    }
  }
  return false;
}

export function isAvatarColumn(col: OrbisColumnDef): boolean {
  if (col.type === "avatar") return true;
  return AVATAR_COLUMN_IDS.has(columnId(col));
}

export function isActionColumn(col: OrbisColumnDef): boolean {
  return (
    col.type === "action" ||
    (Array.isArray(col.meta?.items) && col.meta.items.length > 0)
  );
}

export function splitRowActions(items: ActionItem[], row: GridRow) {
  const visible = items.filter(
    (action) => !action.visible || action.visible(row),
  );
  const primary = visible.filter((action) => !action.secondary);
  if (
    primary.length <= 2 &&
    (primary.length === visible.length || primary.length < 2)
  ) {
    return {
      inline: primary,
      overflow: visible.filter((action) => action.secondary),
    };
  }
  const main =
    primary.find((action) => action.variant !== "destructive") ?? primary[0];
  return {
    inline: main ? [main] : [],
    overflow: visible.filter((action) => action !== main),
  };
}

export function isUtilityColumn(col: OrbisColumnDef): boolean {
  const id = columnId(col);
  return (
    id === "__idx" ||
    id === "__rowIndex" ||
    id === "__selected" ||
    col.type === "action" ||
    id === "actions" ||
    col.prop === "actions"
  );
}

export function editorInputType(col: OrbisColumnDef): string {
  switch (col.type) {
    case "integer":
    case "number":
    case "decimal":
    case "currency":
    case "percentage":
      return "number";
    case "date":
      return "date";
    case "datetime":
      return "datetime-local";
    default:
      return "text";
  }
}

export function countFilterConditions(
  value: GridFilter | null | undefined,
): number {
  if (!value) return 0;
  return (
    (value.conditions?.length ?? 0) +
    (value.groups ?? []).reduce(
      (count, group) => count + countFilterConditions(group),
      0,
    )
  );
}

function normalizeFilterValue(value: unknown): FilterValue {
  if (
    value == null ||
    typeof value === "string" ||
    typeof value === "number" ||
    typeof value === "boolean"
  ) {
    return value;
  }
  if (Array.isArray(value)) {
    return value.map((item) =>
      typeof item === "string" ||
      typeof item === "number" ||
      typeof item === "boolean"
        ? item
        : String(item),
    );
  }
  if (value instanceof Date) return value.toISOString();
  return String(value);
}

export function toBuilderFilter(value: GridFilter | null): UniversalFilter {
  if (!value) return { logic: "AND", conditions: [], groups: [] };
  return {
    logic: value.logic === "OR" ? "OR" : "AND",
    search: value.search,
    conditions: (value.conditions ?? []).map((condition) => ({
      field: condition.field,
      operator: condition.operator as FilterOperatorType,
      value: normalizeFilterValue(condition.value),
    })),
    groups: (value.groups ?? []).map((group) => toBuilderFilter(group)),
  };
}
