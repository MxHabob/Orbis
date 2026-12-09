<!--
  @component AiOverview
  Clean, unified AI Center Overview matching Dashboard & AcademicsOverview.
  Features interactive Avatar + animated insight ticker, 3 KPI cards,
  performance trend + curriculum knowledge card, active sessions & logs, and bottom dock.
-->
<script lang="ts">
import { onDestroy } from "svelte";
import { quadOut } from "svelte/easing";
import { fly } from "svelte/transition";
import * as m from "$lib/paraglide/messages";
import { localizeHref } from "$lib/paraglide/runtime";
import { formatNumber } from "$lib/core/i18n";
import { api, queryKeys } from "$lib/api";
import { createQuery } from "@tanstack/svelte-query";
import {
  createAiStoredSessionsQuery,
  createAutopilotDiagnosticsQuery,
  createAutopilotTasksQuery,
  createIntegrationsQuery,
} from "./queries";
import { createOrgSettingsQuery } from "$lib/features/settings/queries";
import {
  Avatar,
  AvatarController,
  type AvatarHat,
  pickNextAvatarHat,
} from "@orbis/avatar-engine";
import {
  ArrowRight,
  BookOpen,
  ClockRotateRight,
  Folder,
  Sparkles,
} from "@orbis/icons";
import {
  Card,
  CardAction,
  CardContent,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@orbis/ui/card";
import { Skeleton } from "@orbis/ui/skeleton";
import AiPerformanceTrendCard from "$lib/features/ai/components/overview/ai-performance-trend-card.svelte";

let { orgId }: { orgId: string } = $props();

// Queries
const integrationsQuery = createIntegrationsQuery(() => orgId);
const tasksQuery = createAutopilotTasksQuery(
  () => orgId,
  () => ({ limit: 10 }),
);
const diagnosticsQuery = createAutopilotDiagnosticsQuery(() => orgId);
const sessionsQuery = createAiStoredSessionsQuery(() => orgId);
const settingsQuery = createOrgSettingsQuery(() => orgId);
const curriculumQuery = createQuery(() => ({
  queryKey: queryKeys.folder.curriculum(),
  queryFn: () => api.listCurriculumFolders(),
  enabled: !!orgId,
  staleTime: 60_000,
}));

const healthStatus = $derived<"healthy" | "degraded" | "offline">(
  diagnosticsQuery.data?.is_healthy === false ? "degraded" : "healthy",
);
const activeSessions = $derived(
  Array.isArray(sessionsQuery.data) ? sessionsQuery.data : [],
);
const sessionCount = $derived(activeSessions.length);
const connectedIntegrations = $derived(
  Array.isArray(integrationsQuery.data) ? integrationsQuery.data : [],
);
const enabledIntegrationsCount = $derived(
  connectedIntegrations.filter((i) => i.is_enabled).length,
);
const curriculumFolders = $derived(curriculumQuery.data ?? []);
const recentLogs = $derived((tasksQuery.data ?? []).slice(0, 5));
const actionCount = $derived((tasksQuery.data ?? []).length);
const completedTasksCount = $derived(
  (tasksQuery.data ?? []).filter((t) => t.status === "completed").length,
);

const autopilotMode = $derived.by(() => {
  const mode = settingsQuery.data?.autopilot?.mode;
  if (!mode) return m.ai_ui_mode_automatic();
  return mode === "automatic"
    ? m.ai_ui_mode_automatic()
    : mode === "manual"
      ? m.ai_ui_mode_manual()
      : m.ai_ui_mode_suggested();
});

const isLoading = $derived(
  integrationsQuery.isPending &&
    tasksQuery.isPending &&
    sessionsQuery.isPending,
);

type TickerInsight = {
  id: string;
  text: string;
  href: string;
  variant: "warning" | "success" | "neutral";
};

const tickerInsights = $derived.by<TickerInsight[]>(() => {
  const items: TickerInsight[] = [
    {
      id: "health",
      text:
        healthStatus === "healthy"
          ? `${m.ai_center_overview_health()}: ${m.ai_ui_health_healthy()} (${autopilotMode})`
          : `${m.ai_center_overview_health()}: ${m.ai_ui_health_degraded()}`,
      href: `/${orgId}/ai-center/settings`,
      variant: healthStatus === "healthy" ? "success" : "warning",
    },
    {
      id: "curriculum",
      text: m.ai_center_curriculum_linked_count({
        count: formatNumber(curriculumFolders.length),
      }),
      href: `/${orgId}/ai-center/curriculum`,
      variant: curriculumFolders.length > 0 ? "success" : "neutral",
    },
    {
      id: "integrations",
      text: `${m.ai_center_overview_integrations()}: ${formatNumber(enabledIntegrationsCount)} / ${formatNumber(connectedIntegrations.length)}`,
      href: `/${orgId}/ai-center/integrations`,
      variant: enabledIntegrationsCount > 0 ? "success" : "warning",
    },
  ];
  return items;
});

// Interactive Avatar + Ticker (matches AcademicsOverview)
const avatarController = new AvatarController();
let currentHat = $state<AvatarHat>(pickNextAvatarHat());

const TICK_DURATION = 5000;
let tickerIndex = $state(0);
let tickerProgress = $state(0);
let isTickerHovered = $state(false);
let tickerStart = $state(Date.now());
let rafId = 0;

function tick() {
  if (!isTickerHovered && tickerInsights.length > 1) {
    const elapsed = Date.now() - tickerStart;
    tickerProgress = Math.min(elapsed / TICK_DURATION, 1);
    if (elapsed >= TICK_DURATION) {
      tickerIndex = (tickerIndex + 1) % tickerInsights.length;
      tickerStart = Date.now();
      tickerProgress = 0;
    }
  }
  rafId = requestAnimationFrame(tick);
}

function goToInsight(i: number) {
  tickerIndex = i;
  tickerStart = Date.now();
  tickerProgress = 0;
}

function handleAvatarClick() {
  currentHat = pickNextAvatarHat(currentHat);
  avatarController.tapReaction();
  if (tickerInsights.length > 1) {
    goToInsight((tickerIndex + 1) % tickerInsights.length);
  }
}

$effect(() => {
  if (tickerInsights.length > 1 && !rafId) {
    tickerStart = Date.now();
    rafId = requestAnimationFrame(tick);
  }
  return () => {
    if (rafId) cancelAnimationFrame(rafId);
    rafId = 0;
  };
});

onDestroy(() => {
  avatarController.destroy();
});

const quickLinks = $derived([
  { path: `/${orgId}/ai-center/live`, label: m.ai_center_nav_live() },
  { path: `/${orgId}/ai-center/curriculum`, label: m.ai_center_nav_curriculum() },
  { path: `/${orgId}/ai-center/integrations`, label: m.ai_center_nav_integrations() },
  { path: `/${orgId}/ai-center/permissions`, label: m.ai_center_nav_permissions() },
  { path: `/${orgId}/ai-center/settings`, label: m.ai_center_nav_settings() },
  { path: `/${orgId}/ai-center/ai-logs`, label: m.ai_center_nav_logs() },
]);
</script>

<div class="flex h-full w-full flex-col justify-between gap-5 overflow-y-auto p-6 scrollbar-hide font-sans text-start select-none">
  {#if isLoading}
    <div class="flex flex-col gap-5">
      <div class="flex flex-col lg:flex-row items-stretch gap-5">
        <div class="flex items-center gap-4 py-2 lg:w-[330px] xl:w-[370px] shrink-0">
          <Skeleton class="h-28 w-28 rounded-full shrink-0" />
          <Skeleton class="h-12 flex-1 rounded-md" />
        </div>
        <div class="flex-1 grid grid-cols-1 sm:grid-cols-2 2xl:grid-cols-3 gap-4">
          <Skeleton class="h-32 rounded-md" />
          <Skeleton class="h-32 rounded-md" />
          <Skeleton class="h-32 rounded-md sm:col-span-2 2xl:col-span-1" />
        </div>
      </div>
      <Skeleton class="h-56 w-full rounded-md" />
    </div>
  {:else}
    <div class="flex flex-col gap-5">
      <!-- Top Row: Containerless Avatar + Ticker Beside 3 Clean KPI Cards -->
      <div class="flex flex-col lg:flex-row items-stretch gap-5">
        {#if tickerInsights.length > 0}
          {@const current = tickerInsights[tickerIndex % tickerInsights.length]}
          <div
            role="region"
            aria-label={m.ai_center_nav_overview()}
            class="flex items-center justify-start gap-4 py-2 lg:w-[330px] xl:w-[370px] shrink-0"
            onmouseenter={() => (isTickerHovered = true)}
            onmouseleave={() => {
              isTickerHovered = false;
              tickerStart = Date.now();
            }}
          >
            <button
              type="button"
              onclick={handleAvatarClick}
              class="cursor-pointer focus:outline-none transition-transform duration-150 ease-out hover:-translate-y-1 active:translate-y-0 shrink-0"
              aria-label="Interactive Avatar"
            >
              <Avatar
                controller={avatarController}
                hat={currentHat}
                width="112px"
                height="112px"
              />
            </button>

            <div class="flex flex-col items-start gap-2.5 min-w-0 flex-1">
              <div class="relative h-12 w-full overflow-hidden flex items-center justify-start">
                {#key tickerIndex}
                  <a
                    href={localizeHref(current.href)}
                    in:fly={{ y: 5, opacity: 0, duration: 160, easing: quadOut }}
                    out:fly={{ y: -5, opacity: 0, duration: 160, easing: quadOut }}
                    class="absolute inset-0 flex items-center justify-start gap-2.5 text-sm sm:text-base font-medium text-foreground/90 hover:text-primary transition-colors leading-snug"
                  >
                    <span
                      class="h-2 w-2 rounded-full shrink-0 {current.variant === 'warning'
                        ? 'bg-amber-500'
                        : current.variant === 'success'
                          ? 'bg-emerald-500'
                          : 'bg-muted-foreground/40'}"
                    ></span>
                    <span class="line-clamp-2">{current.text}</span>
                  </a>
                {/key}
              </div>

              {#if tickerInsights.length > 1}
                <div class="flex items-center justify-start gap-1.5">
                  {#each tickerInsights as insight, i (insight.id)}
                    <button
                      type="button"
                      class="cursor-pointer py-1.5 -my-1.5 focus:outline-none"
                      aria-label={insight.text}
                      onclick={() => {
                        goToInsight(i);
                        avatarController.tapReaction();
                      }}
                      onmouseenter={() => goToInsight(i)}
                    >
                      <div class="relative h-[2px] w-4 rounded-full bg-primary/15 overflow-hidden">
                        <div
                          class="absolute inset-0 bg-primary/60 rounded-full origin-left rtl:origin-right"
                          style="transform: scaleX({i === tickerIndex ? tickerProgress : 0});"
                        ></div>
                      </div>
                    </button>
                  {/each}
                </div>
              {/if}
            </div>
          </div>
        {/if}

        <!-- 3 KPI Cards -->
        <div class="flex-1 grid grid-cols-1 sm:grid-cols-2 2xl:grid-cols-3 gap-4">
          <a href={localizeHref(`/${orgId}/ai-center/live`)} class="block h-full group">
            <Card class="flex flex-col justify-between h-full transition-colors group-hover:border-primary/40">
              <CardContent class="p-5 flex flex-col justify-between gap-4 h-full">
                <div class="flex items-baseline justify-between gap-2">
                  <span class="text-sm font-medium text-muted-foreground">{m.ai_center_overview_sessions()}</span>
                  <span class="text-xs font-mono text-muted-foreground">{autopilotMode}</span>
                </div>
                <div class="text-3xl sm:text-4xl font-bold font-mono text-foreground leading-none tabular-nums">
                  {formatNumber(sessionCount)}
                </div>
                <div class="h-2 w-full rounded-full bg-muted overflow-hidden">
                  <div class="h-full rounded-full bg-primary/80" style:width="{sessionCount > 0 ? '100%' : '0%'}"></div>
                </div>
              </CardContent>
            </Card>
          </a>

          <a href={localizeHref(`/${orgId}/ai-center/curriculum`)} class="block h-full group">
            <Card class="flex flex-col justify-between h-full transition-colors group-hover:border-primary/40">
              <CardContent class="p-5 flex flex-col justify-between gap-4 h-full">
                <div class="flex items-baseline justify-between gap-2">
                  <span class="text-sm font-medium text-muted-foreground">{m.ai_center_overview_knowledge_title()}</span>
                  <span class="text-xs font-mono text-muted-foreground">{m.ai_center_nav_curriculum()}</span>
                </div>
                <div class="text-3xl sm:text-4xl font-bold font-mono text-foreground leading-none tabular-nums">
                  {formatNumber(curriculumFolders.length)}
                </div>
                <div class="h-2 w-full rounded-full bg-muted overflow-hidden">
                  <div class="h-full rounded-full bg-emerald-500/80" style:width="{curriculumFolders.length > 0 ? '100%' : '0%'}"></div>
                </div>
              </CardContent>
            </Card>
          </a>

          <a href={localizeHref(`/${orgId}/ai-center/integrations`)} class="block h-full group sm:col-span-2 2xl:col-span-1">
            <Card class="flex flex-col justify-between h-full transition-colors group-hover:border-primary/40">
              <CardContent class="p-5 flex flex-col justify-between gap-4 h-full">
                <div class="flex items-baseline justify-between gap-2">
                  <span class="text-sm font-medium text-muted-foreground">{m.ai_center_overview_integrations()}</span>
                  <span class="text-xs font-mono text-muted-foreground">
                    {formatNumber(completedTasksCount)}/{formatNumber(actionCount)}
                  </span>
                </div>
                <div class="text-3xl sm:text-4xl font-bold font-mono text-foreground leading-none tabular-nums">
                  {formatNumber(enabledIntegrationsCount)}<span class="text-sm font-normal text-muted-foreground"> / {formatNumber(connectedIntegrations.length)}</span>
                </div>
                <div class="h-2 w-full rounded-full bg-muted overflow-hidden">
                  <div
                    class="h-full rounded-full bg-primary transition-all"
                    style:width="{connectedIntegrations.length > 0 ? Math.round((enabledIntegrationsCount / connectedIntegrations.length) * 100) : 0}%"
                  ></div>
                </div>
              </CardContent>
            </Card>
          </a>
        </div>
      </div>

      <!-- Performance Trend Chart -->
      <AiPerformanceTrendCard {orgId} {isLoading} />

      <!-- Second Row: Curriculum Knowledge Folders & Recent Activity -->
      <div class="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <Card class="flex flex-col min-h-[240px]">
          <CardHeader class="flex flex-row items-center justify-between py-4 px-5 border-b border-border/40">
            <CardTitle class="text-sm font-semibold flex items-center gap-2">
              <BookOpen size={14} class="text-primary" />
              <span>{m.ai_center_overview_knowledge_title()}</span>
            </CardTitle>
            <CardAction>
              <a href={localizeHref(`/${orgId}/ai-center/curriculum`)} class="text-xs text-primary hover:underline flex items-center gap-1 font-semibold">
                <span>{m.ai_center_nav_curriculum()}</span>
                <ArrowRight size={10} class="rtl:rotate-180" />
              </a>
            </CardAction>
          </CardHeader>
          <CardContent class="p-5 flex-1">
            {#if curriculumFolders.length === 0}
              <div class="h-full flex flex-col items-center justify-center text-center gap-1.5 py-6">
                <Folder size={22} class="text-muted-foreground" />
                <p class="text-sm font-medium text-foreground">{m.ai_center_curriculum_empty()}</p>
                <p class="text-xs text-muted-foreground max-w-xs">{m.ai_center_curriculum_empty_desc()}</p>
              </div>
            {:else}
              <div class="grid grid-cols-1 sm:grid-cols-2 gap-2.5 max-h-[220px] overflow-y-auto scrollbar-hide">
                {#each curriculumFolders.slice(0, 8) as folder (folder.id)}
                  <a
                    href={localizeHref(`/${orgId}/ai-center/curriculum`)}
                    class="flex items-center gap-2.5 rounded-md border border-border/70 bg-muted/20 px-3 py-2.5 hover:border-primary/40 transition-colors min-w-0"
                  >
                    <Folder size={15} class="text-primary shrink-0" />
                    <span class="text-sm font-medium text-foreground truncate">{folder.name}</span>
                  </a>
                {/each}
              </div>
            {/if}
          </CardContent>
        </Card>

        <Card class="flex flex-col min-h-[240px]">
          <CardHeader class="flex flex-row items-center justify-between py-4 px-5 border-b border-border/40">
            <CardTitle class="text-sm font-semibold flex items-center gap-2">
              <ClockRotateRight size={14} class="text-primary" />
              <span>{m.ai_center_overview_recent_activity()}</span>
            </CardTitle>
            <CardAction>
              <a href={localizeHref(`/${orgId}/ai-center/ai-logs`)} class="text-xs text-primary hover:underline flex items-center gap-1 font-semibold">
                <span>{m.ai_ui_view_all()}</span>
                <ArrowRight size={10} class="rtl:rotate-180" />
              </a>
            </CardAction>
          </CardHeader>
          <CardContent class="p-5 flex-1">
            {#if recentLogs.length > 0}
              <div class="divide-y divide-border border border-border rounded-md overflow-hidden bg-muted/10">
                {#each recentLogs as log}
                  <div class="px-4 py-2.5 flex items-center justify-between gap-2 hover:bg-muted/20 transition-colors">
                    <div class="flex items-center gap-2.5 min-w-0">
                      <span class="w-2 h-2 rounded-full {log.status === 'completed' ? 'bg-primary' : log.status === 'failed' ? 'bg-destructive' : 'bg-muted-foreground/60'} shrink-0"></span>
                      <div class="min-w-0">
                        <code class="text-[11px] font-mono font-semibold text-foreground">{log.task_type || m.ai_ui_automation_task()}</code>
                        <p class="text-[11px] text-muted-foreground truncate">{log.error_log || log.reason || (log.status === 'completed' ? m.ai_ui_task_executed_period() : m.ai_ui_scheduled_for_next_run())}</p>
                      </div>
                    </div>
                    <span class="text-[10px] text-muted-foreground font-mono shrink-0">{log.scheduled_at || log.executed_at || "—"}</span>
                  </div>
                {/each}
              </div>
            {:else}
              <div class="h-full flex flex-col items-center justify-center text-center gap-1.5 py-6">
                <Sparkles size={22} class="text-muted-foreground" />
                <p class="text-sm font-medium text-foreground">{m.ai_ui_no_active_agent_sessions()}</p>
              </div>
            {/if}
          </CardContent>
          <CardFooter class="justify-between text-[11px] text-muted-foreground border-t border-border/40 py-3 px-5">
            <span>{m.ai_ui_processing_engines_policy_description()}</span>
            <a href={localizeHref(`/${orgId}/ai-center/settings`)} class="text-primary hover:underline flex items-center gap-1 font-semibold">
              <span>{m.ai_ui_configure_models()}</span>
              <ArrowRight size={10} class="rtl:rotate-180" />
            </a>
          </CardFooter>
        </Card>
      </div>
    </div>

    <!-- Bottom Centered Action Dock -->
    <div class="flex flex-wrap items-center justify-center gap-2 pt-2">
      {#each quickLinks as item (item.path)}
        <a
          href={localizeHref(item.path)}
          class="inline-flex items-center rounded-md border border-border bg-card px-4 py-2 text-xs sm:text-sm font-medium text-muted-foreground hover:border-primary/50 hover:text-foreground transition-colors"
        >
          {item.label}
        </a>
      {/each}
    </div>
  {/if}
</div>
