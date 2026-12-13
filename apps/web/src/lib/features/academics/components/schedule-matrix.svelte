<script lang="ts">
import { Calendar, InfoCircle, Plus, Users } from "@orbis/icons";
import * as m from "$lib/paraglide/messages";
import { getWeekdayOptions, l } from "$lib/core/i18n";
import { getLocale } from "$lib/paraglide/runtime";
import { enrichTimeSlots, type EnrichedTimeSlot } from "@orbis/ui";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";

interface Props {
  timeSlots: any[];
  classes: any[];
  selectedDay: number;
  weekStartsOn?: number;
  lessons: any[];
  conflictLessonIds?: Set<string>;
  getSubjectName: (id: string) => string;
  getTeacherName: (id: string) => string;
  getClassName: (id: string) => string;
  getRoomName: (id: string) => string;
  getSubjectColor: (id: string) => string;
  onLessonClick?: (lesson: any) => void;
  onCellClick?: (sectionId: string, slotId: string, day: number) => void;
  onDayChange?: (day: number) => void;
  onWeekStartChange?: (day: number) => void;
}

let {
  timeSlots = [],
  classes = [],
  selectedDay = 7,
  weekStartsOn = 7,
  lessons = [],
  conflictLessonIds = new Set<string>(),
  getSubjectName,
  getTeacherName,
  getClassName,
  getRoomName,
  getSubjectColor,
  onLessonClick,
  onCellClick,
  onDayChange,
  onWeekStartChange,
}: Props = $props();

let matrixElement = $state<HTMLDivElement>();
let isNarrow = $state(false);

$effect(() => {
  if (!matrixElement) return;

  const updateLayout = () => {
    const rootFontSize =
      Number.parseFloat(getComputedStyle(document.documentElement).fontSize) ||
      16;
    isNarrow = matrixElement!.clientWidth < 720 * (rootFontSize / 16);
  };

  updateLayout();
  const observer = new ResizeObserver(updateLayout);
  observer.observe(matrixElement);

  return () => observer.disconnect();
});

const weekdayOptions = $derived(getWeekdayOptions(weekStartsOn));
const weekdayOrder = $derived(
  new Map(weekdayOptions.map((weekday, index) => [weekday.value, index])),
);
const weekdayLabelByValue = $derived(
  new Map(weekdayOptions.map((weekday) => [weekday.value, weekday.label])),
);

const availableDays = $derived(
  [...new Set(timeSlots.map((slot) => Number(slot.day_of_week)))]
    .filter((day) => Number.isInteger(day) && day >= 1 && day <= 7)
    .sort(
      (left, right) =>
        (weekdayOrder.get(left) ?? 0) - (weekdayOrder.get(right) ?? 0),
    ),
);

const lessonCountByDay = $derived.by(() => {
  const counts = new Map<number, number>();
  for (const item of lessons) {
    const d = Number(item.day_of_week);
    counts.set(d, (counts.get(d) ?? 0) + 1);
  }
  return counts;
});

const enrichedSlots = $derived<EnrichedTimeSlot[]>(
  timeSlots.length > 0 && timeSlots[0]?.display_name !== undefined
    ? timeSlots.filter((slot) => Number(slot.day_of_week) === selectedDay)
    : enrichTimeSlots(
        timeSlots.filter((slot) => Number(slot.day_of_week) === selectedDay),
        getLocale(),
      ),
);

// Fast O(1) lookup map for the selected day's lessons
const dayLessonsMap = $derived.by(() => {
  const map = new Map<string, any>();
  for (const item of lessons) {
    if (Number(item.day_of_week) !== selectedDay) continue;
    const clsId = String(item.section_id ?? item.class_id);
    const slotId = String(item.time_slot_id);
    map.set(`${clsId}:${slotId}`, item);
  }
  return map;
});

function getLessonForClassSlot(sectionId: string, slotId: string) {
  return dayLessonsMap.get(`${String(sectionId)}:${String(slotId)}`);
}
</script>

