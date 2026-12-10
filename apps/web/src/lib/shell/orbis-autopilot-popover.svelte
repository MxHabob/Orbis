<script lang="ts">
import { LoadingIndicator } from "@orbis/ui";
import * as m from "$lib/paraglide/messages";
import { Button } from "@orbis/ui/button";
import { Badge } from "@orbis/ui/badge";
import { Popover, PopoverTrigger, PopoverContent } from "@orbis/ui/popover";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
  TooltipProvider,
} from "@orbis/ui/tooltip";
import { Skeleton } from "@orbis/ui/skeleton";
import { Bolt, Refresh, Settings, Sparkles } from "@orbis/icons";

import { formatDate } from "$lib/core/i18n";
import {
  createAutopilotConfigQuery,
  createAutopilotTasksQuery,
  createAutopilotDiagnosticsQuery,
  createIntegrationCapabilitiesQuery,
  useDismissAutopilotTask,
  useExecuteAutopilotTask,
  useRetryAutopilotTask,
  useRunAutopilotTick,
} from "$lib/features/ai/queries";
import { toast } from "@orbis/ui";
import { soundEngine } from "$lib/core/sound/sound-engine.svelte";
import { extractErrorMessage } from "$lib/api";
import AutopilotSuggestions from "./autopilot-suggestions.svelte";

let { orgId = "" }: { orgId?: string } = $props();

// Autopilot Queries
const configQuery = createAutopilotConfigQuery(() => orgId);
const config = $derived(configQuery.data);

const tasksQuery = createAutopilotTasksQuery(() => orgId);
const tasks = $derived(tasksQuery.data ?? []);

const diagnosticsQuery = createAutopilotDiagnosticsQuery(() => orgId);
const diagnostics = $derived(diagnosticsQuery.data);
const capabilitiesQuery = createIntegrationCapabilitiesQuery(() => orgId);
const capabilities = $derived(capabilitiesQuery.data ?? []);
const notificationChannels = $derived(
  Array.from(
    new Set(
      capabilities
        .filter((c) =>
          ["email", "sms", "whatsapp", "push"].includes(c.method_id),
        )
        .map((c) => c.method_id.toUpperCase()),
    ),
  ),
);

// Mutations
const runTickMutation = useRunAutopilotTick();
const executeTaskMutation = useExecuteAutopilotTask();
const retryTaskMutation = useRetryAutopilotTask();
const dismissTaskMutation = useDismissAutopilotTask();

// Diagnostics state
const hasDiagnosticsWarning = $derived(
  Boolean(
    diagnostics &&
      ((diagnostics.stuck_tasks?.length ?? 0) > 0 ||
        (diagnostics.overdue_tasks?.length ?? 0) > 0),
  ),
);

let hasSeededTasks = false;
const seenTaskStatuses = new Map<string, string>();
let prevDiagWarning = false;

$effect(() => {
  const list = tasks;
  if (!tasksQuery.isSuccess) return;
  if (!hasSeededTasks) {
    for (const task of list) {
      if (task?.id)
        seenTaskStatuses.set(String(task.id), String(task.status ?? ""));
    }
    hasSeededTasks = true;
    return;
  }
  for (const task of list) {
    if (!task?.id) continue;
    const id = String(task.id);
    const nextStatus = String(task.status ?? "");
    const prevStatus = seenTaskStatuses.get(id);
    if (prevStatus === undefined) {
      seenTaskStatuses.set(id, nextStatus);
      soundEngine.play("ai", {
        category: "notifications",
        dedupeKey: `autopilot:new:${id}`,
      });
    } else if (prevStatus !== nextStatus) {
      seenTaskStatuses.set(id, nextStatus);
      if (nextStatus === "completed" || nextStatus === "failed") {
        soundEngine.play(nextStatus === "completed" ? "success" : "error", {
          category: "tasks",
          dedupeKey: `autopilot:done:${id}`,
        });
      }
    }
  }
});

$effect(() => {
  if (!diagnosticsQuery.isSuccess) return;
  const current = hasDiagnosticsWarning;
  if (current && !prevDiagWarning) {
    soundEngine.play("warning", {
      category: "notifications",
      dedupeKey: "autopilot:diag-warning",
    });
  }
  prevDiagWarning = current;
});

function handleOpenChange(open: boolean) {
  if (open) {
    configQuery.refetch?.();
    tasksQuery.refetch?.();
    diagnosticsQuery.refetch?.();
  }
}

