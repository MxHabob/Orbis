<script lang="ts">
import { goto } from "$app/navigation";
import { useQueryClient } from "@tanstack/svelte-query";
import * as m from "#lib/paraglide/messages";
import { getLocale, localizeHref } from "#lib/paraglide/runtime";
import { formatDate } from "#lib/core/i18n";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Card, CardContent } from "@orbis/ui/card";
import { Skeleton } from "@orbis/ui/skeleton";
import { toast } from "@orbis/ui";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import {
  OrbisGrid,
  selectionColumn,
  type GridActionEvent,
  type OrbisColumnDef,
} from "@orbis/svelte-grid";
import { Plus, Search } from "@orbis/icons";
import {
  api,
  queryKeys,
  extractErrorMessage,
  type ExamSessionDto,
} from "#lib/api";
import { authStore, academicContext } from "#lib/stores";
import { usePersistedPreference } from "#lib/core/preferences/persisted-state.svelte";
import { createPeriodsQuery } from "#lib/features/academics";
import PeriodSelect from "#lib/features/academics/components/period-select.svelte";
import EmptyState from "#lib/shared/components/empty-state.svelte";
import SessionCreateSheet from "#lib/features/exams/components/session-create-sheet.svelte";
import { createExamSessionsQuery } from "#lib/features/exams/queries";

let { orgId }: { orgId: string } = $props();

const queryClient = useQueryClient();
let isCreateOpen = $state(false);
let searchQuery = $state("");
let statusFilter = $state("all");
let selectedIdSet = $state<Set<string>>(new Set());

const isArabic = $derived(getLocale() === "ar");
const periodsQuery = createPeriodsQuery(() => orgId);
const periods = $derived(periodsQuery.data ?? []);

const defaultPeriod = $derived(
  periods.find(
    (p) =>
      p.status === "active" ||
      p.status === "active_teaching" ||
      p.status === "final_exams" ||
      p.status === "grade_submission",
  ) ?? periods[0],
);

const prefScope = () => ({ userId: authStore.userId, orgId });
const periodPref = usePersistedPreference("exams.selectedPeriodId", prefScope, {
  fallback: () =>
    academicContext.effectivePeriodId ||
    (defaultPeriod ? String(defaultPeriod.id) : ""),
});

const activePeriodId = $derived.by(() => {
  const candidate = periodPref.value;
  if (
    candidate &&
    (periods.length === 0 || periods.some((p) => String(p.id) === candidate))
  ) {
    return candidate;
  }
  return defaultPeriod ? String(defaultPeriod.id) : "";
});

const sessionsQuery = createExamSessionsQuery(
  () => activePeriodId || undefined,
);
const sessions = $derived((sessionsQuery.data ?? []) as ExamSessionDto[]);

const stats = $derived.by(() => {
  let active = 0;
  let completed = 0;
  let draft = 0;
  for (const s of sessions) {
    if (
      s.status === "active" ||
      s.status === "scheduled" ||
      s.status === "in_progress" ||
      s.status === "published"
    ) {
      active += 1;
    } else if (
      s.status === "completed" ||
      s.status === "closed" ||
      s.status === "archived"
    ) {
      completed += 1;
    } else {
      draft += 1;
    }
  }
  return {
    total: sessions.length,
    active,
    completed,
    draft,
    activeRate:
      sessions.length > 0 ? Math.round((active / sessions.length) * 100) : 0,
    completedRate:
      sessions.length > 0 ? Math.round((completed / sessions.length) * 100) : 0,
  };
});

function displaySessionName(s: ExamSessionDto): string {
  if (isArabic) {
    return (s as { name_ar?: string | null }).name_ar || s.name;
  }
  return s.name;
}

const filteredSessions = $derived.by(() => {
  const q = searchQuery.trim().toLowerCase();
  return sessions.filter((s) => {
    if (statusFilter !== "all" && s.status !== statusFilter) return false;
    if (!q) return true;
    return (
      displaySessionName(s).toLowerCase().includes(q) ||
      (s.session_type ?? "").toLowerCase().includes(q)
    );
  });
});

