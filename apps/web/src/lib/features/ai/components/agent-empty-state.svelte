<!--
@component AgentEmptyState
Welcome empty state for a new Ask Orbis conversation with quick prompt suggestions.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { getLocale } from "$lib/paraglide/runtime";
import { Avatar, type AvatarController } from "@orbis/avatar-engine";
import { ArrowLeft, ArrowRight } from "@orbis/icons";

let {
  avatarController,
  suggestions = [],
  onselectSuggestion,
}: {
  avatarController?: AvatarController;
  suggestions?: string[];
  onselectSuggestion: (suggestion: string) => void;
} = $props();

const isRtl = $derived(getLocale() === "ar");

const defaultSuggestions = $derived([
  {
    title: m.ai_copilot_suggestion_student_stats_title(),
    desc: m.ai_copilot_suggestion_student_stats_description(),
  },
  {
    title: m.ai_copilot_suggestion_financial_title(),
    desc: m.ai_copilot_suggestion_financial_description(),
  },
  {
    title: m.ai_copilot_suggestion_classes_title(),
    desc: m.ai_copilot_suggestion_classes_description(),
  },
  {
    title: m.ai_copilot_suggestion_report_title(),
    desc: m.ai_copilot_suggestion_report_description(),
  },
]);
</script>

<div class="flex-1 flex flex-col items-center justify-center px-4 py-6 select-none overflow-y-auto bg-background">
  <div class="mb-3.5 flex items-center justify-center">
    <Avatar controller={avatarController} hat="pilot" width="92px" height="92px" />
  </div>

  <p class="text-xs text-muted-foreground text-center max-w-[310px] leading-relaxed mb-5 select-none">
    {m.ai_copilot_empty_state_description()}
  </p>

  <div class="flex flex-col gap-2 w-full max-w-[360px]">
    {#each defaultSuggestions as item (item.title)}
      <button
        type="button"
        onclick={() => onselectSuggestion(item.desc)}
        class="w-full text-start px-3 py-2.5 bg-card hover:bg-muted/40 border border-border hover:border-primary/40 rounded-md cursor-pointer transition-colors flex items-center justify-between gap-2 group"
      >
        <div class="flex flex-col min-w-0">
          <span class="text-xs font-semibold text-foreground group-hover:text-primary transition-colors truncate">
            {item.title}
          </span>
          <span class="text-[11px] text-muted-foreground line-clamp-1">
            {item.desc}
          </span>
        </div>
        <div class="size-6 rounded-md bg-muted/60 group-hover:bg-primary/10 flex items-center justify-center text-muted-foreground group-hover:text-primary transition-colors shrink-0">
          {#if isRtl}
            <ArrowLeft size={12} />
          {:else}
            <ArrowRight size={12} />
          {/if}
        </div>
      </button>
    {/each}
  </div>
</div>
