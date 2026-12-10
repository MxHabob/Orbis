<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Skeleton } from "@orbis/ui/skeleton";
import { ClockRotateRight, InfoCircle, Sparkles } from "@orbis/icons";

import { formatDate } from "$lib/core/i18n";

let {
  tasks,
  isLoading,
  config,
  getTaskTypeLabel,
  busyTaskId = "",
  onexecute,
  onretry,
  ondismiss,
}: {
  tasks: any[];
  isLoading: boolean;
  config: any;
  getTaskTypeLabel: (type: string) => string;
  busyTaskId?: string;
  onexecute?: (id: string) => void | Promise<void>;
  onretry?: (id: string) => void | Promise<void>;
  ondismiss?: (id: string) => void | Promise<void>;
} = $props();

let viewMode = $state<"active" | "completed">("active");

const activeTasks = $derived(
  tasks.filter((t) => t.status !== "completed" && t.status !== "skipped"),
);
const completedTasks = $derived(
  tasks.filter((t) => t.status === "completed" || t.status === "skipped"),
);

const sortedTasks = $derived(
  [...(viewMode === "active" ? activeTasks : completedTasks)].sort((a, b) =>
    (b.scheduled_at || "").localeCompare(a.scheduled_at || ""),
  ),
);
</script>

<div class="flex flex-col gap-2 px-3.5 py-3">
  {#if tasks.length > 0 || isLoading}
    <div class="flex items-center justify-between gap-2">
      <div role="tablist" aria-label={m.common_autopilot_popover_tasks_section()} class="inline-flex items-center gap-1 rounded-md bg-muted/60 p-0.5 text-[10px]">
        <button
          type="button"
          class="rounded px-2 py-0.5 font-medium transition-colors {viewMode === 'active' ? 'bg-background text-foreground shadow-xs' : 'text-muted-foreground hover:text-foreground'}"
          onclick={() => { viewMode = "active"; }}
        >
          {m.common_autopilot_filter_active()} ({activeTasks.length})
        </button>
        <button
          type="button"
          class="rounded px-2 py-0.5 font-medium transition-colors {viewMode === 'completed' ? 'bg-background text-foreground shadow-xs' : 'text-muted-foreground hover:text-foreground'}"
          onclick={() => { viewMode = "completed"; }}
        >
          {m.common_autopilot_filter_completed()} ({completedTasks.length})
        </button>
      </div>
    </div>
  {/if}

  {#if isLoading}
    <div class="space-y-2">
      <Skeleton class="h-10 w-full" />
      <Skeleton class="h-10 w-full" />
    </div>
  {:else}
    {#if sortedTasks.length === 0}
      <div class="flex items-start gap-2.5 py-2 text-start">
        <div class="flex size-8 shrink-0 items-center justify-center rounded-md bg-muted text-muted-foreground">
          <Sparkles size={15} />
        </div>
        <div class="flex flex-col gap-0.5 min-w-0">
          <span class="inline-flex items-center gap-1.5 text-xs font-semibold text-foreground">
            <span class="size-1.5 rounded-full bg-success" aria-hidden="true"></span>
            {m.common_phase_active()}
          </span>
          <p class="text-[11px] leading-relaxed text-muted-foreground">
            {m.common_autopilot_popover_no_tasks()}
          </p>
        </div>
      </div>
    {:else}
      <div class="max-h-[220px] overflow-y-auto scrollbar-hide space-y-2 text-start">
        {#each sortedTasks as task}
          {@const isCompleted = task.status === "completed"}
          {@const isFailed = task.status === "failed"}
          {@const isExecuting = task.status === "executing"}
          {@const isSuggested = task.status === "suggested"}
          {@const errorMsg = task.error_log ?? task.last_error}
          
          <div class="flex flex-col gap-1.5 border-b border-border/60 py-2.5 last:border-b-0">
            <div class="flex items-center justify-between gap-1.5 text-xs">
              <div class="flex items-center gap-1.5 min-w-0">
                {#if isCompleted}
                  <span class="size-1.5 rounded-full bg-success shrink-0"></span>
                {:else if isFailed}
                  <span class="size-1.5 rounded-full bg-destructive shrink-0"></span>
                {:else if isExecuting}
                  <span class="size-1.5 rounded-full bg-primary shrink-0 animate-pulse"></span>
                {:else if isSuggested}
                  <span class="size-1.5 rounded-full bg-warning shrink-0"></span>
                {:else}
                  <span class="size-1.5 rounded-full bg-muted-foreground/60 shrink-0"></span>
                {/if}
                <span class="font-semibold text-foreground truncate">
                  {getTaskTypeLabel(task.task_type)}
                </span>
              </div>
              
              <Badge 
                variant={isCompleted ? 'success' : isFailed ? 'destructive' : isExecuting ? 'default' : isSuggested ? 'warning' : 'secondary'} 
                class="text-[9px] h-4 px-1.5 shrink-0"
              >
                {#if isCompleted}
                  {m.common_schedule_ai_status_done()}
                {:else if isFailed}
                  {m.common_calendar_status_failed()}
                {:else if isExecuting}
                  {m.common_promo_job_status_executing()}
                {:else if isSuggested}
                  {m.common_calendar_field_mode_suggested()}
                {:else}
                  {m.common_calendar_status_pending()}
                {/if}
              </Badge>
            </div>
            
            {#if task.reason}
              <p class="text-[10px] leading-snug text-muted-foreground line-clamp-2">
                {task.reason}
              </p>
            {/if}

            <div class="text-[10px] flex items-center justify-between text-muted-foreground">
              <span class="flex items-center gap-1">
                <ClockRotateRight size={10} class="shrink-0" />
                {formatDate(task.scheduled_at)}
              </span>
              
              {#if task.attempts > 0}
                <span class="text-[9px] font-mono">
                  {m.common_autopilot_popover_attempts_count({ attempts: task.attempts, max: task.max_retries ?? config?.max_retries ?? 3 })}
                </span>
              {/if}
            </div>

            {#if (isSuggested || task.status === "pending") && (onexecute || ondismiss)}
              <div class="flex items-center gap-1.5 pt-0.5">
                {#if onexecute}
                  <Button
                    type="button"
                    size="xs"
                    variant="outline"
                    disabled={busyTaskId === String(task.id)}
                    class="h-6 px-2 text-[10px]"
                    onclick={() => onexecute?.(String(task.id))}
                  >
                    {m.common_autopilot_execute_now()}
                  </Button>
                {/if}
                {#if ondismiss}
                  <Button
                    type="button"
                    size="xs"
                    variant="ghost"
                    disabled={busyTaskId === String(task.id)}
                    class="h-6 px-2 text-[10px] text-muted-foreground"
                    onclick={() => ondismiss?.(String(task.id))}
                  >
                    {m.common_autopilot_dismiss_task()}
                  </Button>
                {/if}
              </div>
            {:else if isFailed && onretry}
              <div class="flex items-center gap-1.5 pt-0.5">
                <Button
                  type="button"
                  size="xs"
                  variant="outline"
                  disabled={busyTaskId === String(task.id)}
                  class="h-6 px-2 text-[10px]"
                  onclick={() => onretry?.(String(task.id))}
                >
                  {m.common_retry()}
                </Button>
              </div>
            {/if}

            {#if isFailed && errorMsg}
              <div class="text-destructive bg-destructive/10 border border-destructive/20 rounded p-1.5 font-medium flex items-center gap-1.5 text-[9px]">
                <InfoCircle size={10} class="shrink-0" />
                <span class="truncate">{errorMsg}</span>
              </div>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  {/if}
</div>
