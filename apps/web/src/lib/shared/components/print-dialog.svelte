<script lang="ts">
import { onDestroy, onMount, untrack } from "svelte";
import { realtimeSync } from "#lib/api/realtime-sync";
import {
  createMutation,
  createQuery,
  useQueryClient,
} from "@tanstack/svelte-query";
import { LoadingIndicator } from "@orbis/ui";
import * as m from "#lib/paraglide/messages";
import { formatNumber } from "#lib/core/i18n";
/**
 * PrintDialog — Enhanced bulk printing dialog with Multi-Up support.
 * Supports multiple documents per sheet with WYSIWYG preview.
 */
import { page } from "$app/state";
import {
  api,
  extractErrorMessage,
  isDesktopApp,
  queryKeys,
  type BatchPrintParams,
  type ReportExtractionScope,
} from "#lib/api";
import { Button } from "@orbis/ui/button";
import { Badge } from "@orbis/ui/badge";
import { Label } from "@orbis/ui/label";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogFooter,
} from "@orbis/ui/dialog";
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectItem,
} from "@orbis/ui/select";
import { Tabs, TabsList, TabsTrigger, TabsContent } from "@orbis/ui/tabs";
import { Progress } from "@orbis/ui/progress";
import { Separator } from "@orbis/ui/separator";
import { toast } from "@orbis/ui";

import { getLocale, localizeHref } from "#lib/paraglide/runtime";
import {
  CheckCircle,
  DocumentPage,
  Download,
  Grid,
  InfoCircle,
  Refresh,
  Printer,
} from "@orbis/icons";

import {
  computeMultiUpLayout,
  computeTotalSheets,
  suggestLayouts,
  createDefaultMultiUpConfig,
  getPageDimensions,
  PAGE_SIZES,
  isSheetSize,
  layoutLabel,
  layoutLabelAr,
} from "@docforge/core";
import type { MultiUpConfig, MultiUpLayout } from "@docforge/core";

import MultiUpPreview from "./multi-up-preview.svelte";
import PrintConfigPanel from "./print-config-panel.svelte";
import {
  createShowInFolderToastAction,
  downloadBlob,
  revealDownloadedPath,
  saveReportOutput,
} from "#lib/shared/utils/download";
import { buildExportFilename } from "#lib/shared/utils/export";
import {
  getSavedPrintActiveTab,
  getSavedPrintTemplateId,
  getSavedPrintPreferences,
  savePrintActiveTab,
  savePrintPreferences,
  saveSelectedPrintTemplateId,
} from "#lib/stores/print.svelte";
import SplitActionMenu, {
  type SplitActionItem,
} from "#lib/shared/components/split-action-menu.svelte";
import SearchableMultiFilter, {
  type SearchableMultiFilterGroup,
} from "#lib/shared/components/searchable-multi-filter.svelte";
import SearchableSelect from "#lib/shared/components/searchable-select.svelte";

// ── Props ────────────────────────────────────────────────────

export interface UnifiedPrintExtraAction {
  id: string;
  label: string;
  format: "pdf" | "xlsx" | "csv";
  bundle?: "auto" | "zip";
  scope?: ReportExtractionScope;
  parameters?: Record<
    string,
    | { type: "id" | "text" | "enum" | "date"; value: string }
    | { type: "id_list"; value: string[] }
  >;
  filenameBase?: string;
}

export interface UnifiedPrintConfig {
  reportCode: string;
  scope: ReportExtractionScope;
  parameters?: Record<
    string,
    | { type: "id" | "text" | "enum" | "date"; value: string }
    | { type: "id_list"; value: string[] }
  >;
  filenameBase?: string;
  preferBatchPrint?: boolean;
  extraActions?: UnifiedPrintExtraAction[];
}

export interface PrintScopeOption {
  id: string;
  label: string;
  category?: "teacher" | "subject";
  scope?: UnifiedPrintConfig["scope"];
  entityIds?: string[];
  entityLabels?: string[];
  parameters?: Record<string, unknown>;
  unifiedParameters?: UnifiedPrintConfig["parameters"];
  xlsxBundle?: UnifiedPrintExtraAction["bundle"];
  reportCode?: string;
}

export interface PrintSectionSelection {
  options: {
    id: string;
    label: string;
    xlsxBundle?: UnifiedPrintExtraAction["bundle"];
  }[];
  initialSectionId?: string;
  initialSectionStudentIds?: string[];
  xlsxBundle?: UnifiedPrintExtraAction["bundle"];
  selectedStudents?: { ids: string[]; label: string };
}

const ALL_SECTIONS = "all-sections";
const SELECTED_STUDENTS = "selected-students";
const SCOPE_OPTION_PREFIX = "scope:";
type SectionSelectionMode =
  | "all"
  | "students"
  | "teacher"
  | "subject"
  | "sections";

let {
  open = $bindable(false),
  entityType,
  documentType,
  defaultTemplateCode,
  entityIds = [],
  entityLabels = [],
  sourceKey,
  parameters: suppliedParameters,
  reportCode,
  unifiedReport,
  scopes,
  sectionSelection,
  preparedPdf,
  printCurrentPage = false,
}: {
  open: boolean;
  entityType: string;
  documentType?: string;
  defaultTemplateCode?: string;
  entityIds: string[];
  entityLabels?: string[];
  sourceKey?: string;
  parameters?: Record<string, unknown>;
  reportCode?: string;
  unifiedReport?: UnifiedPrintConfig;
  scopes?: PrintScopeOption[];
  sectionSelection?: PrintSectionSelection;
  preparedPdf?: { bytes: Uint8Array; title: string; filename?: string };
  printCurrentPage?: boolean;
} = $props();

// ── State ────────────────────────────────────────────────────

