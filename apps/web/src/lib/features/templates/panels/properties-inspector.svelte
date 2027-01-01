<script lang="ts">
import PanelResizeHandle from "../layout/panel-resize-handle.svelte";
import {
  getDocumentSource,
  useUploadFile,
} from "#lib/features/documents/queries";
import * as m from "#lib/paraglide/messages";
import {
  AdjustmentsHorizontal,
  ArrowUpTray,
  DocumentPage,
  Plus,
  Trash,
  XMark,
} from "@orbis/icons";
import { toast } from "@orbis/ui";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Checkbox } from "@orbis/ui/checkbox";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { ScrollArea } from "@orbis/ui/scroll-area";
import { Separator } from "@orbis/ui/separator";
import { Textarea } from "@orbis/ui/textarea";
import ColorPicker from "../shared/color-picker.svelte";
import PropertySelect from "../shared/property-select.svelte";
import {
  DEFAULT_FONT_FAMILY as DEFAULT_TEMPLATE_FONT,
  SUPPORTED_FONT_FAMILIES,
  applyStyleToSelection,
  createDynamicSlotColumn,
  distributeColumnWidthsEqual as distributeColumnsEqualCore,
  getTableStylePreset,
  normalizeTextRuns,
  resolveSupportedFontFamily,
  summarizeColumnWidths,
  syncRunsWithContent,
  type TableColumnOverride,
  type TableStylePresetId,
  type TextSpan,
  type TextSpanStylePatch,
} from "@docforge/core";
import type { EditorStore } from "../stores/editor-store.svelte";

let {
  store,
  onclose,
  width = $bindable(348),
}: {
  store: EditorStore;
  onclose?: () => void;
  width?: number;
} = $props();

let tableTab = $state<"data" | "columns" | "style">("data");
let expandedColumnIdx = $state<number | null>(0);
let inspectorTextSel = $state<{ start: number; end: number }>({ start: 0, end: 0 });
let newOverrideKey = $state("");

function handleInspectorTextSelect(el: HTMLTextAreaElement) {
  const start = el.selectionStart ?? 0;
  const end = el.selectionEnd ?? 0;
  inspectorTextSel = { start, end };
  if (node) {
    store.textSelection = { nodeId: node.id, start, end };
  }
}

function applyInspectorSpanStyle(patch: TextSpanStylePatch) {
  if (inspectorTextSel.end <= inspectorTextSel.start) return;
  const nextRuns = applyStyleToSelection(
    nodeProps.content || "",
    nodeProps.runs,
    inspectorTextSel.start,
    inspectorTextSel.end,
    patch,
  );
  updateProp("runs", nextRuns);
}

function updateTextContentWithRuns(nextContent: string) {
  const nextRuns = syncRunsWithContent(nodeProps.runs, nextContent);
  store.updateSelectedProps({
    props: {
      ...nodeProps,
      content: nextContent,
      ...(nextRuns ? { runs: nextRuns } : {}),
    },
  } as any);
}

function upsertColumnOverride(key: string, patch: Partial<TableColumnOverride>) {
  const cleanKey = key.trim();
  if (!cleanKey) return;
  const current = { ...(nodeProps.columnOverrides || {}) } as Record<string, TableColumnOverride>;
  current[cleanKey] = { ...(current[cleanKey] || {}), ...patch };
  updateProp("columnOverrides", current);
}

function removeColumnOverride(key: string) {
  const current = { ...(nodeProps.columnOverrides || {}) } as Record<string, TableColumnOverride>;
  delete current[key];
  updateProp("columnOverrides", Object.keys(current).length > 0 ? current : undefined);
}

const STATIC_ROW_DEFAULTS = () =>
  columns.map((c: any) => ({ value: c.field ? `{{${c.field}}}` : "", colSpan: 1 }));

function addStaticRow() {
  const current = Array.isArray(nodeProps.staticRows) ? [...nodeProps.staticRows] : [];
  current.push({ cells: STATIC_ROW_DEFAULTS() });
  updateProp("staticRows", current);
}

function removeStaticRow(rowIdx: number) {
  const current = Array.isArray(nodeProps.staticRows) ? [...nodeProps.staticRows] : [];
  current.splice(rowIdx, 1);
  updateProp("staticRows", current.length > 0 ? current : undefined);
}

function updateStaticCell(rowIdx: number, cellIdx: number, patch: Record<string, unknown>) {
  const current = Array.isArray(nodeProps.staticRows) ? [...nodeProps.staticRows] : [];
  const row = current[rowIdx];
  if (!row || !Array.isArray(row.cells)) return;
  const cells = [...row.cells];
  const existing = cells[cellIdx];
  const base =
    typeof existing === "string"
      ? { value: existing }
      : { ...(existing || { value: "" }) };
  cells[cellIdx] = { ...base, ...patch };
  current[rowIdx] = { ...row, cells };
  updateProp("staticRows", current);
}

const dynamicSchemaColumnCandidates = $derived.by(() => {
  const schemas = (store.systemSchemas || {}) as Record<string, any>;
  const dataSourceKey = typeof nodeProps.dataSource === "string" ? nodeProps.dataSource.trim() : "";
  const sourceSchema = dataSourceKey ? schemas[dataSourceKey] : undefined;

  const extractFields = (node: any): Array<{ field: string; header: string; headerAr: string }> => {
    if (!node || typeof node !== "object") return [];
    const itemProps = node.itemSchema?.properties || node.items?.properties || node.properties;
    if (!itemProps || typeof itemProps !== "object") return [];
    return Object.entries(itemProps).map(([key, def]: [string, any]) => ({
      field: key,
      header: String(def?.label || key),
      headerAr: String(def?.labelAr || def?.label_ar || def?.label || key),
    }));
  };

  if (Array.isArray(schemas.tableColumns) && schemas.tableColumns.length > 0) {
    return schemas.tableColumns
      .filter((c: any) => c && (c.field || c.key))
      .map((c: any) => ({
        field: String(c.field || c.key),
        header: String(c.header || c.field || c.key),
        headerAr: String(c.headerAr || c.header_ar || c.header || c.field || c.key),
      }));
  }

  return extractFields(sourceSchema);
});

function convertDynamicColumnsToEditable() {
  const existing = Array.isArray(columns) ? columns : [];
  const staticFields = new Set(
    existing
      .filter((c: any) => c.kind !== "dynamic-slot" && (c.field || c.key))
      .map((c: any) => String(c.field || c.key)),
  );
  const candidates = dynamicSchemaColumnCandidates.filter(
    (c) => !staticFields.has(c.field),
  );

  const nextCols: any[] = [];
  let expanded = false;
  for (const col of existing) {
    if (col.kind === "dynamic-slot") {
      if (!expanded && candidates.length > 0) {
        expanded = true;
        for (const cand of candidates) {
          nextCols.push({
            id: cand.field,
            header: cand.header,
            headerAr: cand.headerAr,
            field: cand.field,
            width: "auto",
            alignment: col.alignment || "center",
            headerAlignment: col.headerAlignment || "center",
            isVisible: true,
          });
        }
      }
    } else {
      nextCols.push(col);
    }
  }

  store.updateSelectedProps({
    props: {
      ...nodeProps,
      columnsSource: undefined,
      columns: nextCols,
    },
  } as any);
  expandedColumnIdx = nextCols.length > 0 ? 0 : null;
}

const node = $derived(store.selectedNode);
let imageFileInput: HTMLInputElement | undefined = $state();
const imageUploadMutation = useUploadFile();
const compactTextareaClass = "text-xs";
const pageSetup = $derived(store.document.meta.pageSetup);
const nodeSectionTitle = $derived(
  node?.type === "Table"
    ? m.template_inspector_table_settings()
    : node?.type === "Text"
      ? m.template_inspector_text_properties()
      : node?.type === "Shape"
        ? m.template_inspector_shape_properties()
        : m.template_inspector_element_details(),
);
const nodeProps = $derived(
  node && "props" in node ? (node as any).props || {} : {},
);
const pos = $derived(
  (node as any)?.position ||
    nodeProps.position || { x: 0, y: 0, width: 50, height: 20 },
);

function updateProp(key: string, value: unknown) {
  if (!node) return;
  store.updateSelectedProps({ [key]: value });
}

function updateFrameLayoutProp(key: string, value: unknown) {
  if (!node) return;
  if (node.type === "Frame") {
    store.applyFrameLayout(node.id, { [key]: value });
  } else {
    store.updateSelectedProps({ [key]: value, freeLayout: false });
  }
}

function updateShapePaint(property: "fill" | "stroke", value: string) {
  if (!node) return;
  const alias = property === "fill" ? "fillColor" : "strokeColor";
  store.updateSelectedProps({ [property]: value, [alias]: undefined });
}

function triggerImageReplace() {
  imageFileInput?.click();
}

function handleImageFileSelect(event: Event) {
  const fileInput = event.currentTarget as HTMLInputElement;
  const file = fileInput.files?.[0];
  const targetNodeId = node?.id;
  if (!file || !targetNodeId) return;
  const uploadToast = toast.loading(m.template_inspector_replacing_image(), {
    duration: 0,
  });

  imageUploadMutation.mutate(
    {
      file,
      name: file.name,
      entity_type: "template",
      entity_id: store.document.meta.id || "shared",
      category: "image",
      visibility: "private",
    },
    {
      onSuccess: (uploaded) => {
        if (!uploaded?.id) {
          uploadToast.update({
            title: m.template_inspector_replace_missing_id(),
            variant: "error",
            duration: 5000,
          });
          return;
        }

        try {
          store.addAsset(uploaded.id, "image");
          store.updateNodeProps(targetNodeId, {
            props: {
              assetRef: uploaded.id,
              src: getDocumentSource(uploaded),
            },
          });
          uploadToast.update({
            title: m.template_inspector_replace_success(),
            variant: "success",
            duration: 4000,
          });
        } catch (error) {
          uploadToast.update({
            title:
              error instanceof Error
                ? error.message
                : m.template_inspector_update_failed(),
            variant: "error",
            duration: 5000,
          });
          console.error("Failed to replace template image:", error);
        }
      },
      onError: (error) => {
        uploadToast.update({
          title:
            error instanceof Error
              ? error.message
              : m.template_inspector_image_upload_failed(),
          variant: "error",
          duration: 5000,
        });
      },
      onSettled: () => {
        fileInput.value = "";
      },
    },
  );
}

function updateTableStyle(key: string, value: unknown) {
  if (!node) return;
  const currentStyle = nodeProps.style || {};
  store.updateSelectedProps({
    style: {
      ...currentStyle,
      [key]: value,
    },
  });
}

function updatePosition(key: string, val: number | string) {
  if (!node) return;
  const roundedVal =
    typeof val === "number" ? Math.round(val * 100) / 100 : val;
  const currentPos = { ...pos, [key]: roundedVal };
  store.updateSelectedProps({ position: currentPos });
}

const columns = $derived<any[]>(nodeProps.columns || []);

function addColumn() {
  const newCol = {
    id: `col_${Date.now()}`,
    header: "New Column",
    headerAr: "عمود جديد",
    field: "field",
    width: "auto",
    alignment: "center",
    totalType: "none",
    isVisible: true,
  };
  const next = [...columns, newCol];
  updateProp("columns", next);
  expandedColumnIdx = next.length - 1;
}