const gridRows = $derived(
  filteredSessions.map((s) => ({
    id: s.id,
    name: displaySessionName(s),
    session_type: s.session_type,
    start_date: s.start_date ? formatDate(s.start_date) : "—",
    end_date: s.end_date ? formatDate(s.end_date) : "—",
    status: s.status,
  })),
);

const columns: OrbisColumnDef[] = $derived([
  selectionColumn(),
  { prop: "name", name: m.exams_col_name(), size: 280, readonly: true },
  { prop: "session_type", name: m.exams_col_type(), size: 130, readonly: true },
  {
    prop: "start_date",
    name: m.exams_col_start_date(),
    size: 150,
    readonly: true,
  },
  { prop: "end_date", name: m.exams_col_end_date(), size: 150, readonly: true },
  { prop: "status", name: m.common_status(), size: 130, readonly: true },
]);

function handleGridAction(event: GridActionEvent) {
  if (event.actionId === "dblclick" && event.row?.id) {
    goto(localizeHref(`/${orgId}/academics/exams/sessions/${event.row.id}`));
    return;
  }
  if (event.actionId === "toggle-select") {
    const next = new Set(selectedIdSet);
    const id = String(event.row.id);
    if (event.selected) next.add(id);
    else next.delete(id);
    selectedIdSet = next;
  } else if (event.actionId === "select-all") {
    selectedIdSet = event.selected
      ? new Set(event.selectedIds ?? [])
      : new Set();
  }
}

async function handleDeleteSelected() {
  if (selectedIdSet.size === 0) return;
  try {
    for (const id of selectedIdSet) {
      await api.deleteExamSession(id);
    }
    toast.success(m.common_alert_deleted_successfully());
    selectedIdSet = new Set();
    if (activePeriodId) {
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.sessions(activePeriodId),
      });
    }
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}
</script>