// Friendly task name mapper covering all domain task types
function getTaskTypeLabel(type: string): string {
  switch (type) {
    case "enrollment_open":
      return m.common_autopilot_task_enrollment_open();
    case "enrollment_close":
      return m.common_autopilot_task_enrollment_close();
    case "grade_entry_open":
      return m.common_autopilot_task_grade_entry_open();
    case "grade_entry_close":
      return m.common_autopilot_task_grade_entry_close();
    case "period_lock":
      return (
        m.common_autopilot_task_period_lock?.() ||
        m.autopilot_task_period_lock?.() ||
        m.common_autopilot_task_period_lock()
      );
    case "period_activate":
    case "period_transition":
      return (
        m.common_autopilot_task_period_transition?.() ||
        m.ui_autopilot_period_transition()
      );
    case "year_activate":
      return m.common_phase_active();
    case "year_close":
      return m.common_autopilot_task_year_close();
    case "generate_report":
    case "report_generation":
      return m.common_autopilot_task_report_generation();
    case "backup":
    case "backup_database":
      return (
        m.common_autopilot_task_backup?.() || m.ui_autopilot_system_backup()
      );
    case "promotion_dry_run":
      return m.common_autopilot_task_promotion_dry_run();
    case "promotion_execute":
      return (
        m.common_autopilot_task_promotion_execute?.() ||
        m.ui_autopilot_execute_student_promotion()
      );
    case "attendance_warning":
      return (
        m.common_autopilot_task_attendance_warning?.() ||
        m.ui_autopilot_attendance_warning()
      );
    case "late_fee_reminder":
    case "fee_due_notice":
      return (
        m.common_autopilot_task_fee_due_notice?.() ||
        m.ui_autopilot_fee_due_notice()
      );
    case "sync_calendar":
      return (
        m.common_autopilot_task_sync_calendar?.() ||
        m.ui_autopilot_sync_calendar()
      );
    case "stale_task_cleanup":
      return (
        m.common_autopilot_task_stale_task_cleanup?.() ||
        m.ui_autopilot_cleanup_stale_tasks()
      );
    case "health_check":
      return (
        m.common_autopilot_task_health_check?.() ||
        m.ui_autopilot_health_check()
      );
    default:
      return type;
  }
}

// Mode badge label
function getModeLabel(mode?: string): string {
  switch (mode) {
    case "automatic":
      return (
        m.common_autopilot_popover_mode_automatic?.() || m.ui_autopilot_auto()
      );
    case "suggested":
      return (
        m.common_autopilot_popover_mode_suggested?.() ||
        m.ui_autopilot_suggested()
      );
    case "manual":
      return (
        m.common_autopilot_popover_mode_manual?.() || m.common_dt_type_manual()
      );
    default:
      return m.common_phase_active();
  }
}

async function handleRunTick() {
  if (!orgId) return;
  soundEngine.play("ai", {
    category: "tasks",
    dedupeKey: "autopilot:tick-start",
  });
  try {
    await toast.promise(runTickMutation.mutateAsync({ orgId }), {
      loading: m.common_autopilot_popover_tick_running(),
      success: () => m.common_autopilot_popover_run_tick(),
      error: (e) =>
        extractErrorMessage(e) || m.common_autopilot_popover_run_tick(),
    });
  } catch (e: unknown) {
    toast.error(extractErrorMessage(e));
  }
}
</script>

