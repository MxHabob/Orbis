<!--
  @component LessonSubstitutionsSheet
  Manages daily lesson substitutions for teachers who are on leave / suspended in HR
  or need temporary coverage without duplicating HR leave records.
-->
<script lang="ts">
import { api, extractErrorMessage } from "#lib/api";
import { l } from "#lib/core/i18n";
import { Permissions } from "#lib/core/iam/permissions";
import { effectiveContext } from "#lib/stores";
import * as m from "#lib/paraglide/messages";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import * as Sheet from "@orbis/ui/sheet";
import { toast } from "@orbis/ui";
import { Sparkles, Trash, UserPlus } from "@orbis/icons";

interface Props {
  open?: boolean;
  periodId: string;
  lessons?: any[];
  timeSlots?: any[];
  classes?: any[];
  subjects?: any[];
  teachers?: any[];
  onChanged?: () => void;
}

let {
  open = $bindable(false),
  periodId,
  lessons = [],
  timeSlots = [],
  classes = [],
  subjects = [],
  teachers = [],
  onChanged,
}: Props = $props();

const canWriteSubstitutions = $derived(
  effectiveContext.hasPermission(Permissions.ScheduleSubstitutionWrite) ||
    effectiveContext.hasPermission(Permissions.ScheduleWrite),
);

let substituteDate = $state(new Date().toISOString().slice(0, 10));
let selectedLessonId = $state("");
let selectedSubstituteId = $state("");
let notes = $state("");
let isLoading = $state(false);
let isSubmitting = $state(false);

let substitutions = $state<
  Array<{
    id: string;
    scheduled_lesson_id: string;
    substitute_date: string;
    original_teacher_id: string;
    substitute_teacher_id: string;
    notes?: string | null;
    status: string;
  }>
>([]);

let candidates = $state<
  Array<{
    teacher_id: string;
    full_name: string;
    full_name_ar?: string | null;
    is_designated_substitute: boolean;
    is_assistant: boolean;
    weekly_load: number;
    has_conflict: boolean;
  }>
>([]);

const activeTeacherIds = $derived(new Set(teachers.map((t) => String(t.id))));
const slotById = $derived(new Map(timeSlots.map((s) => [String(s.id), s])));
const classById = $derived(new Map(classes.map((c) => [String(c.id), c])));
const subjectById = $derived(new Map(subjects.map((s) => [String(s.id), s])));
const teacherById = $derived(new Map(teachers.map((t) => [String(t.id), t])));

// Sunday=1 .. Saturday=7 (matches format.ts getWeekdayOptions & time_slots.day_of_week)
const selectedDayOfWeek = $derived.by(() => {
  const d = new Date(`${substituteDate}T00:00:00Z`);
  return Number.isNaN(d.getTime()) ? 1 : d.getUTCDay() + 1;
});

const dayLessons = $derived.by(() => {
  return lessons
    .filter((lesson) => {
      const slot = slotById.get(String(lesson.time_slot_id));
      return slot && slot.day_of_week === selectedDayOfWeek && !slot.is_break;
    })
    .sort((a, b) => {
      const sa = slotById.get(String(a.time_slot_id))?.slot_index ?? 0;
      const sb = slotById.get(String(b.time_slot_id))?.slot_index ?? 0;
      return sa - sb;
    });
});

const lessonsNeedingCoverage = $derived(
  dayLessons.filter(
    (lesson) =>
      lesson.teacher_id &&
      !activeTeacherIds.has(String(lesson.teacher_id)) &&
      !substitutions.some(
        (s) => s.scheduled_lesson_id === lesson.id && s.status !== "cancelled",
      ),
  ),
);

function getTeacherLabel(id: string) {
  const t = teacherById.get(String(id));
  if (!t) return id.slice(0, 8);
  return l(t.full_name_ar || t.full_name, t.full_name) || id.slice(0, 8);
}

function getLessonLabel(lesson: any) {
  const slot = slotById.get(String(lesson.time_slot_id));
  const subj = subjectById.get(String(lesson.subject_id));
  const cls = classById.get(String(lesson.section_id));
  const slotText = slot ? `#${slot.slot_index}` : "";
  const subjText = subj ? l(subj.name_ar, subj.name) : "";
  const clsText = cls ? l(cls.name_ar, cls.name) : "";
  return `${slotText} · ${clsText} · ${subjText}`.trim();
}

