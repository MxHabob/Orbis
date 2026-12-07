<!--
  @component ClassDetails
  Out-of-the-box, zero-duplication Section Overview Command Workspace.
  Features:
  1. Dynamic animated status ticker (no avatar, no box)
  2. Asymmetric Bento Row:
     - Today's Attendance Pulse (live breakdown + direct action)
     - SectionAiInsights (dedicated AI operational analysis component)
  3. 70/30 Schedule & Section Subjects Workspace
  4. RelatedActions Footer (complete section operations & batch print)
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { localizeHref } from "$lib/paraglide/runtime";
import { quadOut } from "svelte/easing";
import { fly } from "svelte/transition";
import { AcademicCap, CheckSquare, Printer, Users } from "@orbis/icons";
import { Button } from "@orbis/ui/button";
import { Card, CardContent } from "@orbis/ui/card";
import { Skeleton } from "@orbis/ui/skeleton";
import { createOrganizationQuery } from "$lib/features/settings/queries";
import { formatDateKey } from "$lib/core/i18n/format";
import { academicContext } from "$lib/stores";
import { extractErrorMessage } from "$lib/api";

import {
  createClassQuery,
  createClassStudentsQuery,
  createClassAttendanceQuery,
  createSectionSubjectsQuery,
} from "$lib/features/academics";

import RelatedActions, {
  type ActionGroup,
  type FooterAction,
} from "$lib/shared/components/related-actions.svelte";
import SectionScheduleWidget from "$lib/shared/components/section-schedule-widget.svelte";
import SectionSubjectsWidget from "$lib/shared/components/section-subjects-widget.svelte";
import SectionAiInsights from "$lib/features/academics/components/section-ai-insights.svelte";
import PrintDialog from "$lib/shared/components/print-dialog.svelte";

let { orgId, sectionId }: { orgId: string; sectionId: string } = $props();

const periodId = $derived(academicContext.effectivePeriodId || undefined);
const organizationQuery = createOrganizationQuery(() => orgId);
const timezone = $derived(organizationQuery.data?.timezone);
const today = $derived(
  timezone ? formatDateKey(new Date(), timezone) : undefined,
);

// Queries
const classQuery = createClassQuery(() => sectionId);
const studentsQuery = createClassStudentsQuery(() => sectionId);
const attendanceQuery = createClassAttendanceQuery(
  () => sectionId,
  () => today,
);
const subjectsQuery = createSectionSubjectsQuery(
  () => sectionId,
  () => periodId,
);

const classData = $derived(classQuery.data);
const students = $derived(studentsQuery.data ?? []);
const attendanceRecords = $derived(attendanceQuery.data ?? []);
const sectionSubjects = $derived(subjectsQuery.data ?? []);

const unassignedSubjectsCount = $derived(
  sectionSubjects.filter((s) => !s.instructor_id).length,
);

const studentIds = $derived(
  students.map((s) => String(s.student?.id ?? s.id ?? "")).filter(Boolean),
);
const studentLabels = $derived(
  students.map(
    (s) =>
      s.person?.full_name_ar ||
      s.person?.full_name ||
      s.student?.student_number ||
      m.common_word_student(),
  ),
);

let printDialogOpen = $state(false);

const isLoading = $derived(classQuery.isLoading);
const fatalError = $derived(
  classQuery.error && !classData ? classQuery.error : null,
);

// Attendance calculations
const totalAttendance = $derived(attendanceRecords.length);
const presentCount = $derived(
  attendanceRecords.filter((r) => r.status === "present").length,
);
const absentCount = $derived(
  attendanceRecords.filter((r) => r.status === "absent").length,
);
const lateCount = $derived(
  attendanceRecords.filter((r) => r.status === "late").length,
);
const excusedCount = $derived(
  attendanceRecords.filter((r) => r.status === "excused").length,
);

const attendanceRate = $derived(
  totalAttendance > 0 ? Math.round((presentCount / totalAttendance) * 100) : 0,
);
const presentPct = $derived(
  totalAttendance > 0 ? (presentCount / totalAttendance) * 100 : 0,
);
const absentPct = $derived(
  totalAttendance > 0 ? (absentCount / totalAttendance) * 100 : 0,
);
const latePct = $derived(
  totalAttendance > 0 ? (lateCount / totalAttendance) * 100 : 0,
);
const excusedPct = $derived(
  totalAttendance > 0 ? (excusedCount / totalAttendance) * 100 : 0,
);

