<script lang="ts">
import { goto } from "$app/navigation";
import { api } from "$lib/api/client";
import type { TemplateDto } from "$lib/api/types";
import * as m from "$lib/paraglide/messages";
import { tabsStore } from "$lib/stores";
import { deserializeDocument, serializeDocument } from "@docforge/core";
import {
  ArrowDownTray,
  ArrowUpTray,
  ChevronDown,
  Component,
  DocumentDuplicate,
  DocumentPage,
  Link,
  Photo,
  Share,
} from "@orbis/icons";
import { toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@orbis/ui/dropdown-menu";
import type { EditorStore } from "../stores/editor-store.svelte";
import {
  exportTemplateAsJson,
  exportTemplateAsPdf,
  exportTemplateAsPng,
  exportTemplateAsSvg,
} from "../utils/template-export";

let {
  orgId,
  templateId,
  templateRecord = null,
  templateTitle = "",
  store,
}: {
  orgId: string;
  templateId: string;
  templateRecord?: TemplateDto | null;
  templateTitle?: string;
  store: EditorStore;
} = $props();

let importFileInput = $state<HTMLInputElement | undefined>(undefined);
let isBusy = $state(false);

const resolvedTitle = $derived(
  templateTitle || templateRecord?.name || "template",
);

async function runWithProgress(task: () => Promise<void>) {
  if (isBusy) return;
  isBusy = true;
  let loadingToast: ReturnType<typeof toast.loading> | undefined;
  const timer = setTimeout(() => {
    loadingToast = toast.loading(m.common_print_multi_up_preview_loading());
  }, 350);
  try {
    await task();
  } finally {
    clearTimeout(timer);
    if (loadingToast) toast.dismiss(loadingToast.id);
    isBusy = false;
  }
}

async function copyShareLink() {
  try {
    await navigator.clipboard.writeText(window.location.href);
    toast.success(m.template_share_link_copied());
  } catch {
    toast.error(m.common_error_load_overview());
  }
}

async function duplicateCurrentTemplate() {
  if (!templateRecord || isBusy) return;
  await runWithProgress(async () => {
    try {
      const created = await api.createTemplate({
        name: `${templateRecord.name} (Copy)`,
        name_ar: templateRecord.name_ar
          ? `${templateRecord.name_ar} (نسخة)`
          : undefined,
        description: templateRecord.description,
        description_ar: templateRecord.description_ar,
        document_type: templateRecord.document_type ?? "REPORT",
        entity_type: templateRecord.entity_type ?? "student",
        locale: templateRecord.locale ?? "ar",
        page_size: store.document.meta.pageSetup.size,
        orientation: store.document.meta.pageSetup.orientation,
        margins_json: JSON.stringify(store.document.meta.pageSetup.margins),
        document_json: serializeDocument(store.document),
      });
      toast.success(m.template_card_duplicated());
      tabsStore.markNextNavigationAsNewTab();
      await goto(`/${orgId}/templates/${created.id}`);
    } catch (e: unknown) {
      toast.error(
        e instanceof Error ? e.message : m.shared_ui_template_save_failed(),
      );
    }
  });
}

function handleExportJson() {
  void exportTemplateAsJson(store.document, resolvedTitle);
}

function handleTriggerImportJson() {
  importFileInput?.click();
}

async function handleImportJsonFile(e: Event) {
  const input = e.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  try {
    const text = await file.text();
    const doc = deserializeDocument(text);
    doc.meta.id = templateId || doc.meta.id;
    store.loadDocument(doc);
    toast.success(m.template_import_success());
  } catch {
    toast.error(m.template_import_failed());
  }
}

async function handleDownloadPdf() {
  await runWithProgress(async () => {
    const result = await exportTemplateAsPdf(
      store.document,
      resolvedTitle,
      templateRecord?.locale ?? "ar",
    );
    if (result === "failed") {
      toast.error(m.shared_ui_template_preview_failed());
    }
  });
}

async function handleDownloadPng() {
  await runWithProgress(async () => {
    const ok = await exportTemplateAsPng(resolvedTitle);
    if (!ok) {
      toast.error(m.shared_ui_template_preview_failed());
    }
  });
}

async function handleDownloadSvg() {
  await exportTemplateAsSvg(resolvedTitle);
}
</script>

<input
  bind:this={importFileInput}
  type="file"
  accept=".json,application/json"
  class="hidden"
  onchange={handleImportJsonFile}
/>

<DropdownMenu>
  <DropdownMenuTrigger>
    {#snippet child({ props }: { props: any })}
      <Button
        {...props}
        variant="outline"
        size="sm"
        disabled={isBusy}
        class="gap-1.5 cursor-pointer"
      >
        <Share size={13} />
        <span>{m.common_action_share()}</span>
        <ChevronDown size={11} class="opacity-60" />
      </Button>
    {/snippet}
  </DropdownMenuTrigger>
  <DropdownMenuContent align="end" class="w-56">
    <DropdownMenuGroup>
      <DropdownMenuLabel class="text-[11px] text-muted-foreground">
        {m.common_action_share()}
      </DropdownMenuLabel>
      <DropdownMenuItem
        class="gap-2 text-xs cursor-pointer"
        onclick={copyShareLink}
      >
        <Link size={13} />
        <span>{m.template_share_copy_link()}</span>
      </DropdownMenuItem>
      {#if templateRecord}
        <DropdownMenuItem
          class="gap-2 text-xs cursor-pointer"
          onclick={duplicateCurrentTemplate}
        >
          <DocumentDuplicate size={13} />
          <span>{m.template_card_duplicate()}</span>
        </DropdownMenuItem>
      {/if}
    </DropdownMenuGroup>

    <DropdownMenuSeparator />

    <DropdownMenuGroup>
      <DropdownMenuLabel class="text-[11px] text-muted-foreground">
        {m.common_action_import()} / {m.common_action_export()}
      </DropdownMenuLabel>
      <DropdownMenuItem
        class="gap-2 text-xs cursor-pointer"
        onclick={handleExportJson}
      >
        <ArrowUpTray size={13} />
        <span>{m.template_export_json()}</span>
      </DropdownMenuItem>
      <DropdownMenuItem
        class="gap-2 text-xs cursor-pointer"
        onclick={handleTriggerImportJson}
      >
        <ArrowDownTray size={13} />
        <span>{m.template_import_json()}</span>
      </DropdownMenuItem>
    </DropdownMenuGroup>

    <DropdownMenuSeparator />

    <DropdownMenuGroup>
      <DropdownMenuLabel class="text-[11px] text-muted-foreground">
        {m.template_download_label()}
      </DropdownMenuLabel>
      <DropdownMenuItem
        class="gap-2 text-xs cursor-pointer"
        onclick={handleDownloadPdf}
      >
        <DocumentPage size={13} />
        <span>{m.template_download_pdf()}</span>
      </DropdownMenuItem>
      <DropdownMenuItem
        class="gap-2 text-xs cursor-pointer"
        onclick={handleDownloadPng}
      >
        <Photo size={13} />
        <span>{m.template_download_png()}</span>
      </DropdownMenuItem>
      <DropdownMenuItem
        class="gap-2 text-xs cursor-pointer"
        onclick={handleDownloadSvg}
      >
        <Component size={13} />
        <span>{m.template_download_svg()}</span>
      </DropdownMenuItem>
    </DropdownMenuGroup>
  </DropdownMenuContent>
</DropdownMenu>
