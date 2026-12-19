<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import { formatDate } from "#lib/core/i18n";
import {
  ArrowRight,
  Calendar,
  CheckCircle,
  Clipboard,
  Document,
  Home,
  Pencil,
  ShieldCheck,
  Users,
} from "@orbis/icons";
import { Button } from "@orbis/ui/button";
import type { ExamSessionDto } from "#lib/api";
import ExamStatusBadge from "#lib/features/exams/components/status-badge.svelte";

export type ControlStudioTab =
  | "schedules"
  | "committees"
  | "seating"
  | "proctors"
  | "secret_control"
  | "audit"
  | "reports";

let {
  activeTab = $bindable<ControlStudioTab>("schedules"),
  session,
  sessionTitle,
  schedulesCount,
  hallsCount,
  seatingCount,
  committeesCount = 0,
  proctorsCount,
  candidatesCount,
  pendingEnrollmentCount = 0,
  readinessPct,
  canWriteSession,
  onSelectTab,
  onEdit,
  onBack,
}: {
  activeTab: ControlStudioTab;
  session: ExamSessionDto;
  sessionTitle: string;
  schedulesCount: number;
  hallsCount: number;
  seatingCount: number;
  committeesCount?: number;
  proctorsCount: number;
  candidatesCount: number;
  pendingEnrollmentCount?: number;
  readinessPct: number;
  canWriteSession: boolean;
  onSelectTab?: (tab: ControlStudioTab) => void;
  onEdit: () => void;
  onBack: () => void;
} = $props();

const isAr = $derived(getLocale() === "ar");
const stepNum = (n: number) => (isAr ? n.toLocaleString("ar-EG") : String(n));

const navItems = $derived.by(() => {
  const policy = session.control_policy;
  const raw = [
    {
      id: "schedules" as const,
      label: m.common_exams_detail_schedule(),
      icon: Calendar,
      badge: schedulesCount > 0 ? schedulesCount : null,
      visible: true,
    },
    {
      id: "committees" as const,
      label: m.exams_step_committees(),
      icon: Home,
      badge:
        committeesCount > 0
          ? committeesCount
          : hallsCount > 0
            ? hallsCount
            : null,
      visible: policy?.use_committees ?? true,
    },
    {
      id: "seating" as const,
      label: m.common_exams_detail_seating(),
      icon: Clipboard,
      badge:
        candidatesCount > 0
          ? `${seatingCount}/${candidatesCount}`
          : seatingCount > 0
            ? seatingCount
            : null,
      visible: policy?.use_seating_numbers ?? true,
    },
    {
      id: "proctors" as const,
      label: m.common_exams_stat_proctors(),
      icon: Users,
      badge: proctorsCount > 0 ? proctorsCount : null,
      visible: true,
    },
    {
      id: "secret_control" as const,
      label: m.exams_secret_title(),
      icon: ShieldCheck,
      badge: null,
      visible: policy?.use_secret_numbers ?? true,
    },
    {
      id: "audit" as const,
      label: m.exams_step_audit(),
      icon: CheckCircle,
      badge: session.grades_approved_at ? "✓" : null,
      visible: true,
    },
    {
      id: "reports" as const,
      label: m.common_nav_reports(),
      icon: Document,
      badge: null,
      visible: true,
    },
  ];
  return raw
    .filter((item) => item.visible)
    .map((item, idx) => ({ ...item, step: stepNum(idx + 1) }));
});
</script>

<aside class="flex h-auto max-h-64 w-full shrink-0 flex-col overflow-y-auto scrollbar-hide select-none border-b border-border/60 bg-background @min-[52rem]/workspace:h-full @min-[52rem]/workspace:max-h-none @min-[52rem]/workspace:w-64 @min-[52rem]/workspace:border-e @min-[52rem]/workspace:border-b-0">
  <!-- Header matching StudioSidebar / SidebarNav -->
  <div class="flex h-14 shrink-0 items-center justify-between gap-2 border-b border-border/60 px-3">
    <Button
      type="button"
      variant="ghost"
      size="xs"
      class="h-7 shrink-0 gap-1 px-2 text-[11px] text-muted-foreground hover:bg-transparent"
      onclick={onBack}
    >
      <ArrowRight size={12} class="rtl:rotate-0 ltr:rotate-180" />
      <span>{m.academics_studio_back()}</span>
    </Button>
    <ExamStatusBadge status={session.status} />
  </div>

  <!-- Navigation Steps -->
  <div class="flex flex-1 flex-col gap-3 p-3 text-xs">
    <div class="flex flex-col gap-1">
      {#each navItems as item (item.id)}
        {@const active = activeTab === item.id}
        <Button
          type="button"
          variant="ghost"
          class="w-full !justify-start gap-2 rounded-lg border px-3 py-2 text-start text-xs hover:bg-transparent {active
            ? 'border-primary/20 bg-primary/5 font-medium text-primary hover:bg-primary/5 hover:text-primary'
            : 'border-transparent text-foreground'}"
          aria-current={active ? "page" : undefined}
          onclick={() => {
            if (onSelectTab) onSelectTab(item.id);
            else activeTab = item.id;
          }}
        >
          <item.icon size={14} class="shrink-0" />
          <span class="flex-1 truncate text-start">{item.label}</span>
          {#if item.badge != null}
            <span class="ms-auto shrink-0 rounded-md border border-border/40 bg-muted/80 px-1.5 py-0.5 font-mono text-[10px] font-bold text-muted-foreground tabular-nums">
              {item.badge}
            </span>
          {/if}
        </Button>
      {/each}
    </div>

    <div class="mx-1 h-px bg-border/60"></div>

    <!-- Session Context & Readiness -->
    <div class="flex flex-col gap-2.5 px-1 text-start">
      <div class="flex items-start justify-between gap-2">
        <div class="min-w-0">
          <p class="truncate text-xs font-semibold text-foreground">
            {sessionTitle}
          </p>
          {#if session.start_date && session.end_date}
            <p class="mt-0.5 font-mono text-[10px] text-muted-foreground">
              {formatDate(session.start_date)} — {formatDate(session.end_date)}
            </p>
          {/if}
        </div>
        {#if canWriteSession}
          <Button
            type="button"
            variant="ghost"
            size="icon-sm"
            class="h-6 w-6 shrink-0 text-muted-foreground"
            onclick={onEdit}
            title={m.common_action_edit()}
          >
            <Pencil size={12} />
          </Button>
        {/if}
      </div>

      <div class="flex flex-col gap-1">
        <div class="flex items-center justify-between text-[11px] text-muted-foreground">
          <span>{candidatesCount} {m.exams_seating_candidates_title()}</span>
          <span class="font-mono font-semibold text-foreground">{readinessPct}%</span>
        </div>
        <div class="h-1.5 w-full overflow-hidden rounded-full bg-muted">
          <div
            class="h-full rounded-full bg-primary transition-all duration-300"
            style="width: {readinessPct}%"
          ></div>
        </div>
        <div class="flex items-center justify-between font-mono text-[10px] text-muted-foreground pt-0.5">
          <span>{m.exams_count_schedules({ count: schedulesCount })}</span>
          <span>{m.exams_count_proctors({ count: proctorsCount })}</span>
        </div>
        {#if pendingEnrollmentCount > 0}
          <p class="rounded-md border border-amber-500/30 bg-amber-500/10 px-2 py-1 text-[10px] text-amber-700 dark:text-amber-300">
            {m.exams_seating_pending_enrollments_notice({ count: pendingEnrollmentCount })}
          </p>
        {/if}
      </div>
    </div>
  </div>
</aside>
