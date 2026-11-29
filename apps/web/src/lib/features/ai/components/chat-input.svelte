<!--
@component ChatInput
Ask Orbis prompt composer with slash command menu and integrated AI provider/model selector.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { ArrowRight, Plus } from "@orbis/icons";
import { Button } from "@orbis/ui/button";
import ProviderModelPicker from "./provider-model-picker.svelte";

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
  onsubmit: (query: string) => void;
  onnewchat: (agentType?: string) => void;
  onOpenSettings?: () => void;
} = $props();

let inputEl = $state<HTMLTextAreaElement | null>(null);

function handleInput(e: Event) {
  value = (e.currentTarget as HTMLTextAreaElement).value;
}

function handleSubmit(e?: SubmitEvent | KeyboardEvent | Event) {
  if (e) e.preventDefault();
  const trimmed = value.trim();
  if (trimmed && !isThinking) {
    onsubmit(trimmed);
    value = "";
    if (inputEl) inputEl.value = "";
  }
}

function handleKeyDown(e: KeyboardEvent) {
  if (e.key === "Enter" && !e.shiftKey) {
    e.preventDefault();
    handleSubmit(e);
  }
}

function handleNewChat(type: string = "default") {
  value = "";
  if (inputEl) inputEl.value = "";
  onnewchat(type);
}

$effect(() => {
  if (inputEl && inputEl.value !== value) inputEl.value = value;
});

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
  if (inputEl) {
    inputEl.value = prompt;
    inputEl.focus();
  }
}
</script>

<div class="relative shrink-0 select-none border-t border-border bg-card px-3 py-2.5">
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
    class="flex flex-col rounded-md border border-border bg-background p-2 text-foreground"
  >
    <textarea
      bind:this={inputEl}
      dir="auto"
      value={value}
      disabled={isThinking}
      onkeydown={handleKeyDown}
      oninput={handleInput}
      placeholder={m.ai_ui_chat_input_placeholder()}
      rows="2"
      class="w-full min-h-[44px] max-h-32 resize-none overflow-y-auto text-[13px] leading-relaxed px-2 py-1 outline-none ring-0 focus:outline-none focus:ring-0 focus-visible:outline-none focus-visible:ring-0 border-0 bg-transparent text-foreground placeholder:text-muted-foreground/60 scrollbar-thin"
    ></textarea>

    <!-- Bottom Actions Toolbar -->
    <div class="flex items-center justify-between gap-1.5 pt-1.5 border-t border-border/60 min-w-0">
      <div class="flex items-center gap-1 min-w-0 flex-1 overflow-hidden">
        <Button
          type="button"
          variant="ghost"
          size="icon-xs"
          class="size-7 rounded-md text-muted-foreground hover:text-foreground hover:bg-muted cursor-pointer shrink-0"
          title={m.ai_ui_new_chat()}
          aria-label={m.ai_ui_new_chat()}
          onclick={() => handleNewChat()}
        >
          <Plus class="h-4 w-4" />
        </Button>

        <ProviderModelPicker
          {orgId}
          {onOpenSettings}
        />
      </div>

      <div class="flex items-center gap-1.5 shrink-0">
        <Button
          type="submit"
          aria-label={m.ai_ui_send()}
          disabled={!value.trim() || isThinking}
          class="size-7 rounded-md bg-primary hover:bg-primary/90 text-primary-foreground disabled:opacity-35 disabled:bg-muted disabled:text-muted-foreground transition-colors cursor-pointer flex items-center justify-center p-0 shrink-0"
          size="icon-xs"
        >
          <ArrowRight class="h-3.5 w-3.5 rtl:rotate-180" />
        </Button>
      </div>
    </div>
  </form>
</div>
