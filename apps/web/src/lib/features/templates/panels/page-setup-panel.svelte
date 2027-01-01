<script lang="ts">
import * as m from "#lib/paraglide/messages";
/**
 * PageSetupPanel — Page size, orientation, margins, background color.
 */
import { PAGE_SIZES, SHEET_SIZES } from "@docforge/core";
import type { EditorStore } from "../stores/editor-store.svelte";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { Button } from "@orbis/ui/button";
import { Separator } from "@orbis/ui/separator";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import ColorPicker from "../shared/color-picker.svelte";
import { DocumentPage, Refresh } from "@orbis/icons";

let {
  store,
}: {
  store: EditorStore;
} = $props();

const pageSetup = $derived(store.document.meta.pageSetup);
const margins = $derived(pageSetup.margins);
const documentType = $derived(store.document.meta.documentType || "REPORT");

const documentTypeOptions = $derived([
  { value: "MONTHLY_CERTIFICATE", label: m.template_doc_monthly_certificate() },
  { value: "MIDTERM_CERTIFICATE", label: m.template_doc_midterm_certificate() },
  { value: "TERM_CERTIFICATE", label: m.template_doc_term_certificate() },
  { value: "ANNUAL_CERTIFICATE", label: m.template_doc_annual_certificate() },
  { value: "CERTIFICATE", label: m.template_doc_certificate() },
  { value: "TRANSCRIPT", label: m.template_doc_transcript() },
  { value: "REPORT", label: m.template_doc_report() },
  { value: "ID_CARD", label: m.template_doc_id_card() },
  { value: "EXAM_CARD", label: m.template_doc_seating() },
  { value: "RECEIPT", label: m.template_doc_receipt() },
  { value: "VOUCHER", label: m.template_doc_custom() },
]);

function updateDocumentType(val: string) {
  if (!val) return;
  store.document.meta.documentType = val;
  store.updatePageSetup({});
}

const pageSizes = $derived(
  SHEET_SIZES.map((id) => ({
    id,
    label:
      id === "ID_CARD"
        ? m.common_print_sheet_id_card()
        : id === "BADGE"
          ? m.common_print_sheet_badge()
          : id === "Custom"
            ? m.common_print_sheet_custom()
            : id,
    ...PAGE_SIZES[id],
  })),
);

function updatePageSetup(updates: Record<string, unknown>) {
  store.updatePageSetup(updates as any);
}

function updateMargin(side: string, value: number) {
  updatePageSetup({
    margins: { ...margins, [side]: Math.max(0, value) },
  });
}

function toggleOrientation() {
  updatePageSetup({
    orientation:
      pageSetup.orientation === "portrait" ? "landscape" : "portrait",
  });
}
</script>