let selectedTemplateId = $state<string>("");
let selectedScopeId = $state<string>("");
let sectionMode = $state<SectionSelectionMode>(
  untrack(() =>
    sectionSelection?.selectedStudents
      ? "students"
      : sectionSelection && scopes?.[0]
        ? scopes[0].category === "subject"
          ? "subject"
          : "teacher"
        : sectionSelection?.initialSectionId
          ? "sections"
          : "all",
  ),
);
let selectedSectionScopeId = $state<string>(
  untrack(() => scopes?.[0]?.id ?? ""),
);
let selectedSectionIds = $state<string[]>(
  untrack(() =>
    sectionSelection?.initialSectionId
      ? [sectionSelection.initialSectionId]
      : [],
  ),
);
const teacherScopes = $derived(
  (scopes ?? []).filter(
    (scope) => scope.category === "teacher" || !scope.category,
  ),
);
const subjectScopes = $derived(
  (scopes ?? []).filter((scope) => scope.category === "subject"),
);
const selectableSectionScopes = $derived(
  sectionMode === "teacher" ? teacherScopes : subjectScopes,
);
const sectionValues = $derived.by(() => {
  if (!sectionSelection) return [];
  switch (sectionMode) {
    case "all":
      return [ALL_SECTIONS];
    case "students":
      return sectionSelection.selectedStudents ? [SELECTED_STUDENTS] : [];
    case "teacher":
      return teacherScopes.some((scope) => scope.id === selectedSectionScopeId)
        ? [SCOPE_OPTION_PREFIX + selectedSectionScopeId]
        : [];
    case "subject":
      return subjectScopes.some((scope) => scope.id === selectedSectionScopeId)
        ? [SCOPE_OPTION_PREFIX + selectedSectionScopeId]
        : [];
    case "sections":
      return selectedSectionIds;
  }
});
const activeScopeOption = $derived(
  sectionSelection
    ? scopes?.find((scope) =>
        sectionValues.includes(SCOPE_OPTION_PREFIX + scope.id),
      )
    : (scopes?.find((scope) => scope.id === selectedScopeId) ?? scopes?.[0]),
);
const sectionScope = $derived.by((): ReportExtractionScope | undefined => {
  if (!sectionSelection || sectionValues.length === 0) return undefined;
  if (activeScopeOption) return activeScopeOption.scope;
  if (sectionValues.includes(ALL_SECTIONS)) return { kind: "organization" };
  if (
    sectionValues.includes(SELECTED_STUDENTS) &&
    sectionSelection.selectedStudents
  ) {
    return {
      kind: "student_group",
      student_ids: sectionSelection.selectedStudents.ids,
    };
  }
  return sectionValues.length === 1
    ? { kind: "section", section_id: sectionValues[0] }
    : { kind: "section_group", section_ids: sectionValues };
});
const sectionScopeMissing = $derived(
  Boolean(sectionSelection && !sectionScope),
);
const sectionSelectionLabel = $derived.by(() => {
  if (activeScopeOption) return activeScopeOption.label;
  if (sectionValues.includes(ALL_SECTIONS))
    return m.common_print_all_sections();
  if (sectionValues.includes(SELECTED_STUDENTS))
    return sectionSelection?.selectedStudents?.label;
  if (sectionValues.length === 1) {
    return sectionSelection?.options.find(({ id }) => id === sectionValues[0])
      ?.label;
  }
  if (sectionValues.length > 1) {
    return m.common_print_selected_sections({
      count: formatNumber(sectionValues.length),
    });
  }
  return m.common_print_choose_sections();
});
const sectionModeLabel = $derived.by(() => {
  switch (sectionMode) {
    case "all":
      return m.common_print_all_sections();
    case "students":
      return (
        sectionSelection?.selectedStudents?.label ??
        m.common_print_choose_sections()
      );
    case "teacher":
      return m.common_print_by_teacher();
    case "subject":
      return m.common_print_by_subject();
    case "sections":
      return m.common_print_choose_sections();
  }
});
const sectionPickerGroups = $derived<SearchableMultiFilterGroup[]>([
  {
    id: "sections",
    label: m.common_print_choose_sections(),
    options: (sectionSelection?.options ?? []).map(({ id, label }) => ({
      value: id,
      label,
    })),
  },
]);
const effectiveEntityIds = $derived.by(() => {
  if (!sectionSelection) return activeScopeOption?.entityIds ?? entityIds;
  if (sectionScope?.kind === "student_group") return sectionScope.student_ids;
  if (
    sectionScope?.kind === "section" &&
    sectionScope.section_id === sectionSelection.initialSectionId
  ) {
    return sectionSelection.initialSectionStudentIds ?? [];
  }
  return [];
});
const entityLabel = $derived(
  effectiveEntityIds.length === 1
    ? sectionSelection && sectionScope?.kind !== "student_group"
      ? undefined
      : (activeScopeOption?.entityLabels ?? entityLabels)[0]
    : undefined,
);
const effectiveParameters = $derived(
  activeScopeOption?.parameters ?? suppliedParameters,
);
const effectiveReportCode = $derived(
  activeScopeOption?.reportCode ?? reportCode,
);
const fullPageReport = $derived(
  Boolean(unifiedReport && !unifiedReport.preferBatchPrint),
);
const effectiveUnifiedScope = $derived(
  sectionScope ?? activeScopeOption?.scope ?? unifiedReport?.scope,
);
let activeTab = $state<"layout" | "preview">("preview");
let pdfPreviewLoading = $state(false);
let pdfUrl = $state<string | null>(null);
// PDF.js uses zoom; native PDF viewers use the PDF open parameter view.
const pdfPreviewUrl = $derived(
  pdfUrl ? `${pdfUrl}#zoom=page-width&view=FitH` : undefined,
);
let pdfBytes: Uint8Array | null = null;
let previewRevision = 0;
let previewDirty = false;
let previewError = $state<string | null>(null);
let pdfPreviewFrame: HTMLIFrameElement | undefined = $state();
let printAfterPreviewLoad = false;
let pdfLoadTimeout: ReturnType<typeof setTimeout> | null = null;
let dialogOpenRequest = 0;

// Batch progress
let batchProgress = $state(0);
let isBatchProcessing = $state(false);
let batchStatusText = $state("");
let generatingPdf = $state(false);
let showingPreviewSample = $state(false);

// Multi-Up config (initialized when template is selected)
let multiUpConfig = $state<MultiUpConfig>(createDefaultMultiUpConfig(90, 50));
const paperParameters = $derived.by(
  (): NonNullable<UnifiedPrintConfig["parameters"]> => ({
    ...(multiUpConfig.sheetSize === "Custom"
      ? {
          paper_width_mm: {
            type: "text",
            value: String(
              multiUpConfig.customSheetWidthMm ?? PAGE_SIZES.Custom.width,
            ),
          },
          paper_height_mm: {
            type: "text",
            value: String(
              multiUpConfig.customSheetHeightMm ?? PAGE_SIZES.Custom.height,
            ),
          },
        }
      : {}),
    paper_size: { type: "enum" as const, value: multiUpConfig.sheetSize },
    paper_orientation: {
      type: "enum" as const,
      value: multiUpConfig.sheetOrientation,
    },
  }),
);
let previewPage = $state(1);

// ── Derived ──────────────────────────────────────────────────

const ministryTemplateCode = "academic.student-certificate-yemeni-preprinted";
const orgId = $derived(page.params.orgId);
const isRtl = $derived(getLocale() === "ar");
const ENTITY_TYPE_ALIASES: Record<string, string[]> = {
  schedule: ["schedule", "section"],
  attendance: ["attendance", "section"],
  sections: ["sections", "section"],
  students: ["students", "student"],
  teachers: ["teachers", "employee"],
  teacher: ["teacher", "employee"],
  exam: ["exam", "examination", "exam_session"],
  exams: ["exams", "examination", "exam_session"],
};

function expandEntityTypes(rawType: string, extraSourceKey?: string): string[] {
  const base = ENTITY_TYPE_ALIASES[rawType] ?? [rawType];
  const extras: string[] = [];
  if (extraSourceKey) {
    extras.push(extraSourceKey);
    if (extraSourceKey.startsWith("finance")) extras.push("finance");
    if (extraSourceKey.startsWith("academic."))
      extras.push("section", "student");
  }
  if (rawType.startsWith("finance")) extras.push("finance");
  return [...new Set([...base, ...extras].filter(Boolean))];
}

function rankTemplatesForDialog(
  items: any[],
  docType?: string,
  preferredCode?: string,
  extraSourceKey?: string,
) {
  const normalizedSource = extraSourceKey?.replaceAll("_", "-");
  return [...items].sort((a, b) => {
    const aCode =
      (preferredCode && a.code === preferredCode) ||
      (normalizedSource && a.code === normalizedSource)
        ? 1
        : 0;
    const bCode =
      (preferredCode && b.code === preferredCode) ||
      (normalizedSource && b.code === normalizedSource)
        ? 1
        : 0;
    if (aCode !== bCode) return bCode - aCode;
    if (docType) {
      const aDoc = a.document_type === docType ? 1 : 0;
      const bDoc = b.document_type === docType ? 1 : 0;
      if (aDoc !== bDoc) return bDoc - aDoc;
    }
    const aDef = a.is_default ? 1 : 0;
    const bDef = b.is_default ? 1 : 0;
    return bDef - aDef;
  });
}