<Popover onOpenChange={handleOpenChange}>
  <PopoverTrigger>
    {#snippet child({ props }: { props: any })}
      <TooltipProvider>
        <Tooltip>
          <TooltipTrigger>
            <Button 
              {...props}
              variant="outline" 
              size="icon-sm" 
              class="relative cursor-pointer"
              aria-label={m.common_autopilot_popover_title()}
            >
              <Bolt size={16} strokeWidth={1.8} class="text-foreground" />
              
              {#if hasDiagnosticsWarning}
                <span class="absolute -top-0.5 -inset-e-0.5 size-1.5 rounded-full bg-destructive border border-background"></span>
              {:else if config?.enabled}
                <span class="absolute -top-0.5 -inset-e-0.5 size-1.5 rounded-full bg-success border border-background"></span>
              {:else}
                <span class="absolute -top-0.5 -inset-e-0.5 size-1.5 rounded-full bg-muted-foreground/60 border border-background"></span>
              {/if}
            </Button>
          </TooltipTrigger>
          <TooltipContent side="inline-end" sideOffset={12}>
            {m.common_autopilot_popover_title()}
          </TooltipContent>
        </Tooltip>
      </TooltipProvider>
    {/snippet}
  </PopoverTrigger>
  
  <PopoverContent
    side="inline-end"
    align="end"
    sideOffset={12}
    class="flex [--orbis-overlay-max-height:min(40rem,calc(100dvh-4rem))] w-[min(340px,calc(100dvw-1rem))] flex-col gap-0 overflow-hidden border border-border bg-card p-0 text-start font-sans shadow-md"
  >
    <!-- Header -->
    <div class="flex items-center justify-between gap-2 border-b border-border/60 px-3.5 py-2.5">
      <div class="flex min-w-0 flex-1 items-center gap-2">
        <span class="truncate text-xs font-semibold text-foreground">{m.common_autopilot_popover_title()}</span>

        {#if !config}
          <Skeleton class="h-4 w-12" />
        {:else if !config.enabled}
          <Badge variant="outline" class="h-5 text-[10px] font-semibold text-muted-foreground shrink-0">
            {m.common_status_disabled()}
          </Badge>
        {:else}
          <Badge variant="success" class="h-5 text-[10px] font-semibold shrink-0">
            {getModeLabel(config.mode)}
          </Badge>
        {/if}
      </div>

      <!-- Quick Header Action Links -->
      <div class="flex items-center gap-0.5 shrink-0">
        <Button
          href="/{orgId}/ai-center"
          variant="ghost"
          size="icon-sm"
          class="size-7 text-muted-foreground hover:text-foreground"
          title={m.common_autopilot_popover_ai_center()}
          aria-label={m.common_autopilot_popover_ai_center()}
        >
          <Sparkles size={14} />
        </Button>

        <Button
          href="/{orgId}/ai-center/settings"
          variant="ghost"
          size="icon-sm"
          class="size-7 text-muted-foreground hover:text-foreground"
          title={m.common_autopilot_popover_config_title()}
          aria-label={m.common_autopilot_popover_config_title()}
        >
          <Settings size={14} />
        </Button>
      </div>
    </div>

    <!-- Diagnostics Panel (Stuck / Overdue Alerts) -->
    {#if hasDiagnosticsWarning && diagnostics}
      <div class="flex items-center gap-1.5 border-b border-destructive/15 bg-destructive/5 px-4 py-2 text-[10px] text-destructive">
        <span class="min-w-0 font-bold [overflow-wrap:anywhere]">{m.common_autopilot_popover_diagnostics_warning()}</span>
        <span class="ms-auto text-[9px] text-destructive/80">{(diagnostics.stuck_tasks?.length ?? 0) + (diagnostics.overdue_tasks?.length ?? 0)}</span>
      </div>
    {/if}

    <!-- Query Error Alert (Prevents Silent Backend Failures) -->
    {#if tasksQuery.isError || configQuery.isError || diagnosticsQuery.isError}
      <div class="flex items-center justify-between gap-2 border-b border-destructive/20 bg-destructive/5 px-3.5 py-2 text-[11px] text-destructive">
        <span class="min-w-0 [overflow-wrap:anywhere]">
          {extractErrorMessage(tasksQuery.error ?? configQuery.error ?? diagnosticsQuery.error)}
        </span>
        <Button
          variant="ghost"
          size="xs"
          class="h-6 shrink-0 px-2 text-[10px] text-destructive hover:text-destructive"
          onclick={() => {
            void configQuery.refetch();
            void tasksQuery.refetch();
            void diagnosticsQuery.refetch();
          }}
        >
          {m.common_retry()}
        </Button>
      </div>
    {/if}

    <!-- Active Alert Channels Strip -->
    <div class="flex flex-wrap items-center justify-between gap-2 border-b border-border/50 bg-muted/15 px-3.5 py-1.5 text-[10px] text-muted-foreground">
      <span>{m.common_autopilot_channels_label()}</span>
      <span class="font-medium text-foreground">
        {notificationChannels.length > 0 ? notificationChannels.join(" · ") : m.common_autopilot_in_app_only()}
      </span>
    </div>

    <!-- Planned Tasks List -->
    <AutopilotSuggestions 
      {tasks} 
      isLoading={tasksQuery.isLoading} 
      {config} 
      {getTaskTypeLabel}
      busyTaskId={executeTaskMutation.isPending
        ? String(executeTaskMutation.variables ?? "")
        : retryTaskMutation.isPending
          ? String(retryTaskMutation.variables ?? "")
          : dismissTaskMutation.isPending
            ? String(dismissTaskMutation.variables ?? "")
            : ""}
      onexecute={async (id) => {
        try {
          await executeTaskMutation.mutateAsync(id);
        } catch (e) {
          toast.error(extractErrorMessage(e));
        }
      }}
      onretry={async (id) => {
        try {
          await retryTaskMutation.mutateAsync(id);
        } catch (e) {
          toast.error(extractErrorMessage(e));
        }
      }}
      ondismiss={async (id) => {
        try {
          await dismissTaskMutation.mutateAsync(id);
        } catch (e) {
          toast.error(extractErrorMessage(e));
        }
      }}
    />

    <!-- Manual Execution Actions -->
    <div class="border-t border-border/60 bg-muted/20 px-3.5 py-2.5">
      <Button
        variant="outline"
        size="sm"
        class="h-8 w-full cursor-pointer text-xs font-medium flex items-center justify-center gap-1.5"
        onclick={handleRunTick}
        disabled={runTickMutation.isPending}
      >
        {#if runTickMutation.isPending}<LoadingIndicator size={13} />{:else}<Refresh size={13} />{/if}
        {#if runTickMutation.isPending}
          {m.common_autopilot_popover_tick_running()}
        {:else}
          {m.common_autopilot_popover_run_tick()}
        {/if}
      </Button>
    </div>
  </PopoverContent>
</Popover>
