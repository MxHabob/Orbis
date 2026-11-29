<!--
@component AgentHeader
Top header bar for the Ask Orbis sidebar and standalone agent window.
-->
<script lang="ts">
import { l } from "$lib/core/i18n";
import type { AiChatSession } from "$lib/features/ai/session-store";
import * as m from "$lib/paraglide/messages";
import type { OrbisApp } from "@orbis/app-store";
import { getAppsByCategory } from "@orbis/app-store";
import { Expand, Plus, Sparkles, Wrench, XMark } from "@orbis/icons";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import ChatHistoryPopover from "./chat-history-popover.svelte";

let {
  isStandalone = false,
  headerTitle = "",
  messagesLength = 0,
  currentOrgId = "",
  viewMode = "chat",
  sessions = [],
  currentSessionId = null,
  pendingActionsCount = 0,
  selectedModel = "",
  selectedProvider = "",
  onClose,
  onOpenStandalone,
  onSelectSession,
  onDeleteSession,
  onNewChat,
  onToggleView,
  onOpenSettings,
}: {
  isStandalone?: boolean;
  headerTitle?: string;
  messagesLength?: number;
  currentOrgId?: string;
  viewMode?: "chat" | "cockpit";
  sessions?: AiChatSession[];
  currentSessionId?: string | null;
  pendingActionsCount?: number;
  selectedModel?: string;
  selectedProvider?: string;
  onToggleView?: () => void;
  onClose?: () => void;
  onOpenStandalone?: () => void;
  onSelectSession?: (id: string) => void;
  onDeleteSession?: (id: string) => void;
  onNewChat?: () => void;
  onOpenSettings?: () => void;
} = $props();

// Canonical AI apps from @orbis/app-store
const aiApps = $derived(getAppsByCategory("ai-provider"));

// Resolve active app from selectedProvider
const currentApp = $derived.by<OrbisApp | undefined>(() => {
  if (!selectedProvider) return aiApps[0];
  const norm = selectedProvider.toLowerCase().trim().replace(/_/g, "-");
  return aiApps.find(
    (app) =>
      app.id.toLowerCase() === norm ||
      app.adapter_name?.toLowerCase() === norm ||
      app.name.toLowerCase().includes(norm) ||
      norm.includes(app.id.toLowerCase()),
  );
});

// Dynamic Display Name
const displayTitle = $derived.by(() => {
  if (
    headerTitle &&
    headerTitle !== "Orbis" &&
    headerTitle !== m.ai_ui_new_chat() &&
    headerTitle !== "New Chat"
  ) {
    return headerTitle;
  }
  if (!currentApp) return "Orbis AI";
  if (currentApp.id === "openrouter") return "OpenRouter";
  if (currentApp.id === "openai") return "OpenAI";
  if (currentApp.id === "anthropic") return "Claude";
  if (currentApp.id === "deepseek") return "DeepSeek";
  if (currentApp.id === "gemini-ai") return "Gemini";
  return String(
    l(currentApp.name_ar, currentApp.name) ?? currentApp.name,
  ).split(" ")[0];
});
</script>

<div
  class="flex items-center justify-between px-3 h-12 shrink-0 border-b border-border select-none bg-card"
>
  <!-- Left/Start Side: Close + Provider Avatar + Title + Model -->
  <div class="flex items-center gap-2 min-w-0 flex-1 overflow-hidden">
    {#if !isStandalone}
      <Button
        variant="ghost"
        size="icon-xs"
        onclick={onClose}
        class="size-7 shrink-0 flex items-center justify-center rounded-md text-muted-foreground hover:text-foreground hover:bg-muted cursor-pointer"
        title={m.ai_ui_close()}
        aria-label={m.ai_ui_close()}
      >
        <XMark size={14} strokeWidth={2.2} />
      </Button>
    {/if}

    <div
      class="size-6 rounded-md border border-border/70 bg-muted/40 flex items-center justify-center shrink-0"
    >
      {#if currentApp?.logo}
        {@html currentApp.logo(currentApp.id)}
      {:else}
        <Sparkles size={13} class="text-primary" />
      {/if}
    </div>

    <div class="flex items-center gap-1.5 min-w-0 truncate">
      <span class="text-xs font-semibold text-foreground truncate">
        {displayTitle}
      </span>

      {#if selectedModel}
        <Badge
          variant="outline"
          class="text-[10px] font-mono px-1.5 py-0 h-4 border-border text-muted-foreground bg-muted/40 truncate max-w-[96px] hidden sm:inline-flex"
        >
          {selectedModel.includes("/")
            ? selectedModel.split("/")[1]
            : selectedModel}
        </Badge>
      {/if}
    </div>
  </div>

  <!-- Right/End Side: Header Action Buttons -->
  <div class="flex items-center gap-1 shrink-0">
    <!-- View mode toggle (Chat <-> Tools) -->
    <Button
      variant={viewMode === "cockpit" ? "secondary" : "ghost"}
      size="icon-xs"
      onclick={onToggleView}
      class="size-7 relative flex items-center justify-center rounded-md cursor-pointer {viewMode ===
      'cockpit'
        ? 'text-primary'
        : 'text-muted-foreground hover:text-foreground hover:bg-muted'}"
      title={viewMode === "cockpit"
        ? m.ai_ui_return_to_chat()
        : m.ai_ui_agent_tab_tools()}
      aria-label={viewMode === "cockpit"
        ? m.ai_ui_return_to_chat()
        : m.ai_ui_agent_tab_tools()}
    >
      <Wrench size={14} />
    </Button>

    {#if !isStandalone}
      <Button
        variant="ghost"
        size="icon-xs"
        onclick={onOpenStandalone}
        class="size-7 flex items-center justify-center rounded-md text-muted-foreground hover:text-foreground hover:bg-muted cursor-pointer"
        title={m.ai_ui_open_standalone_window()}
        aria-label={m.ai_ui_open_standalone_window()}
      >
        <Expand size={13} />
      </Button>
    {/if}

    <ChatHistoryPopover
      {sessions}
      {currentSessionId}
      {onSelectSession}
      {onDeleteSession}
      {onNewChat}
    />

    <Button
      variant="ghost"
      size="icon-xs"
      onclick={onNewChat}
      class="size-7 flex items-center justify-center rounded-md text-muted-foreground hover:text-foreground hover:bg-muted cursor-pointer"
      title={m.ai_ui_new_chat()}
      aria-label={m.ai_ui_new_chat()}
    >
      <Plus size={14} />
    </Button>
  </div>
</div>