const templatesQuery = createQuery(() => ({
  queryKey: queryKeys.report.templates(orgId, {
    entityType,
    documentType,
    ...(sourceKey ? { sourceKey } : {}),
    status: "published",
  }),
  queryFn: async () => {
    const candidateEntityTypes = expandEntityTypes(entityType, sourceKey);

    const fetchForEntityTypes = async (withDocType: boolean) => {
      const results = await Promise.all(
        candidateEntityTypes.map((key) =>
          api.listTemplates({
            entityType: key,
            ...(withDocType && documentType ? { documentType } : {}),
            status: "published",
          }),
        ),
      );
      return [
        ...new Map(
          results.flat().map((template) => [template.id, template]),
        ).values(),
      ];
    };

    const isCertificateDoc =
      documentType === "MONTHLY_CERTIFICATE" ||
      documentType === "MIDTERM_CERTIFICATE" ||
      documentType === "TERM_CERTIFICATE" ||
      documentType === "ANNUAL_CERTIFICATE";

    let list =
      documentType && !isCertificateDoc
        ? await fetchForEntityTypes(true)
        : await fetchForEntityTypes(false);

    if (isCertificateDoc) {
      const certTypes = new Set([
        "MONTHLY_CERTIFICATE",
        "MIDTERM_CERTIFICATE",
        "TERM_CERTIFICATE",
        "ANNUAL_CERTIFICATE",
      ]);
      const certTemplates = list.filter((t) =>
        certTypes.has(String(t.document_type ?? "")),
      );
      if (certTemplates.length > 0) {
        list = certTemplates;
      }
    }

    if ((entityType === "exam" || entityType === "exams") && !documentType) {
      const cardTemplates = await api.listTemplates({
        documentType: "EXAM_CARD",
        status: "published",
      });
      list = [
        ...new Map(
          [...list, ...cardTemplates].map((template) => [
            template.id,
            template,
          ]),
        ).values(),
      ];
    }

    if (list.length === 0 && documentType) {
      list = await fetchForEntityTypes(false);
    }
    if (list.length === 0 && documentType) {
      list = await api.listTemplates({
        documentType,
        status: "published",
      });
    }
    if (!list || list.length === 0) {
      list = await api.listTemplates({ status: "published" });
    }

    const items = Array.isArray(list) ? list : [];
    return rankTemplatesForDialog(
      items,
      documentType,
      defaultTemplateCode,
      sourceKey,
    );
  },
  enabled: Boolean(
    open && entityType && orgId && !preparedPdf && !printCurrentPage,
  ),
  staleTime: 60_000,
}));
const batchPrintMutation = createMutation(() => ({
  mutationFn: (request: BatchPrintParams) => api.batchPrint(request),
}));
const queryClient = useQueryClient();
const templates = $derived(
  (templatesQuery.data ?? []).filter(
    (template) =>
      template.code !== ministryTemplateCode ||
      (documentType === "ANNUAL_CERTIFICATE" &&
        unifiedReport?.preferBatchPrint === true &&
        effectiveParameters?.mode === "annual"),
  ),
);
const loadingTemplates = $derived(templatesQuery.isFetching);
const selectedTemplate = $derived(
  templates.find((template) => template.id === selectedTemplateId) ??
    templates.find((template) => template.is_default) ??
    templates[0] ??
    null,
);
const preprintedA4 = $derived(selectedTemplate?.code === ministryTemplateCode);
const reportDefaultTemplate = { id: "report-default" };
let configuredTemplateId = "";
let exportingUnifiedExtra = $state(false);
const printPage = untrack(() => page.route.id ?? page.url.pathname);
const printScopeKey = $derived(
  JSON.stringify([
    printPage,
    entityType,
    documentType ?? null,
    sourceKey ?? null,
    defaultTemplateCode ?? null,
    reportCode ?? unifiedReport?.reportCode ?? null,
  ]),
);

async function runUnifiedExtraAction(action: UnifiedPrintExtraAction) {
  if (!unifiedReport || sectionScopeMissing) return;
  exportingUnifiedExtra = true;
  try {
    const scope = action.scope ?? effectiveUnifiedScope ?? unifiedReport.scope;
    const sectionBundle =
      scope.kind === "section"
        ? sectionSelection?.options.find(
            (option) => option.id === scope.section_id,
          )?.xlsxBundle
        : undefined;
    const bundle =
      action.bundle ??
      (action.format === "xlsx" && !action.scope
        ? (activeScopeOption?.xlsxBundle ??
          sectionBundle ??
          sectionSelection?.xlsxBundle)
        : undefined) ??
      (action.format === "xlsx" && scope.kind !== "section" ? "zip" : "auto");
    if (selectedTemplate) ensureTemplateConfig(selectedTemplate);
    const archiveLayout: NonNullable<UnifiedPrintConfig["parameters"]> =
      unifiedReport?.preferBatchPrint &&
      bundle === "zip" &&
      action.format === "pdf"
        ? {
            print_layout: {
              type: "text" as const,
              value: serializeMultiUpConfig(multiUpConfig),
            },
          }
        : {};
    const bytes = await api.executeReport({
      reportCode: unifiedReport.reportCode,
      scope,
      parameters: {
        ...unifiedReport.parameters,
        ...(!action.scope ? activeScopeOption?.unifiedParameters : {}),
        ...(action.parameters ?? {}),
        ...archiveLayout,
        ...(fullPageReport && action.format === "pdf" ? paperParameters : {}),
      },
      format: action.format,
      delivery: "sync",
      bundle,
      templateId: selectedTemplateKey || undefined,
      locale: getLocale() === "ar" ? "ar" : "en",
    });
    const ext = bundle === "zip" ? "zip" : action.format;
    const filename = buildExportFilename(
      [
        action.filenameBase ??
          unifiedReport.filenameBase ??
          unifiedReport.reportCode,
        new Date().toISOString().slice(0, 10),
      ],
      ext,
    );
    await saveReportOutput(bytes, filename, ext);
  } catch (e: unknown) {
    toast.error(extractErrorMessage(e));
  } finally {
    exportingUnifiedExtra = false;
  }
}

const printActions = $derived<SplitActionItem[]>([
  {
    id: "preview",
    label: m.common_action_preview(),
    icon: Refresh,
    disabled: generatingPdf || isBatchProcessing || exportingUnifiedExtra,
    onSelect: handlePreviewRequest,
  },
  {
    id: "save-pdf",
    label: m.common_print_multi_up_download(),
    icon: Download,
    disabled: generatingPdf || isBatchProcessing || exportingUnifiedExtra,
    onSelect: () => void downloadCurrentPdf(),
  },
  ...(unifiedReport?.extraActions ?? []).map((act) => ({
    id: act.id,
    label: act.label,
    icon: Download,
    disabled: generatingPdf || isBatchProcessing || exportingUnifiedExtra,
    onSelect: () => void runUnifiedExtraAction(act),
  })),
  ...((selectedTemplate || fullPageReport || effectiveReportCode) &&
  !preprintedA4
    ? [
        {
          id: "reset-print-layout",
          label: m.common_print_reset_layout(),
          separatorBefore: true,
          disabled: isBatchProcessing || exportingUnifiedExtra,
          onSelect: resetPrintLayout,
        },
      ]
    : []),
  ...(selectedTemplate && !selectedTemplate.is_default && !preprintedA4
    ? [
        {
          id: "default-template",
          label: m.settings_templates_action_set_default(),
          separatorBefore: true,
          onSelect: () => void setSelectedTemplateDefault(),
        },
      ]
    : []),
]);
const selectedTemplateKey = $derived(selectedTemplate?.id ?? "");
const templateLoadError = $derived(
  templatesQuery.error ? extractErrorMessage(templatesQuery.error) : null,
);