async function loadSubstitutions() {
  if (!periodId || !substituteDate) return;
  isLoading = true;
  try {
    substitutions = await api.listLessonSubstitutions(periodId, substituteDate);
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isLoading = false;
  }
}

async function loadCandidates(lessonId: string) {
  if (!periodId || !lessonId || !substituteDate) {
    candidates = [];
    return;
  }
  try {
    candidates = await api.listSubstituteCandidates(
      periodId,
      lessonId,
      substituteDate,
    );
    const firstFree = candidates.find((c) => !c.has_conflict);
    selectedSubstituteId = firstFree ? firstFree.teacher_id : "";
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}

$effect(() => {
  if (open && periodId && substituteDate) {
    void loadSubstitutions();
  }
});

$effect(() => {
  if (open && selectedLessonId) {
    void loadCandidates(selectedLessonId);
  } else {
    candidates = [];
    selectedSubstituteId = "";
  }
});

async function handleAssign() {
  if (!selectedLessonId || !selectedSubstituteId) return;
  isSubmitting = true;
  try {
    await api.assignLessonSubstitution({
      period_id: periodId,
      scheduled_lesson_id: selectedLessonId,
      substitute_date: substituteDate,
      substitute_teacher_id: selectedSubstituteId,
      notes: notes.trim() || undefined,
    });
    notes = "";
    selectedLessonId = "";
    selectedSubstituteId = "";
    await loadSubstitutions();
    onChanged?.();
    toast.success(m.academics_substitutions_assign_btn());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isSubmitting = false;
  }
}

async function handleAutoAssign() {
  if (!periodId || !substituteDate) return;
  isSubmitting = true;
  try {
    const created = await api.autoAssignSubstitutions(periodId, substituteDate);
    await loadSubstitutions();
    onChanged?.();
    toast.success(
      m.academics_substitutions_auto_assigned_toast({ count: created.length }),
    );
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isSubmitting = false;
  }
}

async function handleDelete(id: string) {
  try {
    await api.deleteLessonSubstitution(id);
    await loadSubstitutions();
    onChanged?.();
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}
</script>

<Sheet.Root bind:open>
  <Sheet.Content
    side="end"
    contentClass="data-[side=end]:sm:!max-w-xl"
    class="flex h-full w-full flex-col gap-0 overflow-hidden p-0"
  >
    <Sheet.Header class="shrink-0 border-b border-border/40 px-6 py-4 text-start">
      <Sheet.Title class="flex items-center gap-2 text-base font-bold">
        <UserPlus size={16} class="text-primary" />
        <span>{m.academics_leaves_substitutions_title()}</span>
      </Sheet.Title>
    </Sheet.Header>

    <div class="flex-1 space-y-5 overflow-y-auto p-6 text-start">
      <div class="space-y-1.5">
        <Label for="sub-date" class="text-xs font-medium">
          {m.academics_substitutions_date_label()}
        </Label>
        <Input
          id="sub-date"
          type="date"
          bind:value={substituteDate}
          class="h-8 text-xs font-mono"
        />
      </div>

      {#if lessonsNeedingCoverage.length > 0}
        <div class="space-y-2 rounded-md border border-amber-500/30 bg-amber-500/5 p-3">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div class="text-xs font-semibold text-amber-700 dark:text-amber-300">
              {m.academics_substitutions_uncovered_title()} ({lessonsNeedingCoverage.length})
            </div>
            {#if canWriteSubstitutions}
              <Button
                variant="lime"
                size="xs"
                class="h-7 gap-1 px-2.5 text-xs font-semibold"
                disabled={isSubmitting}
                onclick={handleAutoAssign}
              >
                <Sparkles size={12} />
                <span>{m.academics_substitutions_auto_assign_btn()}</span>
              </Button>
            {/if}
          </div>
          <div class="space-y-1.5">
            {#each lessonsNeedingCoverage as lesson (lesson.id)}
              <button
                type="button"
                onclick={() => (selectedLessonId = lesson.id)}
                class="flex w-full items-center justify-between rounded border border-border/50 bg-background px-2.5 py-1.5 text-xs hover:bg-muted"
              >
                <span class="truncate">{getLessonLabel(lesson)}</span>
                <Badge variant="outline" class="text-[10px]">
                  {m.academics_substitutions_assign_btn()}
                </Badge>
              </button>
            {/each}
          </div>
        </div>
      {/if}

      <div class="space-y-3 rounded-md border border-border/60 bg-card p-3.5">
        <div class="space-y-1.5">
          <Label class="text-xs font-medium">{m.academics_substitutions_assign_btn()}</Label>
          <Select type="single" bind:value={selectedLessonId}>
            <SelectTrigger class="h-8 w-full text-xs">
              <span class="truncate">
                {selectedLessonId
                  ? getLessonLabel(dayLessons.find((l) => l.id === selectedLessonId) ?? {})
                  : m.academics_substitutions_uncovered_title()}
              </span>
            </SelectTrigger>
            <SelectContent class="max-h-60">
              {#each dayLessons as lesson (lesson.id)}
                <SelectItem value={String(lesson.id)} class="text-xs">
                  {getLessonLabel(lesson)}
                </SelectItem>
              {/each}
            </SelectContent>
          </Select>
        </div>

        {#if selectedLessonId}
          <div class="space-y-1.5">
            <Label class="text-xs font-medium">{m.academics_leaves_teacher_label()}</Label>
            <Select type="single" bind:value={selectedSubstituteId}>
              <SelectTrigger class="h-8 w-full text-xs">
                <span class="truncate">
                  {#if selectedSubstituteId}
                    {@const chosen = candidates.find((c) => c.teacher_id === selectedSubstituteId)}
                    {chosen ? l(chosen.full_name_ar, chosen.full_name) : selectedSubstituteId}
                  {:else}
                    {m.academics_substitutions_candidate_placeholder()}
                  {/if}
                </span>
              </SelectTrigger>
              <SelectContent class="max-h-60">
                {#each candidates as cand (cand.teacher_id)}
                  <SelectItem
                    value={cand.teacher_id}
                    disabled={cand.has_conflict}
                    class="text-xs"
                  >
                    <div class="flex items-center justify-between gap-2">
                      <span>{l(cand.full_name_ar, cand.full_name)}</span>
                      <span class="font-mono text-[10px] text-muted-foreground">
                        {cand.weekly_load}h {cand.has_conflict ? "· Conflict" : ""}
                      </span>
                    </div>
                  </SelectItem>
                {/each}
              </SelectContent>
            </Select>
          </div>

          <Input
            type="text"
            bind:value={notes}
            placeholder={m.academics_leaves_reason()}
            class="h-8 text-xs"
          />

          <Button
            size="sm"
            class="h-8 w-full text-xs font-semibold"
            disabled={isSubmitting || !selectedSubstituteId || !canWriteSubstitutions}
            onclick={handleAssign}
          >
            {m.academics_substitutions_assign_btn()}
          </Button>
        {/if}
      </div>

      <div class="space-y-2">
        <div class="text-xs font-semibold text-foreground">
          {m.academics_substitutions_assigned_title()} ({substitutions.length})
        </div>
        {#if isLoading}
          <div class="text-xs text-muted-foreground">...</div>
        {:else if substitutions.length === 0}
          <div class="rounded-md border border-dashed border-border/60 p-4 text-center text-xs text-muted-foreground">
            {m.academics_substitutions_none_uncovered()}
          </div>
        {:else}
          <div class="divide-y divide-border/50 rounded-md border border-border/60">
            {#each substitutions as sub (sub.id)}
              {@const lesson = lessons.find((l) => l.id === sub.scheduled_lesson_id)}
              <div class="flex items-center justify-between gap-2 px-3 py-2 text-xs">
                <div class="min-w-0">
                  <div class="truncate font-medium">
                    {lesson ? getLessonLabel(lesson) : sub.scheduled_lesson_id.slice(0, 8)}
                  </div>
                  <div class="text-[11px] text-muted-foreground">
                    {getTeacherLabel(sub.substitute_teacher_id)}
                  </div>
                </div>
                {#if canWriteSubstitutions}
                  <Button
                    variant="ghost"
                    size="icon"
                    class="h-7 w-7 text-destructive hover:bg-destructive/10"
                    onclick={() => handleDelete(sub.id)}
                  >
                    <Trash size={13} />
                  </Button>
                {/if}
              </div>
            {/each}
          </div>
        {/if}
      </div>
    </div>
  </Sheet.Content>
</Sheet.Root>
