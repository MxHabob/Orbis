<script lang="ts">
import * as m from "$lib/paraglide/messages";
/**
 * LayersPanel — Tree view of document elements with drag-and-drop reordering and grouping.
 * Shows the hierarchy of the active page in top-to-bottom visual z-order.
 */
import type { EditorStore } from "../stores/editor-store.svelte";
import type { TemplateNode } from "@docforge/core";
import { isContainerNode } from "@docforge/core";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import {
  CheckBox,
  CheckSquare,
  ChevronDown,
  ChevronRight,
  DocumentPage,
  Eye,
  EyeSlash,
  Grid,
  H1,
  Hashtag,
  Lock,
  Minus,
  Photo,
  Plus,
} from "@orbis/icons";

let {
  store,
}: {
  store: EditorStore;
} = $props();

// Collapsed state for tree nodes
let collapsed = $state<Set<string>>(new Set());

// Drag-and-drop state
let draggingId = $state<string | null>(null);
let dropTarget = $state<{
  id: string;
  placement: "before" | "after" | "inside";
} | null>(null);

function clearDragState() {
  draggingId = null;
  dropTarget = null;
}

function handleDragStart(event: DragEvent, nodeId: string) {
  draggingId = nodeId;
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData("text/plain", nodeId);
  }
}

function handleDragOver(
  event: DragEvent,
  node: TemplateNode,
  isContainer: boolean,
) {
  if (!draggingId || draggingId === node.id) return;
  event.preventDefault();
  if (event.dataTransfer) event.dataTransfer.dropEffect = "move";

  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
  const ratio = (event.clientY - rect.top) / Math.max(rect.height, 1);

  let placement: "before" | "after" | "inside";
  if (isContainer && ratio >= 0.25 && ratio <= 0.75) {
    placement = "inside";
  } else if (ratio < 0.5) {
    placement = "before";
  } else {
    placement = "after";
  }

  dropTarget = { id: node.id, placement };
}

function handleDrop(event: DragEvent, targetNode: TemplateNode) {
  event.preventDefault();
  const sourceId = draggingId ?? event.dataTransfer?.getData("text/plain");
  const target = dropTarget;
  clearDragState();
  if (!sourceId || !target || sourceId === targetNode.id) return;

  store.moveLayer(sourceId, targetNode.id, target.placement);
  if (target.placement === "inside" && collapsed.has(targetNode.id)) {
    toggleCollapse(targetNode.id);
  }
}

const canGroup = $derived(store.selectedIds.length >= 2);
const canUngroup = $derived(
  store.selectedIds.length === 1 &&
    store.selectedNode != null &&
    isContainerNode(store.selectedNode),
);

function toggleCollapse(id: string) {
  const next = new Set(collapsed);
  if (next.has(id)) next.delete(id);
  else next.add(id);
  collapsed = next;
}

function getIcon(type: string) {
  switch (type) {
    case "Text":
      return H1;
    case "Image":
      return Photo;
    case "Shape":
      return CheckBox;
    case "Frame":
    case "Grid":
      return Grid;
    case "Table":
      return Grid;
    case "Barcode":
      return Hashtag;
    case "QRCode":
      return CheckSquare;
    case "Separator":
      return Minus;
    default:
      return DocumentPage;
  }
}

let search = $state("");
const filter = $derived(search.trim().toLocaleLowerCase());

function matches(node: TemplateNode): boolean {
  if (!filter) return true;
  if (
    [node.name, node.id, node.type].some((value) =>
      value?.toLocaleLowerCase().includes(filter),
    )
  ) {
    return true;
  }
  return isContainerNode(node) && node.children.some(matches);
}
</script>

