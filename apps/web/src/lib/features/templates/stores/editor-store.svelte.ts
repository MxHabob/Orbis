import { FloppyDisk, Grid } from "@orbis/icons";
import * as m from "$lib/paraglide/messages";
// ═══════════════════════════════════════════════════════════════
// Template Designer — Editor Store (Svelte 5 Runes)
// Central reactive state for the template designer.
// Wraps @docforge/core EditorState with Svelte 5 reactivity.
// ═══════════════════════════════════════════════════════════════

import type {
  TemplateDocument,
  TemplateNode,
  PageNode,
  PageSetup,
  ImageNode,
} from "@docforge/core";
import {
  getPages,
  getPrimaryPage,
  isContainerNode,
  groupNodes,
  ungroupNode,
} from "@docforge/core";
import { findNode, addNode, removeNode, cloneNode } from "@docforge/core";
import type {
  ViewportTransform,
  BoundingBox,
  NodeLayoutInfo,
} from "@docforge/core";
import {
  createDefaultViewport,
  clampZoom,
  calcZoomToFit,
} from "@docforge/core";
import type { EditorCommand } from "./command-system";
import {
  UpdatePropsCommand,
  MoveNodeCommand,
  ResizeNodeCommand,
  AddNodeCommand,
  RemoveNodeCommand,
  DuplicateNodeCommand,
  AddPageCommand,
  RemovePageCommand,
  BatchCommand,
} from "./command-system";
import { generateNodeId } from "@docforge/core";

// ── Types ────────────────────────────────────────────────────

export type EditorTool =
  | "select"
  | "text"
  | "image"
  | "shape"
  | "frame"
  | "table"
  | "barcode"
  | "qrcode"
  | "separator"
  | "pan";

export type EditorMode = "design" | "preview" | "data";

// ── Store Factory ────────────────────────────────────────────

