<!--
  @component AiOverview
  Streamlined AI Center command overview focused on system readiness,
  integrations, curriculum knowledge, performance trend, and recent activity.
-->
<script lang="ts">
import { onDestroy } from "svelte";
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
  BookOpen,
  ClockRotateRight,
  Cube,
  Folder,
  Sparkles,
} from "@orbis/icons";
import {
  Card,
  CardAction,
  CardContent,
  CardHeader,
  CardTitle,
} from "@orbis/ui/card";
import { Skeleton } from "@orbis/ui/skeleton";
import AiPerformanceTrendCard from "$lib/features/ai/components/overview/ai-performance-trend-card.svelte";

let { orgId }: { orgId: string } = $props();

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

const isHealthy = $derived(diagnosticsQuery.data?.is_healthy !== false);
const activeSessions = $derived(
  Array.isArray(sessionsQuery.data) ? sessionsQuery.data : [],
);
const connectedIntegrations = $derived(
  Array.isArray(integrationsQuery.data) ? integrationsQuery.data : [],
);
const enabledIntegrationsCount = $derived(
  connectedIntegrations.filter((i) => i.is_enabled).length,
);
const curriculumFolders = $derived(curriculumQuery.data ?? []);
const recentLogs = $derived((tasksQuery.data ?? []).slice(0, 6));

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

const avatarController = new AvatarController();
let currentHat = $state<AvatarHat>(pickNextAvatarHat());

function handleAvatarClick() {
  currentHat = pickNextAvatarHat(currentHat);
  avatarController.tapReaction();
}

onDestroy(() => {
  avatarController.destroy();
});

const quickLinks = $derived([
  { path: `/${orgId}/ai-center/live`, label: m.ai_center_nav_live() },
  {
    path: `/${orgId}/ai-center/curriculum`,
    label: m.ai_center_nav_curriculum(),
  },
  {
    path: `/${orgId}/ai-center/integrations`,
    label: m.ai_center_nav_integrations(),
  },
  {
    path: `/${orgId}/ai-center/permissions`,
    label: m.ai_center_nav_permissions(),
  },
  { path: `/${orgId}/ai-center/settings`, label: m.ai_center_nav_settings() },
  { path: `/${orgId}/ai-center/ai-logs`, label: m.ai_center_nav_logs() },
]);
</script>

