import type {
  PrintScopeOption,
  UnifiedPrintConfig,
} from "$lib/shared/components/print-dialog.svelte";
import type { MultiUpConfig } from "@docforge/core";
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
  preferences: Partial<PrintPreferences>;
}

const PRINT_PREFERENCES_KEY = "orbis_print_preferences";
const PRINT_TEMPLATE_MAP_KEY = "orbis_print_selected_templates";
const PRINT_ACTIVE_TAB_KEY = "orbis_print_active_tab";
const SHEET_SIZES = ["A4", "A3", "A5", "Letter", "Legal", "Custom"] as const;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function isNonNegativeNumber(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value) && value >= 0;
}

function readPrintPreferences(value: unknown): Partial<PrintPreferences> {
  if (!isRecord(value)) return {};

  const preferences: Partial<PrintPreferences> = {};
  if (
    typeof value.sheetSize === "string" &&
    SHEET_SIZES.includes(value.sheetSize as (typeof SHEET_SIZES)[number])
  ) {
    preferences.sheetSize = value.sheetSize as PrintPreferences["sheetSize"];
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

function loadPrintPreferences(): Partial<PrintPreferences> {
  const fromPrefs = readPrintPreferences(
    preferencesService.get("print.preferences"),
  );
  if (Object.keys(fromPrefs).length > 0) return fromPrefs;
  if (typeof localStorage === "undefined") return {};
  try {
    const saved = localStorage.getItem(PRINT_PREFERENCES_KEY);
    if (!saved) return {};
    const parsed = readPrintPreferences(JSON.parse(saved));
    if (Object.keys(parsed).length > 0) {
      preferencesService.set("print.preferences", parsed);
    }
    return parsed;
  } catch (error) {
    console.error("Failed to restore print preferences:", error);
    return {};
  }
}

// Global reactive state
export const printState = $state<PrintDialogState>({
  isOpen: false,
  entityType: "",
  requestId: 0,
  entityIds: [],
  preferences: loadPrintPreferences(),
});

export function savePrintPreferences(config: MultiUpConfig) {
  const {
    templateWidthMm: _templateWidthMm,
    templateHeightMm: _templateHeightMm,
    ...configPreferences
  } = config;
  const preferences = readPrintPreferences(configPreferences);
  printState.preferences = preferences;
  preferencesService.set("print.preferences", preferences);
}

function getTemplateScopeKey(entityType: string, documentType?: string) {
  return `${entityType}::${documentType ?? ""}`;
}

function loadSelectedTemplates(): Record<string, string> {
  const fromPrefs = preferencesService.get("print.selectedTemplates");
  if (Object.keys(fromPrefs).length > 0) return fromPrefs;
  if (typeof localStorage === "undefined") return {};
  try {
    const raw = localStorage.getItem(PRINT_TEMPLATE_MAP_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw);
    if (!isRecord(parsed)) return {};
    const sanitized = Object.fromEntries(
      Object.entries(parsed).filter(
        ([, v]) => typeof v === "string" && v.trim(),
      ),
    ) as Record<string, string>;
    if (Object.keys(sanitized).length > 0) {
      preferencesService.set("print.selectedTemplates", sanitized);
    }
    return sanitized;
  } catch {
    return {};
  }
}

export function getSavedPrintTemplateId(
  entityType: string,
  documentType?: string,
): string | null {
  const map = loadSelectedTemplates();
  const id = map[getTemplateScopeKey(entityType, documentType)];
  return typeof id === "string" && id.trim() ? id : null;
}

export function saveSelectedPrintTemplateId(
  entityType: string,
  documentType: string | undefined,
  templateId: string,
) {
  if (!templateId) return;
  const next = {
    ...loadSelectedTemplates(),
    [getTemplateScopeKey(entityType, documentType)]: templateId,
  };
  preferencesService.set("print.selectedTemplates", next);
}

export function getSavedPrintActiveTab(): "layout" | "preview" {
  const fromPrefs = preferencesService.get("print.activeTab");
  if (fromPrefs === "preview") return "preview";
  if (typeof localStorage === "undefined") return "layout";
  try {
    const tab = localStorage.getItem(PRINT_ACTIVE_TAB_KEY);
    if (tab === "preview") {
      preferencesService.set("print.activeTab", "preview");
      return "preview";
    }
    return "layout";
  } catch {
    return "layout";
  }
}

export function savePrintActiveTab(tab: string) {
  if (tab !== "layout" && tab !== "preview") return;
  preferencesService.set("print.activeTab", tab);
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
  printState.preferences = loadPrintPreferences();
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
