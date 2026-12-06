<!--
  @component StudioOverviewGrid
  Practical, responsive weekly planner view for reviewing both saved timetables and solver drafts.
-->
<script lang="ts">
import type { SectionSubjectDto, TimeSlotDto } from "$lib/api";
import * as m from "$lib/paraglide/messages";
import {
  BookOpen,
  Calendar,
  Check,
  ClockRotateRight,
  InfoCircle,
  UserMinus,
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

export interface OverviewLessonEntry {
  id: string;
  teacherId: string | null | undefined;
  roomId: string | null | undefined;
  slot: TimeSlotDto;
  item: SectionSubjectDto;
  isDraft: boolean;
}

interface Props {
  periodTitle: string;
  hasActivePeriod: boolean;
  timeSlots: TimeSlotDto[];
  visibleDays: number[];
  unassignedCount: number;
  hasDraftSolution: boolean;
  draftCount: number;
  solveScore?: string | null;
  unplacedCount?: number;
  hasFeasibleSolution?: boolean;
  canApplySolution: boolean;
  isApplying: boolean;
  entriesForDay: (day: number) => OverviewLessonEntry[];
  curriculumForDay: (day: number) => SectionSubjectDto[];
  scheduledCountForItem: (sectionSubjectId: string) => number;
  getDayName: (day: number) => string;
  getSubjectName: (subjectId: string) => string;
  getSubjectColor: (subjectId: string) => string;
  getClassName: (sectionId: string) => string;
  getTeacherName: (teacherId: string | null | undefined) => string;
  getRoomName: (roomId: string | null | undefined) => string;
  onApplySolution: () => void | Promise<void>;
  onOpenCurriculum: () => void;
  onOpenPeriodSettings: () => void;
  onOpenSlots: () => void;
}

let {
  periodTitle,
  hasActivePeriod,
  timeSlots,
  visibleDays,
  unassignedCount,
  hasDraftSolution,
  draftCount,
  solveScore = null,
  unplacedCount = 0,
  hasFeasibleSolution = true,
  canApplySolution,
  isApplying,
  entriesForDay,
  curriculumForDay,
  scheduledCountForItem,
  getDayName,
  getSubjectName,
  getSubjectColor,
  getClassName,
  getTeacherName,
  getRoomName,
  onApplySolution,
  onOpenCurriculum,
  onOpenPeriodSettings,
  onOpenSlots,
}: Props = $props();

const todayWeekday = $derived.by(() => {
  const jsDay = new Date().getDay();
  return jsDay === 0 ? 7 : jsDay;
});

function teachingSlotsForDay(day: number): number {
  return timeSlots.filter((slot) => slot.day_of_week === day && !slot.is_break)
    .length;
}
</script>

<Card class="flex min-h-0 flex-1 flex-col overflow-hidden">
  <CardHeader class="flex shrink-0 flex-row flex-wrap items-center justify-between gap-3 border-b border-border/60 px-4 py-3">
    <div class="flex flex-wrap items-center gap-2">
      <CardTitle class="text-sm font-semibold text-foreground">{periodTitle}</CardTitle>
      {#if hasDraftSolution}
        <Badge variant="default" class="text-[10px]">
          {m.academics_studio_draft({ count: draftCount })}
        </Badge>
        {#if solveScore}
          <span class="font-mono text-[11px] text-muted-foreground">({solveScore})</span>
        {/if}
      {/if}
    </div>
    <CardAction class="flex flex-wrap items-center gap-2">
      {#if hasDraftSolution && canApplySolution}
        <Button
          size="sm"
          class="h-7 gap-1 text-xs"
          disabled={isApplying}
          onclick={() => void onApplySolution()}
        >
          <Check size={12} />
          {isApplying ? m.academics_schedule_applying() : m.academics_schedule_apply_proposed()}
        </Button>
      {/if}
      {#if unassignedCount > 0}
        <Button
          variant="outline"
          size="sm"
          class="h-7 gap-1 border-amber-500/40 bg-amber-500/10 text-xs text-amber-700 dark:text-amber-300"
          onclick={onOpenCurriculum}
        >
          <UserMinus size={12} />
          {m.academics_studio_unassigned_count({ count: unassignedCount })}
        </Button>
      {/if}
      <Button variant="outline" size="sm" class="h-7 gap-1 text-xs" onclick={onOpenCurriculum}>
        <BookOpen size={12} />
        {m.academics_studio_quotas()}
      </Button>
    </CardAction>
  </CardHeader>

  {#if hasDraftSolution && (unplacedCount > 0 || !hasFeasibleSolution)}
    <div class="flex shrink-0 flex-wrap items-center gap-3 border-b border-destructive/20 bg-destructive/5 px-4 py-2 text-xs text-destructive">
      <InfoCircle size={14} class="shrink-0" />
      {#if unplacedCount > 0}
        <span>{m.academics_studio_unplaced_lessons({ count: unplacedCount })}</span>
      {/if}
      {#if !hasFeasibleSolution}
        <span>{m.academics_studio_infeasible_solution()}</span>
      {/if}
    </div>
  {/if}

  <CardContent class="flex min-h-0 flex-1 flex-col p-0">
    {#if !hasActivePeriod}
      <div class="flex flex-1 flex-col items-center justify-center gap-3 p-10 text-center">
        <Calendar size={26} class="text-muted-foreground" />
        <p class="text-sm font-semibold text-foreground">{m.academics_studio_no_periods()}</p>
        <Button variant="outline" size="sm" onclick={onOpenPeriodSettings}>
          {m.academics_studio_manage_periods()}
        </Button>
      </div>
    {:else if timeSlots.length === 0}
      <div class="flex flex-1 flex-col items-center justify-center gap-3 p-10 text-center">
        <ClockRotateRight size={26} class="text-muted-foreground" />
        <p class="max-w-md text-sm font-semibold text-foreground">{m.academics_studio_no_time_slots()}</p>
        <Button size="sm" onclick={onOpenSlots}>{m.academics_studio_manage_slots()}</Button>
      </div>
    {:else}
      <div class="grid min-h-0 flex-1 grid-cols-1 divide-y divide-border/50 overflow-y-auto sm:grid-cols-2 sm:divide-x sm:divide-y-0 lg:grid-cols-5">
        {#each visibleDays as day (day)}
          {@const daySlotCount = teachingSlotsForDay(day)}
          {@const isToday = day === todayWeekday}
          {@const dayEntries = entriesForDay(day)}
          {@const dayCurriculum = curriculumForDay(day)}
          <section class="flex min-h-[240px] flex-col bg-background">
            <header class="flex items-center justify-between gap-2 border-b border-border/50 px-3 py-2.5 {isToday ? 'bg-primary/[0.06]' : 'bg-muted/20'}">
              <div class="flex min-w-0 items-center gap-1.5">
                <span class="truncate text-xs font-semibold {isToday ? 'text-primary' : 'text-foreground'}">
                  {getDayName(day)}
                </span>
                {#if dayEntries.length > 0}
                  <span class="rounded bg-muted px-1.5 py-0.5 font-mono text-[10px] text-foreground">
                    {dayEntries.length}
                  </span>
                {/if}
              </div>
              <span class="shrink-0 font-mono text-[10px] text-muted-foreground">
                {daySlotCount} {m.academics_studio_slots_label()}
              </span>
            </header>

            <div class="flex flex-1 flex-col justify-between gap-3 p-2.5">
              <div class="space-y-1.5">
                {#each dayEntries as entry (entry.id)}
                  {@const subjectColor = getSubjectColor(entry.item.subject_id)}
                  {@const roomName = getRoomName(entry.roomId)}
                  <div
                    class="rounded-md p-2 transition-colors {entry.isDraft
                      ? 'border border-dashed border-primary/70 bg-primary/[0.06]'
                      : 'border border-border/60 bg-card'}"
                    style={`border-inline-start: 3px solid ${subjectColor};`}
                  >
                    <div class="flex items-center justify-between gap-1.5">
                      <span class="truncate text-xs font-semibold text-foreground">
                        {getSubjectName(entry.item.subject_id)}
                      </span>
                      <div class="flex shrink-0 items-center gap-1">
                        {#if entry.isDraft}
                          <Badge variant="default" class="h-4 px-1 text-[9px]">
                            {m.studio_draft_badge()}
                          </Badge>
                        {/if}
                        <span class="font-mono text-[10px] text-muted-foreground">
                          {entry.slot.start_time.slice(0, 5)}–{entry.slot.end_time.slice(0, 5)}
                        </span>
                      </div>
                    </div>
                    <div class="mt-1 flex flex-wrap items-center gap-x-1.5 text-[10px] text-muted-foreground">
                      <span class="truncate font-medium text-foreground/80">{getClassName(entry.item.section_id)}</span>
                      <span>·</span>
                      <span class="truncate">{getTeacherName(entry.teacherId)}</span>
                      {#if roomName}
                        <span>·</span>
                        <span class="truncate text-primary">{roomName}</span>
                      {/if}
                    </div>
                  </div>
                {:else}
                  <div class="flex min-h-24 items-center justify-center rounded-md border border-dashed border-border/40 text-[10px] text-muted-foreground/50">
                    —
                  </div>
                {/each}
              </div>

              {#if dayCurriculum.length > 0}
                <div class="space-y-1 border-t border-border/40 pt-2">
                  {#each dayCurriculum as item (`${day}-${item.id}`)}
                    {@const scheduled = scheduledCountForItem(item.id)}
                    <div class="flex items-center justify-between gap-2 text-[10px] text-muted-foreground">
                      <span class="truncate">{getSubjectName(item.subject_id)}</span>
                      <span class="shrink-0 font-mono">{scheduled}/{Number(item.weekly_hours) || 0}</span>
                    </div>
                  {/each}
                </div>
              {/if}
            </div>
          </section>
        {/each}
      </div>
    {/if}
  </CardContent>
</Card>
