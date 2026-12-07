<!--
  @component StudioScheduleGrid
  Weekly timetable view powered by @orbis/ui TimetableGrid, overlaying solver draft lessons when present.
-->
<script lang="ts">
import type {
  ClassDto,
  ScheduledLessonDto,
  SectionSubjectDto,
  TimeSlotDto,
  TimetableProblem,
} from "$lib/api";
import * as m from "$lib/paraglide/messages";
import { getLocale } from "$lib/paraglide/runtime";
import { Check, ClockRotateRight } from "@orbis/icons";
import { TimetableGrid } from "@orbis/ui";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import {
  Card,
  CardAction,
  CardContent,
  CardHeader,
  CardTitle,
} from "@orbis/ui/card";
import SectionSelect from "./section-select.svelte";

interface Props {
  orgId: string;
  classes: ClassDto[];
  selectedSectionId: string;
  hasActivePeriod: boolean;
  timeSlots: TimeSlotDto[];
  weekdays: number[];
  lessons: ScheduledLessonDto[];
  solutionAssignments: TimetableProblem["assignments"];
  hasDraftSolution: boolean;
  solveScore?: string | null;
  unplacedCount?: number;
  hasFeasibleSolution?: boolean;
  canApplySolution: boolean;
  isApplying: boolean;
  sectionSubjectById: ReadonlyMap<string, SectionSubjectDto>;
  getDayName: (day: number) => string;
  getClassName: (sectionId: string) => string;
  getSubjectName: (subjectId: string) => string;
  getSubjectColor: (subjectId: string) => string;
  getTeacherName: (teacherId: string | null | undefined) => string;
  getRoomName: (roomId: string | null | undefined) => string;
  onSelectClass: (sectionId: string) => void;
  onOpenGenerator: () => void;
  onApplySolution: () => void | Promise<void>;
  onOpenSlots: () => void;
}

let {
  orgId,
  classes,
  selectedSectionId,
  hasActivePeriod,
  timeSlots,
  weekdays,
  lessons,
  solutionAssignments,
  hasDraftSolution,
  solveScore = null,
  unplacedCount = 0,
  hasFeasibleSolution = true,
  canApplySolution,
  isApplying,
  sectionSubjectById,
  getDayName,
  getClassName,
  getSubjectName,
  getSubjectColor,
  getTeacherName,
  getRoomName,
  onSelectClass,
  onOpenGenerator,
  onApplySolution,
  onOpenSlots,
}: Props = $props();

const gridWeekdays = $derived(
  weekdays.map((day) => ({
    value: day,
    label: getDayName(day),
  })),
);

const sectionLessons = $derived(
  lessons
    .filter((lesson) => {
      const link = sectionSubjectById.get(lesson.section_subject_id);
      return link?.section_id === selectedSectionId;
    })
    .map((lesson) => {
      const link = sectionSubjectById.get(lesson.section_subject_id);
      const slot = timeSlots.find((item) => item.id === lesson.time_slot_id);
      return {
        ...lesson,
        section_id: link?.section_id ?? "",
        subject_id: link?.subject_id ?? "",
        teacher_id: lesson.teacher_id || link?.instructor_id || "",
        day_of_week: slot?.day_of_week,
      };
    }),
);

const sectionDraftLessons = $derived(
  hasDraftSolution
    ? solutionAssignments
        .filter((assignment) => {
          const link = sectionSubjectById.get(assignment.section_subject_id);
          return (
            (assignment.section_id || link?.section_id) === selectedSectionId
          );
        })
        .map((assignment) => {
          const slot = timeSlots.find(
            (item) => item.id === assignment.time_slot_id,
          );
          return {
            ...assignment,
            isDraft: true,
            day_of_week: assignment.day_of_week ?? slot?.day_of_week,
          };
        })
    : [],
);
</script>

<Card class="flex flex-col overflow-hidden">
  <CardHeader class="flex flex-row flex-wrap items-center justify-between gap-3 border-b border-border/60 px-4 py-3">
    <div class="flex items-center gap-2">
      <CardTitle class="text-sm font-semibold text-foreground">
        {m.academics_studio_schedule_tab()}
      </CardTitle>
      <Badge variant="secondary" class="text-[10px]">
        {m.academics_studio_current_schedule({ count: lessons.length })}
      </Badge>
    </div>
    <CardAction>
      {#if classes.length > 0}
        <SectionSelect
          {orgId}
          items={classes}
          value={selectedSectionId || null}
          size="sm"
          class="h-8 w-52 bg-background text-xs"
          onchange={(val) => onSelectClass(val ?? "")}
        />
      {/if}
    </CardAction>
  </CardHeader>

  <CardContent class="flex flex-col gap-3 p-4">
    {#if hasDraftSolution}
      <div class="flex flex-wrap items-center justify-between gap-3 rounded-md border border-primary/30 bg-primary/5 px-4 py-2.5">
        <div class="space-y-0.5 text-xs">
          <div class="flex flex-wrap items-center gap-2">
            <Badge variant="default" class="text-[10px]">{m.studio_draft_badge()}</Badge>
            <span class="font-medium text-foreground">{m.studio_draft_preview_banner()}</span>
            {#if solveScore}
              <span class="font-mono text-[11px] text-muted-foreground">({solveScore})</span>
            {/if}
          </div>
          {#if unplacedCount > 0}
            <p class="text-[11px] text-destructive">
              {m.academics_studio_unplaced_lessons({ count: unplacedCount })}
            </p>
          {/if}
          {#if !hasFeasibleSolution}
            <p class="text-[11px] text-destructive">
              {m.academics_studio_infeasible_solution()}
            </p>
          {/if}
        </div>
        <div class="flex items-center gap-2">
          <Button variant="outline" size="sm" class="h-7 text-xs" onclick={onOpenGenerator}>
            {m.academics_studio_generator_tab()}
          </Button>
          <Button
            size="sm"
            class="h-7 gap-1.5 text-xs"
            disabled={!canApplySolution || isApplying}
            onclick={() => void onApplySolution()}
          >
            <Check size={13} />
            {isApplying ? m.academics_schedule_applying() : m.academics_schedule_apply_proposed()}
          </Button>
        </div>
      </div>
    {/if}

    {#if timeSlots.length === 0}
      <div class="flex flex-col items-center justify-center gap-3 rounded-md border border-dashed border-border/70 p-8 text-center">
        <ClockRotateRight size={24} class="text-muted-foreground" />
        <p class="max-w-md text-sm text-muted-foreground">{m.academics_studio_no_time_slots()}</p>
        <Button variant="outline" size="sm" disabled={!hasActivePeriod} onclick={onOpenSlots}>
          {m.academics_studio_manage_slots()}
        </Button>
      </div>
    {:else}
      <TimetableGrid
        {timeSlots}
        weekdays={gridWeekdays}
        lessons={sectionLessons}
        draftLessons={sectionDraftLessons}
        previewDraft={hasDraftSolution}
        viewMode="class"
        locale={getLocale()}
        {getSubjectName}
        {getTeacherName}
        {getClassName}
        {getRoomName}
        {getSubjectColor}
      />
    {/if}
  </CardContent>
</Card>
