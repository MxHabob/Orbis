<script module lang="ts">
const tabDrafts = new Map<string, string>();
</script>

<script lang="ts">
import { goto } from "$app/navigation";
import { api } from "#lib/api/client";
import { queryKeys } from "#lib/api/query-keys";
import { useQueryClient } from "@tanstack/svelte-query";
import type { TemplateDto, UpdateTemplateRequest } from "#lib/api/types";
import { l } from "#lib/core/i18n";
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import ErrorState from "#lib/shared/components/error-state.svelte";
import { TemplateEditorSkeleton } from "#lib/shared/components/skeletons";
import {
  createDocument,
  deserializeDocument,
  findNode,
  serializeDocument,
  type TemplateDocument,
} from "@docforge/core";
import { toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { tabsStore } from "#lib/stores";
import { useUnsavedGuard } from "#lib/stores/unsaved-guard.svelte";
import { onDestroy, onMount, untrack } from "svelte";
import CanvasContextMenu from "./canvas/canvas-context-menu.svelte";
import CanvasRoot from "./canvas/canvas-root.svelte";
import ContextToolbar from "./layout/context-toolbar.svelte";
import TemplateShareMenu from "./components/template-share-menu.svelte";
import TemplateVersionsSheet from "./components/template-versions-sheet.svelte";
import FlyoutPanel from "./layout/flyout-panel.svelte";
import SideRail from "./layout/side-rail.svelte";
import StatusBar from "./layout/status-bar.svelte";
import PropertiesInspector from "./panels/properties-inspector.svelte";
import { copyNodes, cutNodes, pasteNodes } from "./stores/clipboard-manager";
import { createEditorStore } from "./stores/editor-store.svelte";
import { registerTemplateAiEditor } from "./template-ai-bridge";
import { resolveTemplateBindingSchemas, templateBindingSchemas } from "./binding-schemas";
import { templatePreviewData } from "./preview-data";

let { orgId, templateId }: { orgId: string; templateId: string } = $props();

const queryClient = useQueryClient();

// State
let templateRecord = $state<TemplateDto | null>(null);
const templateTitle = $derived(
  templateRecord
    ? l(
        templateRecord.name_ar ?? (templateRecord as any).nameAr,
        templateRecord.name,
      )
    : "",
);
let isSaving = $state(false);
let isPreviewLoading = $state(false);
let previewPdfUrl = $state<string | null>(null);
let isPropertiesOpen = $state(false);
let isVersionsOpen = $state(false);
let contextMenuVisible = $state(false);
let contextMenuX = $state(0);
let contextMenuY = $state(0);
let canvasWidth = $state(0);
let canvasHeight = $state(0);
let cursorMm = $state({ x: 0, y: 0 });

function updateCanvasSize(width: number, height: number) {
  if (width <= 0 || height <= 0) return;
  if (!canvasWidth) store.zoomToFit(width, height);
  canvasWidth = width;
  canvasHeight = height;
}

// Editor Store
let store = createEditorStore({
  version: "2.0",
  meta: {
    name: "",
    documentType: "",
    entityType: "",
    locale: "ar",
    pageSetup: {
      size: "A4",
      orientation: "portrait",
      margins: { top: 10, bottom: 10, left: 10, right: 10 },
      unit: "mm",
    },
  },
  variables: {},
  assets: {},
  pages: [{ type: "Page", id: "page-root", children: [] }],
});

let propertiesWidth = $state(348);
let isLoading = $state(true);
let error = $state<string | null>(null);
let unregisterTemplateAiEditor: (() => void) | null = null;
let mounted = false;

const boundTabId = tabsStore.activeTabId;
const draftKey = $derived(boundTabId || templateId);

function clearDraftForTab() {
  tabDrafts.delete(draftKey);
}

if (boundTabId) {
  const unregisterDraftCleanup = tabsStore.registerDraftCleanup(
    boundTabId,
    clearDraftForTab,
  );
  onDestroy(() => unregisterDraftCleanup());
}

const unsavedGuard = useUnsavedGuard({
  preserveDraftOnTabSwitch: true,
  onSave: () => saveTemplate(),
  onDiscard: () => {
    store.discardChanges();
    clearDraftForTab();
  },
});

$effect(() => {
  unsavedGuard.setDirty(store.isDirty);
  if (!store.isDirty) {
    clearDraftForTab();
  }
});

$effect(() => {
  if (orgId && templateId && templateTitle) {
    const targetPath = `/${orgId}/templates/${templateId}`;
    const nextTitle = templateTitle;
    untrack(() => tabsStore.setRouteTitle(orgId, targetPath, nextTitle));
  }
});

$effect(() => {
  if (store.selectedIds.length > 0) {
    isPropertiesOpen = true;
    if (window.matchMedia("(max-width: 900px)").matches)
      store.activeRailPanel = null;
  }
});

function toggleProperties() {
  const shouldOpen = !isPropertiesOpen;
  isPropertiesOpen = shouldOpen;
  if (shouldOpen && window.matchMedia("(max-width: 900px)").matches) {
    store.activeRailPanel = null;
  }
}

// Initialize
async function initEditor() {
  isLoading = true;
  error = null;
  try {
    const data = await api.getTemplate(templateId || "");
    if (!mounted) return;
    templateRecord = data;

    const rawJson = data.document_json ?? (data as any).documentJson;
    let doc: TemplateDocument;

    if (
      rawJson &&
      typeof rawJson === "string" &&
      rawJson.trim().startsWith("{")
    ) {
      try {
        doc = deserializeDocument(rawJson);
      } catch (deserErr) {
        console.warn(
          "Failed to deserialize document JSON, generating default:",
          deserErr,
        );
        doc = createDocument(
          data.document_type ?? (data as any).documentType ?? "REPORT",
          data.entity_type ?? (data as any).entityType ?? "student",
          (data.locale as "ar" | "en") || "ar",
        );
      }
    } else {
      doc = createDocument(
        data.document_type ?? (data as any).documentType ?? "REPORT",
        data.entity_type ?? (data as any).entityType ?? "student",
        (data.locale as "ar" | "en") || "ar",
      );
    }

    doc.meta.id = templateId || data.id;
    if (data.name) doc.meta.name = data.name;
    if (data.name_ar ?? (data as any).nameAr) {
      doc.meta.nameAr = data.name_ar ?? (data as any).nameAr;
    }
    if (data.page_size ?? (data as any).pageSize) {
      doc.meta.pageSetup.size = (data.page_size ??
        (data as any).pageSize) as any;
    }
    if (data.orientation) {
      doc.meta.pageSetup.orientation = data.orientation as any;
    }

    store.setSystemSchemas(templateBindingSchemas());
    void queryClient.fetchQuery({
      queryKey: queryKeys.report.dataSourceSchemas(orgId),
      queryFn: () => api.listDocForgeSchemas(),
      staleTime: 5 * 60 * 1000,
    }).then((sources) => {
      if (mounted && templateRecord?.id === data.id) {
        store.setSystemSchemas(resolveTemplateBindingSchemas(sources, data));
      }
    }).catch(() => {
      // Saved bindings and compatibility variables remain available offline.
    });
    store.loadDocument(doc);
    const cachedDraft = tabDrafts.get(draftKey);
    if (cachedDraft) {
      try {
        store.restoreDraft(deserializeDocument(cachedDraft));
      } catch {
        clearDraftForTab();
      }
    }
    unregisterTemplateAiEditor = registerTemplateAiEditor(store);
    isLoading = false;
  } catch (e: unknown) {
    const msg =
      (e as any)?.message || m.shared_ui_template_editor_initialize_failed();
    toast.error(msg);
    error = msg;
    isLoading = false;
  }
}

async function saveTemplate(newName?: string): Promise<boolean> {
  if (!templateRecord || isSaving) return false;
  const name = typeof newName === "string" ? newName.trim() : undefined;
  const arabic = getLocale() === "ar";
  const record = templateRecord;
  const renamed = !!name && name !== l(record.name_ar, record.name);
  if (!renamed && !store.isDirty) return true;

  isSaving = true;
  const snapshot = JSON.stringify(store.document);
  try {
    const document = JSON.parse(snapshot) as TemplateDocument;
    const nextDocType = document.meta.documentType || record.document_type;
    const update: UpdateTemplateRequest & { document_type?: string } = {
      name: renamed && !arabic ? name : record.name,
      name_ar: renamed && arabic ? name : record.name_ar,
      description: record.description,
      description_ar: record.description_ar,
      document_type: nextDocType,
      page_size: document.meta.pageSetup.size,
      orientation: document.meta.pageSetup.orientation,
      margins_json: JSON.stringify(document.meta.pageSetup.margins),
      document_json: serializeDocument(document),
    };
    await api.updateTemplate(record.id, update as UpdateTemplateRequest);
    if (!mounted) return false;
    templateRecord = {
      ...record,
      name: update.name ?? record.name,
      name_ar: update.name_ar,
      document_type: nextDocType,
    };
    store.markSaved(snapshot);
    clearDraftForTab();
    toast.success(m.ui_copy_template_saved_successfully_299be978());
    return true;
  } catch (e: unknown) {
    toast.error(
      e instanceof Error ? e.message : m.shared_ui_template_save_failed(),
    );
    return false;
  } finally {
    isSaving = false;
  }
}

function closePreview() {
  store.editorMode = "design";
  if (previewPdfUrl) URL.revokeObjectURL(previewPdfUrl);
  previewPdfUrl = null;
}

async function generatePreview() {
  if (isPreviewLoading) return;
  isPreviewLoading = true;
  try {
    const pdfBytes = await api.previewTemplate(
      serializeDocument(store.document),
      templatePreviewData(store.document),
      store.document.meta.locale ?? templateRecord?.locale ?? "ar",
    );
    if (!mounted) return;
    const isPdf =
      pdfBytes[0] === 0x25 &&
      pdfBytes[1] === 0x50 &&
      pdfBytes[2] === 0x44 &&
      pdfBytes[3] === 0x46;
    if (!isPdf) throw new Error(m.shared_ui_template_preview_failed());
    closePreview();
    previewPdfUrl = URL.createObjectURL(
      new Blob([Uint8Array.from(pdfBytes)], { type: "application/pdf" }),
    );
    store.editorMode = "preview";
  } catch (e: unknown) {
    toast.error(
      e instanceof Error ? e.message : m.shared_ui_template_preview_failed(),
    );
  } finally {
    isPreviewLoading = false;
  }
}

// Keyboard Shortcuts
function handleKeydown(e: KeyboardEvent) {
  if (e.defaultPrevented) return;
  const isCtrl = e.ctrlKey || e.metaKey;
  const isInputFocused =
    e.target instanceof HTMLElement &&
    (e.target.isContentEditable ||
      !!e.target.closest("input, textarea, select, [role=combobox]"));
  const isTextInputFocused =
    e.target instanceof HTMLElement &&
    (e.target.isContentEditable ||
      e.target.tagName === "TEXTAREA" ||
      (e.target.tagName === "INPUT" &&
        !["range", "color", "checkbox", "radio", "button", "submit", "reset"].includes(
          (e.target as HTMLInputElement).type,
        )));

  if (store.editorMode === "preview") {
    if (e.key === "Escape") closePreview();
    return;
  }

  if (contextMenuVisible) {
    contextMenuVisible = false;
  }

  // Spacebar hold-to-pan
  if (e.code === "Space" && !isInputFocused && !e.repeat) {
    e.preventDefault();
    store.activeTool = "pan";
    return;
  }

  // Zoom shortcuts: Ctrl/Cmd + 0 (fit), Ctrl/Cmd + 1 (100%), Ctrl/Cmd + +/-
  if (isCtrl && e.code === "Digit0" && !isInputFocused) {
    e.preventDefault();
    if (canvasWidth && canvasHeight) store.zoomToFit(canvasWidth, canvasHeight);
    return;
  }
  if (isCtrl && e.code === "Digit1" && !isInputFocused) {
    e.preventDefault();
    store.setZoom(1);
    store.setPan(0, 0);
    return;
  }
  if (
    isCtrl &&
    (e.code === "Equal" || e.code === "NumpadAdd") &&
    !isInputFocused
  ) {
    e.preventDefault();
    store.zoomIn();
    return;
  }
  if (
    isCtrl &&
    (e.code === "Minus" || e.code === "NumpadSubtract") &&
    !isInputFocused
  ) {
    e.preventDefault();
    store.zoomOut();
    return;
  }

  // Page navigation shortcuts
  if (
    e.code === "PageDown" &&
    !isInputFocused &&
    store.activePageIndex < store.pageCount - 1
  ) {
    e.preventDefault();
    store.setActivePage(store.activePageIndex + 1);
    return;
  }
  if (e.code === "PageUp" && !isInputFocused && store.activePageIndex > 0) {
    e.preventDefault();
    store.setActivePage(store.activePageIndex - 1);
    return;
  }

  // Close flyout on Escape
  if (e.code === "Escape" && store.activeRailPanel) {
    e.preventDefault();
    store.activeRailPanel = null;
    return;
  }

  if (isCtrl && e.code === "KeyZ" && !isTextInputFocused) {
    e.preventDefault();
    if (e.shiftKey) {
      store.redo();
    } else {
      store.undo();
    }
  } else if (isCtrl && e.code === "KeyY" && !isTextInputFocused) {
    e.preventDefault();
    store.redo();
  } else if (isCtrl && e.code === "KeyS") {
    e.preventDefault();
    saveTemplate();
  } else if (isCtrl && e.code === "KeyD" && !isInputFocused) {
    e.preventDefault();
    store.duplicateSelected();
  } else if (isCtrl && e.code === "KeyG" && !isInputFocused) {
    e.preventDefault();
    if (e.shiftKey) {
      store.ungroupSelected();
    } else {
      store.groupSelected();
    }
  } else if (isCtrl && e.code === "BracketRight" && !isInputFocused) {
    e.preventDefault();
    if (e.shiftKey) {
      store.bringToFront();
    } else {
      store.bringForward();
    }
  } else if (isCtrl && e.code === "BracketLeft" && !isInputFocused) {
    e.preventDefault();
    if (e.shiftKey) {
      store.sendToBack();
    } else {
      store.sendBackward();
    }
  } else if (isCtrl && e.code === "KeyA" && !isInputFocused) {
    e.preventDefault();
    store.selectAll();
  } else if (isCtrl && e.code === "KeyC" && !isInputFocused) {
    e.preventDefault();
    copyNodes(store.document, store.selectedIds);
  } else if (isCtrl && e.code === "KeyX" && !isInputFocused) {
    e.preventDefault();
    cutNodes(store.document, store.selectedIds).then((cmd) => {
      if (cmd) {
        store.executeCommand(cmd);
        store.clearSelection();
      }
    });
  } else if (isCtrl && e.code === "KeyV" && !isInputFocused) {
    e.preventDefault();
    const parentId = store.activePage?.id;
    if (parentId) {
      pasteNodes(parentId).then((cmd) => {
        if (cmd) store.executeCommand(cmd);
      });
    }
  } else if (e.code === "Delete" || e.code === "Backspace") {
    if (store.selectedIds.length > 0 && !isInputFocused) {
      e.preventDefault();
      store.deleteSelected();
    }
  } else if (e.code === "Escape") {
    store.clearSelection();
  } else if (
    ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"].includes(e.code) &&
    !isInputFocused
  ) {
    if (store.selectedIds.length > 0) {
      e.preventDefault();
      const nudge = e.shiftKey ? 5 : 0.5;
      const dx =
        e.code === "ArrowLeft" ? -nudge : e.code === "ArrowRight" ? nudge : 0;
      const dy =
        e.code === "ArrowUp" ? -nudge : e.code === "ArrowDown" ? nudge : 0;
      const updates: { id: string; x: number; y: number }[] = [];
      for (const id of store.selectedIds) {
        const node = findNode(store.document, id);
        if (!node || node.locked) continue;
        const pos = (node as any).position ?? (node as any).props?.position;
        if (!pos) continue;
        updates.push({
          id: node.id,
          x: Math.round(((pos.x ?? 0) + dx) * 10) / 10,
          y: Math.round(((pos.y ?? 0) + dy) * 10) / 10,
        });
      }
      if (updates.length > 0) {
        store.moveNodes(updates);
      }
    }
  }
}

function handleContextMenu(e: MouseEvent) {
  e.preventDefault();
  contextMenuX = e.clientX;
  contextMenuY = e.clientY;
  contextMenuVisible = true;
}

async function goBack() {
  if (isSaving) return;
  await goto(`/${orgId}/templates`);
}

function handleBeforeUnload(e: BeforeUnloadEvent) {
  if (!store.isDirty) return;
  e.preventDefault();
  e.returnValue = "";
}

function handleKeyup(e: KeyboardEvent) {
  if (e.code === "Space" && store.activeTool === "pan") {
    store.activeTool = "select";
  }
}

onMount(() => {
  mounted = true;
  store.setAutoSaveCallback(() => {
    void saveTemplate();
  });
  void initEditor();
  window.addEventListener("keydown", handleKeydown);
  window.addEventListener("keyup", handleKeyup);
  window.addEventListener("beforeunload", handleBeforeUnload);
  return () => {
    if (store.isDirty) {
      tabDrafts.set(draftKey, JSON.stringify(store.document));
    }
    window.removeEventListener("keydown", handleKeydown);
    window.removeEventListener("keyup", handleKeyup);
    window.removeEventListener("beforeunload", handleBeforeUnload);
    mounted = false;
    closePreview();
    unregisterTemplateAiEditor?.();
    store.destroy();
  };
});
</script>

<svelte:head>
  <title>
    {templateTitle
      ? `${templateTitle} - Orbis`
      : `${m.settings_nav_templates()} - Orbis`}
  </title>
</svelte:head>

<div class="editor-root">
  {#if isLoading}
    <TemplateEditorSkeleton />
  {:else if error}
    <div class="h-full w-full flex items-center justify-center bg-card">
      <ErrorState 
        title={m.common_action_edit()} 
        message={error} 
        onRetry={initEditor} 
      />
    </div>
  {:else}
    <ContextToolbar
          {store}
          isPropertiesVisible={isPropertiesOpen}
          ontoggleproperties={toggleProperties}
          templateName={templateRecord ? (l(templateRecord.name_ar, templateRecord.name) ?? undefined) : "..."}
          onback={goBack}
          onsave={() => void saveTemplate()}
          onpreview={generatePreview}
          onversions={() => (isVersionsOpen = true)}
          templateVersion={templateRecord?.version ?? 1}
          onrename={(name) => {
            const value = name.trim();
            if (value && templateRecord && value !== l(templateRecord.name_ar, templateRecord.name)) void saveTemplate(value);
          }}
          {isSaving}
          {isPreviewLoading}
        >
          {#snippet shareAction()}
            <TemplateShareMenu
              {orgId}
              {templateId}
              {templateRecord}
              {templateTitle}
              {store}
            />
          {/snippet}
        </ContextToolbar>
    <div class="editor-main">
      {#if store.editorMode === "design"}
        <SideRail {store} onopen={() => {
          if (window.matchMedia("(max-width: 900px)").matches) isPropertiesOpen = false;
        }} />
        <FlyoutPanel {store} {orgId} />
      {/if}

      <div class="canvas-area">


        {#if store.editorMode === "preview" && previewPdfUrl}
          <div class="flex grow flex-col min-h-0">
            <div class="flex items-center justify-between gap-4 border-b bg-card px-4 py-2">
              <span class="text-sm font-medium">{m.template_preview_sample_data()}</span>
              <Button variant="outline" size="sm" onclick={closePreview}>
                {m.common_td_back_to_editor()}
              </Button>
            </div>
            <iframe src={previewPdfUrl} title={m.shared_ui_pdf_preview()} class="w-full grow border-none"></iframe>
          </div>
        {:else}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class="canvas-workspace" oncontextmenu={handleContextMenu}>
            <CanvasRoot {store} onresize={updateCanvasSize} oncursor={(position) => { cursorMm = position; }} />
          </div>
        {/if}

      </div>
      {#if store.editorMode === "design" && isPropertiesOpen}
        <PropertiesInspector
          {store}
          bind:width={propertiesWidth}
          onclose={() => isPropertiesOpen = false}
        />
      {/if}
    </div>
    {#if store.editorMode === "design"}
      <StatusBar {store} containerWidth={canvasWidth} containerHeight={canvasHeight} {cursorMm} />
    {/if}
  {/if}

  <CanvasContextMenu
    {store}
    x={contextMenuX}
    y={contextMenuY}
    visible={contextMenuVisible}
    onclose={() => contextMenuVisible = false}
  />

  {#if templateRecord}
    <TemplateVersionsSheet
      bind:open={isVersionsOpen}
      templateId={templateRecord.id}
      templateName={String(l(templateRecord.name_ar, templateRecord.name) || templateRecord.name || "")}
      currentVersion={templateRecord.version}
      publishedVersion={templateRecord.published_version ?? null}
      onreverted={(updated) => {
        templateRecord = updated;
        try {
          const parsed = JSON.parse(updated.document_json);
          store.loadDocument(parsed);
        } catch {}
      }}
      onpublished={(updated) => {
        templateRecord = updated;
      }}
    />
  {/if}
</div>

<style>
  .editor-root {
    height: 100%;
    width: 100%;
    display: flex;
    flex-direction: column;
    background: var(--color-muted);
    overflow: hidden;
  }

  .editor-main {
    flex-grow: 1;
    display: flex;
    overflow: hidden;
    position: relative;
    min-width: 0;
    min-height: 0;
    background: var(--color-muted);
  }

  .canvas-workspace {
    flex: 1;
    min-height: 0;
    display: flex;
  }

  .canvas-area {
    flex: 1 1 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    position: relative;
    min-width: 0;
    background: var(--color-muted);
  }
</style>