// Compute layout reactively whenever config changes
const multiUpLayout = $derived(computeMultiUpLayout(multiUpConfig));
const totalSheets = $derived(
  computeTotalSheets(effectiveEntityIds.length, multiUpLayout.itemsPerSheet),
);

// Suggested layouts for the current template dimensions
const suggestions = $derived(
  multiUpConfig.templateWidthMm > 0 && multiUpConfig.templateHeightMm > 0
    ? suggestLayouts(
        multiUpConfig.templateWidthMm,
        multiUpConfig.templateHeightMm,
        multiUpConfig.sheetSize,
      )
    : [],
);

async function setSelectedTemplateDefault() {
  const selected = selectedTemplate;
  if (!selected || selected.is_default) return;

  try {
    const updated = await api.updateTemplate(selected.id, { is_default: true });
    queryClient.setQueryData(
      queryKeys.report.templates(orgId, {
        entityType,
        documentType,
        ...(sourceKey ? { sourceKey } : {}),
        status: "published",
      }),
      (current: typeof templates | undefined) =>
        (current ?? []).map((template) => ({
          ...template,
          is_default: template.id === updated.id,
        })),
    );
    toast.success(m.settings_templates_set_default_success());
  } catch (error: unknown) {
    const message = error instanceof Error ? error.message : String(error);
    console.error("Failed to set print template as default:", error);
    toast.error(message);
  }
}

function updateConfigFromTemplate(template: Record<string, any>) {
  const rawJson = template.documentJson ?? template.document_json;
  let doc;
  try {
    doc = typeof rawJson === "string" ? JSON.parse(rawJson) : rawJson;
  } catch {
    // The template summary still provides the paper dimensions.
  }
  const pageSetup = doc?.meta?.pageSetup ?? doc?.meta?.page_setup;
  const requestedSize = pageSetup?.size ?? template.page_size ?? "A4";
  const size = isSheetSize(requestedSize) ? requestedSize : "A4";
  const orientation =
    (pageSetup?.orientation ?? template.orientation) === "landscape"
      ? "landscape"
      : "portrait";
  const { width, height } = getPageDimensions(
    size,
    orientation,
    pageSetup?.width ?? pageSetup?.width_mm ?? template.page_width_mm,
    pageSetup?.height ?? pageSetup?.height_mm ?? template.page_height_mm,
  );
  const defaults = createDefaultMultiUpConfig(width, height);
  const preferences = getSavedPrintPreferences(printScopeKey, template.id);
  const isExamCard = effectiveReportCode === "rep.exam.student-exam-card";
  const useTemplatePaper =
    fullPageReport || (!isExamCard && size !== "ID_CARD" && size !== "BADGE");
  multiUpConfig = {
    ...defaults,
    ...(useTemplatePaper
      ? {
          sheetSize: size,
          sheetOrientation: orientation,
          sheetMargins: { top: 0, bottom: 0, left: 0, right: 0 },
        }
      : {}),
    ...(size === "Custom"
      ? {
          customSheetWidthMm: orientation === "landscape" ? height : width,
          customSheetHeightMm: orientation === "landscape" ? width : height,
        }
      : {}),
    ...preferences,
    fillOrder: preferences.fillOrder ?? (isRtl ? "rtl-ttb" : "ltr-ttb"),
  };
}

function ensureTemplateConfig(template: Record<string, any>) {
  if (configuredTemplateId === template.id) return;
  updateConfigFromTemplate(template);
  configuredTemplateId = template.id;
}

// ── Helpers ──────────────────────────────────────────────────

function clearPdfPreview() {
  previewRevision += 1;
  previewDirty = false;
  generatingPdf = false;
  clearPdfLoadTimeout();
  pdfPreviewLoading = false;
  if (pdfUrl?.startsWith("blob:")) URL.revokeObjectURL(pdfUrl);
  pdfUrl = null;
  pdfBytes = null;
  showingPreviewSample = false;
}

function clearPdfLoadTimeout() {
  if (pdfLoadTimeout !== null) {
    clearTimeout(pdfLoadTimeout);
    pdfLoadTimeout = null;
  }
}

const unsubscribeAssessment = realtimeSync.subscribe(
  "assessment",
  (_entity, path) => {
    if (!open || preparedPdf || printCurrentPage || !path) return;
    if (
      !path.startsWith("/api/v1/grades") &&
      !path.startsWith("/api/v1/academic-results") &&
      !path.includes("/secret-grades")
    )
      return;
    if (isBatchProcessing) previewDirty = true;
    else invalidatePreview();
  },
);

onDestroy(() => {
  unsubscribeAssessment();
  clearPdfLoadTimeout();
  clearPdfPreview();
});

function serializeMultiUpConfig(config: MultiUpConfig): string {
  const sheetSize =
    config.sheetSize === "Custom"
      ? {
          type: "Custom",
          value: {
            width_mm: config.customSheetWidthMm ?? 210,
            height_mm: config.customSheetHeightMm ?? 297,
          },
        }
      : { type: config.sheetSize };

  return JSON.stringify({
    ...config,
    sheetSize,
    fillOrder:
      config.fillOrder === "rtl-ttb"
        ? "right-to-left-top-to-bottom"
        : "left-to-right-top-to-bottom",
  });
}

// ── Preview Generation ───────────────────────────────────────

function fetchBatchPdf(request: BatchPrintParams): Promise<Uint8Array> {
  if (request.entityType !== "student") {
    return batchPrintMutation.mutateAsync(request);
  }
  return queryClient.fetchQuery({
    queryKey: [...queryKeys.student.all, "print", orgId, request],
    queryFn: () => api.batchPrint(request),
    staleTime: 0,
    gcTime: 0,
    retry: false,
  });
}