function removeColumn(index: number) {
  const next = [...columns];
  next.splice(index, 1);
  updateProp("columns", next);
  if (expandedColumnIdx === index) {
    expandedColumnIdx =
      next.length > 0 ? Math.min(index, next.length - 1) : null;
  } else if (expandedColumnIdx !== null && expandedColumnIdx > index) {
    expandedColumnIdx -= 1;
  }
}

function updateColumn(index: number, key: string, val: unknown) {
  const next = [...columns];
  next[index] = { ...next[index], [key]: val };
  updateProp("columns", next);
}

function moveColumn(index: number, delta: -1 | 1) {
  const target = index + delta;
  if (target < 0 || target >= columns.length) return;
  const next = [...columns];
  const [moved] = next.splice(index, 1);
  next.splice(target, 0, moved);
  updateProp("columns", next);
  if (expandedColumnIdx === index) {
    expandedColumnIdx = target;
  } else if (expandedColumnIdx === target) {
    expandedColumnIdx = index;
  }
}

function distributeColumnWidthsEqual() {
  updateProp("columns", distributeColumnsEqualCore(columns));
}

const hasDynamicSlot = $derived(
  columns.some((c: any) => c.kind === "dynamic-slot"),
);

function addDynamicSlot() {
  if (hasDynamicSlot) return;
  const slot = {
    id: `slot_${Date.now()}`,
    ...createDynamicSlotColumn(),
  };
  const next = [...columns, slot];
  updateProp("columns", next);
  expandedColumnIdx = next.length - 1;
}

function toggleColumnsSource(enabled: boolean) {
  if (enabled) {
    const nextCols = hasDynamicSlot
      ? columns
      : [
          ...columns,
          { id: `slot_${Date.now()}`, ...createDynamicSlotColumn() },
        ];
    store.updateSelectedProps({
      props: {
        ...nodeProps,
        columnsSource: "tableColumns",
        columns: nextCols,
      },
    } as any);
  } else {
    store.updateSelectedProps({
      props: {
        ...nodeProps,
        columnsSource: undefined,
        columns: columns.filter((c: any) => c.kind !== "dynamic-slot"),
      },
    } as any);
  }
}

const columnWidthSummary = $derived(summarizeColumnWidths(columns));

function applyTableStylePreset(preset: TableStylePresetId) {
  updateProp("style", {
    ...(nodeProps.style || {}),
    ...getTableStylePreset(preset),
  });
}

function applyYemeniCertificateColumnsPreset() {
  const preset = [
    {
      id: "seq",
      header: "#",
      headerAr: "م",
      field: "seq",
      width: "6%",
      alignment: "center",
      totalType: "label",
      isVisible: true,
    },
    {
      id: "subject_name",
      header: "Subject",
      headerAr: "المادة الدراسية",
      field: "subject_name",
      width: "26%",
      alignment: "right",
      totalType: "none",
      isVisible: true,
    },
    {
      id: "max_score",
      header: "Max",
      headerAr: "النهاية الكبرى",
      field: "max_score",
      width: "10%",
      alignment: "center",
      totalType: "sum",
      isVisible: true,
    },
    {
      id: "min_score",
      header: "Min",
      headerAr: "النهاية الصغرى",
      field: "min_score",
      width: "10%",
      alignment: "center",
      totalType: "sum",
      isVisible: true,
    },
    {
      id: "t1_coursework",
      header: "CW 1",
      headerAr: "محصلة ف1",
      field: "t1_coursework",
      width: "10%",
      alignment: "center",
      totalType: "sum",
      isVisible: true,
    },
    {
      id: "t1_exam",
      header: "Exam 1",
      headerAr: "اختبار ف1",
      field: "t1_exam",
      width: "10%",
      alignment: "center",
      totalType: "sum",
      isVisible: true,
    },
    {
      id: "annual_total",
      header: "Total",
      headerAr: "المجموع السنوي",
      field: "annual_total",
      width: "12%",
      alignment: "center",
      totalType: "sum",
      isVisible: true,
    },
    {
      id: "appreciation",
      header: "Grade",
      headerAr: "التقدير",
      field: "appreciation",
      width: "9%",
      alignment: "center",
      totalType: "none",
      isVisible: true,
    },
    {
      id: "status",
      header: "Result",
      headerAr: "النتيجة",
      field: "status",
      width: "7%",
      alignment: "center",
      totalType: "none",
      isVisible: true,
    },
  ];
  updateProp("columns", preset);
  updateProp("dataSource", "subjects");
  updateProp("showHeader", true);
  updateProp("showTotals", true);
  updateProp("showGrid", true);
  updateProp("showBorder", true);
  updateProp("direction", "rtl");
  updateProp("style", {
    headerBgColor: "#1e3a8a",
    headerTextColor: "#ffffff",
    headerFontSize: 9,
    headerFontWeight: "bold",
    rowBgColor: "#ffffff",
    altRowBgColor: "#f8fafc",
    borderColor: "#475569",
    borderWidth: 0.75,
    fontSize: 8.5,
    fontFamily: DEFAULT_TEMPLATE_FONT,
    rowHeight: 20,
    direction: "rtl",
  });
}
</script>

