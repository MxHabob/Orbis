<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { l } from "$lib/core/i18n";
import { Button } from "@orbis/ui/button";
import { Skeleton } from "@orbis/ui/skeleton";
import { Card, CardHeader, CardTitle, CardContent } from "@orbis/ui/card";
import { localizeHref } from "$lib/paraglide/runtime";
import { onDestroy } from "svelte";
import { quadOut } from "svelte/easing";
import { fly } from "svelte/transition";
import {
  Avatar,
  AvatarController,
  type AvatarHat,
  pickNextAvatarHat,
} from "@orbis/avatar-engine";

import {
  createSectionsSummaryQuery,
  createSubjectsQuery,
  createPeriodsQuery,
  createacademicCalendarsQuery,
  createTeachersQuery,
} from "$lib/features/academics/queries";
import { createprogressionJobsQuery } from "$lib/features/academics/promotion-queries";
import { academicContext, licenseStore } from "$lib/stores";
import { createExamSessionsQuery } from "$lib/features/exams/queries";
import { extractErrorMessage, type SectionSummaryItemDto } from "$lib/api";

let { orgId }: { orgId: string } = $props();

// Queries
const yearsQuery = createacademicCalendarsQuery(() => orgId);
const summaryQuery = createSectionsSummaryQuery(
  () => orgId,
  () => academicContext.effectivePeriodId || undefined,
);
const subjectsQuery = createSubjectsQuery(() => orgId);
const periodsQuery = createPeriodsQuery(() => orgId);
const progressionJobsQuery = createprogressionJobsQuery(() => orgId);
const teachersQuery = createTeachersQuery(() => orgId);

// Derived Data (gracefully defaults when a user role lacks permission for an endpoint)
const years = $derived(yearsQuery.data ?? academicContext.allYears ?? []);
const summary = $derived(summaryQuery.data);
const sectionItems = $derived<SectionSummaryItemDto[]>(summary?.items ?? []);
const subjects = $derived(subjectsQuery.data ?? []);
const periods = $derived(periodsQuery.data ?? []);
const progressionJobs = $derived(progressionJobsQuery.data ?? []);
const hasTeachersAccess = $derived(!teachersQuery.isError);
const teachersCount = $derived(
  teachersQuery.data?.total_count ?? teachersQuery.data?.items.length ?? 0,
);
const totalStudentsCount = $derived(
  Number(summary?.total_enrolled_students ?? 0),
);
const sectionsCapacity = $derived(
  summary?.total_capacity ??
    sectionItems.reduce(
      (acc, item) => acc + Number(item.section.capacity || 0),
      0,
    ),
);
const branchCapacity = $derived(Number(summary?.branch_capacity ?? 0));
const totalCapacity = $derived(
  Number(
    summary?.effective_capacity ??
      (sectionsCapacity > 0 ? sectionsCapacity : branchCapacity),
  ),
);
const occupancyRate = $derived(
  summary?.occupancy_rate != null
    ? Math.round(summary.occupancy_rate)
    : totalCapacity > 0
      ? Math.round((totalStudentsCount / totalCapacity) * 100)
      : 0,
);
const totalSubjectsCount = $derived(
  summary?.total_subjects ??
    (subjects.length > 0
      ? subjects.length
      : sectionItems.reduce(
          (acc, item) => acc + Number(item.subject_count || 0),
          0,
        )),
);
const averageSectionSize = $derived(Number(summary?.average_section_size ?? 0));
const totalRooms = $derived(Number(summary?.total_rooms ?? 0));
const roomsCapacity = $derived(Number(summary?.rooms_capacity ?? 0));

const currentYear = $derived(
  years.find((y) => y.status === "active" || y.is_active) ??
    academicContext.currentYear ??
    years[0] ??
    null,
);

const activeYearName = $derived(
  l(currentYear?.name_ar, currentYear?.name) ||
    academicContext.yearLabelAr ||
    "",
);

$effect(() => {
  if (currentYear && !academicContext.currentYear) {
    academicContext.currentYear = currentYear;
    academicContext.allYears = years;
  }
});

