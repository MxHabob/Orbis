export type MenuContext = "cell" | "row" | "selection" | "column" | "filtered";

export interface ContextMenuItem {
  id: string;
  label: string;
  danger?: boolean;
  disabled?: boolean;
}

export function contextMenuItems(args: {
  context: MenuContext;
  hasSelection: boolean;
  canEdit: boolean;
  filtered: boolean;
  arabic?: boolean;
}): ContextMenuItem[] {
  const items: ContextMenuItem[] = [];
  const { context, hasSelection, canEdit, filtered, arabic = false } = args;
  const label = (ar: string, en: string) => (arabic ? ar : en);

  if (context === "cell" || context === "row" || context === "selection") {
    items.push({ id: "copy", label: label("نسخ", "Copy") });
    if (context === "row")
      items.push({ id: "copy-row", label: label("نسخ الصف", "Copy Row") });
    if (hasSelection)
      items.push({
        id: "copy-selection",
        label: label("نسخ التحديد", "Copy Selection"),
      });
    if (canEdit) {
      items.push({ id: "paste", label: label("لصق", "Paste") });
      if (hasSelection) {
        items.push({
          id: "fill-down",
          label: label("تكرار لأسفل (Ctrl+D)", "Fill Down (Ctrl+D)"),
        });
        items.push({
          id: "fill-right",
          label: label("تكرار أفقياً (Ctrl+R)", "Fill Across (Ctrl+R)"),
        });
      }
      items.push({ id: "edit", label: label("تعديل", "Edit") });
      items.push({ id: "duplicate", label: label("تكرار الصف", "Duplicate") });
      items.push({
        id: "delete",
        label: label("مسح", "Delete"),
        danger: true,
      });
      items.push({
        id: "delete-row",
        label: label("حذف الصف", "Delete Row"),
        danger: true,
      });
    }
    items.push({ id: "select-row", label: label("تحديد الصف", "Select Row") });
    items.push({ id: "select-all", label: label("تحديد الكل", "Select All") });
  }

  if (context === "cell") {
    items.push({
      id: "filter-equals",
      label: label("تصفية بهذه القيمة", "Filter by this value"),
    });
    items.push({
      id: "filter-exclude",
      label: label("استبعاد هذه القيمة", "Exclude this value"),
    });
  }

  if (context === "column" || context === "cell") {
    items.push({
      id: "sort-asc",
      label: label("فرز تصاعدي", "Sort Ascending"),
    });
    items.push({
      id: "sort-desc",
      label: label("فرز تنازلي", "Sort Descending"),
    });
    items.push({
      id: "group-by",
      label: label("تجميع بهذا العمود", "Group by this column"),
    });
    items.push({
      id: "hide-column",
      label: label("إخفاء العمود", "Hide Column"),
    });
    items.push({
      id: "pin-column",
      label: label("تثبيت العمود", "Pin Column"),
    });
  }

  items.push({
    id: "export-visible",
    label: label("تصدير المعروض", "Export Visible"),
  });
  if (hasSelection)
    items.push({
      id: "export-selection",
      label: label("تصدير التحديد", "Export Selection"),
    });
  if (filtered)
    items.push({
      id: "export-filtered",
      label: label("تصدير المصفّى", "Export Filtered Data"),
    });
  items.push({ id: "refresh", label: label("تحديث", "Refresh") });
  return items;
}