export function createEditorStore(initialDoc: TemplateDocument) {
  // ── Core Document State ──────────────────────────────────
  let document = $state<TemplateDocument>(initialDoc);
  let savedSnapshot = $state<string>(JSON.stringify(initialDoc));
  let isDirty = $state(false);
  let liveEdit: {
    docBefore: string;
    description: string;
    descriptionAr: string;
  } | null = null;
  let systemSchemas = $state<Record<string, any>>({});

  // ── Selection ────────────────────────────────────────────
  let selectedIds = $state<string[]>([]);
  let activeGroupId = $state<string | null>(null);
  let activePageIndex = $state(0);
  let editingNodeId = $state<string | null>(null);

  // ── Viewport ─────────────────────────────────────────────
  let viewport = $state<ViewportTransform>(createDefaultViewport());

  // ── UI State ─────────────────────────────────────────────
  let activeTool = $state<EditorTool>("select");
  let editorMode = $state<EditorMode>("design");
  let gridVisible = $state(true);
  let gridSize = $state(5); // mm
  let snapEnabled = $state(true);
  let rulersVisible = $state(true);
  let guidesVisible = $state(true);

  // ── Grid UI (Canva-style) ──────────────────────────────
  type RailPanel =
    | "templates"
    | "elements"
    | "text"
    | "uploads"
    | "tools"
    | "page-setup"
    | null;
  let activeRailPanel = $state<RailPanel>(null);
  let flyoutWidth = $state(320);

  // ── Grid Cache ─────────────────────────────────────────
  let nodeLayouts = $state<Map<string, NodeLayoutInfo>>(new Map());

  // ── Undo/Redo ────────────────────────────────────────────
  let undoStack = $state<{ cmd: EditorCommand; docBefore: string }[]>([]);
  let redoStack = $state<{ cmd: EditorCommand; docAfter: string }[]>([]);
  const MAX_UNDO = 100;

  // Flattened history view for the HistoryPanel
  // All executed commands in order (including those ahead of current position if we've undone)
  const commandHistory = $derived([
    ...undoStack.map((e) => ({
      description: e.cmd.description,
      descriptionAr: e.cmd.descriptionAr,
      timestamp: (e.cmd as any).timestamp,
    })),
    ...redoStack
      .slice()
      .reverse()
      .map((e) => ({
        description: e.cmd.description,
        descriptionAr: e.cmd.descriptionAr,
        timestamp: (e.cmd as any).timestamp,
      })),
  ]);
  const historyIndex = $derived(undoStack.length - 1);

  // ── Auto-save timer ──────────────────────────────────────
  let autoSaveTimer: ReturnType<typeof setTimeout> | null = null;
  let onAutoSave: ((doc: TemplateDocument) => void) | null = null;

  // ── Derived ──────────────────────────────────────────────
  const pages = $derived(getPages(document));
  const activePage = $derived<PageNode | null>(
    pages[activePageIndex] ?? pages[0] ?? null,
  );
  const canUndo = $derived(undoStack.length > 0);
  const canRedo = $derived(redoStack.length > 0);
  const selectedNodes = $derived(
    selectedIds
      .map((id) => findNode(document, id))
      .filter(Boolean) as TemplateNode[],
  );
  const selectedNode = $derived<TemplateNode | null>(selectedNodes[0] ?? null);
  const pageCount = $derived(pages.length);
  const zoomPercent = $derived(Math.round(viewport.zoom * 100));

  // ── Command Execution ────────────────────────────────────

  function executeCommand(cmd: EditorCommand): void {
    if (liveEdit) {
      document = cmd.execute(document);
      return;
    }

    const docBefore = JSON.stringify(document);

    // Try to merge with the last command
    if (undoStack.length > 0) {
      const last = undoStack[undoStack.length - 1]!;
      if (cmd.canMerge && cmd.canMerge(last.cmd) && cmd.merge) {
        const merged = cmd.merge(last.cmd);
        undoStack[undoStack.length - 1] = {
          cmd: merged,
          docBefore: last.docBefore,
        };
        document = merged.execute(
          JSON.parse(last.docBefore) as TemplateDocument,
        );
        isDirty = true;
        redoStack = [];
        scheduleAutoSave();
        return;
      }
    }

    undoStack = [...undoStack.slice(-(MAX_UNDO - 1)), { cmd, docBefore }];
    document = cmd.execute(document);
    isDirty = true;
    redoStack = [];
    scheduleAutoSave();
  }

  function undo(): void {
    if (undoStack.length === 0) return;
    const entry = undoStack[undoStack.length - 1]!;
    const docAfter = JSON.stringify(document);
    document = JSON.parse(entry.docBefore) as TemplateDocument;
    isDirty = JSON.stringify(document) !== savedSnapshot;
    undoStack = undoStack.slice(0, -1);
    redoStack = [...redoStack, { cmd: entry.cmd, docAfter }];
  }

  function redo(): void {
    if (redoStack.length === 0) return;
    const entry = redoStack[redoStack.length - 1]!;
    const docBefore = JSON.stringify(document);
    document = JSON.parse(entry.docAfter) as TemplateDocument;
    isDirty = JSON.stringify(document) !== savedSnapshot;
    redoStack = redoStack.slice(0, -1);
    undoStack = [...undoStack, { cmd: entry.cmd, docBefore }];
  }

  // ── Selection ────────────────────────────────────────────

  function select(id: string, addToSelection = false, direct = false): void {
    let targetId = id;
    if (!direct && activePage) {
      let loc = findParentInPage(activePage, targetId);
      while (
        loc &&
        loc.parent.type === "Frame" &&
        (loc.parent.name === "Group" || loc.parent.id.startsWith("group_")) &&
        activeGroupId !== loc.parent.id
      ) {
        targetId = loc.parent.id;
        loc = findParentInPage(activePage, targetId);
      }
    }
    if (addToSelection) {
      if (selectedIds.includes(targetId)) {
        selectedIds = selectedIds.filter((sid) => sid !== targetId);
      } else {
        selectedIds = [...selectedIds, targetId];
      }
    } else {
      selectedIds = [targetId];
      if (activeGroupId && activePage) {
        const loc = findParentInPage(activePage, targetId);
        if (!loc || loc.parent.id !== activeGroupId) {
          activeGroupId = null;
        }
      }
    }
  }

  function selectAll(): void {
    if (!activePage || !Array.isArray((activePage as any).children)) return;
    selectedIds = ((activePage as any).children as TemplateNode[])
      .filter((node) => node.type !== "Page" && !node.locked)
      .map((node) => node.id);
  }

  function clearSelection(): void {
    selectedIds = [];
    activeGroupId = null;
  }

  // ── Page Management ──────────────────────────────────────

  function setActivePage(index: number): void {
    if (index >= 0 && index < pages.length) {
      activePageIndex = index;
      selectedIds = [];
    }
  }

  function addPage(index?: number): void {
    const newPage: PageNode = {
      type: "Page",
      id: generateNodeId("page"),
      name: `Page ${pages.length + 1}`,
      children: [],
    };
    const insertAt =
      index !== undefined
        ? Math.max(0, Math.min(index, pages.length))
        : pages.length;
    executeCommand(new AddPageCommand(newPage, insertAt));
    activePageIndex = Math.min(insertAt, Math.max(0, pages.length - 1));
    selectedIds = [];
  }

  function duplicatePage(index: number): void {
    const source = pages[index];
    if (!source) return;
    const clonedChildren = (source.children ?? []).map((child) =>
      cloneNode(child),
    );
    const duplicated: PageNode = {
      ...source,
      id: generateNodeId("page"),
      name: source.name ? `${source.name} (Copy)` : `Page ${pages.length + 1}`,
      children: clonedChildren,
    };
    const insertAt = Math.min(index + 1, pages.length);
    executeCommand(new AddPageCommand(duplicated, insertAt));
    activePageIndex = Math.min(insertAt, Math.max(0, pages.length - 1));
    selectedIds = [];
  }

  function movePage(fromIndex: number, toIndex: number): void {
    if (
      fromIndex === toIndex ||
      fromIndex < 0 ||
      toIndex < 0 ||
      fromIndex >= pages.length ||
      toIndex >= pages.length
    ) {
      return;
    }
    const previousPages = pages.map((p) => p);
    const reordered = [...previousPages];
    const [moved] = reordered.splice(fromIndex, 1);
    if (!moved) return;
    reordered.splice(toIndex, 0, moved);
    executeCommand({
      type: "reorder-pages",
      description: m.template_page_reorder(),
      descriptionAr: m.template_page_reorder(),
      execute: (doc) => ({ ...doc, pages: reordered, root: reordered[0] }),
      undo: (doc) => ({ ...doc, pages: previousPages, root: previousPages[0] }),
    });
    activePageIndex = toIndex;
  }

  function removePage(index: number): void {
    if (pages.length <= 1) return;
    executeCommand(new RemovePageCommand(index));
    if (activePageIndex >= pages.length) {
      activePageIndex = Math.max(0, pages.length - 1);
    } else if (activePageIndex > index) {
      activePageIndex = Math.max(0, activePageIndex - 1);
    }
    selectedIds = [];
  }

  function moveNodesToPage(
    nodeIds: string[],
    targetPageIndex: number,
    updates: Array<{ id: string; x: number; y: number }>,
  ): void {
    if (
      nodeIds.length === 0 ||
      targetPageIndex < 0 ||
      targetPageIndex >= pages.length
    ) {
      return;
    }
    const idSet = new Set(nodeIds);
    const posMap = new Map(updates.map((u) => [u.id, u]));
    const prevPages = pages;

    const extracted: TemplateNode[] = [];
    const nextPages: PageNode[] = prevPages.map((p) => {
      const remaining: TemplateNode[] = [];
      for (const child of p.children ?? []) {
        if (idSet.has(child.id)) {
          const nextPos = posMap.get(child.id);
          if (nextPos) {
            const cloned = structuredClone(child) as any;
            if (cloned.props?.position) {
              cloned.props.position = {
                ...cloned.props.position,
                x: nextPos.x,
                y: nextPos.y,
              };
            } else if (cloned.position) {
              cloned.position = {
                ...cloned.position,
                x: nextPos.x,
                y: nextPos.y,
              };
            }
            extracted.push(cloned);
          } else {
            extracted.push(child);
          }
        } else {
          remaining.push(child);
        }
      }
      return { ...p, children: remaining };
    });

    if (extracted.length === 0) return;

    const target = nextPages[targetPageIndex]!;
    nextPages[targetPageIndex] = {
      ...target,
      children: [...(target.children ?? []), ...extracted],
    };

    executeCommand({
      type: "move-nodes-to-page",
      description: m.template_page_reorder(),
      descriptionAr: m.template_page_reorder(),
      execute: (doc) => ({ ...doc, pages: nextPages, root: nextPages[0] }),
      undo: (doc) => ({ ...doc, pages: prevPages, root: prevPages[0] }),
    });
    activePageIndex = targetPageIndex;
    selectedIds = [...nodeIds];
  }

  // ── Node Operations ──────────────────────────────────────

  function addElement(
    type: string,
    props: Record<string, unknown> = {},
    x?: number,
    y?: number,
  ): void {
    const parentId = activePage?.id;
    if (!parentId) return;

    const newNode = createDefaultNode(type, props);
    // Apply drop position if provided
    if (x !== undefined && y !== undefined) {
      const propsPosition = (newNode as any).props?.position;
      if (propsPosition) {
        (newNode as any).props = {
          ...(newNode as any).props,
          position: {
            ...propsPosition,
            x: Math.round(x * 10) / 10,
            y: Math.round(y * 10) / 10,
          },
        };
      } else if ((newNode as any).position) {
        (newNode as any).position = {
          ...(newNode as any).position,
          x: Math.round(x * 10) / 10,
          y: Math.round(y * 10) / 10,
        };
      }
    }
    executeCommand(new AddNodeCommand(parentId, newNode));
    selectedIds = [newNode.id];
  }

  function updateSelectedProps(props: Record<string, unknown>): void {
    if (selectedIds.length === 0) return;
    if (selectedIds.length === 1) {
      executeCommand(
        new UpdatePropsCommand(selectedIds[0]!, props, selectedNode?.name),
      );
    } else {
      const cmds = selectedIds.map((id) => new UpdatePropsCommand(id, props));
      executeCommand(
        new BatchCommand(
          cmds,
          m.shared_ui_update_multiple_elements(),
          m.shared_ui_update_multiple_elements(),
        ),
      );
    }
  }

  function updateNodeProps(
    nodeId: string,
    props: Record<string, unknown>,
  ): void {
    executeCommand(
      new UpdatePropsCommand(nodeId, props, findNode(document, nodeId)?.name),
    );
  }

  function addAsset(
    assetId: string,
    type: "image" | "logo" | "signature" | "stamp" = "image",
  ): void {
    if (!assetId || document.assets[assetId]) return;
    const previousAssets = { ...document.assets };
    executeCommand({
      type: "add-asset",
      description: m.shared_ui_add_asset(),
      descriptionAr: m.shared_ui_add_asset(),
      execute: (doc) => ({
        ...doc,
        assets: { ...previousAssets, [assetId]: { assetId, type } },
      }),
      undo: (doc) => ({ ...doc, assets: previousAssets }),
    });
  }

  function setPageBackground(
    assetId: string | undefined,
    src: string,
    sourceNodeId?: string,
  ): void {
    const page = activePage;
    if (!page || (!assetId && !src)) return;

    const previousChildren = page.children;
    const previousAssets = document.assets;
    const backgroundNode: ImageNode = {
      type: "Image",
      id: generateNodeId("image"),
      name: m.template_set_as_background(),
      locked: true,
      props: {
        ...(assetId ? { assetRef: assetId } : {}),
        src,
        position: { x: 0, y: 0, width: "100%", height: "100%" },
        fit: "cover",
        layer: "background",
      },
    };
    const nextChildren = [
      backgroundNode,
      ...page.children.filter(
        (child) =>
          child.id !== sourceNodeId &&
          !(child.type === "Image" && child.props.layer === "background"),
      ),
    ];

    executeCommand({
      type: "set-page-background",
      description: m.template_set_as_background(),
      descriptionAr: m.template_set_as_background(),
      execute: (doc) => ({
        ...doc,
        pages: getPages(doc).map((currentPage) =>
          currentPage.id === page.id
            ? { ...currentPage, children: nextChildren }
            : currentPage,
        ),
        assets: assetId
          ? {
              ...doc.assets,
              [assetId]: doc.assets[assetId] ?? {
                assetId,
                type: "image" as const,
              },
            }
          : doc.assets,
      }),
      undo: (doc) => ({
        ...doc,
        pages: getPages(doc).map((currentPage) =>
          currentPage.id === page.id
            ? { ...currentPage, children: previousChildren }
            : currentPage,
        ),
        assets: previousAssets,
      }),
    });
    selectedIds = [];
  }

  function clearPageBackground(): void {
    const page = activePage;
    if (!page) return;
    const previousChildren = page.children;
    const nextChildren = page.children.filter(
      (child) =>
        !(child.type === "Image" && child.props.layer === "background"),
    );
    if (nextChildren.length === previousChildren.length) return;

    executeCommand({
      type: "clear-page-background",
      description: m.template_remove_background(),
      descriptionAr: m.template_remove_background(),
      execute: (doc) => ({
        ...doc,
        pages: getPages(doc).map((currentPage) =>
          currentPage.id === page.id
            ? { ...currentPage, children: nextChildren }
            : currentPage,
        ),
      }),
      undo: (doc) => ({
        ...doc,
        pages: getPages(doc).map((currentPage) =>
          currentPage.id === page.id
            ? { ...currentPage, children: previousChildren }
            : currentPage,
        ),
      }),
    });
    selectedIds = [];
  }

  function moveNodes(updates: { id: string; x: number; y: number }[]): void {
    if (updates.length === 0) return;
    if (liveEdit) {
      for (const update of updates) {
        document = new MoveNodeCommand(update.id, update.x, update.y).execute(
          document,
        );
      }
      return;
    }
    if (updates.length === 1) {
      executeCommand(
        new MoveNodeCommand(updates[0]!.id, updates[0]!.x, updates[0]!.y),
      );
    } else {
      const cmds = updates.map((u) => new MoveNodeCommand(u.id, u.x, u.y));
      executeCommand(
        new BatchCommand(
          cmds,
          m.shared_ui_move_elements(),
          m.shared_ui_move_elements(),
        ),
      );
    }
  }

  function resizeSelected(w: number | string, h?: number | string): void {
    if (selectedIds.length === 0) return;
    if (liveEdit) {
      for (const id of selectedIds) {
        document = new ResizeNodeCommand(id, w, h).execute(document);
      }
      return;
    }
    if (selectedIds.length === 1) {
      executeCommand(new ResizeNodeCommand(selectedIds[0]!, w, h));
    } else {
      const cmds = selectedIds.map((id) => new ResizeNodeCommand(id, w, h));
      executeCommand(
        new BatchCommand(
          cmds,
          m.shared_ui_resize_elements(),
          m.shared_ui_resize_elements(),
        ),
      );
    }
  }

  function beginLiveMove(
    description = m.shared_ui_move_elements(),
    descriptionAr = description,
  ): void {
    if (liveEdit) return;
    liveEdit = {
      docBefore: JSON.stringify(document),
      description,
      descriptionAr,
    };
  }

  function commitLiveMove(): void {
    if (!liveEdit) return;
    const transaction = liveEdit;
    liveEdit = null;
    if (JSON.stringify(document) === transaction.docBefore) return;

    const command = new BatchCommand(
      [],
      transaction.description,
      transaction.descriptionAr,
    );
    undoStack = [
      ...undoStack.slice(-(MAX_UNDO - 1)),
      { cmd: command, docBefore: transaction.docBefore },
    ];
    redoStack = [];
    isDirty = true;
    scheduleAutoSave();
  }

  function deleteSelected(): void {
    if (selectedIds.length === 0) return;
    if (selectedIds.length === 1) {
      executeCommand(new RemoveNodeCommand(selectedIds[0]!));
    } else {
      const cmds = selectedIds.map((id) => new RemoveNodeCommand(id));
      executeCommand(
        new BatchCommand(
          cmds,
          m.shared_ui_delete_multiple_elements(),
          m.shared_ui_delete_multiple_elements(),
        ),
      );
    }
    selectedIds = [];
  }

  function duplicateSelected(): void {
    if (selectedIds.length === 0) return;
    if (selectedIds.length === 1) {
      executeCommand(new DuplicateNodeCommand(selectedIds[0]!));
    } else {
      const cmds = selectedIds.map((id) => new DuplicateNodeCommand(id));
      executeCommand(
        new BatchCommand(
          cmds,
          m.shared_ui_duplicate_elements(),
          m.shared_ui_duplicate_elements(),
        ),
      );
    }
  }

  // ── Viewport ─────────────────────────────────────────────

  function setZoom(zoom: number): void {
    viewport = { ...viewport, zoom: clampZoom(zoom) };
  }

  function zoomIn(): void {
    setZoom(viewport.zoom + 0.1);
  }

  function zoomOut(): void {
    setZoom(viewport.zoom - 0.1);
  }

  function zoomToFit(containerWidth: number, containerHeight: number): void {
    if (!activePage) return;
    const setup = document.meta.pageSetup;
    const pageW = getEffectivePageWidth(setup);
    const pageH = getEffectivePageHeight(setup);
    const rulerInset = rulersVisible ? 24 : 0;
    const usableW = Math.max(200, containerWidth - rulerInset - 56);
    const usableH = Math.max(200, containerHeight - rulerInset - 56);
    const zoom = calcZoomToFit(pageW, pageH, usableW, usableH);
    viewport = { ...viewport, zoom: clampZoom(zoom), panX: 0, panY: 0 };
  }

  function setPan(x: number, y: number): void {
    viewport = { ...viewport, panX: x, panY: y };
  }

  function setViewport(zoom: number, panX: number, panY: number): void {
    viewport = { ...viewport, zoom: clampZoom(zoom), panX, panY };
  }

  function updatePageSetup(updates: Partial<PageSetup>): void {
    const previous = { ...document.meta.pageSetup };
    const next = { ...previous, ...updates };
    executeCommand({
      type: "update-page-setup",
      description: m.shared_ui_update_page_setup(),
      descriptionAr: m.shared_ui_update_page_setup(),
      execute: (doc) => ({
        ...doc,
        meta: { ...doc.meta, pageSetup: next },
      }),
      undo: (doc) => ({
        ...doc,
        meta: { ...doc.meta, pageSetup: previous },
      }),
    });
  }

  // ── FloppyDisk ─────────────────────────────────────────────────

  function markSaved(snapshot = JSON.stringify(document)): void {
    savedSnapshot = snapshot;
    isDirty = JSON.stringify(document) !== savedSnapshot;
    if (isDirty) scheduleAutoSave();
  }

  function setAutoSaveCallback(cb: (doc: TemplateDocument) => void): void {
    onAutoSave = cb;
  }

  function scheduleAutoSave(): void {
    if (autoSaveTimer) clearTimeout(autoSaveTimer);
    autoSaveTimer = setTimeout(() => {
      if (isDirty && onAutoSave) {
        onAutoSave(document);
      }
    }, 30_000); // 30 seconds
  }

  // ── Grid Cache ─────────────────────────────────────────

  function updateNodeLayout(nodeId: string, layout: NodeLayoutInfo): void {
    const newMap = new Map(nodeLayouts);
    newMap.set(nodeId, layout);
    nodeLayouts = newMap;
  }

  function getNodeBounds(nodeId: string): BoundingBox | undefined {
    return nodeLayouts.get(nodeId)?.bounds;
  }

  // ── Layer & Tree Helpers ─────────────────────────────────

  function getNodePositionMm(
    node: TemplateNode,
    setup: PageSetup,
  ): BoundingBox {
    const pos = (node as any)?.position ?? (node as any)?.props?.position ?? {};
    const x = Number(pos.x) || 0;
    const y = Number(pos.y) || 0;
    const width =
      typeof pos.width === "string" && pos.width.endsWith("%")
        ? (parseFloat(pos.width) / 100) * (setup.width ?? 210)
        : Number(pos.width) || 50;
    const height =
      typeof pos.height === "string" && pos.height.endsWith("%")
        ? (parseFloat(pos.height) / 100) * (setup.height ?? 297)
        : Number(pos.height) || 20;
    return { x, y, width, height };
  }

  function buildPageBoundsMap(
    page: PageNode,
    setup: PageSetup,
  ): Map<string, BoundingBox> {
    const map = new Map<string, BoundingBox>();
    const walk = (n: TemplateNode, offsetX = 0, offsetY = 0) => {
      const local = getNodePositionMm(n, setup);
      const absBox: BoundingBox = {
        x: local.x + offsetX,
        y: local.y + offsetY,
        width: local.width,
        height: local.height,
      };
      map.set(n.id, absBox);
      if (isContainerNode(n)) {
        for (const child of n.children) walk(child, absBox.x, absBox.y);
      }
    };
    for (const child of page.children) walk(child, 0, 0);
    return map;
  }

  function getAncestorOffsetMm(nodeId: string): { x: number; y: number } {
    if (!activePage) return { x: 0, y: 0 };
    let offsetX = 0;
    let offsetY = 0;
    let loc = findParentInPage(activePage, nodeId);
    while (loc && loc.parent.type !== "Page") {
      const pPos =
        (loc.parent as any)?.position ?? (loc.parent as any)?.props?.position;
      if (pPos) {
        offsetX += Number(pPos.x) || 0;
        offsetY += Number(pPos.y) || 0;
      }
      loc = findParentInPage(activePage, loc.parent.id);
    }
    return { x: offsetX, y: offsetY };
  }

  function collectNodeIds(node: TemplateNode, out: Set<string>): void {
    out.add(node.id);
    if (isContainerNode(node)) {
      for (const child of node.children) collectNodeIds(child, out);
    }
  }

  function findNodeInPage(
    node: TemplateNode,
    targetId: string,
  ): TemplateNode | null {
    if (node.id === targetId) return node;
    if (isContainerNode(node)) {
      for (const child of node.children) {
        const found = findNodeInPage(child, targetId);
        if (found) return found;
      }
    }
    return null;
  }

  function findParentInPage(
    container: PageNode | TemplateNode,
    targetId: string,
  ): {
    parent: (PageNode | TemplateNode) & { children: TemplateNode[] };
    index: number;
  } | null {
    if (!isContainerNode(container)) return null;
    const idx = container.children.findIndex((c) => c.id === targetId);
    if (idx !== -1) {
      return { parent: container as any, index: idx };
    }
    for (const child of container.children) {
      const found = findParentInPage(child, targetId);
      if (found) return found;
    }
    return null;
  }

  function isDescendantNode(root: TemplateNode, targetId: string): boolean {
    if (root.id === targetId) return true;
    if (!isContainerNode(root)) return false;
    return root.children.some((c) => isDescendantNode(c, targetId));
  }

  function getAbsolutePosMm(
    node: TemplateNode,
    targetId: string,
    setup: PageSetup,
    accX = 0,
    accY = 0,
  ): { x: number; y: number } | null {
    if (node.id === targetId) {
      const box = getNodePositionMm(node, setup);
      return { x: accX + box.x, y: accY + box.y };
    }
    if (!isContainerNode(node)) return null;
    const isRootPage = node.type === "Page";
    const box = isRootPage ? { x: 0, y: 0 } : getNodePositionMm(node, setup);
    for (const child of node.children) {
      const found = getAbsolutePosMm(
        child,
        targetId,
        setup,
        accX + box.x,
        accY + box.y,
      );
      if (found) return found;
    }
    return null;
  }

  function setNodePositionMm(
    node: TemplateNode,
    x: number,
    y: number,
  ): TemplateNode {
    if (
      "props" in node &&
      node.props &&
      "position" in node.props &&
      (node.props as any).position
    ) {
      return {
        ...node,
        props: {
          ...(node.props as any),
          position: { ...(node.props as any).position, x, y },
        },
      } as TemplateNode;
    }
    return {
      ...node,
      position: { ...((node as any).position ?? {}), x, y },
    } as unknown as TemplateNode;
  }

  function replaceChildrenInPage(
    node: PageNode,
    parentId: string,
    newChildren: TemplateNode[],
  ): PageNode {
    const walk = (current: TemplateNode): TemplateNode => {
      if (current.id === parentId && isContainerNode(current)) {
        return { ...current, children: newChildren } as TemplateNode;
      }
      if (!isContainerNode(current)) return current;
      return {
        ...current,
        children: current.children.map(walk),
      } as TemplateNode;
    };
    return walk(node) as PageNode;
  }

  function reorderSelectedInParent(
    mode: "front" | "forward" | "backward" | "back",
  ): void {
    if (selectedIds.length === 0 || !activePage) return;
    const page = activePage;
    const loc = findParentInPage(page, selectedIds[0]!);
    if (!loc) return;

    const parent = loc.parent;
    const selectedSet = new Set(selectedIds);
    const newChildren = [...parent.children];
    let changed = false;

    if (mode === "front" || mode === "back") {
      const moved = newChildren.filter((c) => selectedSet.has(c.id));
      const rest = newChildren.filter((c) => !selectedSet.has(c.id));
      if (moved.length === 0) return;
      const ordered =
        mode === "front" ? [...rest, ...moved] : [...moved, ...rest];
      changed = ordered.some((c, i) => c.id !== parent.children[i]?.id);
      if (!changed) return;
      newChildren.splice(0, newChildren.length, ...ordered);
    } else if (mode === "forward") {
      for (let i = newChildren.length - 2; i >= 0; i--) {
        if (
          selectedSet.has(newChildren[i]!.id) &&
          !selectedSet.has(newChildren[i + 1]!.id)
        ) {
          const tmp = newChildren[i]!;
          newChildren[i] = newChildren[i + 1]!;
          newChildren[i + 1] = tmp;
          changed = true;
        }
      }
      if (!changed) return;
    } else {
      for (let i = 1; i < newChildren.length; i++) {
        if (
          selectedSet.has(newChildren[i]!.id) &&
          !selectedSet.has(newChildren[i - 1]!.id)
        ) {
          const tmp = newChildren[i]!;
          newChildren[i] = newChildren[i - 1]!;
          newChildren[i - 1] = tmp;
          changed = true;
        }
      }
      if (!changed) return;
    }

    const prevPages = getPages(document);
    const nextPage = replaceChildrenInPage(page, parent.id, newChildren);
    const nextPages = prevPages.map((pg) =>
      pg.id === page.id ? nextPage : pg,
    );

    const desc =
      mode === "front" || mode === "forward"
        ? m.shared_ui_bring_elements_to_front()
        : m.shared_ui_send_elements_to_back();

    executeCommand({
      type: "reorder",
      description: desc,
      descriptionAr: desc,
      execute: (doc) => ({ ...doc, pages: nextPages, root: nextPages[0] }),
      undo: (doc) => ({ ...doc, pages: prevPages, root: prevPages[0] }),
    } as EditorCommand);
  }

  // ── Cleanup ──────────────────────────────────────────────

  function loadDocument(doc: TemplateDocument): void {
    if (autoSaveTimer) clearTimeout(autoSaveTimer);
    autoSaveTimer = null;
    document = doc;
    savedSnapshot = JSON.stringify(doc);
    isDirty = false;
    liveEdit = null;
    selectedIds = [];
    activeGroupId = null;
    editingNodeId = null;
    activePageIndex = 0;
    undoStack = [];
    redoStack = [];
  }

  function destroy(): void {
    if (autoSaveTimer) clearTimeout(autoSaveTimer);
  }

  // ── Public API ───────────────────────────────────────────

  return {
    // State (readonly reactive)
    get document() {
      return document;
    },
    get pages() {
      return pages;
    },
    get activePage() {
      return activePage;
    },
    get activePageIndex() {
      return activePageIndex;
    },
    get editingNodeId() {
      return editingNodeId;
    },
    set editingNodeId(id: string | null) {
      editingNodeId = id;
    },
    get selectedIds() {
      return selectedIds;
    },
    get activeGroupId() {
      return activeGroupId;
    },
    get selectedNode() {
      return selectedNode;
    },
    get selectedNodes() {
      return selectedNodes;
    },
    get isDirty() {
      return isDirty;
    },
    get canUndo() {
      return canUndo;
    },
    get canRedo() {
      return canRedo;
    },
    get viewport() {
      return viewport;
    },
    get zoomPercent() {
      return zoomPercent;
    },
    get pageCount() {
      return pageCount;
    },
    get activeTool() {
      return activeTool;
    },
    get editorMode() {
      return editorMode;
    },
    get gridVisible() {
      return gridVisible;
    },
    get gridSize() {
      return gridSize;
    },
    get snapEnabled() {
      return snapEnabled;
    },
    get rulersVisible() {
      return rulersVisible;
    },
    get guidesVisible() {
      return guidesVisible;
    },
    get nodeLayouts() {
      return nodeLayouts;
    },
    get undoHistory() {
      return undoStack.map((e) => e.cmd.description);
    },
    get commandHistory() {
      return commandHistory;
    },
    get historyIndex() {
      return historyIndex;
    },
    get activeRailPanel() {
      return activeRailPanel;
    },
    get flyoutWidth() {
      return flyoutWidth;
    },

    // Setters
    set activeTool(t: EditorTool) {
      activeTool = t;
    },
    set editorMode(m: EditorMode) {
      editorMode = m;
    },
    set gridVisible(v: boolean) {
      gridVisible = v;
    },
    set gridSize(s: number) {
      gridSize = s;
    },
    set snapEnabled(v: boolean) {
      snapEnabled = v;
    },
    set rulersVisible(v: boolean) {
      rulersVisible = v;
    },
    set guidesVisible(v: boolean) {
      guidesVisible = v;
    },
    set activeRailPanel(p: RailPanel) {
      activeRailPanel = p;
    },
    set flyoutWidth(w: number) {
      flyoutWidth = Math.max(280, Math.min(480, w));
    },
    toggleRailPanel(panel: string) {
      if (activeRailPanel === panel) {
        activeRailPanel = null;
      } else {
        activeRailPanel = panel as RailPanel;
      }
    },

    // Commands
    executeCommand,
    undo,
    redo,
    jumpToHistoryIndex(targetIndex: number) {
      // Jump to a specific point in the unified history
      // targetIndex = -1 means initial state, 0 = after first command, etc.
      const currentIdx = undoStack.length - 1;
      if (targetIndex === currentIdx) return;

      if (targetIndex < currentIdx) {
        // Undo multiple times
        const steps = currentIdx - targetIndex;
        for (let i = 0; i < steps; i++) undo();
      } else {
        // Redo multiple times
        const steps = targetIndex - currentIdx;
        for (let i = 0; i < steps; i++) redo();
      }
    },

    // Selection
    select,
    selectAll,
    clearSelection,

    // Pages
    setActivePage,
    addPage,
    duplicatePage,
    movePage,
    moveNodesToPage,
    removePage,

    // Nodes
    addElement,
    updateSelectedProps,
    updateNodeProps,
    addAsset,
    setPageBackground,
    clearPageBackground,
    moveNodes,
    resizeSelected,
    beginLiveMove,
    deleteSelected,
    duplicateSelected,
    commitLiveMove,

    // Layer ordering & grouping
    bringToFront() {
      reorderSelectedInParent("front");
    },
    bringForward() {
      reorderSelectedInParent("forward");
    },
    sendBackward() {
      reorderSelectedInParent("backward");
    },
    sendToBack() {
      reorderSelectedInParent("back");
    },
    groupSelected() {
      if (selectedIds.length < 2 || !activePage) return;
      const page = activePage;
      const targetIds = [...new Set(selectedIds)].filter((id) => {
        const n = findNode(document, id);
        return n && n.type !== "Page" && !n.locked;
      });
      if (targetIds.length < 2) return;
      const layouts = buildPageBoundsMap(page, document.meta.pageSetup);
      const beforeIds = new Set<string>();
      collectNodeIds(page, beforeIds);
      const nextDoc = groupNodes(document, targetIds, layouts);
      const nextPage = getPages(nextDoc).find((pg) => pg.id === page.id);
      if (!nextPage) return;
      let createdGroupId: string | null = null;
      const afterIds = new Set<string>();
      collectNodeIds(nextPage, afterIds);
      for (const id of afterIds) {
        if (!beforeIds.has(id)) {
          createdGroupId = id;
          break;
        }
      }
      if (!createdGroupId) return;
      const prevSelection = [...selectedIds];
      const prevDoc = document;
      const newGroupId = createdGroupId;
      executeCommand({
        type: "group",
        description: m.template_action_group(),
        descriptionAr: m.template_action_group(),
        execute: () => {
          selectedIds = [newGroupId];
          activeGroupId = null;
          return nextDoc;
        },
        undo: () => {
          selectedIds = prevSelection;
          activeGroupId = null;
          return prevDoc;
        },
      } as EditorCommand);
    },
    ungroupSelected() {
      if (selectedIds.length !== 1 || !activePage) return;
      const page = activePage;
      let groupId = selectedIds[0]!;
      let target = findNode(document, groupId);
      if (!target) return;
      if (!isContainerNode(target)) {
        const loc = findParentInPage(page, groupId);
        if (
          loc &&
          loc.parent.type === "Frame" &&
          (loc.parent.name === "Group" || loc.parent.id.startsWith("group_"))
        ) {
          groupId = loc.parent.id;
          target = loc.parent;
        } else {
          return;
        }
      }
      const childIds = target.children.map((c) => c.id);
      const layouts = buildPageBoundsMap(page, document.meta.pageSetup);
      const nextDoc = ungroupNode(document, groupId, layouts);
      const prevDoc = document;
      const resolvedGroupId = groupId;
      executeCommand({
        type: "ungroup",
        description: m.template_action_ungroup(),
        descriptionAr: m.template_action_ungroup(),
        execute: () => {
          selectedIds = childIds;
          activeGroupId = null;
          return nextDoc;
        },
        undo: () => {
          selectedIds = [resolvedGroupId];
          activeGroupId = null;
          return prevDoc;
        },
      } as EditorCommand);
    },
    enterGroup(groupId: string) {
      activeGroupId = groupId;
    },
    applyFrameLayout(frameId: string, propUpdates: Record<string, unknown>) {
      const frame = findNode(document, frameId);
      if (!frame || frame.type !== "Frame" || !isContainerNode(frame)) return;
      const children = frame.children;
      const currentProps = ("props" in frame ? (frame.props as any) : {}) || {};
      const nextProps = { ...currentProps, ...propUpdates, freeLayout: false };

      const cmds: EditorCommand[] = [
        new UpdatePropsCommand(
          frameId,
          { ...propUpdates, freeLayout: false },
          frame.name,
        ),
      ];

      if (children.length > 0) {
        const round1 = (v: number) => Math.round(v * 10) / 10;
        const setup = document.meta.pageSetup;
        const framePos = (frame as any).position ??
          currentProps.position ?? { x: 0, y: 0, width: 80, height: 30 };
        let frameW = Number(framePos.width) || 80;
        let frameH = Number(framePos.height) || 30;

        const isHoriz = nextProps.layout === "horizontal";
        const gap = Math.max(0, Number(nextProps.gap) || 0);
        const padObj =
          typeof nextProps.padding === "number"
            ? {
                top: nextProps.padding,
                right: nextProps.padding,
                bottom: nextProps.padding,
                left: nextProps.padding,
              }
            : nextProps.padding || { top: 0, right: 0, bottom: 0, left: 0 };
        const padTop = Math.max(0, Number(padObj.top) || 0);
        const padRight = Math.max(0, Number(padObj.right) || 0);
        const padBottom = Math.max(0, Number(padObj.bottom) || 0);
        const padLeft = Math.max(0, Number(padObj.left) || 0);

        const items = children.map((child) => {
          const box = getNodePositionMm(child, setup);
          return {
            id: child.id,
            w: box.width,
            h: box.height,
          };
        });

        let innerW = Math.max(10, frameW - padLeft - padRight);
        let innerH = Math.max(10, frameH - padTop - padBottom);
        const wrap = nextProps.wrap === true;
        const alignment = (nextProps.alignment as string) || "start";
        const crossAlign = (nextProps.crossAlignment as string) || "stretch";

        // Partition into lines (single line when !wrap, multi-line when wrap)
        const lines: Array<typeof items> = [];
        if (!wrap) {
          lines.push(items);
          const totalMain = items.reduce(
            (s, it) => s + (isHoriz ? it.w : it.h),
            0,
          );
          const totalGaps = Math.max(0, items.length - 1) * gap;
          const maxCross = Math.max(
            ...items.map((it) => (isHoriz ? it.h : it.w)),
            0,
          );
          if (isHoriz) {
            if (totalMain + totalGaps > innerW) {
              innerW = totalMain + totalGaps;
              frameW = round1(innerW + padLeft + padRight);
            }
            if (maxCross > innerH) {
              innerH = maxCross;
              frameH = round1(innerH + padTop + padBottom);
            }
          } else {
            if (totalMain + totalGaps > innerH) {
              innerH = totalMain + totalGaps;
              frameH = round1(innerH + padTop + padBottom);
            }
            if (maxCross > innerW) {
              innerW = maxCross;
              frameW = round1(innerW + padLeft + padRight);
            }
          }
        } else {
          const maxLineMain = isHoriz ? innerW : innerH;
          let currentLine: typeof items = [];
          let currentMain = 0;
          for (const it of items) {
            const mSize = isHoriz ? it.w : it.h;
            const needed =
              currentLine.length > 0 ? currentMain + gap + mSize : mSize;
            if (currentLine.length > 0 && needed > maxLineMain) {
              lines.push(currentLine);
              currentLine = [it];
              currentMain = mSize;
            } else {
              currentLine.push(it);
              currentMain = needed;
            }
          }
          if (currentLine.length > 0) lines.push(currentLine);

          const totalCrossNeeded =
            lines.reduce(
              (sum, ln) =>
                sum + Math.max(...ln.map((it) => (isHoriz ? it.h : it.w)), 0),
              0,
            ) +
            Math.max(0, lines.length - 1) * gap;
          if (isHoriz && totalCrossNeeded > innerH) {
            innerH = totalCrossNeeded;
            frameH = round1(innerH + padTop + padBottom);
          } else if (!isHoriz && totalCrossNeeded > innerW) {
            innerW = totalCrossNeeded;
            frameW = round1(innerW + padLeft + padRight);
          }
        }

        if (
          frameW !== Number(framePos.width) ||
          frameH !== Number(framePos.height)
        ) {
          cmds.push(new ResizeNodeCommand(frameId, frameW, frameH));
        }

        const availMain = isHoriz ? innerW : innerH;
        let crossCursor = 0;
        for (const line of lines) {
          const lineMain = line.reduce(
            (s, it) => s + (isHoriz ? it.w : it.h),
            0,
          );
          const lineGaps = Math.max(0, line.length - 1) * gap;
          const freeSpace = Math.max(0, availMain - lineMain - lineGaps);
          const lineCross =
            lines.length === 1
              ? isHoriz
                ? innerH
                : innerW
              : Math.max(...line.map((it) => (isHoriz ? it.h : it.w)), 0);

          let mainCursor = 0;
          let stepGap = gap;
          if (alignment === "center") {
            mainCursor = freeSpace / 2;
          } else if (alignment === "end") {
            mainCursor = freeSpace;
          } else if (alignment === "space-between" && line.length > 1) {
            stepGap = gap + freeSpace / (line.length - 1);
          } else if (alignment === "space-around" && line.length > 0) {
            const around = freeSpace / line.length;
            mainCursor = around / 2;
            stepGap = gap + around;
          }

          for (const it of line) {
            const mSize = isHoriz ? it.w : it.h;
            const cSize = isHoriz ? it.h : it.w;
            let cOffset = 0;
            if (crossAlign === "center") {
              cOffset = (lineCross - cSize) / 2;
            } else if (crossAlign === "end") {
              cOffset = lineCross - cSize;
            }

            const targetX = round1(
              padLeft + (isHoriz ? mainCursor : crossCursor + cOffset),
            );
            const targetY = round1(
              padTop + (isHoriz ? crossCursor + cOffset : mainCursor),
            );
            cmds.push(new MoveNodeCommand(it.id, targetX, targetY));
            mainCursor += mSize + stepGap;
          }
          crossCursor += lineCross + gap;
        }
      }

      executeCommand(
        new BatchCommand(
          cmds,
          m.template_action_group(),
          m.template_action_group(),
        ),
      );
    },
    getEnclosingGroupId(nodeId: string): string | null {
      if (!activePage) return null;
      const loc = findParentInPage(activePage, nodeId);
      if (
        loc &&
        loc.parent.type === "Frame" &&
        (loc.parent.name === "Group" || loc.parent.id.startsWith("group_"))
      ) {
        return loc.parent.id;
      }
      return null;
    },
    getAncestorOffsetMm,
    moveLayer(
      sourceId: string,
      targetId: string,
      placement: "before" | "after" | "inside",
    ) {
      if (!activePage || sourceId === targetId) return;
      const page = activePage;
      const sourceNode = findNode(document, sourceId);
      const targetNode = findNode(document, targetId);
      if (!sourceNode || !targetNode) return;
      if (isDescendantNode(sourceNode, targetId)) return;

      const sourceLoc = findParentInPage(page, sourceId);
      if (!sourceLoc) return;

      const destParentId =
        placement === "inside" && isContainerNode(targetNode)
          ? targetNode.id
          : findParentInPage(page, targetId)?.parent.id;
      if (!destParentId) return;

      // Preserve visual position on canvas when moving across parents
      let movedNode = sourceNode;
      if (sourceLoc.parent.id !== destParentId) {
        const absSource = getAbsolutePosMm(
          page,
          sourceId,
          document.meta.pageSetup,
        );
        const absDestParent =
          destParentId === page.id
            ? { x: 0, y: 0 }
            : getAbsolutePosMm(page, destParentId, document.meta.pageSetup);
        if (absSource && absDestParent) {
          movedNode = setNodePositionMm(
            sourceNode,
            Math.round((absSource.x - absDestParent.x) * 100) / 100,
            Math.round((absSource.y - absDestParent.y) * 100) / 100,
          );
        }
      }

      // 1. Remove from source parent
      let nextPage = replaceChildrenInPage(
        page,
        sourceLoc.parent.id,
        sourceLoc.parent.children.filter((c) => c.id !== sourceId),
      );

      // 2. Insert into destination parent
      const destParent =
        destParentId === nextPage.id
          ? nextPage
          : (findNodeInPage(nextPage, destParentId) as any);
      if (!destParent || !Array.isArray(destParent.children)) return;

      const destChildren = [...destParent.children];
      if (placement === "inside") {
        // Put on top of container's stack (end of children array)
        destChildren.push(movedNode);
      } else {
        const targetIdx = destChildren.findIndex((c) => c.id === targetId);
        if (targetIdx === -1) return;
        // LayersPanel displays children in reverse order (top = highest index):
        // "before" (above in panel) = higher z-index = targetIdx + 1
        // "after" (below in panel) = lower z-index = targetIdx
        const insertIdx = placement === "before" ? targetIdx + 1 : targetIdx;
        destChildren.splice(insertIdx, 0, movedNode);
      }

      nextPage = replaceChildrenInPage(nextPage, destParentId, destChildren);
      const prevPages = getPages(document);
      const nextPages = prevPages.map((pg) =>
        pg.id === page.id ? nextPage : pg,
      );

      executeCommand({
        type: "reorder",
        description: m.shared_ui_move_element(),
        descriptionAr: m.shared_ui_move_element(),
        execute: (doc) => ({ ...doc, pages: nextPages, root: nextPages[0] }),
        undo: (doc) => ({ ...doc, pages: prevPages, root: prevPages[0] }),
      } as EditorCommand);
      selectedIds = [sourceId];
    },

    // Viewport
    setZoom,
    zoomIn,
    zoomOut,
    zoomToFit,
    setPan,
    setViewport,
    updatePageSetup,

    // FloppyDisk
    markSaved,
    setAutoSaveCallback,

    // Grid
    updateNodeLayout,
    getNodeBounds,

    // Load
    loadDocument,
    discardChanges() {
      loadDocument(JSON.parse(savedSnapshot) as TemplateDocument);
    },
    restoreDraft(draftDoc: TemplateDocument) {
      document = draftDoc;
      isDirty = JSON.stringify(draftDoc) !== savedSnapshot;
      liveEdit = null;
      selectedIds = [];
      activePageIndex = 0;
    },
    replaceDocument(doc: TemplateDocument) {
      if (liveEdit) commitLiveMove();
      const previous = document;
      executeCommand({
        type: "replace-document",
        description: m.template_ai_apply_design(),
        descriptionAr: m.template_ai_apply_design(),
        execute: () => doc,
        undo: () => previous,
      });
      selectedIds = [];
      activePageIndex = 0;
    },

    // Cleanup
    destroy,

    // Schema
    get systemSchemas() {
      return systemSchemas;
    },
    setSystemSchemas(schemas: Record<string, any>) {
      systemSchemas = schemas;
    },
  };
}