$effect(() => {
  if (orgId && !academicContext.isInitialized) {
    void academicContext.resolveContext(orgId);
  }
});

const activePeriod = $derived(
  periods.find(
    (c) =>
      c.status === "active" ||
      c.status === "active_teaching" ||
      c.status === "grade_submission",
  ) || periods[0],
);

const activePeriodId = $derived(activePeriod ? String(activePeriod.id) : "");
const activePeriodName = $derived(
  activePeriod ? l(activePeriod.name_ar, activePeriod.name) : null,
);

const canViewExams = $derived(licenseStore.isFeatureEnabled("exam_tools"));
const examSessionsQuery = createExamSessionsQuery(() =>
  canViewExams ? activePeriodId : undefined,
);
const examSessions = $derived(examSessionsQuery.data ?? []);

const isLoading = $derived(
  yearsQuery.isLoading ||
    summaryQuery.isLoading ||
    subjectsQuery.isLoading ||
    periodsQuery.isLoading,
);

// Only show full-page error if all core academic endpoints fail
const error = $derived.by(() => {
  if (yearsQuery.isError && summaryQuery.isError && periodsQuery.isError) {
    const queryError =
      yearsQuery.error || summaryQuery.error || periodsQuery.error;
    return queryError ? extractErrorMessage(queryError) : null;
  }
  return null;
});

function refetchAll() {
  yearsQuery.refetch();
  summaryQuery.refetch();
  subjectsQuery.refetch();
  periodsQuery.refetch();
  progressionJobsQuery.refetch();
  teachersQuery.refetch();
  if (canViewExams) examSessionsQuery.refetch();
  academicContext.resolveContext(orgId);
}

const isGradeEntryOpen = $derived(
  activePeriod
    ? activePeriod.status === "grade_submission" ||
        activePeriod.status === "active_teaching" ||
        activePeriod.status === "open"
    : false,
);

const quickLinks = $derived([
  {
    path: `/${orgId}/academics/sections`,
    label: m.common_search_group_classes(),
  },
  {
    path: `/${orgId}/academics/assignments`,
    label: m.academics_nav_assignments(),
  },
  {
    path: `/${orgId}/academics/schedule`,
    label: m.common_exams_detail_schedule(),
  },
  { path: `/${orgId}/academics/grades`, label: m.common_breadcrumb_grades() },
  { path: `/${orgId}/academics/attendance`, label: m.common_nav_attendance() },
  {
    path: `/${orgId}/academics/promotion`,
    label: m.academics_overview_card_promotion_title(),
  },
  {
    path: `/${orgId}/academics/exams`,
    label: m.academics_overview_card_exams_title(),
  },
]);

type TickerInsight = {
  id: string;
  text: string;
  href: string;
  variant: "warning" | "success" | "neutral";
};

const tickerInsights = $derived.by<TickerInsight[]>(() => {
  const items: TickerInsight[] = [];

  if (activePeriodName) {
    items.push({
      id: "grade-entry",
      text: isGradeEntryOpen
        ? m.academics_overview_insight_grades_open({ period: activePeriodName })
        : m.academics_overview_insight_grades_closed(),
      href: `/${orgId}/academics/grades`,
      variant: isGradeEntryOpen ? "warning" : "neutral",
    });
  }

  items.push({
    id: "schedule",
    text:
      sectionItems.length > 0
        ? m.academics_overview_insight_schedule_ok()
        : m.academics_overview_insight_schedule_warn(),
    href: `/${orgId}/academics/schedule`,
    variant: sectionItems.length > 0 ? "success" : "warning",
  });

  if (!progressionJobsQuery.isError) {
    const activePromoJob = progressionJobs.find(
      (job) =>
        job.status === "dry_run" ||
        job.status === "promoting" ||
        job.status === "pending",
    );
    if (activePromoJob) {
      items.push({
        id: "promotion",
        text:
          activePromoJob.status === "promoting"
            ? m.academics_overview_insight_promo_running()
            : m.academics_overview_insight_promo_ready({
                promoted: activePromoJob.promoted_count ?? 0,
                retained: activePromoJob.retained_count ?? 0,
              }),
        href: `/${orgId}/academics/promotion`,
        variant: activePromoJob.status === "promoting" ? "warning" : "success",
      });
    } else {
      items.push({
        id: "promotion",
        text: m.academics_overview_insight_promo_none(),
        href: `/${orgId}/academics/promotion`,
        variant: "neutral",
      });
    }
  }

  if (canViewExams && !examSessionsQuery.isError) {
    const activeExamSession = examSessions.find(
      (s: any) => s.status === "active" || s.status === "running",
    );
    items.push({
      id: activeExamSession ? "exams-active" : "exams-none",
      text: activeExamSession
        ? m.academics_overview_insight_exams_active({
            session: activeExamSession.name || "",
          })
        : m.academics_overview_insight_exams_none(),
      href: `/${orgId}/academics/exams`,
      variant: activeExamSession ? "success" : "neutral",
    });
  }

  return items;
});