<div class="flex h-full w-full flex-col gap-5 overflow-y-auto p-6 scrollbar-hide font-sans text-start select-none">
  <!-- KPI Cards (Matching Academics Overview style) -->
  <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
    <Card class="flex flex-col justify-between">
      <CardContent class="flex h-full flex-col justify-between gap-4 p-5">
        <div class="flex items-baseline justify-between gap-2">
          <span class="text-sm font-medium text-muted-foreground">
            {m.common_exams_sessions_title()}
          </span>
          <span class="text-sm font-mono text-muted-foreground">100%</span>
        </div>
        <div class="text-3xl font-bold font-mono leading-none text-foreground sm:text-4xl">
          {stats.total}
        </div>
      </CardContent>
    </Card>

    <Card class="flex flex-col justify-between">
      <CardContent class="flex h-full flex-col justify-between gap-4 p-5">
        <div class="flex items-baseline justify-between gap-2">
          <span class="text-sm font-medium text-muted-foreground">
            {m.common_phase_active()}
          </span>
          <span class="text-sm font-mono text-muted-foreground">
            {stats.activeRate}%
          </span>
        </div>
        <div class="text-3xl font-bold font-mono leading-none text-foreground sm:text-4xl">
          {stats.active}
        </div>
      </CardContent>
    </Card>

    <Card class="flex flex-col justify-between">
      <CardContent class="flex h-full flex-col justify-between gap-4 p-5">
        <div class="flex items-baseline justify-between gap-2">
          <span class="text-sm font-medium text-muted-foreground">
            {m.common_exams_status_completed()}
          </span>
          <span class="text-sm font-mono text-muted-foreground">
            {stats.completedRate}%
          </span>
        </div>
        <div class="text-3xl font-bold font-mono leading-none text-foreground sm:text-4xl">
          {stats.completed}
        </div>
      </CardContent>
    </Card>

    <Card class="flex flex-col justify-between">
      <CardContent class="flex h-full flex-col justify-between gap-4 p-5">
        <div class="flex items-baseline justify-between gap-2">
          <span class="text-sm font-medium text-muted-foreground">
            {m.common_status_draft()}
          </span>
          <span class="text-sm font-mono text-muted-foreground">
            {stats.total > 0 ? Math.round((stats.draft / stats.total) * 100) : 0}%
          </span>
        </div>
        <div class="text-3xl font-bold font-mono leading-none text-foreground sm:text-4xl">
          {stats.draft}
        </div>
      </CardContent>
    </Card>
  </div>

  <!-- Filter & Action Toolbar -->
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div class="flex flex-wrap items-center gap-2">
      <div class="w-52">
        <PeriodSelect
          {orgId}
          value={activePeriodId || null}
          onchange={(value) => {
            periodPref.value = value ?? "";
          }}
        />
      </div>

      <div class="relative w-64">
        <Search class="pointer-events-none absolute top-1/2 size-4 -translate-y-1/2 text-muted-foreground ltr:left-2.5 rtl:right-2.5" />
        <Input
          bind:value={searchQuery}
          placeholder={m.common_exams_sessions_search()}
          class="h-9 ltr:pl-8 rtl:pr-8"
        />
      </div>

      <Select type="single" bind:value={statusFilter}>
        <SelectTrigger class="h-9 w-40">
          {statusFilter === "all" ? m.common_filter_all() : statusFilter}
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="all">{m.common_filter_all()}</SelectItem>
          <SelectItem value="draft">{m.common_status_draft()}</SelectItem>
          <SelectItem value="scheduled">{m.common_exams_status_scheduled()}</SelectItem>
          <SelectItem value="active">{m.common_phase_active()}</SelectItem>
          <SelectItem value="grading">{m.common_exams_status_grading()}</SelectItem>
          <SelectItem value="completed">{m.common_exams_status_completed()}</SelectItem>
          <SelectItem value="archived">{m.common_year_status_archived()}</SelectItem>
        </SelectContent>
      </Select>
    </div>

    <div class="flex items-center gap-2">
      {#if selectedIdSet.size === 1}
        {@const selectedId = [...selectedIdSet][0]}
        <Button
          variant="outline"
          size="sm"
          onclick={() => goto(localizeHref(`/${orgId}/academics/exams/sessions/${selectedId}`))}
        >
          {m.exams_open_control()}
        </Button>
      {/if}
      {#if selectedIdSet.size > 0}
        <Button variant="destructive" size="sm" onclick={handleDeleteSelected}>
          {m.common_action_delete()} ({selectedIdSet.size})
        </Button>
      {/if}
      <Button size="sm" onclick={() => (isCreateOpen = true)}>
        <Plus class="size-4" />
        {m.common_exams_sessions_create()}
      </Button>
    </div>
  </div>

  <!-- Sessions Grid (Double-click row to open Control Workspace) -->
  <div class="min-h-[380px] flex-1 overflow-hidden rounded-md border border-border/80 bg-card">
    {#if sessionsQuery.isPending}
      <div class="space-y-2 p-4">
        <Skeleton class="h-10 w-full" />
        <Skeleton class="h-10 w-full" />
        <Skeleton class="h-10 w-full" />
      </div>
    {:else if sessionsQuery.isError}
      <div class="p-6 text-center text-sm text-destructive">
        {extractErrorMessage(sessionsQuery.error)}
      </div>
    {:else if filteredSessions.length === 0}
      <EmptyState
        title={m.common_exams_sessions_empty()}
        description={m.exams_control_overview_subtitle()}
        actionLabel={m.common_exams_sessions_create()}
        onaction={() => (isCreateOpen = true)}
      />
    {:else}
      <OrbisGrid
        {columns}
        loading={sessionsQuery.isPending || sessionsQuery.isFetching}
        source={gridRows}
        rowIdKey="id"
        height="100%"
        rowSize={36}
        headerRowSize={34}
        rtl={isArabic}
        readonly
        fixedRows
        selectedRowIds={selectedIdSet}
        toolbar={false}
        onaction={handleGridAction}
      />
    {/if}
  </div>
</div>

<SessionCreateSheet
  bind:open={isCreateOpen}
  {orgId}
  onSuccess={(periodId) => {
    const targetPeriod = periodId || activePeriodId;
    if (targetPeriod) {
      periodPref.value = targetPeriod;
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.sessions(targetPeriod),
      });
    }
  }}
/>
