import type {
  PrintScopeOption,
  PrintSectionSelection,
  UnifiedPrintConfig,
} from "$lib/shared/components/print-dialog.svelte";
import { isSheetSize, type MultiUpConfig } from "@docforge/core";
import { preferencesService } from "$lib/core/preferences/preferences.svelte";

// ═══════════════════════════════════════════════════════════════
// Global Print Store (Svelte 5)
// Provides a unified way to trigger the print dialog from anywhere.
// ═══════════════════════════════════════════════════════════════

export type PrintPreferences = Omit<
  MultiUpConfig,
  "templateWidthMm" | "templateHeightMm"
>;

interface PrintRequestOptions {
  sourceKey?: string;
  documentType?: string;
  defaultTemplateCode?: string;
  parameters?: Record<string, unknown>;
  reportCode?: string;
  scopes?: PrintScopeOption[];
  sectionSelection?: PrintSectionSelection;
  unifiedReport?: UnifiedPrintConfig;
  preparedPdf?: { bytes: Uint8Array; title: string; filename?: string };
  printCurrentPage?: boolean;
}

export interface PrintDialogState {
  isOpen: boolean;
  entityType: string;
  requestId: number;
  options?: PrintRequestOptions;
  entityIds: string[];
  entityLabels?: string[];
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function isNonNegativeNumber(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value) && value >= 0;
}

function readPrintPreferences(value: unknown): Partial<PrintPreferences> {
  if (!isRecord(value)) return {};

  const preferences: Partial<PrintPreferences> = {};
  if (isSheetSize(value.sheetSize)) {
    preferences.sheetSize = value.sheetSize;
  }
  if (
    value.sheetOrientation === "portrait" ||
    value.sheetOrientation === "landscape"
  ) {
    preferences.sheetOrientation = value.sheetOrientation;
  }
  if (isRecord(value.sheetMargins)) {
    const margins = value.sheetMargins;
    if (
      isNonNegativeNumber(margins.top) &&
      isNonNegativeNumber(margins.bottom) &&
      isNonNegativeNumber(margins.left) &&
      isNonNegativeNumber(margins.right)
    ) {
      preferences.sheetMargins = {
        top: margins.top,
        bottom: margins.bottom,
        left: margins.left,
        right: margins.right,
      };
    }
  }
  if (isNonNegativeNumber(value.gapHorizontalMm)) {
    preferences.gapHorizontalMm = value.gapHorizontalMm;
  }
  if (isNonNegativeNumber(value.gapVerticalMm)) {
    preferences.gapVerticalMm = value.gapVerticalMm;
  }
  if (value.fillOrder === "ltr-ttb" || value.fillOrder === "rtl-ttb") {
    preferences.fillOrder = value.fillOrder;
  }
  if (isNonNegativeNumber(value.cutLineWidthMm)) {
    preferences.cutLineWidthMm = value.cutLineWidthMm;
  }
  if (
    typeof value.cutLineColor === "string" &&
    /^#[\da-f]{6}$/i.test(value.cutLineColor)
  ) {
    preferences.cutLineColor = value.cutLineColor;
  }
  if (typeof value.centerOnSheet === "boolean") {
    preferences.centerOnSheet = value.centerOnSheet;
  }
  if (typeof value.scaleToFit === "boolean") {
    preferences.scaleToFit = value.scaleToFit;
  }
  if (
    isRecord(value.forcedGrid) &&
    Number.isInteger(value.forcedGrid.columns) &&
    Number(value.forcedGrid.columns) > 0 &&
    Number.isInteger(value.forcedGrid.rows) &&
    Number(value.forcedGrid.rows) > 0
  ) {
    preferences.forcedGrid = {
      columns: Number(value.forcedGrid.columns),
      rows: Number(value.forcedGrid.rows),
    };
  }
  if (
    isNonNegativeNumber(value.customSheetWidthMm) &&
    value.customSheetWidthMm > 0
  ) {
    preferences.customSheetWidthMm = value.customSheetWidthMm;
  }
  if (
    isNonNegativeNumber(value.customSheetHeightMm) &&
    value.customSheetHeightMm > 0
  ) {
    preferences.customSheetHeightMm = value.customSheetHeightMm;
  }

  return preferences;
}

// Existing global preferences have no page or template identity.
function getPrintSettings(scope: string) {
  const entry = preferencesService.get("print.preferences")[scope];
  return isRecord(entry) ? entry : {};
}

function savePrintSettings(scope: string, entry: Record<string, unknown>) {
  preferencesService.set("print.preferences", {
    ...preferencesService.get("print.preferences"),
    [scope]: entry,
  });
}

export const printState = $state<PrintDialogState>({
  isOpen: false,
  entityType: "",
  requestId: 0,
  entityIds: [],
});

export function getSavedPrintPreferences(scope: string, templateId: string) {
  const { layouts } = getPrintSettings(scope);
  return readPrintPreferences(
    isRecord(layouts) ? layouts[templateId] : undefined,
  );
}

export function savePrintPreferences(
  scope: string,
  templateId: string,
  config: MultiUpConfig | null,
) {
  const entry = getPrintSettings(scope);
  const layouts = isRecord(entry.layouts) ? { ...entry.layouts } : {};
  if (config) {
    layouts[templateId] = readPrintPreferences(config);
  } else {
    delete layouts[templateId];
  }
  savePrintSettings(scope, { ...entry, layouts });
}

export function getSavedPrintTemplateId(scope: string): string | null {
  const id = preferencesService.get("print.selectedTemplates")[scope];
  return typeof id === "string" && id.trim() ? id : null;
}

export function saveSelectedPrintTemplateId(scope: string, templateId: string) {
  if (!templateId) return;
  preferencesService.set("print.selectedTemplates", {
    ...preferencesService.get("print.selectedTemplates"),
    [scope]: templateId,
  });
}

export function getSavedPrintActiveTab(scope: string): "layout" | "preview" {
  return getPrintSettings(scope).activeTab === "layout" ? "layout" : "preview";
}

export function savePrintActiveTab(scope: string, tab: "layout" | "preview") {
  savePrintSettings(scope, { ...getPrintSettings(scope), activeTab: tab });
}

/**
 * Open the print dialog for specific entities.
 * @param entityType The entity type (e.g., 'invoice', 'user', 'enrollment')
 * @param entityIds Array of entity IDs to print
 * @param entityLabels Optional array of labels corresponding to IDs
 */
export function openPrintDialog(
  entityType: string,
  entityIds: string[],
  entityLabels?: string[],
  options?: PrintRequestOptions,
) {
  printState.entityType = entityType;
  printState.options = options;
  printState.requestId += 1;
  printState.entityIds = entityIds;
  printState.entityLabels = entityLabels;
  printState.isOpen = true;
}

/**
 * Close the print dialog
 */
export function closePrintDialog() {
  printState.isOpen = false;
}
