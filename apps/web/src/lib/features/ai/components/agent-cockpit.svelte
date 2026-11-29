<!--
@component AgentCockpit
Searchable and filterable catalog of system tools available to the Ask Orbis agent.
-->
<script lang="ts">
import { createAiToolsQuery } from "$lib/features/ai/queries";
import * as m from "$lib/paraglide/messages";
import SearchField from "$lib/shared/components/search-field.svelte";
import { ArrowRight, Lock, Wrench } from "@orbis/icons";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Skeleton } from "@orbis/ui/skeleton";

let {
  onBack,
}: {
  onBack: () => void;
} = $props();

const toolsQuery = createAiToolsQuery();
const tools = $derived(toolsQuery.data ?? []);

type ToolScopeFilter = "all" | "read" | "write";
let searchQuery = $state("");
let scopeFilter = $state<ToolScopeFilter>("all");

const filterOptions = $derived<{ id: ToolScopeFilter; label: string }[]>([
  { id: "all", label: m.ai_ui_all() },
  { id: "read", label: m.ai_ui_read_only() },
  { id: "write", label: m.ai_ui_modify_data() },
]);

const filteredTools = $derived.by(() => {
  const query = searchQuery.trim().toLowerCase();
  return tools.filter((tool) => {
    if (scopeFilter === "read" && tool.is_consequential) return false;
    if (scopeFilter === "write" && !tool.is_consequential) return false;
    if (!query) return true;
    return (
      tool.name.toLowerCase().includes(query) ||
      tool.description.toLowerCase().includes(query) ||
      (tool.required_permission?.toLowerCase().includes(query) ?? false)
    );
  });
});
</script>

<!-- Sub-header bar -->
<div
  class="flex items-center justify-between gap-2 border-b border-border bg-muted/30 px-3 py-2 shrink-0 select-none"
>
  <Button
    type="button"
    variant="ghost"
    size="xs"
    class="h-7 gap-1.5 text-xs font-medium text-muted-foreground hover:text-foreground cursor-pointer"
    onclick={onBack}
  >
    <ArrowRight size={13} class="rtl:rotate-0 rotate-180" />
    <span>{m.ai_ui_return_to_chat()}</span>
  </Button>

  <span class="flex items-center gap-1.5 text-xs font-semibold text-foreground truncate">
    <Wrench size={13} class="text-primary shrink-0" />
    <span class="truncate">{m.ai_ui_agent_available_tools({ count: tools.length })}</span>
  </span>
</div>

<!-- Search & Scope Filters -->
<div class="border-b border-border bg-card px-3.5 py-2.5 space-y-2 shrink-0 select-none">
  <SearchField
    bind:value={searchQuery}
    placeholder={m.ai_ui_search_tools()}
    class="w-full max-w-full text-xs"
  />
  <div class="flex items-center gap-1 flex-wrap">
    {#each filterOptions as opt (opt.id)}
      <Button
        type="button"
        size="xs"
        variant={scopeFilter === opt.id ? "secondary" : "ghost"}
        class="h-6.5 px-2 text-[11px] font-medium cursor-pointer"
        onclick={() => (scopeFilter = opt.id)}
      >
        {opt.label}
      </Button>
    {/each}
  </div>
</div>

<!-- Tools List -->
<div class="flex-1 overflow-y-auto p-3.5 min-h-0 select-text scrollbar-hide bg-background">
  {#if toolsQuery.isLoading}
    <div class="space-y-2">
      <Skeleton class="h-16 w-full rounded-md" />
      <Skeleton class="h-16 w-full rounded-md" />
      <Skeleton class="h-16 w-full rounded-md" />
    </div>
  {:else if toolsQuery.isError}
    <div
      class="rounded-md border border-destructive/25 bg-destructive/5 p-3 text-center text-xs text-destructive"
    >
      {m.ai_ui_failed_load_system_tools()}
    </div>
  {:else if filteredTools.length === 0}
    <div
      class="rounded-md border border-dashed border-border bg-muted/20 py-6 text-center text-xs text-muted-foreground"
    >
      {m.ai_ui_no_matching_tools()}
    </div>
  {:else}
    <div class="space-y-2">
      {#each filteredTools as tool (tool.name)}
        <div
          class="rounded-md border border-border bg-card p-3 space-y-1.5 text-start transition-colors hover:border-primary/40"
        >
          <div class="flex items-center justify-between gap-2">
            <span class="min-w-0 truncate font-mono text-xs font-semibold text-primary">
              {tool.name}
            </span>
            {#if tool.is_consequential}
              <Badge
                variant="secondary"
                class="shrink-0 text-[10px] bg-amber-500/15 text-amber-700 dark:text-amber-300 border-amber-500/20"
              >
                {m.ai_ui_modify_data()}
              </Badge>
            {:else}
              <Badge variant="outline" class="shrink-0 text-[10px] text-muted-foreground">
                {m.ai_ui_read_only()}
              </Badge>
            {/if}
          </div>

          <p class="text-[11px] text-muted-foreground leading-relaxed">
            {tool.description}
          </p>

          {#if tool.required_permission}
            <div class="flex items-center gap-1 pt-1 text-[10px] text-muted-foreground">
              <Lock size={10} class="shrink-0" />
              <span>{m.ai_ui_required_permission()}</span>
              <code class="font-mono text-foreground/85 truncate">
                {tool.required_permission}
              </code>
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</div>