<div
  bind:this={matrixElement}
  class="flex min-h-0 w-full flex-1 flex-col overflow-hidden rounded-md border border-border/60 bg-card"
>
  <!-- Day Tabs + Organization Week-Start Control -->
  <div class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-border/60 px-3 py-2">
    <div class="flex min-w-0 items-center gap-1 overflow-x-auto scrollbar-hide">
      <Calendar size={14} class="me-1 shrink-0 text-muted-foreground" />
      {#each availableDays as day (day)}
        {@const isSelected = selectedDay === day}
        {@const count = lessonCountByDay.get(day) ?? 0}
        <button
          type="button"
          aria-pressed={isSelected}
          class="inline-flex h-7 shrink-0 items-center gap-1.5 rounded-md px-2.5 text-xs font-medium transition-colors cursor-pointer {isSelected
            ? 'bg-primary text-primary-foreground'
            : 'text-muted-foreground hover:bg-muted hover:text-foreground'}"
          onclick={() => onDayChange?.(day)}
        >
          <span>{weekdayLabelByValue.get(day)}</span>
          {#if count > 0}
            <span
              class="rounded-full px-1.5 font-mono text-[10px] {isSelected
                ? 'bg-primary-foreground/20 text-primary-foreground'
                : 'bg-muted text-muted-foreground'}"
            >
              {count}
            </span>
          {/if}
        </button>
      {/each}
    </div>

    {#if onWeekStartChange}
      <div class="flex shrink-0 items-center gap-1.5">
        <span class="hidden text-[11px] text-muted-foreground sm:inline">
          {m.schedule_week_starts_on()}:
        </span>
        <Select
          type="single"
          value={String(weekStartsOn)}
          onValueChange={(val) => {
            if (val) onWeekStartChange(Number(val));
          }}
        >
          <SelectTrigger class="h-7 w-28 border-border/60 bg-background text-[11px] font-medium">
            <span class="truncate">{weekdayLabelByValue.get(weekStartsOn)}</span>
          </SelectTrigger>
          <SelectContent class="text-start">
            {#each getWeekdayOptions(7) as opt (opt.value)}
              <SelectItem value={String(opt.value)} class="text-xs">
                {opt.label}
              </SelectItem>
            {/each}
          </SelectContent>
        </Select>
      </div>
    {/if}
  </div>

  {#if isNarrow}
    <!-- Responsive Stacked View (< 720px) -->
    <div class="min-h-0 flex-1 overflow-y-auto p-3 scrollbar-hide">
      <div class="flex flex-col gap-3">
        {#each classes as cls (cls.id)}
          <section class="rounded-md border border-border/60 bg-background/50 p-3">
            <div class="mb-2.5 flex items-center gap-1.5 border-b border-border/50 pb-2 text-xs font-semibold text-foreground">
              <Users size={13} class="shrink-0 text-primary" />
              <span class="truncate">{l(cls.name_ar, cls.name)}</span>
            </div>
            <div class="flex flex-col gap-1.5">
              {#each enrichedSlots as slot (slot.id)}
                {@const isBreak = Boolean(slot.is_break)}
                {@const lessonItem = getLessonForClassSlot(cls.id, slot.id)}
                {#if isBreak}
                  <div class="flex items-center justify-between rounded-sm bg-amber-500/8 px-2.5 py-1 text-[11px] text-amber-600 dark:text-amber-400">
                    <span class="font-medium">{slot.display_name}</span>
                    <span class="font-mono text-[10px] opacity-80">
                      {slot.start_time?.slice(0, 5)} - {slot.end_time?.slice(0, 5)}
                    </span>
                  </div>
                {:else}
                  <div class="grid grid-cols-[5.25rem_minmax(0,1fr)] items-stretch gap-2">
                    <div class="flex flex-col justify-center rounded-sm bg-muted/30 px-2 py-1.5 text-center">
                      <span class="truncate text-[11px] font-medium text-foreground">
                        {slot.display_name}
                      </span>
                      <span class="font-mono text-[10px] text-muted-foreground">
                        {slot.start_time?.slice(0, 5)} - {slot.end_time?.slice(0, 5)}
                      </span>
                    </div>
                    {#if lessonItem}
                      {@const hasConflict = conflictLessonIds.has(String(lessonItem.id))}
                      {@const teacherLabel = getTeacherName(lessonItem.teacher_id)}
                      <button
                        type="button"
                        class="relative min-h-11 overflow-hidden rounded-md border p-2 text-start transition-colors hover:border-primary/50 cursor-pointer {hasConflict
                          ? 'border-destructive/80 bg-destructive/10'
                          : ''}"
                        style={hasConflict
                          ? `--subject-color: var(--destructive);`
                          : `--subject-color: ${getSubjectColor(lessonItem.subject_id)}; background-color: color-mix(in oklch, var(--subject-color) 11%, var(--card)); border-color: color-mix(in oklch, var(--subject-color) 28%, var(--border));`}
                        onclick={() => onLessonClick?.(lessonItem)}
                      >
                        <div class="absolute inset-s-0 top-0 bottom-0 w-1" style="background-color: var(--subject-color);"></div>
                        <div class="ps-2">
                          <div class="flex items-center justify-between gap-1">
                            <span class="truncate text-xs font-semibold text-foreground">
                              {getSubjectName(lessonItem.subject_id)}
                            </span>
                            {#if hasConflict}
                              <InfoCircle size={12} class="shrink-0 text-destructive" />
                            {/if}
                          </div>
                          <div class="mt-0.5 flex items-center justify-between gap-2 text-[10px] text-muted-foreground">
                            <span class="truncate {!teacherLabel ? 'italic text-muted-foreground/70' : ''}">
                              {teacherLabel || m.academics_studio_unassigned()}
                            </span>
                            {#if lessonItem.room_id}
                              <span class="shrink-0 font-medium text-primary">{getRoomName(lessonItem.room_id)}</span>
                            {/if}
                          </div>
                        </div>
                      </button>
                    {:else}
                      <button
                        type="button"
                        class="flex min-h-11 w-full items-center justify-center rounded-md border border-dashed border-border/60 text-muted-foreground/60 transition-colors hover:border-primary/50 hover:bg-primary/5 hover:text-primary cursor-pointer"
                        aria-label={m.common_lesson_sheet_title()}
                        onclick={() => onCellClick?.(String(cls.id), String(slot.id), selectedDay)}
                      >
                        <Plus size={14} />
                      </button>
                    {/if}
                  </div>
                {/if}
              {/each}
            </div>
          </section>
        {/each}
      </div>
    </div>
  {:else}
    <!-- Desktop Matrix Grid -->
    <div class="min-h-0 min-w-0 flex-1 overflow-auto scrollbar-hide">
      <table class="w-full min-w-[680px] border-separate border-spacing-0 text-xs select-none">
        <thead class="sticky top-0 z-20 bg-card">
          <tr class="bg-muted/25">
            <th class="sticky start-0 z-30 w-36 min-w-36 border-b border-e border-border/60 bg-card px-3 py-2.5 text-start text-[11px] font-semibold text-muted-foreground">
              {m.common_table_class()}
            </th>
            {#each enrichedSlots as slot (slot.id)}
              {@const isBreak = Boolean(slot.is_break)}
              <th
                class="border-b border-e border-border/50 px-2.5 py-2 text-start last:border-e-0 {isBreak
                  ? 'w-20 min-w-20 bg-amber-500/8 text-center'
                  : 'min-w-32'}"
              >
                <div
                  class="truncate text-[11px] font-semibold {isBreak
                    ? 'text-amber-600 dark:text-amber-400'
                    : 'text-foreground'}"
                >
                  {slot.display_name}
                </div>
                <div class="mt-0.5 whitespace-nowrap font-mono text-[10px] text-muted-foreground">
                  {slot.start_time?.slice(0, 5)} - {slot.end_time?.slice(0, 5)}
                </div>
              </th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each classes as cls (cls.id)}
            <tr class="group/row transition-colors hover:bg-muted/15">
              <!-- Sticky Class Label -->
              <td class="sticky start-0 z-10 border-b border-e border-border/60 bg-card px-3 py-2.5 font-semibold text-foreground group-hover/row:bg-muted/20">
                <div class="flex items-center gap-2 truncate">
                  <Users size={12} class="shrink-0 text-muted-foreground" />
                  <span class="truncate text-xs">{l(cls.name_ar, cls.name)}</span>
                </div>
              </td>

              <!-- Slot Cells -->
              {#each enrichedSlots as slot (slot.id)}
                {@const isBreak = Boolean(slot.is_break)}
                {@const lessonItem = getLessonForClassSlot(cls.id, slot.id)}

                <td
                  class="border-b border-e border-border/40 align-top last:border-e-0 {isBreak
                    ? 'w-14 bg-amber-500/[0.04] p-0'
                    : 'p-1.5'}"
                >
                  {#if isBreak}
                    <div
                      class="flex h-full min-h-12 items-center justify-center"
                      title={`${slot.display_name} (${slot.start_time?.slice(0, 5)} - ${slot.end_time?.slice(0, 5)})`}
                    >
                      <span class="h-5 w-px rounded-full bg-amber-500/25"></span>
                    </div>
                  {:else if lessonItem}
                    {@const hasConflict = conflictLessonIds.has(String(lessonItem.id))}
                    {@const teacherLabel = getTeacherName(lessonItem.teacher_id)}
                    <button
                      type="button"
                      onclick={() => onLessonClick?.(lessonItem)}
                      style={hasConflict
                        ? `--subject-color: var(--destructive);`
                        : `--subject-color: ${getSubjectColor(lessonItem.subject_id)}; background-color: color-mix(in oklch, var(--subject-color) 11%, var(--card)); border-color: color-mix(in oklch, var(--subject-color) 28%, var(--border));`}
                      class="relative flex min-h-12 w-full flex-col justify-between overflow-hidden rounded-md border p-2 text-start transition-colors hover:border-primary/50 cursor-pointer {hasConflict
                        ? 'border-destructive/80 bg-destructive/10'
                        : ''}"
                    >
                      <div
                        class="absolute inset-s-0 top-0 bottom-0 w-1"
                        style="background-color: var(--subject-color);"
                      ></div>
                      <div class="ps-1.5 flex flex-col gap-1">
                        <div class="flex items-center justify-between gap-1">
                          <span
                            class="truncate text-[11px] font-semibold text-foreground"
                            title={getSubjectName(lessonItem.subject_id)}
                          >
                            {getSubjectName(lessonItem.subject_id)}
                          </span>
                          {#if hasConflict}
                            <InfoCircle size={12} class="shrink-0 text-destructive" />
                          {/if}
                        </div>
                        <div class="flex items-center justify-between gap-1.5 text-[10px] text-muted-foreground">
                          <span class="truncate {!teacherLabel ? 'italic text-muted-foreground/70' : ''}">
                            {teacherLabel || m.academics_studio_unassigned()}
                          </span>
                          {#if lessonItem.room_id}
                            <span class="shrink-0 font-medium text-primary">
                              {getRoomName(lessonItem.room_id)}
                            </span>
                          {/if}
                        </div>
                      </div>
                    </button>
                  {:else}
                    <button
                      type="button"
                      class="group/cell flex min-h-12 w-full items-center justify-center rounded-md border border-transparent text-muted-foreground/50 transition-colors hover:border-dashed hover:border-primary/40 hover:bg-primary/[0.04] hover:text-primary focus-visible:border-primary focus-visible:outline-none cursor-pointer"
                      aria-label={m.common_lesson_sheet_title()}
                      onclick={() => onCellClick?.(String(cls.id), String(slot.id), selectedDay)}
                    >
                      <Plus
                        size={14}
                        class="opacity-0 transition-opacity group-hover/cell:opacity-100 group-focus-visible/cell:opacity-100"
                      />
                    </button>
                  {/if}
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</div>