<div class="flex flex-col h-full text-start">
  <!-- Header -->
  <div class="px-3 py-2.5 border-b border-border flex items-center gap-2">
    <Input type="search" class="h-8" aria-label={m.common_header_search()} placeholder={m.common_header_search()} bind:value={search} />
    <div class="flex items-center gap-1 shrink-0">
      {#if canGroup}
        <Button
          variant="ghost"
          size="xs"
          class="h-7 px-2 text-[11px]"
          title={`${m.template_action_group()} (Ctrl+G)`}
          onclick={() => store.groupSelected()}
        >
          {m.template_action_group()}
        </Button>
      {:else if canUngroup}
        <Button
          variant="ghost"
          size="xs"
          class="h-7 px-2 text-[11px]"
          title={`${m.template_action_ungroup()} (Ctrl+Shift+G)`}
          onclick={() => store.ungroupSelected()}
        >
          {m.template_action_ungroup()}
        </Button>
      {/if}
      <span class="text-[11px] text-muted-foreground">
        {store.activePageIndex + 1}/{store.pageCount}
      </span>
      <Button variant="ghost" size="icon-sm" aria-label={m.shared_ui_add_page()} onclick={() => store.addPage()}>
        <Plus size={14} />
      </Button>
    </div>
  </div>

  <!-- Pages tabs -->
  {#if store.pageCount > 1}
    <div class="flex items-center gap-1.5 px-3 py-2 border-b border-border overflow-x-auto scrollbar-hide">
      {#each store.pages as page, i (page.id)}
        <button
          type="button"
          class="px-2.5 py-1 rounded-md text-[11px] transition-colors cursor-pointer shrink-0
            {store.activePageIndex === i
              ? 'bg-muted text-foreground font-medium'
              : 'text-muted-foreground hover:bg-muted/60'}"
          onclick={() => store.setActivePage(i)}
        >
          {i + 1}
        </button>
      {/each}
    </div>
  {/if}

  <!-- Tree -->
  <div class="flex-grow overflow-y-auto scrollbar-hide px-2 py-2" role="list">
    {#if store.activePage}
      {#snippet treeNode(node: TemplateNode, depth: number)}
        {@const isContainer = isContainerNode(node)}
        {@const isCollapsed = !filter && collapsed.has(node.id)}
        {@const isSelected = store.selectedIds.includes(node.id)}
        {@const IconComp = getIcon(node.type)}
        {@const isDragging = draggingId === node.id}
        {@const activeDrop = dropTarget?.id === node.id ? dropTarget.placement : null}

        <div class="flex flex-col">
          <div
            role="listitem"
            draggable={!filter}
            ondragstart={(e) => handleDragStart(e, node.id)}
            ondragover={(e) => handleDragOver(e, node, isContainer)}
            ondragleave={() => {
              if (dropTarget?.id === node.id) dropTarget = null;
            }}
            ondrop={(e) => handleDrop(e, node)}
            ondragend={clearDragState}
            class="group relative flex min-w-0 items-center rounded-md transition-colors
              {isDragging ? 'opacity-40' : ''}
              {activeDrop === 'inside' ? 'ring-1 ring-primary bg-primary/10' : ''}
              {activeDrop === 'before' ? 'border-t-2 border-primary' : ''}
              {activeDrop === 'after' ? 'border-b-2 border-primary' : ''}"
          >
            <button
              type="button"
              class="min-w-0 flex-1 flex items-center gap-2 py-1.5 px-2 rounded-md text-xs transition-colors cursor-pointer
                {isSelected ? 'bg-primary/10 text-primary font-medium' : 'text-foreground hover:bg-muted/60'}"
              style="padding-inline-start: {depth * 12 + 6}px;"
              aria-expanded={isContainer ? !isCollapsed : undefined}
              aria-pressed={isSelected}
              onclick={(event) => {
                if ((event.target as HTMLElement).closest(".collapse-toggle")) {
                  toggleCollapse(node.id);
                } else {
                  store.select(node.id, event.shiftKey || event.ctrlKey || event.metaKey, true);
                }
              }}
              onkeydown={(event) => {
                if (
                  isContainer &&
                  ((event.key === "ArrowRight" && isCollapsed) ||
                    (event.key === "ArrowLeft" && !isCollapsed))
                ) {
                  event.preventDefault();
                  event.stopPropagation();
                  toggleCollapse(node.id);
                }
              }}
            >
              <!-- Collapse toggle -->
              {#if isContainer && (node as any).children?.length > 0}
                <span class="collapse-toggle shrink-0 cursor-pointer">
                  {#if isCollapsed}
                    <ChevronRight size={10} />
                  {:else}
                    <ChevronDown size={10} />
                  {/if}
                </span>
              {:else}
                <span class="w-[10px] shrink-0"></span>
              {/if}

              <!-- Icon -->
              <IconComp size={14} class="shrink-0 text-muted-foreground" />

              <!-- Name -->
              <span class="truncate flex-grow">
                {node.name || node.id}
              </span>

              {#if node.locked}
                <Lock size={11} class="text-muted-foreground shrink-0" />
              {/if}
            </button>
            <Button
              variant="ghost"
              size="icon-xs"
              class="shrink-0"
              aria-label={node.visible === false ? m.template_action_show() : m.template_action_hide()}
              onclick={() => store.updateNodeProps(node.id, { visible: node.visible === false })}
            >
              {#if node.visible === false}
                <EyeSlash size={13} />
              {:else}
                <Eye size={13} />
              {/if}
            </Button>
          </div>

          <!-- Children (if expanded, top-to-bottom z-order) -->
          {#if isContainer && !isCollapsed}
            {#each [...node.children].reverse().filter(matches) as child (child.id)}
              {@render treeNode(child, depth + 1)}
            {/each}
          {/if}
        </div>
      {/snippet}

      {#each [...store.activePage.children].reverse().filter(matches) as child (child.id)}
        {@render treeNode(child, 0)}
      {/each}

      {#if store.activePage.children.length === 0}
        <div class="text-center py-8 text-xs text-muted-foreground">
          {m.template_msg_empty_page()}
        </div>
      {:else if !store.activePage.children.some(matches)}
        <p class="py-8 text-center text-xs text-muted-foreground">{m.template_msg_no_results()}</p>
      {/if}
    {/if}
  </div>
</div>