const avatarController = new AvatarController();
let currentHat = $state<AvatarHat>(pickNextAvatarHat());

function handleAvatarClick() {
  currentHat = pickNextAvatarHat(currentHat);
  avatarController.tapReaction();
  if (tickerInsights.length > 1) {
    goToInsight((tickerIndex + 1) % tickerInsights.length);
  }
}

onDestroy(() => {
  avatarController.destroy();
});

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
</script>

<div class="flex h-full w-full flex-col justify-between gap-5 overflow-y-auto p-6 scrollbar-hide font-sans text-start select-none">
  {#if isLoading}
    <div class="flex flex-col gap-5">
      <div class="flex flex-col items-center gap-3 py-2">
        <Skeleton class="h-20 w-20 rounded-full" />
        <Skeleton class="h-6 w-72 rounded-md" />
      </div>
      <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
        {#each Array(3) as _}
          <Skeleton class="h-40 w-full rounded-md" />
        {/each}
      </div>
      <div class="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <Skeleton class="h-60 rounded-md" />
        <Skeleton class="h-60 rounded-md" />
      </div>
    </div>
  {:else if error}
    <div class="flex flex-col items-center justify-center py-14 text-destructive border border-destructive/20 bg-destructive/5 rounded-md gap-2">
      <span class="text-sm font-medium">{m.common_error_load_overview()}</span>
      <span class="text-xs text-muted-foreground">{extractErrorMessage(error)}</span>
      <Button variant="outline" size="sm" onclick={refetchAll} class="mt-2">
        {m.common_retry()}
      </Button>
    </div>
  {:else}
    <div class="flex flex-col gap-5">
      <!-- Top Row: Larger Containerless Avatar + Animated Status Beside Responsive KPI Cards -->
      <div class="flex flex-col lg:flex-row items-stretch gap-5">
        {#if tickerInsights.length > 0}
          {@const current = tickerInsights[tickerIndex % tickerInsights.length]}
          <div
            role="region"
            aria-label={m.academics_overview_sidebar_title()}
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

        <!-- KPI Cards Beside Avatar (2 cols on smaller/laptop screens, 3 cols on 2xl) -->
        <div class="flex-1 grid grid-cols-1 sm:grid-cols-2 {hasTeachersAccess ? '2xl:grid-cols-3' : ''} gap-4">
          <Card class="flex flex-col justify-between">
            <CardContent class="p-5 flex flex-col justify-between gap-4 h-full">
              <div class="flex items-baseline justify-between gap-2">
                <span class="text-sm font-medium text-muted-foreground">{m.common_word_students()}</span>
                <span class="text-sm font-mono text-muted-foreground">{occupancyRate}%</span>
              </div>
              <div class="text-3xl sm:text-4xl font-bold font-mono text-foreground leading-none">
                {totalStudentsCount}{#if totalCapacity > 0}<span class="text-sm font-normal text-muted-foreground"> / {totalCapacity}</span>{/if}
              </div>
              {#if branchCapacity > 0 || roomsCapacity > 0}
                <div class="flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] font-mono text-muted-foreground">
                  {#if branchCapacity > 0}
                    <span>{m.common_header_org_branches()}: {branchCapacity}</span>
                  {/if}
                  {#if roomsCapacity > 0}
                    <span>{m.common_nav_rooms?.() ?? ""}: {totalRooms} ({roomsCapacity})</span>
                  {/if}
                </div>
              {/if}
              {#if sectionItems.length > 0 && totalStudentsCount > 0}
                <div class="flex h-2 w-full overflow-hidden rounded-full bg-muted gap-0.5">
                  {#each sectionItems as item (item.section.id)}
                    {@const count = Number(item.active_students || 0)}
                    {#if count > 0}
                      <a
                        href={localizeHref(`/${orgId}/academics/sections/${item.section.id}`)}
                        title="{l(item.section.name_ar, item.section.name)}: {count}"
                        class="h-full transition-opacity hover:opacity-80"
                        style:width="{Math.max(4, Math.round((count / totalStudentsCount) * 100))}%"
                        style:background-color={item.section.color || "var(--primary)"}
                      ></a>
                    {/if}
                  {/each}
                </div>
              {:else}
                <div class="h-2 w-full rounded-full bg-muted"></div>
              {/if}
            </CardContent>
          </Card>

          <Card class="flex flex-col justify-between">
            <CardContent class="p-5 flex flex-col justify-between gap-4 h-full">
              <div class="flex items-baseline justify-between gap-2">
                <span class="text-sm font-medium text-muted-foreground">{m.common_search_group_classes()}</span>
                <span class="text-sm font-mono text-muted-foreground">
                  {totalSubjectsCount} {m.common_search_group_subjects()}{#if averageSectionSize > 0} · ~{averageSectionSize}{/if}
                </span>
              </div>
              <div class="text-3xl sm:text-4xl font-bold font-mono text-foreground leading-none">
                {summary?.total_sections ?? sectionItems.length}
              </div>
              {#if sectionItems.length > 0}
                <div class="flex h-2 w-full overflow-hidden rounded-full bg-muted gap-0.5">
                  {#each sectionItems as item (item.section.id)}
                    <a
                      href={localizeHref(`/${orgId}/academics/sections/${item.section.id}`)}
                      title={l(item.section.name_ar, item.section.name)}
                      class="h-full flex-1 transition-opacity hover:opacity-80"
                      style:background-color={item.section.color || "var(--primary)"}
                    ></a>
                  {/each}
                </div>
              {:else}
                <div class="h-2 w-full rounded-full bg-muted"></div>
              {/if}
            </CardContent>
          </Card>

          {#if hasTeachersAccess}
            <Card class="flex flex-col justify-between sm:col-span-2 2xl:col-span-1">
              <CardContent class="p-5 flex flex-col justify-between gap-4 h-full">
                <div class="flex items-baseline justify-between gap-2">
                  <span class="text-sm font-medium text-muted-foreground">{m.academics_overview_kpi_total_teachers()}</span>
                  <span class="text-xs font-mono text-muted-foreground truncate max-w-[120px]">{activeYearName}</span>
                </div>
                <div class="text-3xl sm:text-4xl font-bold font-mono text-foreground leading-none">
                  {teachersCount}
                </div>
                <div class="h-2 w-full rounded-full bg-muted overflow-hidden">
                  <div class="h-full rounded-full bg-primary/70" style:width="{teachersCount > 0 ? '100%' : '0%'}"></div>
                </div>
              </CardContent>
            </Card>
          {/if}
        </div>
      </div>

      <!-- Second Row: System Cards (All Sections Colored + Subjects Catalog) -->
      <div class="grid grid-cols-1 {subjects.length > 0 || !subjectsQuery.isError ? 'lg:grid-cols-2' : ''} gap-4">
        <Card class="flex flex-col min-h-[240px]">
          <CardHeader class="flex flex-row items-center justify-between py-4 px-5 border-b border-border/40">
            <CardTitle class="text-sm font-semibold text-foreground">{m.common_search_group_classes()}</CardTitle>
            <a
              href={localizeHref(`/${orgId}/academics/sections`)}
              class="text-xs font-mono text-muted-foreground hover:text-primary transition-colors"
            >
              {sectionItems.length}
            </a>
          </CardHeader>

          <CardContent class="p-5 flex-1 flex flex-col">
            {#if sectionItems.length === 0}
              <div class="flex-1 flex items-center justify-center text-sm text-muted-foreground">
                {m.academics_overview_insight_schedule_warn()}
              </div>
            {:else}
              <div class="grid grid-cols-1 sm:grid-cols-2 gap-x-6 gap-y-3.5 max-h-[240px] overflow-y-auto scrollbar-hide">
                {#each sectionItems as item (item.section.id)}
                  {@const sec = item.section}
                  {@const secName = l(sec.name_ar, sec.name) || sec.code || "—"}
                  {@const studentsCount = Number(item.active_students || 0)}
                  {@const capacity = Number(sec.capacity || 0)}
                  {@const fillPct = capacity > 0 ? Math.min(100, Math.round((studentsCount / capacity) * 100)) : 0}

                  <a
                    href={localizeHref(`/${orgId}/academics/sections/${sec.id}`)}
                    class="group flex flex-col gap-1.5 min-w-0 hover:opacity-90 transition-opacity"
                  >
                    <div class="flex items-center justify-between gap-2">
                      <div class="flex items-center gap-2 min-w-0">
                        <span
                          class="h-2.5 w-2.5 rounded-full shrink-0"
                          style:background-color={sec.color || "var(--primary)"}
                        ></span>
                        <span class="text-sm font-medium text-foreground group-hover:text-primary truncate transition-colors">
                          {secName}
                        </span>
                      </div>
                      <span class="text-xs font-mono text-muted-foreground shrink-0">
                        {studentsCount}{#if capacity > 0}/{capacity}{/if}
                      </span>
                    </div>
                    <div class="h-1.5 w-full rounded-full bg-muted overflow-hidden">
                      <div
                        class="h-full rounded-full transition-all"
                        style:width="{capacity > 0 ? fillPct : 100}%"
                        style:background-color={sec.color || "var(--primary)"}
                      ></div>
                    </div>
                  </a>
                {/each}
              </div>
            {/if}
          </CardContent>
        </Card>

        {#if subjects.length > 0 || !subjectsQuery.isError}
          <Card class="flex flex-col min-h-[240px]">
            <CardHeader class="flex flex-row items-center justify-between py-4 px-5 border-b border-border/40">
              <CardTitle class="text-sm font-semibold text-foreground">{m.common_search_group_subjects()}</CardTitle>
              <a
                href={localizeHref(`/${orgId}/settings/subjects`)}
                class="text-xs font-mono text-muted-foreground hover:text-primary transition-colors"
              >
                {subjects.length}
              </a>
            </CardHeader>

            <CardContent class="p-5 flex-1 flex flex-col">
              {#if subjects.length === 0}
                <div class="flex-1 flex items-center justify-center text-sm text-muted-foreground">
                  —
                </div>
              {:else}
                <div class="flex flex-wrap content-start gap-2.5 max-h-[240px] overflow-y-auto scrollbar-hide">
                  {#each subjects as sub (sub.id)}
                    {@const subName = l(sub.name_ar, sub.name) || sub.name || sub.code || "—"}
                    {@const subColor = (sub as any).color as string | undefined}
                    <div
                      class="inline-flex items-center gap-2 rounded-md border border-border/70 bg-background/50 px-3 py-2 text-sm"
                      style={subColor ? `border-inline-start: 3px solid ${subColor};` : ""}
                    >
                      {#if subColor}
                        <span
                          class="h-2 w-2 rounded-full shrink-0"
                          style:background-color={subColor}
                        ></span>
                      {/if}
                      <span class="font-medium text-foreground">{subName}</span>
                      {#if sub.code}
                        <span class="font-mono text-xs text-muted-foreground">{sub.code}</span>
                      {/if}
                    </div>
                  {/each}
                </div>
              {/if}
            </CardContent>
          </Card>
        {/if}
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