async function generatePdf(mode: "preview" | "output"): Promise<boolean> {
  if (sectionScopeMissing) return false;
  if (!selectedTemplateKey && !fullPageReport && !effectiveReportCode) {
    previewError = m.common_print_multi_up_no_templates();
    return false;
  }
  if (
    !unifiedReport &&
    !effectiveReportCode &&
    !effectiveParameters &&
    effectiveEntityIds.length === 0
  ) {
    previewError = m.shared_ui_print_preview_failed();
    return false;
  }
  const sampleSize = multiUpLayout.itemsPerSheet;
  const useSectionSample =
    sectionSelection && effectiveReportCode && !fullPageReport;
  const useEntitySample =
    entityType === "student" &&
    !unifiedReport &&
    !effectiveReportCode &&
    !sourceKey &&
    !effectiveParameters &&
    effectiveEntityIds.length > sampleSize;
  const useSample =
    mode === "preview" && (Boolean(useSectionSample) || useEntitySample);
  const requestedEntityIds = useSample
    ? effectiveEntityIds.slice(0, sampleSize)
    : effectiveEntityIds;
  clearPdfPreview();
  generatingPdf = true;
  const revision = previewRevision;
  previewError = null;
  try {
    const generatedBytes =
      fullPageReport && unifiedReport
        ? await api.executeReport({
            reportCode: unifiedReport.reportCode,
            scope: effectiveUnifiedScope ?? unifiedReport.scope,
            parameters: {
              ...unifiedReport.parameters,
              ...activeScopeOption?.unifiedParameters,
              ...paperParameters,
            },
            format: "pdf",
            delivery: "sync",
            bundle: "merged_pdf",
            templateId:
              selectedTemplate &&
              (!documentType ||
                selectedTemplate.document_type === documentType ||
                ([
                  "MONTHLY_CERTIFICATE",
                  "MIDTERM_CERTIFICATE",
                  "TERM_CERTIFICATE",
                  "ANNUAL_CERTIFICATE",
                ].includes(documentType) &&
                  [
                    "MONTHLY_CERTIFICATE",
                    "MIDTERM_CERTIFICATE",
                    "TERM_CERTIFICATE",
                    "ANNUAL_CERTIFICATE",
                  ].includes(String(selectedTemplate.document_type ?? ""))))
                ? selectedTemplateKey || undefined
                : undefined,
            locale: getLocale() === "ar" ? "ar" : "en",
          })
        : await fetchBatchPdf({
            templateId:
              selectedTemplate &&
              (!documentType ||
                selectedTemplate.document_type === documentType ||
                ([
                  "MONTHLY_CERTIFICATE",
                  "MIDTERM_CERTIFICATE",
                  "TERM_CERTIFICATE",
                  "ANNUAL_CERTIFICATE",
                ].includes(documentType) &&
                  [
                    "MONTHLY_CERTIFICATE",
                    "MIDTERM_CERTIFICATE",
                    "TERM_CERTIFICATE",
                    "ANNUAL_CERTIFICATE",
                  ].includes(String(selectedTemplate.document_type ?? ""))))
                ? selectedTemplateKey || undefined
                : undefined,
            reportCode: effectiveReportCode || unifiedReport?.reportCode,
            scope:
              effectiveUnifiedScope ?? unifiedReport?.scope ?? sectionScope,
            previewLimit:
              useSample && useSectionSample ? sampleSize : undefined,
            sourceKey,
            entityType,
            entityIds: effectiveReportCode ? undefined : requestedEntityIds,
            parameters: effectiveParameters,
            title: selectedTemplate?.name,
            batchConfig: JSON.parse(serializeMultiUpConfig(multiUpConfig)),
            locale: getLocale(),
          });
    if (revision !== previewRevision) return false;

    const isPdf =
      generatedBytes.length >= 4 &&
      generatedBytes[0] === 0x25 &&
      generatedBytes[1] === 0x50 &&
      generatedBytes[2] === 0x44 &&
      generatedBytes[3] === 0x46;
    if (!isPdf) throw new Error(m.shared_ui_print_preview_failed());

    showingPreviewSample = useSample;
    if (!useSample) pdfBytes = generatedBytes;
    pdfUrl = URL.createObjectURL(
      new Blob([new Uint8Array(generatedBytes)], { type: "application/pdf" }),
    );
    pdfPreviewLoading = true;
    activeTab = "preview";
    // WebKitGTK / Tauri often does not fire iframe onload for blob: PDFs;
    // release the loading overlay promptly so the user sees the rendered PDF or can print/save.
    pdfLoadTimeout = setTimeout(() => {
      pdfLoadTimeout = null;
      if (!pdfPreviewLoading) return;
      pdfPreviewLoading = false;
      if (printAfterPreviewLoad) {
        printAfterPreviewLoad = false;
        triggerFramePrint();
      }
    }, 1200);
    return true;
  } catch (e: unknown) {
    if (revision !== previewRevision) return false;
    previewError = extractErrorMessage(e) || m.shared_ui_print_preview_failed();
    console.error("Failed to generate print preview:", e);
    toast.error(previewError);
    return false;
  } finally {
    if (revision === previewRevision) generatingPdf = false;
  }
}

async function downloadCurrentPdf() {
  if (previewDirty) invalidatePreview();
  if (selectedTemplate) ensureTemplateConfig(selectedTemplate);
  if (
    (pdfBytes && (entityType !== "student" || preparedPdf)) ||
    (await generatePdf("output"))
  ) {
    await savePdf();
  }
}

function handleSectionChange(values: string[]) {
  selectedSectionIds = values;
  sectionMode = "sections";
  invalidatePreview();
}

function handleSectionModeChange(value: string | undefined) {
  switch (value) {
    case "all":
      sectionMode = "all";
      break;
    case "students":
      if (!sectionSelection?.selectedStudents) return;
      sectionMode = "students";
      break;
    case "teacher":
      if (teacherScopes.length === 0) return;
      sectionMode = "teacher";
      if (!teacherScopes.some((scope) => scope.id === selectedSectionScopeId)) {
        selectedSectionScopeId = teacherScopes[0]?.id ?? "";
      }
      break;
    case "subject":
      if (subjectScopes.length === 0) return;
      sectionMode = "subject";
      if (!subjectScopes.some((scope) => scope.id === selectedSectionScopeId)) {
        selectedSectionScopeId = subjectScopes[0]?.id ?? "";
      }
      break;
    case "sections":
      sectionMode = "sections";
      break;
    default:
      return;
  }
  invalidatePreview();
}

function handleSectionScopeChange(nextScopeId: string | null) {
  if (
    !nextScopeId ||
    !selectableSectionScopes.some((scope) => scope.id === nextScopeId)
  ) {
    return;
  }
  selectedSectionScopeId = nextScopeId;
  invalidatePreview();
}

function handleScopeChange(nextScopeId: string | undefined) {
  if (!nextScopeId) return;
  selectedScopeId = nextScopeId;
  ensureTemplateConfig(selectedTemplate ?? reportDefaultTemplate);
  invalidatePreview();
}

function handleTemplateChange(templateId: string | undefined) {
  if (!templateId) return;
  selectedTemplateId = templateId;
  saveSelectedPrintTemplateId(printScopeKey, templateId);
  invalidatePreview();
  const template = templates.find((item) => item.id === templateId);
  if (template) ensureTemplateConfig(template);
  if (template?.code === ministryTemplateCode) {
    activeTab = "preview";
  }
}

function handlePreviewRequest() {
  if (loadingTemplates || generatingPdf || isBatchProcessing) return;
  if (
    !fullPageReport &&
    !effectiveReportCode &&
    (templatesQuery.isError || templates.length === 0)
  ) {
    void reloadTemplates(true);
    return;
  }
  if (selectedTemplate) ensureTemplateConfig(selectedTemplate);
  activeTab = "preview";
  void generatePdf("preview");
}

async function reloadTemplates(force = false) {
  const requestId = dialogOpenRequest;
  let data: typeof templatesQuery.data;
  try {
    data =
      force || !templatesQuery.data
        ? (await templatesQuery.refetch()).data
        : templatesQuery.data;
  } catch {
    data = templatesQuery.data;
  }
  if (!open || requestId !== dialogOpenRequest) return;

  if (data?.length) {
    const savedTemplateId = getSavedPrintTemplateId(printScopeKey);
    const initialTemplate =
      (defaultTemplateCode
        ? data.find((template) => template.code === defaultTemplateCode)
        : undefined) ??
      (savedTemplateId
        ? data.find((template) => template.id === savedTemplateId)
        : undefined) ??
      data.find(
        (template) =>
          template.document_type === documentType && template.is_default,
      ) ??
      data.find((template) => template.document_type === documentType) ??
      data.find((template) => template.is_default) ??
      data[0];
    if (initialTemplate) {
      selectedTemplateId = initialTemplate.id;
      ensureTemplateConfig(initialTemplate);
    }
  }
  previewError = null;
}

function invalidatePreview() {
  printAfterPreviewLoad = false;
  clearPdfPreview();
  previewError = null;
}

function handleConfigChange() {
  const templateId = selectedTemplateKey || reportDefaultTemplate.id;
  savePrintPreferences(printScopeKey, templateId, multiUpConfig);
  invalidatePreview();
}