<div class="page-setup-panel">
  <div class="panel-content">
    <!-- Document / Certificate Type -->
    <div class="section">
      <div class="section-header">
        <span class="section-title">{m.template_label_doc_type()}</span>
      </div>
      <Select type="single" value={documentType} onValueChange={updateDocumentType}>
        <SelectTrigger class="h-8 w-full text-xs">
          <span>
            {documentTypeOptions.find((o) => o.value === documentType)?.label ?? documentType}
          </span>
        </SelectTrigger>
        <SelectContent>
          {#each documentTypeOptions as opt (opt.value)}
            <SelectItem value={opt.value} class="text-xs">{opt.label}</SelectItem>
          {/each}
        </SelectContent>
      </Select>
    </div>

    <Separator />

    <!-- Page Size -->
    <div class="section">
      <Label class="text-xs font-medium text-foreground">{m.template_prop_page_size()}</Label>
      <div class="size-grid">
        {#each pageSizes as size (size.id)}
          <button
            type="button"
            class="size-card"
            class:active={pageSetup.size === size.id}
            onclick={() => updatePageSetup({ size: size.id })}
          >
            <div class="size-icon" class:landscape={pageSetup.orientation === "landscape" && pageSetup.size === size.id}>
              <DocumentPage size={14} />
            </div>
            <div class="size-info">
              <span class="size-name">{size.label}</span>
              {#if size.id !== "Custom"}
                <span class="size-dims">{size.width}×{size.height}</span>
              {/if}
            </div>
          </button>
        {/each}
      </div>
    </div>

    <Separator class="opacity-30" />

    <!-- Orientation -->
    <div class="section">
      <Label class="text-xs font-medium text-foreground">{m.template_prop_page_orientation()}</Label>
      <div class="orientation-row">
        <button
          type="button"
          class="orient-btn"
          class:active={pageSetup.orientation === "portrait"}
          onclick={() => updatePageSetup({ orientation: "portrait" })}
        >
          <div class="orient-icon portrait-icon"></div>
          <span>{m.template_orientation_vert()}</span>
        </button>
        <button
          type="button"
          class="orient-btn"
          class:active={pageSetup.orientation === "landscape"}
          onclick={() => updatePageSetup({ orientation: "landscape" })}
        >
          <div class="orient-icon landscape-icon"></div>
          <span>{m.template_orientation_horz()}</span>
        </button>
      </div>
    </div>

    <Separator class="opacity-30" />

    <!-- Margins -->
    <div class="section">
      <Label class="text-xs font-medium text-foreground">{m.template_prop_margins()}</Label>
      <div class="margins-grid">
        <div class="margin-field">
          <span class="margin-label">{m.template_margin_top()}</span>
          <Input
            type="number"
            value={margins.top}
            oninput={(e) => updateMargin("top", parseFloat(e.currentTarget.value) || 0)}
            class="h-8 text-xs text-center"
            min="0" max="100" step="1"
          />
        </div>
        <div class="margin-field">
          <span class="margin-label">{m.template_margin_bottom()}</span>
          <Input
            type="number"
            value={margins.bottom}
            oninput={(e) => updateMargin("bottom", parseFloat(e.currentTarget.value) || 0)}
            class="h-8 text-xs text-center"
            min="0" max="100" step="1"
          />
        </div>
        <div class="margin-field">
          <span class="margin-label">{m.template_margin_right()}</span>
          <Input
            type="number"
            value={margins.right}
            oninput={(e) => updateMargin("right", parseFloat(e.currentTarget.value) || 0)}
            class="h-6 text-[10px] text-center"
            min="0" max="100" step="1"
          />
        </div>
        <div class="margin-field">
          <span class="margin-label">{m.template_margin_left()}</span>
          <Input
            type="number"
            value={margins.left}
            oninput={(e) => updateMargin("left", parseFloat(e.currentTarget.value) || 0)}
            class="h-6 text-[10px] text-center"
            min="0" max="100" step="1"
          />
        </div>
      </div>
    </div>

    <Separator class="opacity-30" />

    <!-- Custom Size (only when Custom is selected) -->
    {#if pageSetup.size === "Custom"}
      <div class="section">
        <Label class="text-xs font-medium text-foreground">{m.template_prop_custom_dims()}</Label>
        <div class="custom-dims">
          <div class="margin-field">
            <span class="margin-label">{m.template_prop_width()}</span>
            <Input
              type="number"
              value={pageSetup.width ?? 210}
              oninput={(e) => updatePageSetup({ width: parseFloat(e.currentTarget.value) || 210 })}
              class="h-8 text-xs text-center"
              min="20" max="1000"
            />
          </div>
          <div class="margin-field">
            <span class="margin-label">{m.template_prop_height()}</span>
            <Input
              type="number"
              value={pageSetup.height ?? 297}
              oninput={(e) => updatePageSetup({ height: parseFloat(e.currentTarget.value) || 297 })}
              class="h-8 text-xs text-center"
              min="20" max="1000"
            />
          </div>
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  .page-setup-panel {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  .panel-content {
    flex-grow: 1;
    overflow-y: auto;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .panel-content::-webkit-scrollbar { display: none; }

  .section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .size-grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 6px;
  }

  .size-card {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 8px;
    border: 1px solid var(--color-border);
    border-radius: var(--radius-md);
    background: var(--color-card);
    cursor: pointer;
    transition: background-color 0.15s ease, border-color 0.15s ease;
    text-align: start;
  }

  .size-card:hover {
    background: var(--color-muted);
    border-color: var(--color-border);
  }

  .size-card.active {
    background: color-mix(in srgb, var(--color-primary) 9%, var(--color-card));
    border-color: color-mix(in srgb, var(--color-primary) 35%, var(--color-border));
  }

  .size-icon {
    color: var(--color-muted-foreground);
    transition: transform 0.15s;
  }

  .size-icon.landscape {
    transform: rotate(90deg);
  }

  .size-card.active .size-icon {
    color: var(--color-primary);
  }

  .size-info {
    display: flex;
    flex-direction: column;
    gap: 0;
  }

  .size-name {
    font-size: 11px;
    font-weight: 600;
    color: var(--color-foreground);
  }

  .size-dims {
    font-size: 8px;
    color: var(--color-muted-foreground);
    font-family: monospace;
  }

  .orientation-row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }

  .orient-btn {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 12px;
    border: 1px solid var(--color-border);
    border-radius: var(--radius-md);
    background: var(--color-card);
    cursor: pointer;
    font-size: 11px;
    color: var(--color-muted-foreground);
    transition: background-color 0.15s ease, border-color 0.15s ease;
  }

  .orient-btn:hover {
    background: var(--color-muted);
  }

  .orient-btn.active {
    background: color-mix(in srgb, var(--color-primary) 9%, var(--color-card));
    border-color: color-mix(in srgb, var(--color-primary) 35%, var(--color-border));
    color: var(--color-primary);
  }

  .orient-icon {
    border: 1.5px solid currentColor;
    border-radius: 2px;
  }

  .portrait-icon {
    width: 16px;
    height: 22px;
  }

  .landscape-icon {
    width: 22px;
    height: 16px;
  }

  .margins-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }

  .margin-field {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .margin-label {
    font-size: 10px;
    color: var(--color-muted-foreground);
  }

  .custom-dims {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }
</style>
