<!--
@component ChatInput
Ask Orbis prompt composer with slash command menu and integrated AI provider/model selector.
-->
<script lang="ts">
import type { AiAttachment } from "$lib/api/types";
import { useUploadFile } from "$lib/features/documents/queries";
import * as m from "$lib/paraglide/messages";
import { ArrowRight, Clip, Photo, Plus, XMark } from "@orbis/icons";
import { toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { onDestroy } from "svelte";
import ProviderModelPicker from "./provider-model-picker.svelte";

interface PendingAttachment {
  localId: string;
  fileName: string;
  mimeType: string;
  previewUrl?: string;
  documentId?: string;
  uploading: boolean;
}

let {
  value = $bindable(""),
  isThinking = false,
  messagesLength = 0,
  orgId = "",
  onsubmit,
  onnewchat,
  onOpenSettings,
}: {
  value?: string;
  isThinking?: boolean;
  messagesLength?: number;
  orgId?: string;
  onsubmit: (query: string, attachments?: AiAttachment[]) => void;
  onnewchat: (agentType?: string) => void;
  onOpenSettings?: () => void;
} = $props();

const uploadMutation = useUploadFile({ invalidateOnSuccess: false });

let inputEl = $state<HTMLTextAreaElement | null>(null);
let fileInputEl = $state<HTMLInputElement | null>(null);
let attachments = $state<PendingAttachment[]>([]);
let isDragging = $state(false);

const isUploading = $derived(
  uploadMutation.isPending || attachments.some((a) => a.uploading),
);
const canSubmit = $derived(
  (value.trim().length > 0 || attachments.some((a) => !!a.documentId)) &&
    !isThinking &&
    !isUploading,
);

onDestroy(() => {
  for (const att of attachments) {
    if (att.previewUrl) URL.revokeObjectURL(att.previewUrl);
  }
});

async function handleFilesSelected(files: FileList | File[]) {
  const list = Array.from(files);
  for (const file of list) {
    const isImage = file.type.startsWith("image/");
    const isPdf = file.type === "application/pdf";
    if (!isImage && !isPdf) {
      toast.error(m.ai_ui_attachment_unsupported());
      continue;
    }

    const localId = `att_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`;
    const previewUrl = isImage ? URL.createObjectURL(file) : undefined;
    attachments = [
      ...attachments,
      {
        localId,
        fileName: file.name,
        mimeType: file.type,
        previewUrl,
        uploading: true,
      },
    ];

    try {
      const doc = await uploadMutation.mutateAsync({
        file,
        name: file.name,
        category: "ai_attachment",
        entity_type: "ai_chat",
      });
      attachments = attachments.map((a) =>
        a.localId === localId
          ? {
              ...a,
              documentId: doc.id,
              mimeType: doc.mime_type || file.type,
              fileName: doc.name || file.name,
              uploading: false,
            }
          : a,
      );
    } catch (err) {
      if (previewUrl) URL.revokeObjectURL(previewUrl);
      attachments = attachments.filter((a) => a.localId !== localId);
      toast.error(
        err instanceof Error ? err.message : m.ai_ui_attachment_upload_failed(),
      );
    }
  }
}

function removeAttachment(localId: string) {
  const target = attachments.find((a) => a.localId === localId);
  if (target?.previewUrl) URL.revokeObjectURL(target.previewUrl);
  attachments = attachments.filter((a) => a.localId !== localId);
}

function handleFileInputChange(e: Event) {
  const input = e.currentTarget as HTMLInputElement;
  if (input.files && input.files.length > 0) {
    void handleFilesSelected(input.files);
    input.value = "";
  }
}

function handlePaste(e: ClipboardEvent) {
  const items = e.clipboardData?.files;
  if (items && items.length > 0) {
    void handleFilesSelected(items);
  }
}

function handleDrop(e: DragEvent) {
  e.preventDefault();
  isDragging = false;
  const files = e.dataTransfer?.files;
  if (files && files.length > 0) {
    void handleFilesSelected(files);
  }
}

function handleSubmit(e?: SubmitEvent | KeyboardEvent | Event) {
  if (e) e.preventDefault();
  if (!canSubmit) return;

  const readyAttachments: AiAttachment[] = attachments
    .filter((a) => !!a.documentId)
    .map((a) => ({
      document_id: a.documentId,
      mime_type: a.mimeType,
      file_name: a.fileName,
    }));
  const trimmed =
    value.trim() ||
    (readyAttachments.length > 0 ? m.ai_ui_attachment_default_prompt() : "");

  for (const att of attachments) {
    if (att.previewUrl) URL.revokeObjectURL(att.previewUrl);
  }
  attachments = [];
  value = "";

  onsubmit(trimmed, readyAttachments.length > 0 ? readyAttachments : undefined);
}

function handleKeyDown(e: KeyboardEvent) {
  const mod = e.ctrlKey || e.metaKey;
  if (mod && !e.altKey) {
    if (e.code === "KeyZ" && e.key.toLowerCase() !== "z") {
      e.preventDefault();
      document.execCommand(e.shiftKey ? "redo" : "undo");
      return;
    }
    if (e.code === "KeyY" && !e.shiftKey && e.key.toLowerCase() !== "y") {
      e.preventDefault();
      document.execCommand("redo");
      return;
    }
    if (e.code === "KeyA" && !e.shiftKey && e.key.toLowerCase() !== "a") {
      e.preventDefault();
      inputEl?.select();
      return;
    }
  }

  if (e.key === "Enter" && !e.shiftKey) {
    e.preventDefault();
    handleSubmit(e);
  }
}

function handleNewChat(type: string = "default") {
  value = "";
  onnewchat(type);
}

const showCommands = $derived(value === "/");

const commandOptions = [
  {
    id: "students",
    label: m.ai_ui_student_stats_label(),
    desc: m.ai_ui_student_stats_description(),
    prompt: m.ai_ui_student_stats_prompt(),
  },
  {
    id: "finance",
    label: m.ai_ui_financial_summary_label(),
    desc: m.ai_ui_financial_summary_description(),
    prompt: m.ai_ui_financial_summary_prompt(),
  },
  {
    id: "academic",
    label: m.ai_ui_classes_schedule_label(),
    desc: m.ai_ui_classes_schedule_description(),
    prompt: m.ai_ui_classes_schedule_prompt(),
  },
  {
    id: "report",
    label: m.ai_ui_admin_report_label(),
    desc: m.ai_ui_admin_report_description(),
    prompt: m.ai_ui_admin_report_prompt(),
  },
];

function handleCommandSelect(prompt: string) {
  value = prompt;
  inputEl?.focus();
}
</script>

<div class="relative shrink-0 select-none bg-background px-3 pb-3 pt-1.5">
  <!-- Quick Commands Popup Menu -->
  {#if showCommands}
    <div class="absolute bottom-[calc(100%+4px)] inset-x-3 z-30 flex max-h-[min(20rem,calc(100dvh-8rem))] flex-col gap-0 overflow-y-auto rounded-md border border-border bg-card p-1 shadow-md animate-in fade-in slide-in-from-bottom-2 duration-150">
      <div class="border-b border-border px-2 py-2 text-[10px] font-semibold text-muted-foreground">
        {m.ai_ui_suggested_smart_commands()}
      </div>
      {#each commandOptions as cmd (cmd.id)}
        <button
          type="button"
          class="group flex w-full cursor-pointer flex-col gap-0.5 rounded-md px-2.5 py-2 text-start transition-colors hover:bg-muted/50"
          onclick={() => handleCommandSelect(cmd.prompt)}
        >
          <span class="text-xs font-semibold text-foreground group-hover:text-primary">{cmd.label}</span>
          <span class="text-[10px] leading-tight text-muted-foreground [overflow-wrap:anywhere]">{cmd.desc}</span>
        </button>
      {/each}
    </div>
  {/if}

  <!-- Unified Input Surface -->
  <form
    onsubmit={handleSubmit}
    ondragover={(e) => {
      e.preventDefault();
      isDragging = true;
    }}
    ondragleave={() => {
      isDragging = false;
    }}
    ondrop={handleDrop}
    class="flex flex-col gap-1.5 rounded-lg border px-2.5 py-2 text-card-foreground transition-colors {isDragging ? 'border-primary bg-primary/5 ring-2 ring-primary/15' : 'border-border bg-card'}"
  >
    <input
      bind:this={fileInputEl}
      type="file"
      accept="image/jpeg,image/png,image/webp,image/gif,application/pdf"
      multiple
      class="hidden"
      onchange={handleFileInputChange}
    />

    {#if attachments.length > 0}
      <div class="flex flex-wrap gap-2 px-1.5 pb-2 pt-0.5">
        {#each attachments as att (att.localId)}
          {#if att.previewUrl}
            <div class="group/att relative size-14 shrink-0 rounded-md border border-border bg-muted/40 overflow-visible">
              <img
                src={att.previewUrl}
                alt={att.fileName}
                class="size-full rounded-md object-cover {att.uploading ? 'opacity-50' : ''}"
              />
              {#if att.uploading}
                <div class="absolute inset-0 flex items-center justify-center rounded-md bg-background/40">
                  <span class="size-4 rounded-full border-2 border-primary border-t-transparent animate-spin"></span>
                </div>
              {/if}
              <button
                type="button"
                class="absolute -top-1.5 -end-1.5 flex size-4 items-center justify-center rounded-full border border-border bg-card text-muted-foreground shadow-xs hover:text-destructive hover:border-destructive/40 cursor-pointer transition-colors"
                aria-label={m.ai_ui_remove_attachment()}
                onclick={() => removeAttachment(att.localId)}
              >
                <XMark class="size-2.5" />
              </button>
            </div>
          {:else}
            <div class="flex h-14 items-center gap-2 rounded-md border border-border bg-muted/40 px-2.5 text-[11px] text-foreground max-w-[190px]">
              <Photo class="size-4 text-primary shrink-0" />
              <span class="truncate font-medium">
                {att.uploading ? "..." : att.fileName}
              </span>
              <button
                type="button"
                class="text-muted-foreground hover:text-destructive cursor-pointer shrink-0"
                aria-label={m.ai_ui_remove_attachment()}
                onclick={() => removeAttachment(att.localId)}
              >
                <XMark class="size-3.5" />
              </button>
            </div>
          {/if}
        {/each}
      </div>
    {/if}

    <textarea
      bind:this={inputEl}
      bind:value
      disabled={isThinking}
      onkeydown={handleKeyDown}
      onpaste={handlePaste}
      placeholder={m.ai_ui_chat_input_placeholder()}
      rows="1"
      class="ai-chat-textarea select-text w-full min-h-[28px] max-h-28 resize-none overflow-y-auto text-[13px] leading-snug px-1 py-0.5 [field-sizing:content] appearance-none shadow-none focus:shadow-none focus-visible:shadow-none !outline-none ring-0 focus:!outline-none focus:ring-0 focus-visible:!outline-none focus-visible:ring-0 border-0 bg-transparent text-card-foreground placeholder:text-muted-foreground/60 scrollbar-thin"
    ></textarea>

    <!-- Bottom Actions Toolbar -->
    <div class="flex items-center justify-between gap-1.5 min-w-0">
      <div class="flex items-center gap-0.5 min-w-0 flex-1 overflow-hidden">
        <Button
          type="button"
          variant="ghost"
          size="icon-xs"
          class="size-6 rounded-md text-muted-foreground hover:text-foreground hover:bg-muted cursor-pointer shrink-0"
          title={m.ai_ui_new_chat()}
          aria-label={m.ai_ui_new_chat()}
          onclick={() => handleNewChat()}
        >
          <Plus class="h-3.5 w-3.5" />
        </Button>

        <Button
          type="button"
          variant="ghost"
          size="icon-xs"
          class="size-6 rounded-md text-muted-foreground hover:text-foreground hover:bg-muted cursor-pointer shrink-0"
          title={m.ai_ui_attach_file()}
          aria-label={m.ai_ui_attach_file()}
          disabled={isThinking}
          onclick={() => fileInputEl?.click()}
        >
          <Clip class="h-3.5 w-3.5" />
        </Button>

        <ProviderModelPicker
          {orgId}
          {onOpenSettings}
        />
      </div>

      <div class="flex items-center gap-1 shrink-0">
        <Button
          type="submit"
          aria-label={m.ai_ui_send()}
          disabled={!canSubmit}
          class="size-6.5 rounded-full bg-primary text-primary-foreground hover:bg-primary/90 disabled:opacity-40 disabled:bg-secondary disabled:text-muted-foreground transition-colors cursor-pointer flex items-center justify-center p-0 shrink-0"
          size="icon-xs"
        >
          <ArrowRight class="h-3.5 w-3.5 rtl:rotate-180" />
        </Button>
      </div>
    </div>
  </form>
</div>

<style>
  :global(html[data-focus-indicator="strong"]) .ai-chat-textarea:focus,
  :global(html[data-focus-indicator="strong"]) .ai-chat-textarea:focus-visible,
  .ai-chat-textarea:focus,
  .ai-chat-textarea:focus-visible {
    outline: none !important;
    outline-offset: 0 !important;
    box-shadow: none !important;
  }
</style>