function resetPrintLayout() {
  const template = selectedTemplate ?? reportDefaultTemplate;
  savePrintPreferences(printScopeKey, template.id, null);
  updateConfigFromTemplate(template);
  invalidatePreview();
}

function handleTabChange(value: string) {
  const nextTab = fullPageReport || value === "preview" ? "preview" : "layout";
  activeTab = nextTab;
  if (!fullPageReport) savePrintActiveTab(printScopeKey, nextTab);
}

let wasOpen = false;

function initializeDialog() {
  if (wasOpen) return;
  wasOpen = true;
  dialogOpenRequest += 1;
  configuredTemplateId = "";
  previewError = null;
  batchProgress = 0;
  isBatchProcessing = false;
  previewPage = 1;
  activeTab = fullPageReport
    ? "preview"
    : getSavedPrintActiveTab(printScopeKey);
  if (preparedPdf) {
    pdfBytes = preparedPdf.bytes;
    pdfUrl = URL.createObjectURL(
      new Blob([new Uint8Array(pdfBytes)], { type: "application/pdf" }),
    );
  } else if (!printCurrentPage) {
    ensureTemplateConfig(reportDefaultTemplate);
    void reloadTemplates();
  }
}

function cleanupDialog() {
  if (!wasOpen) return;
  wasOpen = false;
  dialogOpenRequest += 1;
  configuredTemplateId = "";
  printAfterPreviewLoad = false;
  clearPdfPreview();
  isBatchProcessing = false;
}

onMount(() => {
  if (open) initializeDialog();
});

function handleDialogOpenChange(nextOpen: boolean) {
  open = nextOpen;
  if (nextOpen) initializeDialog();
  else cleanupDialog();
}

// ── Print Action ─────────────────────────────────────────────

function triggerFramePrint() {
  const printWindow = pdfPreviewFrame?.contentWindow;
  if (printWindow) {
    try {
      printWindow.addEventListener(
        "afterprint",
        () => {
          batchProgress = 100;
          toast.success(
            m.common_print_multi_up_complete_detail({
              count: String(entityIds.length),
            }),
          );
        },
        { once: true },
      );
      printWindow.focus();
      printWindow.print();
      isBatchProcessing = false;
      return;
    } catch {
      // Fallback below for WebKitGTK / cross-context PDF viewers
    }
  }

  if (pdfUrl && !isDesktopApp) {
    const popup = window.open(pdfUrl, "_blank");
    if (popup) {
      popup.focus();
      isBatchProcessing = false;
      return;
    }
  }

  isBatchProcessing = false;
  void savePdf();
}

function handlePdfPreviewLoad() {
  pdfPreviewLoading = false;
  clearPdfLoadTimeout();
  if (!printAfterPreviewLoad) return;
  printAfterPreviewLoad = false;
  triggerFramePrint();
}

function handlePdfPreviewError() {
  pdfPreviewLoading = false;
  clearPdfLoadTimeout();
  if (printAfterPreviewLoad) {
    printAfterPreviewLoad = false;
    isBatchProcessing = false;
    void savePdf();
  }
}

async function handlePrintAction() {
  if (isBatchProcessing || generatingPdf || sectionScopeMissing) return;
  if (previewDirty) invalidatePreview();
  if (!selectedTemplateKey && !fullPageReport && !effectiveReportCode) {
    toast.error(m.common_print_multi_up_no_templates());
    return;
  }
  if (
    !unifiedReport &&
    !effectiveReportCode &&
    !effectiveParameters &&
    effectiveEntityIds.length === 0
  ) {
    previewError = m.shared_ui_print_preview_failed();
    toast.error(previewError);
    return;
  }

  if (pdfBytes && pdfUrl && (entityType !== "student" || preparedPdf)) {
    if (activeTab !== "preview" || pdfPreviewLoading) {
      printAfterPreviewLoad = true;
      activeTab = "preview";
    } else {
      triggerFramePrint();
    }
    return;
  }

  isBatchProcessing = true;
  batchProgress = 30;
  batchStatusText = m.common_print_multi_up_processing();
  if (selectedTemplate) ensureTemplateConfig(selectedTemplate);
  printAfterPreviewLoad = true;
  const requestId = dialogOpenRequest;
  const output = generatePdf("output");
  const revision = previewRevision;
  const generated = await output;
  if (requestId !== dialogOpenRequest || revision !== previewRevision) return;
  if (!generated) {
    printAfterPreviewLoad = false;
    isBatchProcessing = false;
    return;
  }
  if (!printAfterPreviewLoad) return;

  batchProgress = 85;
}

async function savePdf() {
  const revision = previewRevision;
  const bytes = pdfBytes;
  if (!bytes) {
    toast.error(m.shared_ui_print_preview_failed());
    return;
  }

  const entityLabel =
    entityType === "student"
      ? m.export_entity_students()
      : entityType === "employee"
        ? m.export_entity_employees()
        : entityType;
  const filename =
    preparedPdf?.filename ??
    buildExportFilename(
      [
        preparedPdf?.title ?? m.export_filename_bulk_print(),
        entityLabel,
        selectedTemplate?.name,
        new Date().toISOString().slice(0, 10),
      ],
      "pdf",
    );
  try {
    if (!isDesktopApp) {
      downloadBlob(
        new Blob([new Uint8Array(bytes)], { type: "application/pdf" }),
        filename,
      );
      toast.success(m.common_print_multi_up_pdf_saved());
      return;
    }

    const [{ save }, { writeFile }] = await Promise.all([
      import("@tauri-apps/plugin-dialog"),
      import("@tauri-apps/plugin-fs"),
    ]);
    const path = await save({
      defaultPath: filename,
      filters: [{ name: "PDF", extensions: ["pdf"] }],
    });
    if (!path) return;
    if (revision !== previewRevision) return;

    await writeFile(path, new Uint8Array(bytes));
    toast.success(m.common_print_multi_up_pdf_saved(), {
      action: createShowInFolderToastAction(revealDownloadedPath(path)),
    });
  } catch (error) {
    console.error("Failed to save print PDF:", error);
    toast.error(extractErrorMessage(error));
  }
}

function applySuggestion(suggestion: MultiUpLayout) {
  multiUpConfig.sheetOrientation =
    suggestion.sheetWidthMm < suggestion.sheetHeightMm
      ? "portrait"
      : "landscape";
  multiUpConfig.forcedGrid =
    suggestion.columns * suggestion.rows > 1
      ? { columns: suggestion.columns, rows: suggestion.rows }
      : undefined;
  multiUpConfig.scaleToFit = multiUpConfig.scaleToFit ?? true;
  handleConfigChange();
}
</script>

