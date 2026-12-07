/**
 * Optional local view snapshots (filters/sort/columns).
 */
import type { GridFilter, SortSpec } from "./types";

export interface TableViewState {
  id: string;
  name: string;
  filter?: GridFilter;
  sorts?: SortSpec[];
  hidden?: string[];
  widths?: Record<string, number>;
  density?: number;
}

const keyFor = (tableId: string, scope?: string) =>
  scope
    ? `orbis:v2:${scope}:grid:${encodeURIComponent(tableId)}:views`
    : `orbis.table.views.${tableId}`;

export function loadViews(tableId: string, scope?: string): TableViewState[] {
  if (typeof localStorage === "undefined") return [];
  try {
    const raw =
      localStorage.getItem(keyFor(tableId, scope)) ??
      (scope ? localStorage.getItem(keyFor(tableId)) : null);
    return raw ? (JSON.parse(raw) as TableViewState[]) : [];
  } catch {
    return [];
  }
}

export function saveView(
  tableId: string,
  view: TableViewState,
  scope?: string,
): TableViewState[] {
  const views = loadViews(tableId, scope).filter((v) => v.id !== view.id);
  views.push(view);
  if (typeof localStorage !== "undefined") {
    localStorage.setItem(keyFor(tableId, scope), JSON.stringify(views));
  }
  return views;
}

export function deleteView(
  tableId: string,
  viewId: string,
  scope?: string,
): TableViewState[] {
  const views = loadViews(tableId, scope).filter((v) => v.id !== viewId);
  if (typeof localStorage !== "undefined") {
    localStorage.setItem(keyFor(tableId, scope), JSON.stringify(views));
  }
  return views;
}