<aside class="properties-inspector" style:width={`${width}px`} aria-label={m.template_inspector_editor_properties()}>
  <PanelResizeHandle
    edge="start"
    {width}
    min={280}
    max={520}
    label={m.template_inspector_resize_panel()}
    onresize={(value) => { width = value; }}
  />
  <div class="inspector-header">
    <div class="flex min-w-0 items-center gap-2">
      <AdjustmentsHorizontal class="size-4 shrink-0 text-muted-foreground" />
      <h2 class="inspector-title">{node ? m.template_inspector_element_properties() : m.template_inspector_page_properties()}</h2>
    </div>
    <div class="flex shrink-0 items-center gap-1">
      {#if node}
        <Badge variant="outline" class="inspector-type">{node.type}</Badge>
      {/if}
      {#if onclose}
        <Button variant="ghost" size="icon-sm" aria-label={m.template_inspector_hide_properties()} onclick={onclose}>
          <XMark class="size-4" />
        </Button>
      {/if}
    </div>
  </div>

  <ScrollArea class="inspector-scroll">
    <div class="inspector-body">
      {#if !node}
        <div class="page-inspector">
          <div class="page-summary">
            <DocumentPage class="size-4 text-muted-foreground" />
            <span>{pageSetup.size} · {pageSetup.orientation === "landscape" ? m.template_orientation_horz() : m.template_orientation_vert()}</span>
          </div>

          <Button
            variant="outline"
            size="sm"
            class="w-full"
            onclick={() => {
              onclose?.();
              store.activeRailPanel = "page-setup";
            }}
          >
            <AdjustmentsHorizontal class="size-4" />
            {m.template_inspector_page_setup()}
          </Button>

          <p class="text-xs leading-5 text-muted-foreground">{m.template_inspector_select_element_hint()}</p>
        </div>
      {:else}
        <div class="selected-layer">
          <span class="selected-layer-name" title={node.name || node.id}>{node.name || node.id}</span>
        </div>

        <details class="property-section" open>
          <summary><span>{m.template_inspector_general()}</span></summary>
          <div class="property-section-body space-y-3">
            <div class="space-y-1">
              <Label class="property-label">{m.template_inspector_layer_name()}</Label>
              <Input
                value={node.name || ""}
                placeholder={node.type}
                onchange={(e) => updateProp("name", (e.target as HTMLInputElement).value)}
                class="h-8 text-xs"
              />
            </div>
            <div class="grid grid-cols-2 gap-2">
              <div class="flex items-center gap-2 text-xs">
                <Checkbox
                  checked={node.visible !== false}
                  onCheckedChange={(checked) => updateProp("visible", checked === true)}
                  aria-label={m.template_inspector_show_element()}
                />
                <span>{m.template_inspector_show_element()}</span>
              </div>
              <div class="flex items-center gap-2 text-xs">
                <Checkbox
                  checked={node.locked === true}
                  onCheckedChange={(checked) => updateProp("locked", checked === true)}
                  aria-label={m.template_inspector_lock_element()}
                />
                <span>{m.template_inspector_lock_element()}</span>
              </div>
            </div>
            <div class="grid grid-cols-2 gap-2">
              <div class="space-y-1">
                <Label class="property-label">{m.template_inspector_opacity()}</Label>
                <Input type="number" min="0" max="1" step="0.05" value={node.opacity ?? 1} onchange={(e) => updateProp("opacity", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" />
              </div>
              <div class="space-y-1">
                <Label class="property-label">{m.template_inspector_rotation()}</Label>
                <Input type="number" step="1" value={node.rotation ?? 0} onchange={(e) => updateProp("rotation", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" />
              </div>
            </div>
          </div>
        </details>

        <details class="property-section" open>
          <summary>
            <span>{m.template_inspector_position_size()}</span>
            <span class="section-unit">{m.template_inspector_unit_mm()}</span>
          </summary>
          <div class="property-section-body">
          <div class="grid grid-cols-2 gap-2 text-xs">
            <div class="space-y-1">
              <span class="property-label">X</span>
              <Input
                type="number"
                step="0.5"
                value={pos.x ?? 0}
                onchange={(e) => updatePosition("x", parseFloat((e.target as HTMLInputElement).value) || 0)}
                class="h-8 border-border/80 bg-background text-xs font-mono"
              />
            </div>
            <div class="space-y-1">
              <span class="property-label">Y</span>
              <Input
                type="number"
                step="0.5"
                value={pos.y ?? 0}
                onchange={(e) => updatePosition("y", parseFloat((e.target as HTMLInputElement).value) || 0)}
                class="h-8 border-border/80 bg-background text-xs font-mono"
              />
            </div>
            <div class="space-y-1">
              <span class="property-label">{m.template_inspector_width()}</span>
              <Input
                type="text"
                value={pos.width ?? "100%"}
                onchange={(e) => updatePosition("width", (e.target as HTMLInputElement).value)}
                class="h-8 border-border/80 bg-background text-xs font-mono"
              />
            </div>
            <div class="space-y-1">
              <span class="property-label">{m.template_inspector_height()}</span>
              <Input
                type="text"
                value={pos.height ?? "auto"}
                onchange={(e) => updatePosition("height", (e.target as HTMLInputElement).value)}
                class="h-8 border-border/80 bg-background text-xs font-mono"
              />
            </div>
          </div>
          </div>
        </details>

        <details class="property-section" open>
          <summary>
            <span>{nodeSectionTitle}</span>
          </summary>
          <div class="property-section-body">
        {#if node.type === "Table"}
          <div class="space-y-3">
            <div class="flex flex-wrap items-center justify-between gap-2">
              <Label class="text-xs font-semibold text-foreground">{m.template_inspector_table()}</Label>
              <Button
                variant="outline"
                size="xs"
                onclick={applyYemeniCertificateColumnsPreset}
                class="h-7 px-2 text-[11px] text-primary cursor-pointer hover:bg-primary/10"
                title={m.template_inspector_yemeni_certificate_preset_title()}
              >
                {m.template_inspector_approved_certificate_preset()}
              </Button>
            </div>

            <!-- Table Category Tabs -->
            <div class="inspector-tabs" role="tablist" aria-label={m.template_inspector_table()}>
              <button
                type="button"
                role="tab"
                aria-selected={tableTab === "data"}
                class="inspector-tab"
                class:is-active={tableTab === "data"}
                onclick={() => { tableTab = "data"; }}
              >
                {m.template_inspector_data_display()}
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={tableTab === "columns"}
                class="inspector-tab"
                class:is-active={tableTab === "columns"}
                onclick={() => { tableTab = "columns"; }}
              >
                {m.template_inspector_columns()} ({columns.length})
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={tableTab === "style"}
                class="inspector-tab"
                class:is-active={tableTab === "style"}
                onclick={() => { tableTab = "style"; }}
              >
                {m.template_inspector_formatting()}
              </button>
            </div>

            {#if tableTab === "data"}
              <div class="space-y-3 pt-1">
                <div class="inspector-field">
                  <Label class="property-label">{m.template_inspector_data_source()}</Label>
                  <Input
                    type="text"
                    placeholder="e.g. subjects or rows"
                    value={nodeProps.dataSource || "subjects"}
                    onchange={(e) => updateProp("dataSource", (e.target as HTMLInputElement).value)}
                    class="h-8 text-xs font-mono"
                  />
                </div>

                <div class="inspector-grid-2">
                  <label class="inspector-check">
                    <Checkbox
                      checked={nodeProps.showHeader !== false}
                      onCheckedChange={(checked) => updateProp("showHeader", checked === true)}
                      aria-label={m.template_inspector_show_header()}
                    />
                    <span>{m.template_inspector_show_header()}</span>
                  </label>

                  <label class="inspector-check">
                    <Checkbox
                      checked={nodeProps.showTotals === true}
                      onCheckedChange={(checked) => updateProp("showTotals", checked === true)}
                      aria-label={m.template_inspector_grand_total_row()}
                    />
                    <span>{m.template_inspector_grand_total_row()}</span>
                  </label>

                  <label class="inspector-check">
                    <Checkbox
                      checked={nodeProps.showGrid !== false}
                      onCheckedChange={(checked) => updateProp("showGrid", checked === true)}
                      aria-label={m.template_inspector_grid_lines()}
                    />
                    <span>{m.template_inspector_grid_lines()}</span>
                  </label>

                  <label class="inspector-check">
                    <Checkbox
                      checked={nodeProps.showBorder !== false}
                      onCheckedChange={(checked) => updateProp("showBorder", checked === true)}
                      aria-label={m.template_inspector_outer_border()}
                    />
                    <span>{m.template_inspector_outer_border()}</span>
                  </label>

                  <label class="inspector-check">
                    <Checkbox
                      checked={nodeProps.showSubtotals === true}
                      onCheckedChange={(checked) => updateProp("showSubtotals", checked === true)}
                      aria-label={m.template_table_subtotals()}
                    />
                    <span>{m.template_table_subtotals()}</span>
                  </label>

                  <label class="inspector-check">
                    <Checkbox
                      checked={nodeProps.repeatingHeader === true}
                      onCheckedChange={(checked) => updateProp("repeatingHeader", checked === true)}
                      aria-label={m.template_table_repeat_header()}
                    />
                    <span>{m.template_table_repeat_header()}</span>
                  </label>
                </div>

                <div class="space-y-2 pt-1">
                  <label class="inspector-check" title={m.template_inspector_dynamic_columns_desc()}>
                    <Checkbox
                      checked={Boolean(nodeProps.columnsSource)}
                      onCheckedChange={(checked) => toggleColumnsSource(checked === true)}
                      aria-label={m.template_inspector_dynamic_columns()}
                    />
                    <span>{m.template_inspector_dynamic_columns()}</span>
                  </label>

                  <label class="inspector-check" title={m.template_inspector_fit_to_bounds_desc()}>
                    <Checkbox
                      checked={nodeProps.fitToBounds === true}
                      onCheckedChange={(checked) => updateProp("fitToBounds", checked === true)}
                      aria-label={m.template_inspector_fit_to_bounds()}
                    />
                    <span>{m.template_inspector_fit_to_bounds()}</span>
                  </label>
                </div>

                <div class="inspector-grid-2 pt-1">
                  <div class="inspector-field">
                    <span class="property-label">{m.template_table_group_by()}</span>
                    <Input
                      value={nodeProps.groupBy || ""}
                      onchange={(e) => updateProp("groupBy", (e.target as HTMLInputElement).value || undefined)}
                      placeholder="category"
                      class="h-8 text-xs font-mono"
                    />
                  </div>
                  <div class="inspector-field">
                    <span class="property-label">{m.template_table_sort_by()}</span>
                    <Input
                      value={nodeProps.sortBy || ""}
                      onchange={(e) => updateProp("sortBy", (e.target as HTMLInputElement).value || undefined)}
                      placeholder="score"
                      class="h-8 text-xs font-mono"
                    />
                  </div>
                  <div class="inspector-field">
                    <span class="property-label">{m.template_table_sort_dir()}</span>
                    <PropertySelect
                      value={nodeProps.sortDirection || "asc"}
                      options={[
                        { value: "asc", label: m.template_table_sort_asc() },
                        { value: "desc", label: m.template_table_sort_desc() },
                      ]}
                      onchange={(value) => updateProp("sortDirection", value)}
                    />
                  </div>
                  <div class="inspector-field">
                    <span class="property-label">{m.template_table_filter()}</span>
                    <Input
                      value={nodeProps.filter || ""}
                      onchange={(e) => updateProp("filter", (e.target as HTMLInputElement).value || undefined)}
                      placeholder="score >= 50"
                      class="h-8 text-xs font-mono"
                    />
                  </div>
                </div>

                <div class="inspector-field pt-1">
                  <Label class="property-label">{m.template_inspector_table_direction()}</Label>
                  <div class="flex gap-2">
                    <Button
                      variant={nodeProps.direction === "rtl" ? "default" : "outline"}
                      size="xs"
                      onclick={() => updateProp("direction", "rtl")}
                      class="grow h-8 text-xs cursor-pointer"
                    >
                      {m.template_inspector_rtl()}
                    </Button>
                    <Button
                      variant={nodeProps.direction === "ltr" ? "default" : "outline"}
                      size="xs"
                      onclick={() => updateProp("direction", "ltr")}
                      class="grow h-8 text-xs cursor-pointer"
                    >
                      {m.template_inspector_ltr()}
                    </Button>
                  </div>
                </div>

                <!-- Freeform Static Rows Builder -->
                <div class="space-y-2 pt-2 border-t border-border/60">
                  <div class="flex items-center justify-between">
                    <span class="property-label">{m.template_inspector_freeform_rows_title()}</span>
                    <Button variant="outline" size="xs" onclick={addStaticRow} class="h-6 px-2 text-[10px] gap-1 cursor-pointer">
                      <Plus class="size-3" /> {m.template_inspector_freeform_add_row()}
                    </Button>
                  </div>
                  {#if Array.isArray(nodeProps.staticRows) && nodeProps.staticRows.length > 0}
                    <div class="space-y-2">
                      {#each nodeProps.staticRows as sRow, rIdx (rIdx)}
                        <div class="rounded border border-border/70 p-2 space-y-1.5 bg-muted/20">
                          <div class="flex items-center justify-between text-[10px] text-muted-foreground">
                            <span>{m.template_inspector_freeform_row_label({ index: rIdx + 1 })}</span>
                            <button type="button" onclick={() => removeStaticRow(rIdx)} class="text-destructive hover:underline cursor-pointer">{m.template_inspector_dynamic_override_remove()}</button>
                          </div>
                          {#if Array.isArray(sRow.cells)}
                            {#each sRow.cells as sCell, cIdx (cIdx)}
                              {@const cellObj = typeof sCell === "string" ? { value: sCell, colSpan: 1, rowSpan: 1 } : sCell}
                              <div class="grid grid-cols-[1fr_42px_42px_28px] gap-1 items-center">
                                <Input
                                  value={cellObj.value || ""}
                                  placeholder={m.template_inspector_freeform_cell_placeholder()}
                                  onchange={(e) => updateStaticCell(rIdx, cIdx, { value: (e.target as HTMLInputElement).value })}
                                  class="h-7 text-[11px] font-mono"
                                />
                                <Input
                                  type="number"
                                  min="1"
                                  value={cellObj.colSpan ?? 1}
                                  title={m.template_inspector_freeform_colspan_title()}
                                  onchange={(e) => updateStaticCell(rIdx, cIdx, { colSpan: Math.max(1, parseInt((e.target as HTMLInputElement).value) || 1) })}
                                  class="h-7 text-[11px] text-center"
                                />
                                <Input
                                  type="number"
                                  min="1"
                                  value={cellObj.rowSpan ?? 1}
                                  title={m.template_inspector_freeform_rowspan_title()}
                                  onchange={(e) => updateStaticCell(rIdx, cIdx, { rowSpan: Math.max(1, parseInt((e.target as HTMLInputElement).value) || 1) })}
                                  class="h-7 text-[11px] text-center"
                                />
                                <input
                                  type="color"
                                  value={cellObj.color || "#000000"}
                                  title={m.template_inspector_freeform_cell_color_title()}
                                  oninput={(e) => updateStaticCell(rIdx, cIdx, { color: e.currentTarget.value })}
                                  class="h-7 w-7 rounded border border-border cursor-pointer"
                                />
                              </div>
                            {/each}
                          {/if}
                        </div>
                      {/each}
                    </div>
                  {/if}
                </div>
              </div>

            {:else if tableTab === "columns"}

              <div class="space-y-2.5 pt-1">
                {#if Boolean(nodeProps.columnsSource)}
                  <div class="rounded-md border border-blue-500/30 bg-blue-500/10 p-2.5 flex items-center justify-between gap-2 text-[11px] leading-relaxed text-foreground">
                    <span>
                      <strong class="font-semibold">⚡ {m.template_inspector_dynamic_columns()}:</strong>
                      <span class="text-muted-foreground">
                        {hasDynamicSlot
                          ? m.template_inspector_dynamic_slot_move_help()
                            : m.template_inspector_dynamic_slot_add_help()}
                      </span>
                    </span>
                    {#if !hasDynamicSlot}
                      <Button
                        variant="outline"
                        size="xs"
                        onclick={addDynamicSlot}
                        class="h-6 px-2 text-[10px] shrink-0 cursor-pointer"
                      >
                        {m.template_inspector_add_dynamic_slot()}
                      </Button>
                    {/if}
                  </div>
                  <Button
                    variant="secondary"
                    size="xs"
                    onclick={convertDynamicColumnsToEditable}
                    class="w-full h-7 text-[11px] cursor-pointer"
                  >
                    {m.template_inspector_convert_dynamic_to_editable()}
                  </Button>
                {/if}

                <div class="flex items-center justify-between gap-2">
                  <span class="text-xs font-medium text-muted-foreground">
                    {m.template_inspector_column_display()} ({columns.length})
                  </span>
                  <div class="flex items-center gap-1.5">
                    <Button
                      variant="ghost"
                      size="sm"
                      onclick={distributeColumnWidthsEqual}
                      title={m.template_inspector_distribute_column_widths_equally()}
                      class="h-7 px-2 text-[11px] cursor-pointer"
                    >
                      {m.template_inspector_distribute_equally()}
                    </Button>
                    <Button
                      variant="outline"
                      size="sm"
                      onclick={addColumn}
                      class="h-7 text-xs gap-1 cursor-pointer"
                    >
                      <Plus class="size-3.5" />
                      {m.template_inspector_add_column()}
                    </Button>
                  </div>
                </div>

                <!-- Visual Width Distribution Summary -->
                <div class="flex items-center justify-between rounded bg-muted/50 px-2 py-1 text-[10px] text-muted-foreground">
                  <span>{m.template_inspector_selected_width()} <strong class="font-mono text-foreground">{columnWidthSummary.fixedPct}%</strong></span>
                  <span>{m.template_inspector_automatic_columns()} <strong class="font-mono text-foreground">{columnWidthSummary.autoCount}</strong></span>
                </div>

                <div class="inspector-col-list">
                  {#each columns as col, idx (col.id || idx)}
                    {@const isColOpen = expandedColumnIdx === idx}
                    <div class="inspector-col-row" class:is-hidden-col={col.isVisible === false}>
                      <div class="inspector-col-header">
                        <Checkbox
                          checked={col.isVisible !== false}
                          onCheckedChange={(checked) => updateColumn(idx, "isVisible", checked === true)}
                          aria-label={col.headerAr || col.header || `Column ${idx + 1}`}
                        />
                        <button
                          type="button"
                          class="inspector-col-toggle"
                          aria-expanded={isColOpen}
                          onclick={() => { expandedColumnIdx = isColOpen ? null : idx; }}
                        >
                          <span class="inspector-col-index">{col.kind === "dynamic-slot" ? "⚡" : `#${idx + 1}`}</span>
                          <span class="inspector-col-title">
                            {col.kind === "dynamic-slot" ? m.template_inspector_dynamic_columns_region_count({ count: col.previewCount ?? 3 }) : (col.headerAr || col.header || col.field)}
                          </span>
                          <span class="inspector-col-meta">{col.width || "auto"}</span>
                        </button>
                        <div class="flex items-center gap-0.5 shrink-0">
                          <Button
                            variant="ghost"
                            size="icon"
                            disabled={idx === 0}
                            onclick={() => moveColumn(idx, -1)}
                            aria-label={m.template_inspector_move_up()}
                            class="size-6 text-muted-foreground hover:text-foreground cursor-pointer disabled:opacity-30"
                          >
                            <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M2.5 7.5L6 4l3.5 3.5"/></svg>
                          </Button>
                          <Button
                            variant="ghost"
                            size="icon"
                            disabled={idx === columns.length - 1}
                            onclick={() => moveColumn(idx, 1)}
                            aria-label={m.template_inspector_move_down()}
                            class="size-6 text-muted-foreground hover:text-foreground cursor-pointer disabled:opacity-30"
                          >
                            <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M2.5 4.5L6 8l3.5-3.5"/></svg>
                          </Button>
                          <Button
                            variant="ghost"
                            size="icon"
                            onclick={() => removeColumn(idx)}
                            aria-label={m.template_inspector_delete_element()}
                            class="size-6 text-muted-foreground hover:text-destructive hover:bg-destructive/10 cursor-pointer"
                          >
                            <Trash class="size-3.5" />
                          </Button>
                        </div>
                      </div>

                      {#if isColOpen}
                        <div class="inspector-col-body">
                          <div class="inspector-grid-2">
                            {#if col.kind === "dynamic-slot"}
                              <div class="inspector-field">
                                <span class="property-label">{m.template_inspector_preview_columns()}</span>
                                <Input
                                  type="number"
                                  min="1"
                                  max="12"
                                  value={col.previewCount ?? 3}
                                  onchange={(e) => {
                                    const n = Math.max(1, Math.min(12, parseInt((e.target as HTMLInputElement).value, 10) || 3));
                                    updateColumn(idx, "previewCount", n);
                                  }}
                                  class="h-8 text-xs font-mono"
                                />
                              </div>
                            {:else}
                              <div class="inspector-field">
                                <span class="property-label">{m.template_inspector_arabic_heading()}</span>
                                <Input
                                  type="text"
                                  value={col.headerAr || ""}
                                  placeholder={m.template_inspector_subject()}
                                  onchange={(e) => updateColumn(idx, "headerAr", (e.target as HTMLInputElement).value)}
                                  class="h-8 text-xs"
                                />
                              </div>
                              <div class="inspector-field">
                                <span class="property-label">{m.template_inspector_english_heading()}</span>
                                <Input
                                  type="text"
                                  value={col.header || ""}
                                  placeholder="Subject"
                                  onchange={(e) => updateColumn(idx, "header", (e.target as HTMLInputElement).value)}
                                  class="h-8 text-xs"
                                />
                              </div>
                              <div class="inspector-field">
                                <span class="property-label">{m.template_inspector_parent_group_ar()}</span>
                                <Input
                                  type="text"
                                  value={col.parentGroupAr || ""}
                                  onchange={(e) => updateColumn(idx, "parentGroupAr", (e.target as HTMLInputElement).value || undefined)}
                                  class="h-8 text-xs"
                                />
                              </div>
                              <div class="inspector-field">
                                <span class="property-label">{m.template_inspector_parent_group_en()}</span>
                                <Input
                                  type="text"
                                  value={col.parentGroup || ""}
                                  onchange={(e) => updateColumn(idx, "parentGroup", (e.target as HTMLInputElement).value || undefined)}
                                  class="h-8 text-xs"
                                />
                              </div>
                              <div class="inspector-field">
                                <span class="property-label">{m.template_inspector_field()}</span>
                                <Input
                                  type="text"
                                  value={col.field || col.key || ""}
                                  placeholder="e.g. max_score"
                                  onchange={(e) => updateColumn(idx, "field", (e.target as HTMLInputElement).value)}
                                  class="h-8 text-xs font-mono"
                                />
                              </div>
                            {/if}
                            <div class="inspector-field">
                              <span class="property-label">{col.kind === "dynamic-slot" ? m.template_inspector_width_budget() : m.template_inspector_width()}</span>
                              <Input
                                type="text"
                                value={col.width || "auto"}
                                placeholder="35% or auto"
                                onchange={(e) => updateColumn(idx, "width", (e.target as HTMLInputElement).value)}
                                class="h-8 text-xs font-mono"
                              />
                            </div>
                            <div class="inspector-field">
                              <span class="property-label">{m.template_inspector_header_alignment()}</span>
                              <div class="flex rounded-md border border-border overflow-hidden h-8">
                                {#each [
                                  { val: "right", label: m.template_inspector_right() },
                                  { val: "center", label: m.template_inspector_center() },
                                  { val: "left", label: m.template_inspector_left() },
                                ] as opt}
                                  {@const active = (col.headerAlignment || "center") === opt.val}
                                  <button
                                    type="button"
                                    class="flex-1 text-[11px] cursor-pointer transition-colors {active ? 'bg-primary text-primary-foreground font-medium' : 'bg-background hover:bg-muted text-muted-foreground'}"
                                    onclick={() => updateColumn(idx, "headerAlignment", opt.val)}
                                  >{opt.label}</button>
                                {/each}
                              </div>
                            </div>
                            <div class="inspector-field">
                              <span class="property-label">{m.template_inspector_alignment()}</span>
                              <div class="flex rounded-md border border-border overflow-hidden h-8">
                                {#each [
                                  { val: "right", label: m.template_inspector_right() },
                                  { val: "center", label: m.template_inspector_center() },
                                  { val: "left", label: m.template_inspector_left() },
                                ] as opt}
                                  {@const active = (col.alignment || "center") === opt.val}
                                  <button
                                    type="button"
                                    class="flex-1 text-[11px] cursor-pointer transition-colors {active ? 'bg-primary text-primary-foreground font-medium' : 'bg-background hover:bg-muted text-muted-foreground'}"
                                    onclick={() => updateColumn(idx, "alignment", opt.val)}
                                  >{opt.label}</button>
                                {/each}
                              </div>
                            </div>
                            <div class="inspector-field">
                              <span class="property-label">{m.template_inspector_total()}</span>
                              <PropertySelect
                                value={col.totalType || "none"}
                                options={[
                                  { value: "none", label: m.template_inspector_none() },
                                  { value: "sum", label: m.template_inspector_sum() },
                                  { value: "avg", label: m.template_inspector_average() },
                                  { value: "min", label: m.template_inspector_min() },
                                  { value: "max", label: m.template_inspector_max() },
                                  { value: "count", label: m.template_inspector_count() },
                                  { value: "label", label: m.template_inspector_label() },
                                ]}
                                onchange={(value) => updateColumn(idx, "totalType", value)}
                              />
                            </div>
                            <div class="inspector-field">
                              <span class="property-label">{m.template_inspector_content_font_weight()}</span>
                              <PropertySelect
                                value={col.fontWeight || ""}
                                options={[
                                  { value: "", label: m.template_inspector_inherit() },
                                  { value: "normal", label: m.template_inspector_normal() },
                                  { value: "bold", label: m.template_inspector_bold() },
                                ]}
                                onchange={(value) => updateColumn(idx, "fontWeight", value || undefined)}
                              />
                            </div>
                            <div class="inspector-field">
                              <span class="property-label">{m.template_inspector_column_format()}</span>
                              <Input
                                type="text"
                                value={col.format || ""}
                                placeholder="number:2"
                                onchange={(e) => updateColumn(idx, "format", (e.target as HTMLInputElement).value || undefined)}
                                class="h-8 text-xs font-mono"
                              />
                            </div>
                            <div class="inspector-field">
                              <span class="property-label">{m.template_inspector_default_value()}</span>
                              <Input
                                type="text"
                                value={col.defaultValue || ""}
                                placeholder="-"
                                onchange={(e) => updateColumn(idx, "defaultValue", (e.target as HTMLInputElement).value || undefined)}
                                class="h-8 text-xs"
                              />
                            </div>
                            <div class="inspector-field">
                              <span class="property-label">{m.template_inspector_content_text_color()}</span>
                              <ColorPicker
                                value={col.textColor || ""}
                                allowNone
                                onchange={(c) => updateColumn(idx, "textColor", c || undefined)}
                              />
                            </div>
                          </div>
                        </div>
                      {/if}
                    </div>
                  {/each}
                </div>

                {#if Boolean(nodeProps.columnsSource)}
                  {@const overrides = (nodeProps.columnOverrides || {}) as Record<string, TableColumnOverride>}
                  <div class="space-y-2 pt-3 border-t border-border/60">
                    <div class="flex items-center justify-between">
                      <span class="property-label">{m.template_inspector_dynamic_overrides_title()}</span>
                    </div>
                    {#if dynamicSchemaColumnCandidates.length > 0}
                      <div class="flex flex-wrap gap-1">
                        {#each dynamicSchemaColumnCandidates as cand (cand.field)}
                          {#if !overrides[cand.field]}
                            <button
                              type="button"
                              onclick={() => upsertColumnOverride(cand.field, { headerAr: cand.headerAr, header: cand.header })}
                              class="px-1.5 py-0.5 text-[10px] font-mono rounded border border-border bg-muted/40 hover:bg-accent cursor-pointer"
                            >+ {cand.field}</button>
                          {/if}
                        {/each}
                      </div>
                    {/if}
                    <div class="flex gap-1">
                      <Input
                        bind:value={newOverrideKey}
                        placeholder={m.template_inspector_dynamic_override_key_placeholder()}
                        class="h-7 text-[11px] font-mono"
                      />
                      <Button
                        variant="outline"
                        size="xs"
                        onclick={() => { upsertColumnOverride(newOverrideKey, { headerAr: "" }); newOverrideKey = ""; }}
                        class="h-7 px-2 text-[11px] shrink-0 cursor-pointer"
                      >{m.template_inspector_dynamic_override_add()}</Button>
                    </div>
                    {#each Object.entries(overrides) as [oKey, oVal] (oKey)}
                      <div class="rounded border border-border/70 p-2 space-y-1.5 bg-muted/20">
                        <div class="flex items-center justify-between">
                          <span class="text-[11px] font-mono font-semibold">{oKey}</span>
                          <div class="flex items-center gap-2">
                            <label class="flex items-center gap-1 text-[10px] cursor-pointer">
                              <Checkbox
                                checked={oVal.isVisible !== false}
                                onCheckedChange={(c) => upsertColumnOverride(oKey, { isVisible: c === true })}
                              />
                              <span>{m.template_inspector_dynamic_override_show()}</span>
                            </label>
                            <button type="button" onclick={() => removeColumnOverride(oKey)} class="text-[10px] text-destructive hover:underline cursor-pointer">{m.template_inspector_dynamic_override_remove()}</button>
                          </div>
                        </div>
                        <div class="grid grid-cols-2 gap-1.5">
                          <Input
                            value={oVal.headerAr || ""}
                            placeholder={m.template_inspector_dynamic_override_ar_placeholder()}
                            onchange={(e) => upsertColumnOverride(oKey, { headerAr: (e.target as HTMLInputElement).value || undefined })}
                            class="h-7 text-[11px]"
                          />
                          <Input
                            value={oVal.header || ""}
                            placeholder={m.template_inspector_dynamic_override_en_placeholder()}
                            onchange={(e) => upsertColumnOverride(oKey, { header: (e.target as HTMLInputElement).value || undefined })}
                            class="h-7 text-[11px]"
                          />
                        </div>
                      </div>
                    {/each}
                  </div>
                {/if}
              </div>

            {:else}

              <div class="space-y-4 pt-1">
                <!-- Quick Style Presets -->
                <div class="space-y-1.5">
                  <span class="property-label">{m.template_inspector_table_presets()}</span>
                  <div class="grid grid-cols-4 gap-1.5">
                    <Button variant="outline" size="xs" onclick={() => applyTableStylePreset("official")} class="h-7 text-[11px] cursor-pointer">{m.template_inspector_preset_official()}</Button>
                    <Button variant="outline" size="xs" onclick={() => applyTableStylePreset("modern")} class="h-7 text-[11px] cursor-pointer">{m.template_inspector_preset_modern()}</Button>
                    <Button variant="outline" size="xs" onclick={() => applyTableStylePreset("minimal")} class="h-7 text-[11px] cursor-pointer">{m.template_inspector_preset_minimal()}</Button>
                    <Button variant="outline" size="xs" onclick={() => applyTableStylePreset("striped")} class="h-7 text-[11px] cursor-pointer">{m.template_inspector_preset_striped()}</Button>
                  </div>
                </div>

                <Separator />

                <!-- Colors Group -->
                <div class="inspector-grid-2">
                  <div class="inspector-field">
                    <span class="property-label">{m.template_inspector_header_background()}</span>
                    <ColorPicker
                      value={nodeProps.style?.headerBgColor || "#1e3a8a"}
                      allowNone
                      onchange={(c) => updateTableStyle("headerBgColor", c)}
                    />
                  </div>
                  <div class="inspector-field">
                    <span class="property-label">{m.template_inspector_text_color()}</span>
                    <ColorPicker
                      value={nodeProps.style?.headerTextColor || "#ffffff"}
                      onchange={(c) => updateTableStyle("headerTextColor", c)}
                    />
                  </div>
                  <div class="inspector-field">
                    <span class="property-label">{m.template_inspector_content_text_color()}</span>
                    <ColorPicker
                      value={nodeProps.style?.textColor || "#000000"}
                      allowNone
                      onchange={(c) => updateTableStyle("textColor", c)}
                    />
                  </div>
                  <div class="inspector-field">
                    <span class="property-label">{m.template_inspector_border_color()}</span>
                    <ColorPicker
                      value={nodeProps.style?.borderColor || "#475569"}
                      allowNone
                      onchange={(c) => updateTableStyle("borderColor", c)}
                    />
                  </div>
                  <div class="inspector-field">
                    <span class="property-label">{m.template_inspector_row_background()}</span>
                    <ColorPicker
                      value={nodeProps.style?.rowBgColor || "#ffffff"}
                      allowNone
                      onchange={(c) => updateTableStyle("rowBgColor", c)}
                    />
                  </div>
                  <div class="inspector-field">
                    <span class="property-label">{m.template_inspector_alt_row_background()}</span>
                    <ColorPicker
                      value={nodeProps.style?.altRowBgColor || "#f8fafc"}
                      allowNone
                      onchange={(c) => updateTableStyle("altRowBgColor", c)}
                    />
                  </div>
                </div>

                <Separator />

                <!-- Typography & Dimensions Group -->
                <div class="inspector-grid-2">
                  <div class="inspector-field">
                    <span class="property-label">{m.template_inspector_heading_font_size()}</span>
                    <Input
                      type="number"
                      min="4"
                      step="0.5"
                      value={nodeProps.style?.headerFontSize ?? 9}
                      onchange={(e) => {
                        const v = parseFloat((e.target as HTMLInputElement).value);
                        updateTableStyle("headerFontSize", Number.isFinite(v) && v > 0 ? v : 9);
                      }}
                      class="h-8 text-xs"
                    />
                  </div>
                  <div class="inspector-field">
                    <span class="property-label">{m.template_inspector_content_font_size()}</span>
                    <Input
                      type="number"
                      min="4"
                      step="0.5"
                      value={nodeProps.style?.fontSize ?? 8.5}
                      onchange={(e) => {
                        const v = parseFloat((e.target as HTMLInputElement).value);
                        updateTableStyle("fontSize", Number.isFinite(v) && v > 0 ? v : 8.5);
                      }}
                      class="h-8 text-xs"
                    />
                  </div>
                  <div class="inspector-field">
                    <span class="property-label">{m.template_inspector_heading_font_weight()}</span>
                    <PropertySelect
                      value={nodeProps.style?.headerFontWeight || "bold"}
                      options={[
                        { value: "bold", label: m.template_inspector_bold() },
                        { value: "normal", label: m.template_inspector_normal() },
                      ]}
                      onchange={(value) => updateTableStyle("headerFontWeight", value)}
                    />
                  </div>
                  <div class="inspector-field">
                    <span class="property-label">{m.template_inspector_content_font_weight()}</span>
                    <PropertySelect
                      value={nodeProps.style?.fontWeight || "normal"}
                      options={[
                        { value: "normal", label: m.template_inspector_normal() },
                        { value: "bold", label: m.template_inspector_bold() },
                      ]}
                      onchange={(value) => updateTableStyle("fontWeight", value)}
                    />
                  </div>
                  <div class="inspector-field">
                    <span class="property-label">{m.template_inspector_font_family_label()}</span>
                    <PropertySelect
                      value={resolveSupportedFontFamily(nodeProps.style?.fontFamily)}
                      options={SUPPORTED_FONT_FAMILIES.map((f) => ({ value: f.value, label: f.label }))}
                      onchange={(value) => updateTableStyle("fontFamily", value)}
                    />
                  </div>
                  <div class="inspector-field">
                    <span class="property-label">{m.template_inspector_header_height()}</span>
                    <Input
                      type="number"
                      min="12"
                      step="1"
                      value={nodeProps.style?.headerHeight ?? 24}
                      onchange={(e) => {
                        const v = parseFloat((e.target as HTMLInputElement).value);
                        updateTableStyle("headerHeight", Number.isFinite(v) && v >= 10 ? v : undefined);
                      }}
                      class="h-8 text-xs"
                    />
                  </div>
                  <div class="inspector-field">
                    <span class="property-label">{m.template_inspector_row_height()}</span>
                    <Input
                      type="number"
                      min="6"
                      step="1"
                      value={nodeProps.style?.rowHeight ?? 20}
                      onchange={(e) => {
                        const v = parseFloat((e.target as HTMLInputElement).value);
                        updateTableStyle("rowHeight", Number.isFinite(v) && v > 0 ? v : 20);
                      }}
                      class="h-8 text-xs"
                    />
                  </div>
                  <div class="inspector-field">
                    <span class="property-label">{m.template_inspector_inner_padding()}</span>
                    <Input
                      type="number"
                      min="0"
                      step="0.5"
                      value={nodeProps.style?.padding ?? 3.5}
                      onchange={(e) => {
                        const v = parseFloat((e.target as HTMLInputElement).value);
                        updateTableStyle("padding", Number.isFinite(v) && v >= 0 ? v : 3.5);
                      }}
                      class="h-8 text-xs"
                    />
                  </div>
                  <div class="inspector-field">
                    <span class="property-label">{m.template_inspector_border_width()}</span>
                    <Input
                      type="number"
                      min="0"
                      step="0.25"
                      value={nodeProps.style?.borderWidth ?? 0.75}
                      onchange={(e) => {
                        const v = parseFloat((e.target as HTMLInputElement).value);
                        updateTableStyle("borderWidth", Number.isFinite(v) && v >= 0 ? v : 0.75);
                      }}
                      class="h-8 text-xs"
                    />
                  </div>
                </div>
              </div>
            {/if}
          </div>

        <!-- ══════════════ TEXT NODE INSPECTOR ══════════════ -->
        {:else if node.type === "Text"}
          <div class="space-y-3">
            <Label class="text-xs font-semibold text-foreground">{m.template_inspector_content()}</Label>
            <Textarea
              value={nodeProps.content || ""}
              oninput={(e) => updateTextContentWithRuns((e.target as HTMLTextAreaElement).value)}
              onselect={(e) => handleInspectorTextSelect(e.currentTarget)}
              onkeyup={(e) => handleInspectorTextSelect(e.currentTarget)}
              onmouseup={(e) => handleInspectorTextSelect(e.currentTarget)}
              rows={4}
              class="text-xs font-mono"
              placeholder={m.template_inspector_text_expression_placeholder({ "{student_name": "{{student_name" })}
            />

            {#if inspectorTextSel.end > inspectorTextSel.start}
              <div class="rounded-md border border-primary/30 bg-primary/5 p-2 space-y-1.5">
                <div class="flex items-center justify-between text-[11px]">
                  <span class="font-medium text-primary">{m.template_inspector_rich_text_selection({ count: inspectorTextSel.end - inspectorTextSel.start })}</span>
                </div>
                <div class="flex items-center gap-1.5 flex-wrap">
                  <input
                    type="color"
                    value={nodeProps.color || "#000000"}
                    oninput={(e) => applyInspectorSpanStyle({ color: e.currentTarget.value })}
                    class="h-7 w-8 rounded border border-border cursor-pointer"
                    title={m.template_inspector_rich_text_color_title()}
                  />
                  <Button variant="outline" size="xs" onclick={() => applyInspectorSpanStyle({ fontWeight: "bold" })} class="h-7 px-2 text-xs font-bold cursor-pointer">B</Button>
                  <Button variant="outline" size="xs" onclick={() => applyInspectorSpanStyle({ fontWeight: "normal" })} class="h-7 px-2 text-xs cursor-pointer">{m.template_inspector_normal()}</Button>
                  <Button variant="outline" size="xs" onclick={() => applyInspectorSpanStyle({ fontStyle: "italic" })} class="h-7 px-2 text-xs italic cursor-pointer">I</Button>
                  <Button variant="outline" size="xs" onclick={() => applyInspectorSpanStyle({ textDecoration: "underline" })} class="h-7 px-2 text-xs underline cursor-pointer">U</Button>
                </div>
              </div>
            {:else if Array.isArray(nodeProps.runs) && nodeProps.runs.length > 0}
              <div class="flex items-center justify-between rounded border border-border/60 px-2 py-1 text-[10px] text-muted-foreground">
                <span>{m.template_inspector_rich_text_runs_count({ count: nodeProps.runs.length })}</span>
                <button type="button" onclick={() => updateProp("runs", undefined)} class="text-destructive hover:underline cursor-pointer">{m.template_inspector_rich_text_clear_runs()}</button>
              </div>
            {/if}

            <div class="grid grid-cols-2 gap-2 text-xs">
              <div>
                <span class="text-[10px] text-muted-foreground">{m.template_inspector_font_size_label()}</span>
                <Input
                  type="number"
                  step="0.5"
                  value={nodeProps.fontSize ?? 10}
                  onchange={(e) => updateProp("fontSize", parseFloat((e.target as HTMLInputElement).value) || 10)}
                  class="h-7 text-xs"
                />
              </div>
              <div>
                <span class="text-[10px] text-muted-foreground">{m.template_inspector_font_family_label()}</span>
                <PropertySelect
                  value={resolveSupportedFontFamily(nodeProps.fontFamily)}
                  class="h-7"
                  options={SUPPORTED_FONT_FAMILIES.map((f) => ({ value: f.value, label: f.label }))}
                  onchange={(value) => updateProp("fontFamily", value)}
                />
              </div>
            </div>

            <div class="space-y-1">
              <span class="text-[10px] text-muted-foreground">{m.template_inspector_text_color_label()}</span>
              <ColorPicker
                value={nodeProps.color || "#000000"}
                onchange={(c) => updateProp("color", c)}
              />
            </div>
            <div class="grid grid-cols-2 gap-2">
              <div class="space-y-1">
                <Label class="property-label">{m.template_inspector_font_weight()}</Label>
                <PropertySelect
                  value={nodeProps.fontWeight || "normal"}
                  options={[
                    { value: "light", label: m.template_inspector_light() },
                    { value: "normal", label: m.template_inspector_normal() },
                    { value: "bold", label: m.template_inspector_bold() },
                  ]}
                  onchange={(value) => updateProp("fontWeight", value)}
                />
              </div>
              <div class="space-y-1">
                <Label class="property-label">{m.template_inspector_text_alignment()}</Label>
                <PropertySelect
                  value={nodeProps.textAlign || "start"}
                  options={[
                    { value: "start", label: m.template_inspector_beginning() },
                    { value: "center", label: m.template_inspector_center() },
                    { value: "end", label: m.template_inspector_end() },
                    { value: "justify", label: m.template_inspector_justify() },
                  ]}
                  onchange={(value) => updateProp("textAlign", value)}
                />
              </div>
              <div class="space-y-1">
                <Label class="property-label">{m.template_inspector_text_direction()}</Label>
                <PropertySelect
                  value={nodeProps.direction || "auto"}
                  options={[
                    { value: "auto", label: m.template_inspector_automatic() },
                    { value: "rtl", label: m.template_inspector_right_to_left() },
                    { value: "ltr", label: m.template_inspector_left_to_right() },
                  ]}
                  onchange={(value) => updateProp("direction", value)}
                />
              </div>
              <div class="space-y-1">
                <Label class="property-label">{m.template_inspector_font_style()}</Label>
                <PropertySelect
                  value={nodeProps.fontStyle || "normal"}
                  options={[
                    { value: "normal", label: m.template_inspector_normal() },
                    { value: "italic", label: m.template_inspector_italic() },
                  ]}
                  onchange={(value) => updateProp("fontStyle", value)}
                />
              </div>
              <div class="space-y-1">
                <Label class="property-label">{m.template_inspector_text_decoration()}</Label>
                <PropertySelect
                  value={nodeProps.textDecoration || "none"}
                  options={[
                    { value: "none", label: m.template_inspector_none() },
                    { value: "underline", label: m.template_inspector_underline() },
                    { value: "line-through", label: m.template_inspector_line_through() },
                  ]}
                  onchange={(value) => updateProp("textDecoration", value)}
                />
              </div>
              <div class="space-y-1">
                <Label class="property-label">{m.template_inspector_letter_case()}</Label>
                <PropertySelect
                  value={nodeProps.textTransform || "none"}
                  options={[
                    { value: "none", label: m.template_inspector_unchanged_case() },
                    { value: "uppercase", label: m.template_inspector_uppercase() },
                    { value: "lowercase", label: m.template_inspector_lowercase() },
                  ]}
                  onchange={(value) => updateProp("textTransform", value)}
                />
              </div>
              <div class="space-y-1">
                <Label class="property-label">{m.template_inspector_line_height()}</Label>
                <Input type="number" min="0.5" step="0.1" value={nodeProps.lineHeight ?? 1.2} onchange={(e) => updateProp("lineHeight", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" />
              </div>
              <div class="space-y-1">
                <Label class="property-label">{m.template_inspector_letter_spacing()}</Label>
                <Input type="number" step="0.1" value={nodeProps.letterSpacing ?? 0} onchange={(e) => updateProp("letterSpacing", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" />
              </div>
              <div class="space-y-1">
                <Label class="property-label">{m.template_inspector_max_lines()}</Label>
                <Input type="number" min="1" step="1" value={nodeProps.maxLines ?? ""} onchange={(e) => updateProp("maxLines", Number((e.target as HTMLInputElement).value) || undefined)} class="h-8 text-xs" />
              </div>
              <div class="space-y-1">
                <Label class="property-label">{m.template_inspector_content_overflow()}</Label>
                <PropertySelect
                  value={nodeProps.overflow || "visible"}
                  options={[
                    { value: "visible", label: m.template_inspector_visible() },
                    { value: "hidden", label: m.template_inspector_hide() },
                    { value: "ellipsis", label: m.template_inspector_ellipsis() },
                  ]}
                  onchange={(value) => updateProp("overflow", value)}
                />
              </div>
            </div>
            <div class="space-y-1">
              <Label class="property-label">{m.template_inspector_background_color()}</Label>
              <ColorPicker value={nodeProps.backgroundColor || "transparent"} allowNone onchange={(c) => updateProp("backgroundColor", c)} />
            </div>
          </div>

        {:else if node.type === "Image"}
          <div class="space-y-3">
            <div class="flex items-center justify-between gap-3">
              <div class="min-w-0">
                <Label class="property-label">{m.template_inspector_image()}</Label>
                <p class="text-[10px] text-muted-foreground">
                  {nodeProps.assetRef ? m.template_inspector_image_media_library() : m.template_inspector_custom_image()}
                </p>
              </div>
              <Button
                variant="outline"
                size="sm"
                class="shrink-0"
                onclick={triggerImageReplace}
                disabled={imageUploadMutation.isPending}
              >
                <ArrowUpTray size={14} />
                {imageUploadMutation.isPending ? m.template_inspector_replacing_image() : m.template_inspector_replace_image()}
              </Button>
              <input
                type="file"
                bind:this={imageFileInput}
                class="hidden"
                accept="image/*"
                onchange={handleImageFileSelect}
              />
            </div>
            <div class="space-y-1">
              <Label class="property-label">{m.template_inspector_image_source_expression()}</Label>
              <Input value={nodeProps.expression || ""} placeholder={"{{image_url}}"} onchange={(e) => updateProp("expression", (e.target as HTMLInputElement).value)} class="h-8 text-xs font-mono" />
            </div>
            <div class="grid grid-cols-2 gap-2">
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_image_fit()}</Label>
                <PropertySelect
                  value={nodeProps.fit || "contain"}
                  options={[
                    { value: "contain", label: m.template_inspector_fit_contain() },
                    { value: "cover", label: m.template_inspector_fit_cover() },
                    { value: "fill", label: m.template_inspector_fit_fill() },
                    { value: "none", label: m.template_inspector_fit_original() },
                  ]}
                  onchange={(value) => updateProp("fit", value)}
                />
              </div>
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_image_layer()}</Label>
                <PropertySelect
                  value={nodeProps.layer || "foreground"}
                  options={[
                    { value: "foreground", label: m.template_inspector_foreground() },
                    { value: "background", label: m.template_inspector_background() },
                  ]}
                  onchange={(value) => updateProp("layer", value)}
                />
              </div>
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_corner_radius()}</Label><Input type="number" min="0" step="0.5" value={nodeProps.borderRadius ?? 0} onchange={(e) => updateProp("borderRadius", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_border_width()}</Label><Input type="number" min="0" step="0.25" value={nodeProps.borderWidth ?? 0} onchange={(e) => updateProp("borderWidth", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
            </div>
            <div class="space-y-1"><Label class="property-label">{m.template_inspector_border_color()}</Label><ColorPicker value={nodeProps.borderColor || (nodeProps.borderWidth > 0 ? "#000000" : "transparent")} allowNone onchange={(c) => updateProp("borderColor", c)} /></div>
          </div>

        <!-- ══════════════ SHAPE NODE INSPECTOR ══════════════ -->
        {:else if node.type === "Shape"}
          <div class="space-y-3">
            <Label class="text-xs font-semibold text-foreground">{m.template_inspector_fill_and_border()}</Label>
            <div class="space-y-1">
              <Label class="property-label">{m.template_inspector_shape_type()}</Label>
              <PropertySelect
                value={nodeProps.shapeType || nodeProps.shape || "rectangle"}
                options={[
                  { value: "rectangle", label: m.template_inspector_shape_rectangle() },
                  { value: "rounded-rect", label: m.template_inspector_shape_rounded_rectangle() },
                  { value: "circle", label: m.template_inspector_shape_circle() },
                  { value: "ellipse", label: m.template_inspector_shape_ellipse() },
                  { value: "line", label: m.template_inspector_shape_line() },
                ]}
                onchange={(value) => updateProp("shapeType", value)}
              />
            </div>
            <div class="space-y-1">
              <span class="text-[10px] text-muted-foreground">{m.template_inspector_fill_color()}</span>
              <ColorPicker
                value={nodeProps.fill || nodeProps.fillColor || "#ffffff"}
                allowNone
                onchange={(c) => updateShapePaint("fill", c)}
              />
            </div>

            <div class="space-y-1">
              <span class="text-[10px] text-muted-foreground">{m.template_inspector_stroke_color()}</span>
              <ColorPicker
                value={nodeProps.stroke || nodeProps.strokeColor || "#000000"}
                allowNone
                onchange={(c) => updateShapePaint("stroke", c)}
              />
            </div>

            <div class="grid grid-cols-2 gap-2 text-xs">
              <div>
                <span class="text-[10px] text-muted-foreground">{m.template_inspector_border_width_label()}</span>
                <Input
                  type="number"
                  step="0.25"
                  value={nodeProps.strokeWidth ?? 1}
                  onchange={(e) => updateProp("strokeWidth", parseFloat((e.target as HTMLInputElement).value) || 0)}
                  class="h-7 text-xs"
                />
              </div>
              <div>
                <span class="text-[10px] text-muted-foreground">{m.template_inspector_corner_radius_label()}</span>
                <Input
                  type="number"
                  step="0.5"
                  value={nodeProps.borderRadius ?? 0}
                  onchange={(e) => updateProp("borderRadius", parseFloat((e.target as HTMLInputElement).value) || 0)}
                  class="h-7 text-xs"
                />
              </div>
            </div>
          </div>

        <!-- ══════════════ QR CODE / BARCODE INSPECTOR ══════════════ -->
        {:else if node.type === "QRCode" || node.type === "Barcode"}
          <div class="space-y-3">
            <Label class="text-xs font-semibold text-foreground">{m.template_inspector_code_data()}</Label>
            <div class="space-y-1">
              <span class="text-[10px] text-muted-foreground">{m.template_inspector_data_or_link()}</span>
              <Input
                type="text"
                value={nodeProps.data || ""}
                placeholder={"https://... or {{student_id}}"}
                onchange={(e) => updateProp("data", (e.target as HTMLInputElement).value)}
                class="h-7 text-xs font-mono"
              />
            </div>
            {#if node.type === "QRCode"}
              <div class="grid grid-cols-2 gap-2">
                <div class="space-y-1"><Label class="property-label">{m.template_inspector_size()}</Label><Input type="number" min="5" value={nodeProps.size ?? pos.width ?? 30} onchange={(e) => updateProp("size", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
                <div class="space-y-1"><Label class="property-label">{m.template_inspector_error_correction()}</Label>
                  <PropertySelect
                    value={nodeProps.errorCorrection || "M"}
                    options={[
                      { value: "L", label: m.template_inspector_low() },
                      { value: "M", label: m.template_inspector_medium() },
                      { value: "Q", label: m.template_inspector_good() },
                      { value: "H", label: m.template_inspector_high() },
                    ]}
                    onchange={(value) => updateProp("errorCorrection", value)}
                  />
                </div>
                <div class="space-y-1"><Label class="property-label">{m.template_inspector_quiet_zone()}</Label><Input type="number" min="0" value={nodeProps.quietZone ?? 4} onchange={(e) => updateProp("quietZone", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
                <div class="space-y-1"><Label class="property-label">{m.template_inspector_logo_size_percent()}</Label><Input type="number" min="0" max="40" value={nodeProps.logoSize ?? 20} onchange={(e) => updateProp("logoSize", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
              </div>
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_logo_reference()}</Label><Input value={nodeProps.logoAssetRef || ""} placeholder={m.template_inspector_media_file_id_placeholder()} onchange={(e) => updateProp("logoAssetRef", (e.target as HTMLInputElement).value)} class="h-8 text-xs font-mono" /></div>
            {:else}
              <div class="grid grid-cols-2 gap-2">
                <div class="space-y-1"><Label class="property-label">{m.template_inspector_format()}</Label>
                  <PropertySelect
                    value={nodeProps.format || "code128"}
                    options={[
                      { value: "code128", label: "Code 128" },
                      { value: "code39", label: "Code 39" },
                      { value: "ean13", label: "EAN-13" },
                      { value: "ean8", label: "EAN-8" },
                      { value: "upc_a", label: "UPC-A" },
                      { value: "itf", label: "ITF" },
                      { value: "codabar", label: "Codabar" },
                    ]}
                    onchange={(value) => updateProp("format", value)}
                  />
                </div>
                <div class="space-y-1"><Label class="property-label">{m.template_inspector_symbol_height()}</Label><Input type="number" min="5" value={nodeProps.height ?? pos.height ?? 20} onchange={(e) => updateProp("height", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
                <div class="space-y-1"><Label class="property-label">{m.template_inspector_module_width()}</Label><Input type="number" min="0.1" step="0.1" value={nodeProps.moduleWidth ?? 0.3} onchange={(e) => updateProp("moduleWidth", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
                <div class="space-y-1"><Label class="property-label">{m.template_inspector_code_text_size()}</Label><Input type="number" min="1" value={nodeProps.textFontSize ?? 8} onchange={(e) => updateProp("textFontSize", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
              </div>
              <div class="flex items-center gap-2 text-xs">
                <Checkbox
                  checked={nodeProps.showText !== false}
                  onCheckedChange={(checked) => updateProp("showText", checked === true)}
                  aria-label={m.template_inspector_show_data_below_symbol()}
                />
                <span>{m.template_inspector_show_data_below_symbol()}</span>
              </div>
            {/if}
            <div class="grid grid-cols-2 gap-3">
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_symbol_color()}</Label><ColorPicker value={nodeProps.color || "#000000"} onchange={(c) => updateProp("color", c)} /></div>
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_background_color()}</Label><ColorPicker value={nodeProps.backgroundColor || "#ffffff"} onchange={(c) => updateProp("backgroundColor", c)} /></div>
            </div>
          </div>
        {:else if node.type === "Separator"}
          <div class="grid grid-cols-2 gap-2">
            <div class="space-y-1">
              <Label class="property-label">{m.template_inspector_direction()}</Label>
              <PropertySelect
                value={nodeProps.direction || "horizontal"}
                options={[
                  { value: "horizontal", label: m.template_orientation_horz() },
                  { value: "vertical", label: m.template_orientation_vert() },
                ]}
                onchange={(value) => updateProp("direction", value)}
              />
            </div>
            <div class="space-y-1">
              <Label class="property-label">{m.template_inspector_style()}</Label>
              <PropertySelect
                value={nodeProps.style || "solid"}
                options={[
                  { value: "solid", label: m.template_inspector_solid() },
                  { value: "dashed", label: m.template_inspector_dashed() },
                  { value: "dotted", label: m.template_inspector_dotted() },
                ]}
                onchange={(value) => updateProp("style", value)}
              />
            </div>
            <div class="space-y-1"><Label class="property-label">{m.template_inspector_thickness()}</Label><Input type="number" min="0.1" step="0.1" value={nodeProps.thickness ?? 1} onchange={(e) => updateProp("thickness", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
            <div class="space-y-1"><Label class="property-label">{m.template_inspector_length()}</Label><Input type="number" min="1" value={nodeProps.length ?? pos.width} onchange={(e) => updateProp("length", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
            <div class="col-span-2 space-y-1"><Label class="property-label">{m.template_inspector_color()}</Label><ColorPicker value={nodeProps.color || "#cbd5e1"} onchange={(c) => updateProp("color", c)} /></div>
          </div>
        {:else if node.type === "Spacer"}
          <div class="grid grid-cols-2 gap-2">
            <div class="space-y-1"><Label class="property-label">{m.template_inspector_width()}</Label><Input type="number" min="0" value={nodeProps.width ?? pos.width} onchange={(e) => updateProp("width", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
            <div class="space-y-1"><Label class="property-label">{m.template_inspector_height()}</Label><Input type="number" min="0" value={nodeProps.height ?? pos.height} onchange={(e) => updateProp("height", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
          </div>
        {:else if node.type === "Frame" || node.type === "Grid"}
          <div class="space-y-3">
            {#if node.type === "Frame"}
              <div class="grid grid-cols-2 gap-2">
                <div class="space-y-1">
                  <Label class="property-label">{m.template_inspector_layout_direction()}</Label>
                  <PropertySelect
                    value={nodeProps.layout || "vertical"}
                    options={[
                      { value: "vertical", label: m.template_orientation_vert() },
                      { value: "horizontal", label: m.template_orientation_horz() },
                    ]}
                    onchange={(value) => updateFrameLayoutProp("layout", value)}
                  />
                </div>
                <div class="space-y-1">
                  <Label class="property-label">{m.template_inspector_alignment()}</Label>
                  <PropertySelect
                    value={nodeProps.alignment || "start"}
                    options={[
                      { value: "start", label: m.template_inspector_start() },
                      { value: "center", label: m.template_inspector_center() },
                      { value: "end", label: m.template_inspector_end() },
                      { value: "space-between", label: m.template_inspector_distribute() },
                      { value: "space-around", label: m.template_inspector_equal_spacing() },
                    ]}
                    onchange={(value) => updateFrameLayoutProp("alignment", value)}
                  />
                </div>
                <div class="space-y-1">
                  <Label class="property-label">{m.template_inspector_align_items()}</Label>
                  <PropertySelect
                    value={nodeProps.crossAlignment || "stretch"}
                    options={[
                      { value: "start", label: m.template_inspector_start() },
                      { value: "center", label: m.template_inspector_center() },
                      { value: "end", label: m.template_inspector_end() },
                      { value: "stretch", label: m.template_inspector_stretch() },
                    ]}
                    onchange={(value) => updateFrameLayoutProp("crossAlignment", value)}
                  />
                </div>
                <div class="flex items-center gap-2 text-xs">
                  <Checkbox
                    checked={nodeProps.wrap === true}
                    onCheckedChange={(checked) => updateFrameLayoutProp("wrap", checked === true)}
                    aria-label={m.template_inspector_wrap_items()}
                  />
                  <span>{m.template_inspector_wrap_items()}</span>
                </div>
              </div>
            {:else}
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_columns_example()}</Label><Input value={(nodeProps.columns || []).join(", ")} onchange={(e) => updateProp("columns", (e.target as HTMLInputElement).value.split(",").map((part) => part.trim()).filter(Boolean))} class="h-8 text-xs font-mono" /></div>
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_optional_rows()}</Label><Input value={(nodeProps.rows || []).join(", ")} onchange={(e) => updateProp("rows", (e.target as HTMLInputElement).value.split(",").map((part) => part.trim()).filter(Boolean))} class="h-8 text-xs font-mono" /></div>
            {/if}
            <div class="grid grid-cols-2 gap-2">
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_item_spacing()}</Label><Input type="number" min="0" value={nodeProps.gap ?? 0} onchange={(e) => updateFrameLayoutProp("gap", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_border_width()}</Label><Input type="number" min="0" value={nodeProps.borderWidth ?? 0} onchange={(e) => updateProp("borderWidth", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
              {#if node.type === "Grid"}
                <div class="space-y-1"><Label class="property-label">{m.template_inspector_column_gap()}</Label><Input type="number" min="0" value={nodeProps.columnGap ?? nodeProps.gap ?? 0} onchange={(e) => updateFrameLayoutProp("columnGap", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
                <div class="space-y-1"><Label class="property-label">{m.template_inspector_row_gap()}</Label><Input type="number" min="0" value={nodeProps.rowGap ?? nodeProps.gap ?? 0} onchange={(e) => updateFrameLayoutProp("rowGap", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
              {/if}
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_inner_padding()}</Label><Input type="number" min="0" value={typeof nodeProps.padding === "number" ? nodeProps.padding : nodeProps.padding?.top ?? 0} onchange={(e) => { const value = Number((e.target as HTMLInputElement).value); updateFrameLayoutProp("padding", { top: value, right: value, bottom: value, left: value }); }} class="h-8 text-xs" /></div>
            </div>
            <div class="grid grid-cols-2 gap-3">
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_background_color()}</Label><ColorPicker value={nodeProps.backgroundColor || "transparent"} allowNone onchange={(c) => updateProp("backgroundColor", c)} /></div>
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_border_color()}</Label><ColorPicker value={nodeProps.borderColor || "transparent"} allowNone onchange={(c) => updateProp("borderColor", c)} /></div>
            </div>
          </div>
        {:else if node.type === "Repeater"}
          <div class="space-y-3">
            <div class="space-y-1"><Label class="property-label">{m.template_inspector_repeat_source()}</Label><Input value={nodeProps.dataSource || ""} onchange={(e) => updateProp("dataSource", (e.target as HTMLInputElement).value)} class="h-8 text-xs font-mono" /></div>
            <div class="grid grid-cols-2 gap-2">
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_item_name()}</Label><Input value={nodeProps.itemVariable || "item"} onchange={(e) => updateProp("itemVariable", (e.target as HTMLInputElement).value)} class="h-8 text-xs" /></div>
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_index_name()}</Label><Input value={nodeProps.indexVariable || "index"} onchange={(e) => updateProp("indexVariable", (e.target as HTMLInputElement).value)} class="h-8 text-xs" /></div>
              <div class="space-y-1">
                <Label class="property-label">{m.template_inspector_repeat_direction()}</Label>
                <PropertySelect
                  value={nodeProps.layout || "vertical"}
                  options={[
                    { value: "vertical", label: m.template_orientation_vert() },
                    { value: "horizontal", label: m.template_orientation_horz() },
                    { value: "grid", label: m.template_inspector_grid() },
                  ]}
                  onchange={(value) => updateProp("layout", value)}
                />
              </div>
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_column_count()}</Label><Input type="number" min="1" value={nodeProps.columns ?? 2} onchange={(e) => updateProp("columns", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_sort_by()}</Label><Input value={nodeProps.sortBy || ""} onchange={(e) => updateProp("sortBy", (e.target as HTMLInputElement).value)} class="h-8 text-xs" /></div>
              <div class="space-y-1">
                <Label class="property-label">{m.template_inspector_sort_direction()}</Label>
                <PropertySelect
                  value={nodeProps.sortDirection || "asc"}
                  options={[
                    { value: "asc", label: m.template_inspector_ascending() },
                    { value: "desc", label: m.template_inspector_descending() },
                  ]}
                  onchange={(value) => updateProp("sortDirection", value)}
                />
              </div>
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_spacing()}</Label><Input type="number" min="0" value={nodeProps.gap ?? 0} onchange={(e) => updateProp("gap", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_maximum_limit()}</Label><Input type="number" min="1" value={nodeProps.limit ?? ""} onchange={(e) => updateProp("limit", Number((e.target as HTMLInputElement).value) || undefined)} class="h-8 text-xs" /></div>
            </div>
            <div class="space-y-1"><Label class="property-label">{m.template_inspector_filter_condition()}</Label><Input value={nodeProps.filter || ""} onchange={(e) => updateProp("filter", (e.target as HTMLInputElement).value)} class="h-8 text-xs font-mono" /></div>
            <div class="space-y-1"><Label class="property-label">{m.template_inspector_empty_list_message()}</Label><Input value={nodeProps.emptyMessage || ""} onchange={(e) => updateProp("emptyMessage", (e.target as HTMLInputElement).value)} class="h-8 text-xs" /></div>
          </div>
        {:else if node.type === "Conditional"}
          <div class="space-y-1">
            <Label class="property-label">{m.template_inspector_display_condition()}</Label>
            <Textarea
              value={nodeProps.condition || ""}
              oninput={(e) => updateProp("condition", (e.target as HTMLTextAreaElement).value)}
              rows={3}
              class={compactTextareaClass}
            />
          </div>
        {:else if node.type === "ComponentRef"}
          <div class="space-y-1"><Label class="property-label">{m.template_inspector_component_id()}</Label><Input value={nodeProps.componentId || ""} onchange={(e) => updateProp("componentId", (e.target as HTMLInputElement).value)} class="h-8 text-xs font-mono" /></div>
        {:else if node.type === "Header" || node.type === "Footer"}
          <div class="space-y-3">
            <div class="space-y-1"><Label class="property-label">{m.template_inspector_height()}</Label><Input type="number" min="1" value={nodeProps.height ?? 20} onchange={(e) => updateProp("height", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
            {#if node.type === "Footer"}
              <div class="flex items-center gap-2 text-xs">
                <Checkbox
                  checked={nodeProps.showPageNumber === true}
                  onCheckedChange={(checked) => updateProp("showPageNumber", checked === true)}
                  aria-label={m.template_inspector_show_page_number()}
                />
                <span>{m.template_inspector_show_page_number()}</span>
              </div>
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_page_number_format()}</Label><Input value={nodeProps.pageNumberFormat || "{{page}}/{{total}}"} onchange={(e) => updateProp("pageNumberFormat", (e.target as HTMLInputElement).value)} class="h-8 text-xs font-mono" /></div>
            {/if}
          </div>
        {:else if node.type === "Watermark"}
          <div class="space-y-3">
            <div class="space-y-1">
              <Label class="property-label">{m.template_inspector_watermark_type()}</Label>
              <PropertySelect
                value={nodeProps.watermarkType || "text"}
                options={[
                  { value: "text", label: m.template_element_text() },
                  { value: "image", label: m.template_element_image() },
                ]}
                onchange={(value) => updateProp("watermarkType", value)}
              />
            </div>
            {#if nodeProps.watermarkType !== "image"}
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_watermark_text()}</Label><Input value={nodeProps.text || ""} onchange={(e) => updateProp("text", (e.target as HTMLInputElement).value)} class="h-8 text-xs" /></div>
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_text_color()}</Label><ColorPicker value={nodeProps.color || "#94a3b8"} onchange={(c) => updateProp("color", c)} /></div>
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_font_size()}</Label><Input type="number" min="1" value={nodeProps.fontSize ?? 36} onchange={(e) => updateProp("fontSize", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
            {:else}
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_image_id()}</Label><Input value={nodeProps.assetRef || ""} onchange={(e) => updateProp("assetRef", (e.target as HTMLInputElement).value)} class="h-8 text-xs font-mono" /></div>
            {/if}
            <div class="grid grid-cols-2 gap-2">
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_opacity()}</Label><Input type="number" min="0" max="1" step="0.05" value={nodeProps.opacity ?? 0.2} onchange={(e) => updateProp("opacity", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
              <div class="space-y-1"><Label class="property-label">{m.template_inspector_rotation()}</Label><Input type="number" value={nodeProps.rotation ?? 0} onchange={(e) => updateProp("rotation", Number((e.target as HTMLInputElement).value))} class="h-8 text-xs" /></div>
            </div>
          </div>
        {:else if node.type === "PageBreak"}
          <p class="text-xs leading-5 text-muted-foreground">{m.template_inspector_page_break_print_hint()}</p>
        {/if}

          </div>
        </details>

      {/if}
    </div>
  </ScrollArea>

  {#if node}
    <div class="inspector-footer">
      <Button
        variant="outline"
        size="sm"
        onclick={() => store.duplicateSelected()}
        class="grow h-9"
      >
        {m.template_inspector_duplicate_element()}
      </Button>
      <Button
        variant="destructive"
        size="sm"
        onclick={() => store.deleteSelected()}
        class="grow h-9"
      >
        <Trash class="size-4" />
        {m.template_inspector_delete_element()}
      </Button>
    </div>
  {/if}
</aside>

<style>
  .properties-inspector {
    position: relative;
    container-type: inline-size;
    container-name: inspector;
    width: 348px;
    height: 100%;
    max-width: min(520px, 46vw);
    background: var(--color-card);
    border-inline-start: 1px solid var(--color-border);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    flex: 0 0 auto;
    z-index: 10;
  }

  @media (max-width: 900px) {
    .properties-inspector {
      position: absolute;
      inset-block: 0;
      inset-inline-end: 0;
      max-width: min(380px, 100%);
      z-index: 16;
      box-shadow: 0 8px 28px color-mix(in srgb, var(--color-foreground) 14%, transparent);
    }
  }

  @media (max-width: 520px) {
    .properties-inspector {
      width: 100% !important;
      max-width: 100%;
    }
  }

  .inspector-header {
    min-height: 52px;
    padding: 8px 14px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    border-bottom: 1px solid var(--color-border);
    flex-shrink: 0;
  }

  .inspector-title {
    margin: 0;
    color: var(--color-foreground);
    font-size: 13px;
    font-weight: 700;
  }

  :global(.inspector-type) {
    max-width: 96px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 10px;
  }

  :global(.inspector-scroll) {
    flex: 1 1 0;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: thin;
  }

  .inspector-body {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 12px 14px 18px;
  }

  .inspector-footer {
    display: flex;
    gap: 8px;
    padding: 10px 14px;
    border-top: 1px solid var(--color-border);
    background: var(--color-card);
    flex-shrink: 0;
  }

  .inspector-grid-2 {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
  }

  @container inspector (max-width: 285px) {
    .inspector-grid-2 {
      grid-template-columns: minmax(0, 1fr);
    }
  }

  .inspector-field {
    display: flex;
    flex-direction: column;
    gap: 5px;
    min-width: 0;
  }

  .inspector-check {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 30px;
    font-size: 12px;
    color: var(--color-foreground);
    cursor: pointer;
    user-select: none;
  }

  .inspector-tabs {
    display: flex;
    align-items: stretch;
    gap: 4px;
    border-bottom: 1px solid var(--color-border);
  }

  .inspector-tab {
    flex: 1 1 0;
    min-width: 0;
    min-height: 34px;
    padding: 6px 4px;
    border-bottom: 2px solid transparent;
    margin-bottom: -1px;
    font-size: 11px;
    font-weight: 500;
    color: var(--color-muted-foreground);
    cursor: pointer;
    transition: color 0.15s ease, border-color 0.15s ease;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .inspector-tab:hover {
    color: var(--color-foreground);
  }

  .inspector-tab.is-active {
    color: var(--color-primary);
    border-bottom-color: var(--color-primary);
    font-weight: 600;
  }

  .inspector-col-list {
    display: flex;
    flex-direction: column;
    border-top: 1px solid var(--color-border);
  }

  .inspector-col-row {
    border-bottom: 1px solid var(--color-border);
  }

  .inspector-col-row.is-hidden-col {
    opacity: 0.55;
  }

  .inspector-col-header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 2px;
    min-height: 40px;
    transition: background-color 0.12s ease;
  }

  .inspector-col-header:hover {
    background: color-mix(in srgb, var(--color-muted) 45%, transparent);
  }

  .inspector-col-toggle {
    flex: 1 1 0;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    text-align: start;
    font-size: 12px;
    cursor: pointer;
  }

  .inspector-col-index {
    color: var(--color-muted-foreground);
    font-family: var(--font-mono);
    font-size: 11px;
    flex-shrink: 0;
  }

  .inspector-col-title {
    flex: 1 1 0;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 500;
    color: var(--color-foreground);
  }

  .inspector-col-meta {
    color: var(--color-muted-foreground);
    font-family: var(--font-mono);
    font-size: 10px;
    flex-shrink: 0;
  }

  .inspector-col-body {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 8px 4px 14px;
    padding-inline-start: 22px;
  }

  .page-inspector {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .page-summary {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 36px;
    color: var(--color-muted-foreground);
    font-size: 11px;
  }

  .selected-layer {
    display: flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
    padding: 1px 0 3px;
  }

  .selected-layer-name {
    overflow: hidden;
    color: var(--color-foreground);
    font-size: 11px;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .property-section {
    overflow: hidden;
    border-bottom: 1px solid var(--color-border);
  }

  .property-section > summary {
    display: flex;
    min-height: 38px;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 0 2px;
    color: var(--color-foreground);
    cursor: pointer;
    font-size: 12px;
    font-weight: 600;
    list-style: none;
    user-select: none;
  }

  .property-section > summary::-webkit-details-marker {
    display: none;
  }

  .property-section > summary::after {
    width: 7px;
    height: 7px;
    flex: 0 0 auto;
    border-inline-end: 1px solid var(--color-muted-foreground);
    border-bottom: 1px solid var(--color-muted-foreground);
    content: "";
    transform: rotate(45deg) translateY(-2px);
    transition: transform 0.15s ease;
  }

  .property-section:not([open]) > summary::after {
    transform: rotate(135deg);
  }

  .section-unit {
    color: var(--color-muted-foreground);
    font-size: 10px;
    font-weight: 500;
  }

  .property-section-body {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 4px 0 12px;
  }

  .property-label {
    color: var(--color-muted-foreground);
    font-size: 11px;
  }
</style>