<Dialog bind:open={open} onOpenChange={handleDialogOpenChange}>
  <DialogContent class="w-[calc(100dvw-1rem)] h-[92dvh] max-h-[92dvh] text-start flex flex-col overflow-hidden sm:w-[calc(100dvw-2rem)] sm:max-w-195">
    <DialogHeader class="shrink-0">
      <DialogTitle class="flex items-center gap-2">
        <Grid class="text-primary h-5 w-5" />
        <span>{preparedPdf?.title ?? (printCurrentPage ? m.titlebar_menu_print() : m.common_print_multi_up_title())}</span>
        {#if entityLabel}
          <span class="min-w-0 truncate text-sm font-normal text-muted-foreground">{entityLabel}</span>
        {/if}
      </DialogTitle>
    </DialogHeader>

    {#if preparedPdf || printCurrentPage}
      {#if preparedPdf && pdfUrl}
        <iframe
          bind:this={pdfPreviewFrame}
          src={pdfPreviewUrl}
          title={preparedPdf.title}
          class="w-full flex-1 border-none"
        ></iframe>
      {/if}
      <DialogFooter>
        <Button variant="outline" onclick={() => (open = false)}>
          {m.common_action_cancel()}
        </Button>
        <Button onclick={() => {
          if (preparedPdf) {
            triggerFramePrint();
          } else {
            open = false;
            requestAnimationFrame(() => window.print());
          }
        }}>
          {m.titlebar_menu_print()}
        </Button>
      </DialogFooter>
    {:else}
    <!-- ═══ Main Content: Config + Preview ═══ -->
    <div class="relative flex-1 min-h-0 overflow-hidden">
      <div class="absolute inset-0 flex flex-col md:flex-row gap-3 md:gap-4 overflow-hidden py-2 md:py-3">

        <!-- Left Panel: Config -->
        <div class="w-full max-h-[36%] min-h-0 min-w-0 md:max-h-none md:w-64 flex flex-col gap-3 shrink-0 overflow-y-auto overflow-x-hidden px-0.5 scrollbar-hide">
          {#if sectionSelection}
            <div class="flex flex-col gap-1.5">
              <Label id="print-sections-label" class="text-xs font-semibold text-muted-foreground">
                {m.common_print_scope()}
              </Label>
              <Select
                type="single"
                value={sectionMode}
                onValueChange={handleSectionModeChange}
              >
                <SelectTrigger aria-labelledby="print-sections-label" class="h-8 w-full min-w-0 text-xs" disabled={isBatchProcessing || exportingUnifiedExtra}>
                  <span class="min-w-0 flex-1 truncate text-start">{sectionModeLabel}</span>
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="all">{m.common_print_all_sections()}</SelectItem>
                  {#if sectionSelection.selectedStudents}
                    <SelectItem value="students">{sectionSelection.selectedStudents.label}</SelectItem>
                  {/if}
                  {#if teacherScopes.length > 0}
                    <SelectItem value="teacher">{m.common_print_by_teacher()}</SelectItem>
                  {/if}
                  {#if subjectScopes.length > 0}
                    <SelectItem value="subject">{m.common_print_by_subject()}</SelectItem>
                  {/if}
                  <SelectItem value="sections">{m.common_print_choose_sections()}</SelectItem>
                </SelectContent>
              </Select>
            </div>
            {#if sectionMode === "teacher" || sectionMode === "subject"}
              <div class="flex flex-col gap-1.5">
                <Label for="print-section-scope" class="text-xs font-semibold text-muted-foreground">
                  {sectionModeLabel}
                </Label>
                <SearchableSelect
                  id="print-section-scope"
                  items={selectableSectionScopes}
                  value={selectedSectionScopeId || null}
                  getItemValue={(scope) => scope.id}
                  getItemLabel={(scope) => scope.label}
                  placeholder={sectionMode === "teacher"
                    ? m.common_print_select_teacher()
                    : m.common_print_select_subject()}
                  searchPlaceholder={sectionMode === "teacher"
                    ? m.common_print_search_teacher()
                    : m.common_print_search_subject()}
                  size="sm"
                  disabled={isBatchProcessing || exportingUnifiedExtra}
                  onchange={handleSectionScopeChange}
                  class="w-full"
                />
              </div>
            {/if}
            {#if sectionMode === "sections"}
              <div class="flex flex-col gap-1.5">
                <Label id="print-section-list-label" class="text-xs font-semibold text-muted-foreground">
                  {m.common_print_choose_sections()}
                </Label>
                <SearchableMultiFilter
                  groups={sectionPickerGroups}
                  bind:selectedValues={selectedSectionIds}
                  selectedLabel={sectionSelectionLabel}
                  ariaLabelledby="print-section-list-label"
                  placeholder={m.common_print_choose_sections()}
                  searchPlaceholder={m.common_print_search_sections()}
                  clearLabel={m.common_filter_clear()}
                  disabled={isBatchProcessing || exportingUnifiedExtra}
                  onchange={handleSectionChange}
                />
              </div>
            {/if}
          {:else if scopes && scopes.length > 1}
            <div class="flex flex-col gap-1.5">
              <Label class="text-xs font-semibold text-muted-foreground">
                {m.common_print_scope()}
              </Label>
              <Select type="single" value={activeScopeOption?.id ?? ""} onValueChange={handleScopeChange}>
                <SelectTrigger class="h-8 w-full min-w-0 text-xs" disabled={isBatchProcessing}>
                  <span class="min-w-0 flex-1 truncate text-start">{activeScopeOption?.label ?? ""}</span>
                </SelectTrigger>
                <SelectContent>
                  {#each scopes as sc (sc.id)}
                    <SelectItem value={sc.id}>{sc.label}</SelectItem>
                  {/each}
                </SelectContent>
              </Select>
            </div>
          {/if}
          <!-- Template Selection -->
          <div class="flex flex-col gap-1.5">
            <Label class="text-xs font-semibold text-muted-foreground">
              {m.common_print_multi_up_template()}
            </Label>
            {#if loadingTemplates}
              <div class="h-8 bg-muted rounded animate-pulse"></div>
            {:else if templatesQuery.isError && templates.length === 0}
              <div class="space-y-2">
                <p class="text-xs text-destructive" role="alert">{m.common_loading_error()}</p>
                <Button type="button" size="sm" variant="outline" onclick={() => templatesQuery.refetch()}>{m.common_retry()}</Button>
              </div>
            {:else if templates.length === 0}
              <div class="text-xs text-destructive flex items-center gap-1">
                <InfoCircle size={12} />
                <span>{m.common_print_multi_up_no_templates()}</span>
              </div>
              {#if orgId && entityType.startsWith("finance")}
                <a href={localizeHref("/" + orgId + "/templates")} class="text-xs text-primary underline underline-offset-2">{m.finance_ui_manage_print_templates()}</a>
              {/if}
            {:else}
              <SearchableSelect
                id="print-template-select"
                items={templates}
                value={selectedTemplateKey || null}
                getItemValue={(t) => t.id}
                getItemLabel={(t) =>
                  isRtl && t.name_ar ? t.name_ar : t.name}
                placeholder={m.common_print_multi_up_template_placeholder()}
                searchPlaceholder={m.common_print_multi_up_template_placeholder()}
                size="sm"
                disabled={isBatchProcessing || loadingTemplates}
                onchange={(value) => handleTemplateChange(value ?? undefined)}
                class="w-full min-w-0"
              />
            {/if}
          </div>

          {#if !fullPageReport && !preprintedA4 && effectiveEntityIds.length > 0}
          <div class="bg-card border border-border rounded-md p-3 flex flex-col gap-2">
            <div class="flex items-center justify-between text-[10px] text-muted-foreground border-b border-border/40 pb-2">
              <span>{m.common_print_multi_up_records_selected()}</span>
              <Badge variant="secondary" class="text-[10px]">{effectiveEntityIds.length}</Badge>
            </div>
            <div class="flex items-center justify-between text-[10px] text-muted-foreground border-b border-border/40 pb-2">
              <span>{m.common_print_multi_up_items_per_sheet()}</span>
              <Badge variant="success" class="text-[10px]">{multiUpLayout.itemsPerSheet}</Badge>
            </div>
            <div class="flex items-center justify-between text-[10px] text-muted-foreground border-b border-border/40 pb-2">
              <span>{m.common_print_multi_up_sheets_needed()}</span>
              <Badge variant="outline" class="text-[10px]">{totalSheets}</Badge>
            </div>
            <div class="flex items-center justify-between text-[10px] text-muted-foreground">
              <span>{m.common_print_multi_up_entity_type()}</span>
              <Badge variant="ghost" class="text-[10px] capitalize">{entityType}</Badge>
            </div>
          </div>

          {:else if !fullPageReport && !preprintedA4 && effectiveReportCode}
            <div class="flex items-center justify-between gap-2 text-xs text-muted-foreground">
              <span>{m.common_print_multi_up_items_per_sheet()}</span>
              <Badge variant="secondary" class="tabular-nums">{multiUpLayout.itemsPerSheet}</Badge>
            </div>
          {/if}
          <Separator />

          {#if preprintedA4}
            <p class="text-xs leading-normal text-muted-foreground">{m.common_print_preprinted_a4_hint()}</p>
          {:else}
          <PrintConfigPanel
            bind:config={multiUpConfig}
            fullPage={fullPageReport}
            onConfigChange={handleConfigChange}
            disabled={isBatchProcessing}
          />
          {/if}
        </div>

        <!-- Right Panel: Preview -->
        <div class="min-h-0 min-w-0 flex-1 flex flex-col gap-2 md:gap-3 overflow-hidden">
          <Tabs value={preprintedA4 ? "preview" : activeTab} onValueChange={handleTabChange} class="min-h-0 min-w-0 flex-1 flex flex-col overflow-hidden">
            <TabsList class="w-full shrink-0">
              <TabsTrigger value="preview" class="flex-1 text-xs">
                {m.common_action_preview()}
              </TabsTrigger>
              {#if !fullPageReport && !preprintedA4}
              <TabsTrigger value="layout" class="flex-1 text-xs">
                {m.common_print_multi_up_layout_preview()}
              </TabsTrigger>
              {/if}
            </TabsList>

            <!-- Rendered document preview -->
            <TabsContent value="preview" class="min-h-0 min-w-0 flex-1 border border-border rounded-xl bg-muted/20 mt-2 relative overflow-hidden flex items-center justify-center">
              {#if generatingPdf || pdfPreviewLoading}
                <div role="status" class="absolute inset-0 z-10 flex flex-col items-center justify-center gap-2 bg-background/60 px-3 text-center backdrop-blur-xs">
                  <LoadingIndicator class="text-primary" size={20} />
                  <p class="font-sans text-xs leading-normal font-medium">{m.common_print_multi_up_preview_loading()}</p>
                  {#if !isBatchProcessing}
                    <Button variant="outline" size="sm" onclick={invalidatePreview}>
                      {m.common_action_cancel()}
                    </Button>
                  {/if}
                </div>
              {/if}

              {#if pdfUrl}
                {#if showingPreviewSample}
                  <p class="absolute inset-x-0 bottom-0 z-10 bg-background px-3 py-1 text-center text-xs text-muted-foreground">
                    {m.common_print_multi_up_preview_sample()}
                  </p>
                {/if}
                <iframe
                  bind:this={pdfPreviewFrame}
                  src={pdfPreviewUrl}
                  title={m.shared_ui_multi_up_print_preview()}
                  class={showingPreviewSample ? "w-full h-full border-none pb-6" : "w-full h-full border-none"}
                  onload={handlePdfPreviewLoad}
                  onerror={handlePdfPreviewError}
                ></iframe>
              {:else if !generatingPdf && !pdfPreviewLoading}
                <div class="text-muted-foreground flex flex-col items-center gap-2 text-[10px]">
                  <DocumentPage size={28} />
                  <p class={previewError || templateLoadError ? "text-destructive" : ""}>
                    {previewError || templateLoadError ||
                      m.common_print_multi_up_preview_empty()}
                  </p>
                  <Button
                    variant="outline"
                    size="sm"
                    onclick={handlePreviewRequest}
                    disabled={loadingTemplates || generatingPdf || isBatchProcessing || sectionScopeMissing || (!selectedTemplateKey && !fullPageReport && !effectiveReportCode)}
                  >
                    <Refresh class="me-1.5 h-3.5 w-3.5" />
                    {m.common_action_preview()}
                  </Button>
                </div>
              {/if}
            </TabsContent>

            <!-- Layout-only preview -->
            <TabsContent value="layout" class="min-h-0 min-w-0 flex-1 flex items-center justify-center p-2 md:p-3 border border-border rounded-xl bg-muted/10 mt-2 overflow-hidden">
              <MultiUpPreview
                layout={multiUpLayout}
                totalRecords={effectiveEntityIds.length || (effectiveReportCode ? multiUpLayout.itemsPerSheet : 0)}
                cutLineWidthMm={multiUpConfig.cutLineWidthMm}
                cutLineColor={multiUpConfig.cutLineColor}
                sheetMargins={multiUpConfig.sheetMargins}
                bind:currentPage={previewPage}
              />
            </TabsContent>
          </Tabs>

          <!-- Suggested Layouts -->
          {#if !fullPageReport && !preprintedA4 && suggestions.length > 1}
            <div class="flex flex-col gap-1.5">
              <Label class="text-[10px] text-muted-foreground font-semibold">
                {m.common_print_multi_up_suggested_layouts()}
              </Label>
              <div class="flex items-center gap-1.5 flex-wrap">
                {#each suggestions.slice(0, 4) as suggestion (suggestion.itemsPerSheet)}
                  <Button
                    variant={suggestion.itemsPerSheet === multiUpLayout.itemsPerSheet ? "default" : "outline"}
                    size="xs"
                    class="text-[10px] cursor-pointer"
                    disabled={isBatchProcessing}
                    onclick={() => applySuggestion(suggestion)}
                  >
                    {suggestion.columns}×{suggestion.rows}={suggestion.itemsPerSheet}
                  </Button>
                {/each}
              </div>
            </div>
          {/if}
        </div>
      </div>

      {#if isBatchProcessing}
        <div
          class="absolute inset-0 z-20 flex flex-col items-center justify-center gap-6 bg-background/85 px-4 backdrop-blur-xs"
          role="status"
          aria-live="polite"
        >
          <div class="w-full max-w-md flex flex-col gap-3">
            <div class="flex items-center justify-between text-xs text-muted-foreground">
              <span>{batchStatusText}</span>
              <span class="font-bold text-foreground">{batchProgress}%</span>
            </div>
            <Progress value={batchProgress} class="h-2 w-full" />
          </div>
          {#if batchProgress === 100}
            <div class="flex items-center gap-2 text-success text-xs font-semibold mt-2">
              <CheckCircle size={16} />
              <span>{m.common_print_multi_up_complete()}</span>
            </div>
          {:else}
            <LoadingIndicator class="text-primary mt-2" size={24} />
          {/if}
        </div>
      {/if}
    </div>

    <!-- ═══ Footer ═══ -->
    <DialogFooter class="shrink-0 flex-row items-center justify-between border-t border-border/40 pt-4 gap-3">
      <Button
        variant="outline"
        size="lg"
        onclick={() => (open = false)}
      >
        {m.common_action_cancel()}
      </Button>

      <SplitActionMenu
        label={m.shared_ui_print()}
        menuLabel={m.operations_ui_actions()}
        icon={Printer}
        actions={printActions}
        variant="lime"
        size="lg"
        disabled={sectionScopeMissing || (!selectedTemplateKey && !fullPageReport && !effectiveReportCode) || generatingPdf || isBatchProcessing || loadingTemplates || (!unifiedReport && !effectiveReportCode && !effectiveParameters && effectiveEntityIds.length === 0)}
        onprimary={handlePrintAction}
      />
    </DialogFooter>
    {/if}
  </DialogContent>
</Dialog>