<div class="flex h-full w-full flex-col justify-between gap-5 overflow-y-auto p-6 scrollbar-hide font-sans text-start select-none">
  {#if isLoading}
    <div class="flex flex-col gap-5">
      <div class="grid grid-cols-1 md:grid-cols-4 gap-4">
        <Skeleton class="h-24 rounded-md" />
        <Skeleton class="h-24 rounded-md" />
        <Skeleton class="h-24 rounded-md" />
        <Skeleton class="h-24 rounded-md" />
      </div>
      <Skeleton class="h-56 w-full rounded-md" />
    </div>
  {:else}
    <div class="flex flex-col gap-5">
      <!-- Compact Command Strip: Status Avatar + 3 Clean Metric Tiles -->
      <div class="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-4 items-stretch">
        <Card class="flex items-center justify-between px-4 py-3">
          <div class="flex items-center gap-3 min-w-0">
            <button
              type="button"
              onclick={handleAvatarClick}
              class="cursor-pointer focus:outline-none transition-transform duration-150 hover:-translate-y-0.5 shrink-0"
              aria-label="Interactive Avatar"
            >
              <Avatar
                controller={avatarController}
                hat={currentHat}
                width="64px"
                height="64px"
              />
            </button>
            <div class="flex flex-col gap-1 min-w-0">
              <div class="flex items-center gap-1.5">
                <span class="h-2 w-2 rounded-full shrink-0 {isHealthy ? 'bg-emerald-500' : 'bg-amber-500'}"></span>
                <span class="text-sm font-semibold text-foreground truncate">
                  {isHealthy ? m.ai_ui_health_healthy() : m.ai_ui_health_degraded()}
                </span>
              </div>
              <span class="text-xs font-mono text-muted-foreground truncate">{autopilotMode}</span>
            </div>
          </div>
        </Card>

        <a href={localizeHref(`/${orgId}/ai-center/integrations`)} class="block group">
          <Card class="h-full transition-colors group-hover:border-primary/40">
            <CardContent class="p-4 flex items-center justify-between gap-3 h-full">
              <div class="flex flex-col gap-1">
                <span class="text-xs font-medium text-muted-foreground">{m.ai_center_overview_integrations()}</span>
                <span class="text-2xl font-bold font-mono tabular-nums text-foreground">
                  {formatNumber(enabledIntegrationsCount)}<span class="text-xs font-normal text-muted-foreground"> / {formatNumber(connectedIntegrations.length)}</span>
                </span>
              </div>
              <Cube size={18} class="text-muted-foreground group-hover:text-primary transition-colors shrink-0" />
            </CardContent>
          </Card>
        </a>

        <a href={localizeHref(`/${orgId}/ai-center/curriculum`)} class="block group">
          <Card class="h-full transition-colors group-hover:border-primary/40">
            <CardContent class="p-4 flex items-center justify-between gap-3 h-full">
              <div class="flex flex-col gap-1">
                <span class="text-xs font-medium text-muted-foreground">{m.ai_center_overview_knowledge_title()}</span>
                <span class="text-2xl font-bold font-mono tabular-nums text-foreground">
                  {formatNumber(curriculumFolders.length)}
                </span>
              </div>
              <BookOpen size={18} class="text-muted-foreground group-hover:text-primary transition-colors shrink-0" />
            </CardContent>
          </Card>
        </a>

        <a href={localizeHref(`/${orgId}/ai-center/live`)} class="block group">
          <Card class="h-full transition-colors group-hover:border-primary/40">
            <CardContent class="p-4 flex items-center justify-between gap-3 h-full">
              <div class="flex flex-col gap-1">
                <span class="text-xs font-medium text-muted-foreground">{m.ai_center_overview_sessions()}</span>
                <span class="text-2xl font-bold font-mono tabular-nums text-foreground">
                  {formatNumber(activeSessions.length)}
                </span>
              </div>
              <Sparkles size={18} class="text-muted-foreground group-hover:text-primary transition-colors shrink-0" />
            </CardContent>
          </Card>
        </a>
      </div>

      <!-- Main Workspace: Trend Chart (2 cols) + Linked Curriculum & Activity (1 col) -->
      <div class="grid grid-cols-1 lg:grid-cols-3 gap-4 items-stretch">
        <div class="lg:col-span-2">
          <AiPerformanceTrendCard {orgId} {isLoading} />
        </div>

        <Card class="flex flex-col">
          <CardHeader class="flex flex-row items-center justify-between py-4 px-5 border-b border-border/40">
            <CardTitle class="text-sm font-semibold flex items-center gap-2">
              {#if curriculumFolders.length > 0}
                <Folder size={14} class="text-primary" />
                <span>{m.ai_center_overview_knowledge_title()}</span>
              {:else}
                <ClockRotateRight size={14} class="text-primary" />
                <span>{m.ai_center_overview_recent_activity()}</span>
              {/if}
            </CardTitle>
            <CardAction>
              <a
                href={localizeHref(
                  curriculumFolders.length > 0
                    ? `/${orgId}/ai-center/curriculum`
                    : `/${orgId}/ai-center/ai-logs`,
                )}
                class="text-xs font-mono text-muted-foreground hover:text-primary transition-colors"
              >
                {formatNumber(
                  curriculumFolders.length > 0
                    ? curriculumFolders.length
                    : recentLogs.length,
                )}
              </a>
            </CardAction>
          </CardHeader>

          <CardContent class="p-4 flex-1 flex flex-col gap-2 overflow-y-auto max-h-[240px] scrollbar-hide">
            {#if curriculumFolders.length > 0}
              {#each curriculumFolders.slice(0, 5) as folder (folder.id)}
                {@const meta = folder.metadata as Record<string, unknown> | null | undefined}
                {@const subj = typeof meta?.subject_name === "string" ? meta.subject_name : ""}
                <a
                  href={localizeHref(`/${orgId}/ai-center/curriculum`)}
                  class="flex items-center justify-between gap-2 rounded-md border border-border/70 bg-background/50 px-3 py-2 hover:border-primary/40 transition-colors min-w-0"
                >
                  <div class="flex items-center gap-2 min-w-0">
                    <Folder size={14} class="text-primary shrink-0" />
                    <span class="text-sm font-medium text-foreground truncate">{folder.name}</span>
                  </div>
                  {#if subj}
                    <span class="text-[11px] font-mono text-muted-foreground shrink-0 truncate max-w-[90px]">{subj}</span>
                  {/if}
                </a>
              {/each}
            {:else if recentLogs.length > 0}
              {#each recentLogs as log}
                <div class="flex items-center justify-between gap-2 rounded-md border border-border/60 px-3 py-2">
                  <div class="flex items-center gap-2 min-w-0">
                    <span class="w-2 h-2 rounded-full {log.status === 'completed' ? 'bg-primary' : log.status === 'failed' ? 'bg-destructive' : 'bg-muted-foreground/60'} shrink-0"></span>
                    <code class="text-[11px] font-mono font-semibold text-foreground truncate">{log.task_type || m.ai_ui_automation_task()}</code>
                  </div>
                  <span class="text-[10px] text-muted-foreground font-mono shrink-0">{log.scheduled_at || log.executed_at || "—"}</span>
                </div>
              {/each}
            {:else}
              <div class="flex-1 flex items-center justify-center text-sm text-muted-foreground">
                {m.ai_center_curriculum_empty()}
              </div>
            {/if}
          </CardContent>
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