// ── Export type ───────────────────────────────────────────────

export type EditorStore = ReturnType<typeof createEditorStore>;

// ── Helpers ──────────────────────────────────────────────────

function getEffectivePageWidth(setup: PageSetup): number {
  const size = getEffectivePageDimensions(setup);
  return setup.orientation === "landscape" ? size.height : size.width;
}

function getEffectivePageHeight(setup: PageSetup): number {
  const size = getEffectivePageDimensions(setup);
  return setup.orientation === "landscape" ? size.width : size.height;
}

function getEffectivePageDimensions(setup: PageSetup): {
  width: number;
  height: number;
} {
  const sizes: Record<string, { width: number; height: number }> = {
    A4: { width: 210, height: 297 },
    A3: { width: 297, height: 420 },
    A5: { width: 148, height: 210 },
    Letter: { width: 216, height: 279 },
    Legal: { width: 216, height: 356 },
    ID_CARD: { width: 53.98, height: 85.6 },
    BADGE: { width: 54, height: 86 },
  };
  const size =
    setup.size === "Custom"
      ? { width: setup.width ?? 210, height: setup.height ?? 297 }
      : (sizes[setup.size] ?? { width: 210, height: 297 });
  return size;
}

function createDefaultNode(
  type: string,
  overrides: Record<string, unknown> = {},
): TemplateNode {
  const id = generateNodeId(type.toLowerCase());
  const base = { id, name: type, visible: true, locked: false };

  switch (type) {
    case "Text":
      return {
        ...base,
        type: "Text",
        props: {
          content: m.template_text_new(),
          fontSize: 14,
          fontFamily: "IBM Plex Sans Arabic",
          fontWeight: "400",
          color: "#000000",
          textAlign: "start",
          ...overrides,
        },
        position: { x: 10, y: 10, width: 80, height: 20 },
        positionMode: "absolute",
      } as any;

    case "Image":
      return {
        ...base,
        type: "Image",
        props: {
          src: "",
          fit: "contain",
          ...overrides,
        },
        position: { x: 10, y: 10, width: 50, height: 50 },
        positionMode: "absolute",
      } as any;

    case "Shape":
      return {
        ...base,
        type: "Shape",
        props: {
          shape: "rectangle",
          fillColor: "#e2e8f0",
          strokeColor: "#94a3b8",
          strokeWidth: 1,
          borderRadius: 2,
          ...overrides,
        },
        position: { x: 10, y: 10, width: 60, height: 40 },
        positionMode: "absolute",
      } as any;

    case "Frame":
      return {
        ...base,
        type: "Frame",
        children: [],
        position: { x: 10, y: 10, width: "100%", height: 50 },
        positionMode: "absolute",
        props: { layout: "flex", direction: "row", gap: 2, ...overrides },
      } as any;

    case "Barcode":
      return {
        ...base,
        type: "Barcode",
        props: {
          data: "{{id}}",
          format: "Code128",
          height: 12,
          showText: true,
          ...overrides,
        },
        position: { x: 10, y: 10, width: 60, height: 20 },
        positionMode: "absolute",
      } as any;

    case "QRCode":
      return {
        ...base,
        type: "QRCode",
        props: {
          data: "{{id}}",
          size: 25,
          errorCorrection: "M",
          ...overrides,
        },
        position: { x: 10, y: 10, width: 25, height: 25 },
        positionMode: "absolute",
      } as any;

    case "Separator":
      return {
        ...base,
        type: "Separator",
        props: {
          direction: "horizontal",
          thickness: 0.5,
          color: "#d1d5db",
          ...overrides,
        },
        position: { x: 10, y: 10, width: "100%" },
        positionMode: "absolute",
      } as any;

    case "Table":
      return {
        ...base,
        type: "Table",
        props: {
          columns: [
            {
              key: "col1",
              header: m.template_table_col1(),
              headerAr: m.template_table_col1(),
              width: 50,
            },
            {
              key: "col2",
              header: m.template_table_col2(),
              headerAr: m.template_table_col2(),
              width: 50,
            },
          ],
          rows: [],
          headerStyle: {},
          cellStyle: {},
          ...overrides,
        },
        position: { x: 10, y: 10, width: "100%", height: 40 },
        positionMode: "absolute",
      } as any;

    case "Grid":
      return {
        ...base,
        type: "Grid",
        children: [],
        props: { columns: ["1fr", "1fr"], gap: 4, ...overrides },
        position: { x: 10, y: 10, width: "100%", height: 50 },
        positionMode: "absolute",
      } as any;

    case "Repeater":
      return {
        ...base,
        type: "Repeater",
        children: [],
        props: {
          dataSource: "items",
          itemVariable: "item",
          indexVariable: "index",
          layout: "vertical",
          gap: 2,
          ...overrides,
        },
        position: { x: 10, y: 10, width: "100%", height: 60 },
        positionMode: "flow",
      } as any;

    case "Conditional":
      return {
        ...base,
        type: "Conditional",
        children: [],
        props: { condition: "status == 'active'", ...overrides },
        position: { x: 10, y: 10, width: "100%", height: 30 },
        positionMode: "flow",
      } as any;

    case "ComponentRef":
      return {
        ...base,
        type: "ComponentRef",
        props: { componentId: "", ...overrides },
        position: { x: 10, y: 10, width: "100%", height: 30 },
        positionMode: "flow",
      } as any;

    case "PageBreak":
      return { ...base, type: "PageBreak", ...overrides } as any;

    case "Header":
      return {
        ...base,
        type: "Header",
        props: { height: 20, ...overrides },
        children: [],
        positionMode: "flow",
      } as any;

    case "Footer":
      return {
        ...base,
        type: "Footer",
        props: { height: 15, showPageNumber: true, ...overrides },
        children: [],
        positionMode: "flow",
      } as any;

    case "Watermark":
      return {
        ...base,
        type: "Watermark",
        props: {
          watermarkType: "text",
          text: "DRAFT",
          opacity: 0.15,
          rotation: -35,
          fontSize: 48,
          ...overrides,
        },
        positionMode: "absolute",
      } as any;

    case "Spacer":
      return {
        ...base,
        type: "Spacer",
        props: { height: 10, ...overrides },
        positionMode: "flow",
      } as any;

    default:
      return {
        ...base,
        type: "Frame",
        children: [],
        position: { x: 10, y: 10, width: 60, height: 40 },
        positionMode: "absolute",
        ...overrides,
      } as any;
  }
}
