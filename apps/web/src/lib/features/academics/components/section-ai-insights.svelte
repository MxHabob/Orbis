<!--
  @component SectionAiInsights
  Dedicated AI Operational Analysis component for a Section.
  Evaluates live staffing, attendance, capacity, and grading readiness,
  surfacing prioritized actionable operations and direct Ask Orbis AI integration.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import { getLocale, localizeHref } from "$lib/paraglide/runtime";
import { l } from "$lib/core/i18n";
import {
  ArrowLeft,
  ArrowRight,
  CheckCircle,
  InfoCircle,
  Sparkles,
} from "@orbis/icons";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import {
  Card,
  CardAction,
  CardContent,
  CardHeader,
  CardTitle,
} from "@orbis/ui/card";
import type { AttendanceDto, SectionDto, SectionSubjectDto } from "$lib/api";

let {
  orgId,
  sectionId,
  classData,
  studentsCount,
  attendanceRecords,
  sectionSubjects,
  isPending = false,
}: {
  orgId: string;
  sectionId: string;
  classData?: SectionDto | null;
  studentsCount: number;
  attendanceRecords: AttendanceDto[];
  sectionSubjects: SectionSubjectDto[];
  isPending?: boolean;
} = $props();

const isArabic = $derived(getLocale() === "ar");
const sectionColor = $derived(classData?.color || "var(--primary)");

const capacity = $derived(Number(classData?.capacity || 0));
const occupancyPct = $derived(
  capacity > 0 ? Math.round((studentsCount / capacity) * 100) : 0,
);
const unassignedSubjects = $derived(
  sectionSubjects.filter((s) => !s.instructor_id),
);
const totalAttendance = $derived(attendanceRecords.length);
const presentCount = $derived(
  attendanceRecords.filter((r) => r.status === "present").length,
);
const absentOrLateCount = $derived(
  attendanceRecords.filter((r) => r.status === "absent" || r.status === "late")
    .length,
);
const attendanceRate = $derived(
  totalAttendance > 0 ? Math.round((presentCount / totalAttendance) * 100) : 0,
);

type AiRecommendation = {
  id: string;
  severity: "warning" | "info" | "ok";
  title: string;
  actionLabel: string;
  href: string;
};

const recommendations = $derived.by<AiRecommendation[]>(() => {
  const list: AiRecommendation[] = [];

  if (unassignedSubjects.length > 0) {
    list.push({
      id: "unassigned-teachers",
      severity: "warning",
      title: `${unassignedSubjects.length} ${m.academics_studio_filter_unassigned()}`,
      actionLabel: m.academics_nav_assignments(),
      href: `/${orgId}/academics/assignments?sectionId=${sectionId}`,
    });
  }

  if (totalAttendance === 0) {
    list.push({
      id: "attendance-missing",
      severity: "info",
      title: m.common_attendance_empty_title(),
      actionLabel: m.ui_copy_daily_attendance_cc39a674(),
      href: `/${orgId}/academics/attendance?sectionId=${sectionId}`,
    });
  } else if (attendanceRate < 85 && absentOrLateCount > 0) {
    list.push({
      id: "attendance-alert",
      severity: "warning",
      title: `${m.common_nav_attendance()} ${attendanceRate}% (${absentOrLateCount} ${m.common_attendance_status_absent()}/${m.common_attendance_status_late()})`,
      actionLabel: m.common_nav_attendance(),
      href: `/${orgId}/academics/attendance?sectionId=${sectionId}`,
    });
  }

  if (capacity > 0 && occupancyPct >= 95) {
    list.push({
      id: "capacity-high",
      severity: "warning",
      title: `${m.common_classes_enrolled_students()}: ${occupancyPct}% (${studentsCount}/${capacity})`,
      actionLabel: m.common_student_layout_transfer_class(),
      href: `/${orgId}/students?sectionId=${sectionId}`,
    });
  } else if (sectionSubjects.length === 0 && !isPending) {
    list.push({
      id: "no-subjects",
      severity: "info",
      title: m.ui_section_subjects_no_subjects_linked(),
      actionLabel: m.ui_section_subjects_link_subject(),
      href: `/${orgId}/academics/sections/${sectionId}/curriculum`,
    });
  }

  if (list.length === 0) {
    list.push({
      id: "all-clear",
      severity: "ok",
      title: `${m.common_search_group_subjects()}: ${sectionSubjects.length} • ${m.academics_nav_grade_entry()}`,
      actionLabel: m.academics_nav_grade_entry(),
      href: `/${orgId}/academics/grades?sectionId=${sectionId}`,
    });
  }

  return list.slice(0, 3);
});

function handleAskOrbisSection() {
  const name = classData
    ? l(classData.name_ar, classData.name) || classData.code || sectionId
    : sectionId;
  const newUrl = new URL(page.url);
  newUrl.searchParams.set(
    "ask_orbis",
    m.academics_class_evaluation_ai_ask_orbis_query({ name }),
  );
  goto(newUrl.pathname + newUrl.search, {
    replaceState: true,
    keepFocus: true,
    noScroll: true,
  });
}
</script>

<Card
  class="h-full overflow-hidden rounded-md border-border/80 shadow-none"
  style={`border-inline-start: 3px solid ${sectionColor};`}
>
  <CardHeader class="flex flex-row items-center justify-between gap-2 border-b border-border/50 px-4 py-2.5">
    <div class="flex items-center gap-2 min-w-0">
      <Sparkles size={15} class="text-primary shrink-0" />
      <CardTitle class="text-xs font-bold text-foreground truncate">
        {m.academics_student_evaluation_ask_orbis_btn_short()}
      </CardTitle>
      <Badge variant="secondary" class="h-4.5 px-1.5 py-0 text-[10px] font-mono">
        {recommendations.length}
      </Badge>
    </div>

    <CardAction>
      <Button
        variant="ghost"
        size="xs"
        class="h-6 px-2 text-[11px] font-semibold text-primary hover:bg-primary/10 hover:text-primary gap-1"
        onclick={handleAskOrbisSection}
      >
        <Sparkles size={12} />
        <span>{m.academics_student_evaluation_ask_orbis_btn_short()}</span>
      </Button>
    </CardAction>
  </CardHeader>

  <CardContent class="p-0 divide-y divide-border/50">
    {#each recommendations as rec (rec.id)}
      <a
        href={localizeHref(rec.href)}
        class="group flex items-center justify-between gap-3 px-4 py-2.5 hover:bg-muted/40 transition-colors"
      >
        <div class="flex items-center gap-2.5 min-w-0">
          {#if rec.severity === "warning"}
            <InfoCircle size={14} class="text-amber-500 shrink-0" />
          {:else if rec.severity === "ok"}
            <CheckCircle size={14} class="text-emerald-500 shrink-0" />
          {:else}
            <Sparkles size={14} class="text-primary shrink-0" />
          {/if}
          <span class="text-xs font-medium text-foreground truncate">
            {rec.title}
          </span>
        </div>

        <span class="flex items-center gap-1 text-[11px] font-semibold text-primary shrink-0">
          <span>{rec.actionLabel}</span>
          {#if isArabic}
            <ArrowLeft size={12} class="opacity-70 group-hover:-translate-x-0.5 transition-transform" />
          {:else}
            <ArrowRight size={12} class="opacity-70 group-hover:translate-x-0.5 transition-transform" />
          {/if}
        </span>
      </a>
    {/each}
  </CardContent>
</Card>