function refetchAll() {
  classQuery.refetch();
  studentsQuery.refetch();
  subjectsQuery.refetch();
  if (today) attendanceQuery.refetch();
  if (organizationQuery.isError) organizationQuery.refetch();
}

// Dynamic animated section status ticker (no avatar, no container)
type SectionInsight = {
  id: string;
  text: string;
  href: string;
  variant: "warning" | "success" | "neutral";
};

const tickerInsights = $derived.by<SectionInsight[]>(() => {
  const items: SectionInsight[] = [];

  if (totalAttendance > 0) {
    items.push({
      id: "attendance",
      text: `${m.common_nav_attendance()}: ${attendanceRate}% (${presentCount}/${totalAttendance})`,
      href: `/${orgId}/academics/attendance?sectionId=${sectionId}`,
      variant: attendanceRate >= 85 ? "success" : "warning",
    });
  } else {
    items.push({
      id: "attendance-empty",
      text: m.common_attendance_empty_title(),
      href: `/${orgId}/academics/attendance?sectionId=${sectionId}`,
      variant: "neutral",
    });
  }

  if (unassignedSubjectsCount > 0) {
    items.push({
      id: "unassigned-subjects",
      text: `${unassignedSubjectsCount} ${m.academics_studio_filter_unassigned()} — ${m.academics_nav_assignments()}`,
      href: `/${orgId}/academics/assignments?sectionId=${sectionId}`,
      variant: "warning",
    });
  } else if (sectionSubjects.length > 0) {
    items.push({
      id: "subjects-ready",
      text: `${m.common_search_group_subjects()}: ${sectionSubjects.length} (${m.academics_nav_grade_entry()})`,
      href: `/${orgId}/academics/grades?sectionId=${sectionId}`,
      variant: "success",
    });
  }

  return items;
});

const TICK_DURATION = 4800;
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

// Complete Section Operations in RelatedActions Footer
const relatedActionGroups = $derived<ActionGroup[]>(
  classData
    ? [
        {
          id: "students_roster",
          title: m.common_word_students(),
          icon: Users,
          defaultExpanded: true,
          subLinks: [
            {
              id: "class_roster",
              label: m.ui_copy_class_roster_students_7c634c5e(),
              href: `/${orgId}/students?sectionId=${sectionId}`,
            },
            {
              id: "class_transfer",
              label: m.common_student_layout_transfer_class(),
              href: `/${orgId}/students?sectionId=${sectionId}`,
            },
            {
              id: "class_promotion",
              label: m.common_promo_title(),
              href: `/${orgId}/academics/promotion`,
            },
          ],
        },
        {
          id: "academic_operations",
          title: m.ui_copy_academic_operations_d82a1c76(),
          icon: AcademicCap,
          defaultExpanded: true,
          subLinks: [
            {
              id: "class_curriculum",
              label: m.ui_copy_curriculum_subjects_70041ea1(),
              href: `/${orgId}/academics/sections/${sectionId}/curriculum`,
            },
            {
              id: "class_assignments",
              label: m.academics_nav_assignments(),
              href: `/${orgId}/academics/assignments?sectionId=${sectionId}`,
            },
            {
              id: "class_schedule",
              label: m.ui_copy_weekly_schedule_e30b8a34(),
              href: `/${orgId}/academics/schedule?sectionId=${sectionId}`,
            },
          ],
        },
        {
          id: "classroom_records",
          title: m.ui_copy_classroom_records_grading_8d9c9224(),
          icon: CheckSquare,
          defaultExpanded: true,
          subLinks: [
            {
              id: "daily_attendance",
              label: m.ui_copy_daily_attendance_cc39a674(),
              href: `/${orgId}/academics/attendance?sectionId=${sectionId}`,
            },
            {
              id: "grade_entry",
              label: m.academics_nav_grade_entry(),
              href: `/${orgId}/academics/grades?sectionId=${sectionId}`,
            },
            {
              id: "results_review",
              label: m.academics_nav_results_review(),
              href: `/${orgId}/academics/results?sectionId=${sectionId}`,
            },
            {
              id: "grades_exams",
              label: m.common_nav_exams(),
              href: `/${orgId}/academics/exams?sectionId=${sectionId}`,
            },
            {
              id: "academic_reports",
              label: m.common_nav_reports(),
              href: `/${orgId}/academics/reports`,
            },
          ],
        },
      ]
    : [],
);

const relatedFooterActions = $derived<FooterAction[]>(
  classData
    ? [
        {
          id: "print_section_documents",
          label: m.common_print_templates(),
          icon: Printer,
          disabled: studentIds.length === 0,
          onclick: () => (printDialogOpen = true),
        },
      ]
    : [],
);
</script>

<div class="flex h-full w-full flex-col gap-4 overflow-y-auto scrollbar-hide pb-6 font-sans text-start select-none">
  {#if isLoading}
    <div class="space-y-4" aria-busy="true">
      <Skeleton class="h-6 w-64 rounded-md" />
      <div class="grid grid-cols-1 gap-3 lg:grid-cols-12">
        <Skeleton class="h-32 rounded-md lg:col-span-5" />
        <Skeleton class="h-32 rounded-md lg:col-span-7" />
      </div>
      <div class="grid grid-cols-1 gap-4 lg:grid-cols-10">
        <Skeleton class="h-80 rounded-md lg:col-span-7" />
        <Skeleton class="h-80 rounded-md lg:col-span-3" />
      </div>
    </div>
  {:else if fatalError}
    <div class="flex flex-col items-center justify-center py-14 text-destructive border border-destructive/20 bg-destructive/5 rounded-md gap-2">
      <span class="text-sm font-medium">{m.academics_class_overview_load_failed()}</span>
      <span class="text-xs text-muted-foreground">{extractErrorMessage(fatalError)}</span>
      <Button variant="outline" size="sm" onclick={refetchAll} class="mt-2">
        {m.common_retry()}
      </Button>
    </div>
  {:else}
    <!-- 1. Dynamic Animated Status Text (No Avatar, No Container) -->
    {#if tickerInsights.length > 0}
      {@const current = tickerInsights[tickerIndex % tickerInsights.length]}
      <div
        role="region"
        aria-label={m.common_nav_dashboard()}
        class="flex flex-wrap items-center justify-between gap-3 py-0.5"
        onmouseenter={() => (isTickerHovered = true)}
        onmouseleave={() => {
          isTickerHovered = false;
          tickerStart = Date.now();
        }}
      >
        <div class="relative h-6 flex-1 min-w-[220px] overflow-hidden flex items-center">
          {#key tickerIndex}
            <a
              href={localizeHref(current.href)}
              in:fly={{ y: 4, opacity: 0, duration: 150, easing: quadOut }}
              out:fly={{ y: -4, opacity: 0, duration: 150, easing: quadOut }}
              class="absolute inset-0 flex items-center gap-2 text-sm font-medium text-foreground/90 hover:text-primary transition-colors"
            >
              <span
                class="h-2 w-2 rounded-full shrink-0 {current.variant === 'warning'
                  ? 'bg-amber-500'
                  : current.variant === 'success'
                    ? 'bg-emerald-500'
                    : 'bg-muted-foreground/40'}"
              ></span>
              <span class="truncate">{current.text}</span>
            </a>
          {/key}
        </div>

        {#if tickerInsights.length > 1}
          <div class="flex items-center gap-1.5 shrink-0">
            {#each tickerInsights as insight, i (insight.id)}
              <button
                type="button"
                class="cursor-pointer py-1.5 -my-1.5 focus:outline-none"
                aria-label={insight.text}
                onclick={() => goToInsight(i)}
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
    {/if}

    <!-- 2. Asymmetric Operational Row: Today's Attendance Pulse + Dedicated AI Analysis Component -->
    <div class="grid grid-cols-1 gap-3 lg:grid-cols-12">
      <!-- Left (5 cols): Today's Attendance Pulse -->
      <Card class="lg:col-span-5 overflow-hidden rounded-md border-border/80 shadow-none">
        <CardContent class="p-4 flex flex-col justify-between gap-3 h-full">
          <div class="flex items-start justify-between gap-3">
            <div>
              <span class="text-xs font-medium text-muted-foreground">
                {m.common_nav_attendance()}
              </span>
              <div class="mt-1 flex items-baseline gap-2">
                <span class="text-2xl font-bold font-mono text-foreground leading-none">
                  {attendanceQuery.isPending || totalAttendance === 0 ? "—" : `${attendanceRate}%`}
                </span>
                {#if totalAttendance > 0}
                  <span class="text-xs font-mono text-muted-foreground">
                    ({presentCount}/{totalAttendance})
                  </span>
                {/if}
              </div>
            </div>

            <Button
              variant="outline"
              size="sm"
              class="h-7 px-2.5 text-xs font-semibold gap-1.5 shrink-0"
              href={localizeHref(`/${orgId}/academics/attendance?sectionId=${sectionId}`)}
            >
              <CheckSquare size={13} />
              <span>{m.ui_copy_daily_attendance_cc39a674()}</span>
            </Button>
          </div>

          <div class="flex h-1.5 w-full overflow-hidden rounded-full bg-muted gap-0.5">
            {#if totalAttendance > 0}
              {#if presentPct > 0}
                <div class="h-full bg-emerald-500" style:width="{presentPct}%"></div>
              {/if}
              {#if latePct > 0}
                <div class="h-full bg-amber-500" style:width="{latePct}%"></div>
              {/if}
              {#if excusedPct > 0}
                <div class="h-full bg-sky-500" style:width="{excusedPct}%"></div>
              {/if}
              {#if absentPct > 0}
                <div class="h-full bg-rose-500" style:width="{absentPct}%"></div>
              {/if}
            {/if}
          </div>

          {#if totalAttendance > 0}
            <div class="flex flex-wrap items-center gap-3 text-[11px] text-muted-foreground">
              <span class="flex items-center gap-1">
                <span class="h-1.5 w-1.5 rounded-full bg-emerald-500"></span>
                {m.common_attendance_status_present()}: <strong class="font-mono text-foreground">{presentCount}</strong>
              </span>
              <span class="flex items-center gap-1">
                <span class="h-1.5 w-1.5 rounded-full bg-amber-500"></span>
                {m.common_attendance_status_late()}: <strong class="font-mono text-foreground">{lateCount}</strong>
              </span>
              <span class="flex items-center gap-1">
                <span class="h-1.5 w-1.5 rounded-full bg-sky-500"></span>
                {m.common_attendance_status_excused()}: <strong class="font-mono text-foreground">{excusedCount}</strong>
              </span>
              <span class="flex items-center gap-1">
                <span class="h-1.5 w-1.5 rounded-full bg-rose-500"></span>
                {m.common_attendance_status_absent()}: <strong class="font-mono text-foreground">{absentCount}</strong>
              </span>
            </div>
          {:else}
            <p class="text-[11px] text-muted-foreground">
              {m.common_attendance_empty_title()}
            </p>
          {/if}
        </CardContent>
      </Card>

      <!-- Right (7 cols): Dedicated AI Operational Analysis Component -->
      <div class="lg:col-span-7 min-w-0">
        <SectionAiInsights
          {orgId}
          {sectionId}
          {classData}
          studentsCount={students.length}
          {attendanceRecords}
          {sectionSubjects}
          isPending={studentsQuery.isPending || subjectsQuery.isPending}
        />
      </div>
    </div>

    <!-- 3. Main Operational Workspace (70/30 Split) -->
    <div class="grid grid-cols-1 gap-4 lg:grid-cols-10">
      <div class="lg:col-span-7 flex min-w-0 flex-col gap-4">
        <SectionScheduleWidget {sectionId} periodId={periodId ?? ""} />
      </div>
      <div class="lg:col-span-3 flex min-w-0 flex-col gap-4">
        <SectionSubjectsWidget {sectionId} periodId={periodId ?? ""} />
      </div>
    </div>

    <!-- 4. RelatedActions Footer (All Section Operations & Batch Print) -->
    <RelatedActions
      title={m.ui_copy_related_support_bf36e16f()}
      groups={relatedActionGroups}
      footerActions={relatedFooterActions}
    />
  {/if}
</div>

<PrintDialog
  bind:open={printDialogOpen}
  entityType="student"
  entityIds={studentIds}
  entityLabels={studentLabels}
/>
