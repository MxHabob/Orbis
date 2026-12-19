<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { l, getWeekdayOptions } from "#lib/core/i18n";
import type {
  EmploymentTypeRuleDto,
  SolverPreferencesDto,
  TeacherConstraintDto,
  TimetableProblem,
} from "#lib/api";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { Switch } from "@orbis/ui/switch";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@orbis/ui/tabs";

export interface StudioTeacherItem {
  id: string;
  full_name?: string | null;
  full_name_ar?: string | null;
  employment_type?: string | null;
}

export interface StudioRegularSlotItem {
  id: string;
  day_of_week: number;
  slot_index: number;
  name?: string | null;
  name_ar?: string | null;
}

let {
  teachers = [],
  teacherAssignedHours = new Map<string, number>(),
  availableDays = [7, 1, 2, 3, 4],
  regularSlots = [],
  minSlotNumber = 1,
  maxSlotNumber = 7,
  employmentTypeRules = $bindable<EmploymentTypeRuleDto[]>(),
  teacherConstraints = $bindable<Record<string, TeacherConstraintDto>>(),
  unavailableSlots = $bindable<TimetableProblem["unavailable_slots"]>([]),
  solverPreferences = $bindable<SolverPreferencesDto>(),
  onReset,
}: {
  teachers: StudioTeacherItem[];
  teacherAssignedHours: ReadonlyMap<string, number>;
  availableDays: number[];
  regularSlots?: StudioRegularSlotItem[];
  minSlotNumber: number;
  maxSlotNumber: number;
  employmentTypeRules: EmploymentTypeRuleDto[];
  teacherConstraints: Record<string, TeacherConstraintDto>;
  unavailableSlots?: TimetableProblem["unavailable_slots"];
  solverPreferences: SolverPreferencesDto;
  onReset: () => void;
} = $props();

let activeRuleTab = $state<"preferences" | "employment" | "teachers">(
  "preferences",
);
let teacherSearch = $state("");

const dayLabels: Record<number, string> = Object.fromEntries(
  getWeekdayOptions().map((weekday) => [weekday.value, weekday.label]),
);

const employmentTypeLabels: Record<string, string> = {
  full_time: m.studio_rules_emp_full_time(),
  part_time: m.studio_rules_emp_part_time(),
  contract: m.studio_rules_emp_contract(),
  hourly: m.studio_rules_emp_hourly(),
  volunteer: m.studio_rules_emp_volunteer(),
};

const activeEmploymentTypes = $derived.by(() => {
  const present = new Set(
    teachers
      .map((t) => t.employment_type)
      .filter((et): et is string => Boolean(et && et.trim())),
  );
  if (present.size === 0) {
    return new Set(["full_time", "part_time"]);
  }
  return present;
});

const visibleEmploymentTypeRules = $derived(
  employmentTypeRules.filter((rule) =>
    activeEmploymentTypes.has(rule.employment_type),
  ),
);

const filteredTeachers = $derived.by(() => {
  const q = teacherSearch.trim().toLowerCase();
  if (!q) return teachers;
  return teachers.filter((t) => {
    const name = `${t.full_name_ar ?? ""} ${t.full_name ?? ""}`.toLowerCase();
    return name.includes(q);
  });
});

function getTeacherRule(teacher: StudioTeacherItem): TeacherConstraintDto {
  return (
    teacherConstraints[teacher.id] ?? {
      teacher_id: teacher.id,
      employment_type: teacher.employment_type ?? null,
    }
  );
}

function patchTeacherRule(
  teacher: StudioTeacherItem,
  patch: Partial<TeacherConstraintDto>,
) {
  const current = getTeacherRule(teacher);
  teacherConstraints = {
    ...teacherConstraints,
    [teacher.id]: {
      ...current,
      ...patch,
      teacher_id: teacher.id,
      employment_type:
        teacher.employment_type ?? current.employment_type ?? null,
    },
  };
}

function toggleTeacherDay(teacher: StudioTeacherItem, day: number) {
  const current = getTeacherRule(teacher);
  const existing = current.allowed_days ?? [...availableDays];
  const next = existing.includes(day)
    ? existing.filter((d) => d !== day)
    : [...existing, day];
  patchTeacherRule(teacher, {
    allowed_days: next.length === availableDays.length ? null : next,
  });
}

function isSlotUnavailable(
  teacherId: string,
  day: number,
  slotId: string,
): boolean {
  return unavailableSlots.some(
    (entry) =>
      entry.teacher_id === teacherId &&
      entry.day_of_week === day &&
      entry.time_slot_id === slotId,
  );
}

function toggleTeacherUnavailableSlot(
  teacherId: string,
  day: number,
  slotId: string,
) {
  if (isSlotUnavailable(teacherId, day, slotId)) {
    unavailableSlots = unavailableSlots.filter(
      (entry) =>
        !(
          entry.teacher_id === teacherId &&
          entry.day_of_week === day &&
          entry.time_slot_id === slotId
        ),
    );
  } else {
    unavailableSlots = [
      ...unavailableSlots,
      { teacher_id: teacherId, day_of_week: day, time_slot_id: slotId },
    ];
  }
}

function updateEmpRule(empType: string, patch: Partial<EmploymentTypeRuleDto>) {
  employmentTypeRules = employmentTypeRules.map((rule) =>
    rule.employment_type === empType ? { ...rule, ...patch } : rule,
  );
}

function parseNullableInt(raw: string): number | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  const parsed = Number(trimmed);
  return Number.isFinite(parsed) && parsed > 0 ? Math.floor(parsed) : null;
}
</script>

<div class="flex flex-col gap-4">
  <div class="flex items-center justify-between gap-3">
    <span class="text-sm font-semibold text-foreground">
      {m.studio_rules_title()}
    </span>
    <Button
      type="button"
      variant="ghost"
      size="sm"
      class="h-7 px-2.5 text-xs text-muted-foreground hover:text-foreground"
      onclick={onReset}
    >
      {m.studio_rules_reset()}
    </Button>
  </div>

  <Tabs
    value={activeRuleTab}
    onValueChange={(v) => {
      if (v === "employment" || v === "teachers" || v === "preferences") {
        activeRuleTab = v;
      }
    }}
  >
    <TabsList class="grid w-full grid-cols-3">
      <TabsTrigger value="preferences" class="text-xs">
        {m.studio_rules_prefs_tab()}
      </TabsTrigger>
      <TabsTrigger value="employment" class="text-xs">
        {m.studio_rules_emp_type_tab()}
      </TabsTrigger>
      <TabsTrigger value="teachers" class="text-xs">
        {m.studio_rules_teachers_tab()} ({teachers.length})
      </TabsTrigger>
    </TabsList>

    <!-- Employment Type Rules -->
    <TabsContent value="employment" class="m-0 divide-y divide-border/50">
      {#each visibleEmploymentTypeRules as rule (rule.employment_type)}
        <div class="flex flex-col gap-3 px-5 py-4">
          <div class="flex items-center justify-between gap-4">
            <span class="text-xs font-semibold text-foreground">
              {employmentTypeLabels[rule.employment_type] || rule.employment_type}
            </span>

            <label class="flex items-center gap-2.5 cursor-pointer text-xs text-muted-foreground">
              <span>{m.studio_rules_prefer_last_slots()}</span>
              <Switch
                checked={Boolean(rule.prefer_last_slots)}
                onCheckedChange={(checked) =>
                  updateEmpRule(rule.employment_type, {
                    prefer_last_slots: Boolean(checked),
                  })
                }
              />
            </label>
          </div>

          <div class="grid grid-cols-2 sm:grid-cols-5 gap-3">
            <div class="flex flex-col gap-1">
              <Label class="text-[11px] text-muted-foreground">
                {m.studio_rules_from_slot()}
              </Label>
              <Input
                type="number"
                min={minSlotNumber}
                max={maxSlotNumber}
                value={rule.min_slot_number ?? ""}
                placeholder={String(minSlotNumber)}
                class="h-8 text-xs"
                oninput={(e) =>
                  updateEmpRule(rule.employment_type, {
                    min_slot_number: parseNullableInt(e.currentTarget.value),
                  })
                }
              />
            </div>

            <div class="flex flex-col gap-1">
              <Label class="text-[11px] text-muted-foreground">
                {m.studio_rules_to_slot()}
              </Label>
              <Input
                type="number"
                min={minSlotNumber}
                max={maxSlotNumber}
                value={rule.max_slot_number ?? ""}
                placeholder={String(maxSlotNumber)}
                class="h-8 text-xs"
                oninput={(e) =>
                  updateEmpRule(rule.employment_type, {
                    max_slot_number: parseNullableInt(e.currentTarget.value),
                  })
                }
              />
            </div>

            <div class="flex flex-col gap-1">
              <Label class="text-[11px] text-muted-foreground">
                {m.studio_rules_max_daily()}
              </Label>
              <Input
                type="number"
                min={1}
                max={12}
                value={rule.max_daily_hours ?? ""}
                class="h-8 text-xs"
                oninput={(e) =>
                  updateEmpRule(rule.employment_type, {
                    max_daily_hours: parseNullableInt(e.currentTarget.value),
                  })
                }
              />
            </div>

            <div class="flex flex-col gap-1">
              <Label class="text-[11px] text-muted-foreground">
                {m.studio_rules_max_weekly()}
              </Label>
              <Input
                type="number"
                min={1}
                max={60}
                value={rule.max_weekly_hours ?? ""}
                class="h-8 text-xs"
                oninput={(e) =>
                  updateEmpRule(rule.employment_type, {
                    max_weekly_hours: parseNullableInt(e.currentTarget.value),
                  })
                }
              />
            </div>

            <div class="flex flex-col gap-1">
              <Label class="text-[11px] text-muted-foreground">
                {m.studio_rules_max_consecutive()}
              </Label>
              <Input
                type="number"
                min={1}
                max={12}
                value={rule.max_consecutive_hours ?? ""}
                class="h-8 text-xs"
                oninput={(e) =>
                  updateEmpRule(rule.employment_type, {
                    max_consecutive_hours: parseNullableInt(e.currentTarget.value),
                  })
                }
              />
            </div>
          </div>
        </div>
      {/each}
    </TabsContent>

    <!-- Per-Teacher Quotas & Working Days -->
    <TabsContent value="teachers" class="m-0 pt-3">
      {#if teachers.length > 3}
        <div class="pb-3">
          <Input
            type="text"
            bind:value={teacherSearch}
            placeholder={m.studio_rules_teacher_col()}
            class="h-8 w-full text-xs"
          />
        </div>
      {/if}

      <div class="divide-y divide-border/40">
        {#each filteredTeachers as teacher (teacher.id)}
          {@const rule = getTeacherRule(teacher)}
          {@const assigned = teacherAssignedHours.get(teacher.id) ?? 0}
          {@const overQuota = Boolean(rule.max_weekly_hours && assigned > rule.max_weekly_hours)}
          {@const activeDays = rule.allowed_days ?? availableDays}
          <div class="space-y-3 py-3.5 first:pt-1 last:pb-1">
            <div class="flex flex-wrap items-center justify-between gap-2">
              <span class="text-xs font-semibold text-foreground">
                {l(teacher.full_name_ar, teacher.full_name) || teacher.id}
              </span>
              <span class="font-mono text-[11px] {overQuota ? 'font-semibold text-destructive' : 'text-muted-foreground'}">
                {m.studio_rules_assigned_hours()}: {assigned}
                {#if rule.max_weekly_hours}
                  / {rule.max_weekly_hours}
                {/if}
              </span>
            </div>

            <div class="flex flex-wrap items-center gap-1.5">
              <span class="me-1 text-[11px] text-muted-foreground">{m.studio_rules_working_days()}:</span>
              {#each availableDays as day (day)}
                {@const enabled = activeDays.includes(day)}
                <button
                  type="button"
                  onclick={() => toggleTeacherDay(teacher, day)}
                  class="rounded-md border px-2 py-1 text-[11px] font-medium transition-colors {enabled
                    ? 'border-primary bg-primary text-primary-foreground'
                    : 'border-border/60 bg-background text-muted-foreground hover:bg-muted'}"
                >
                  {dayLabels[day] ?? day}
                </button>
              {/each}
            </div>

            <div class="grid grid-cols-2 gap-2.5 sm:grid-cols-3">
              <div class="flex flex-col gap-1">
                <Label class="text-[11px] text-muted-foreground">{m.studio_rules_min_weekly()}</Label>
                <Input
                  type="number"
                  min={1}
                  max={60}
                  value={rule.min_weekly_hours ?? ""}
                  placeholder="—"
                  class="h-8 text-xs"
                  oninput={(e) =>
                    patchTeacherRule(teacher, {
                      min_weekly_hours: parseNullableInt(e.currentTarget.value),
                    })
                  }
                />
              </div>

              <div class="flex flex-col gap-1">
                <Label class="text-[11px] text-muted-foreground">{m.studio_rules_max_weekly()}</Label>
                <Input
                  type="number"
                  min={1}
                  max={60}
                  value={rule.max_weekly_hours ?? ""}
                  placeholder="—"
                  class="h-8 text-xs"
                  oninput={(e) =>
                    patchTeacherRule(teacher, {
                      max_weekly_hours: parseNullableInt(e.currentTarget.value),
                    })
                  }
                />
              </div>

              <div class="flex flex-col gap-1">
                <Label class="text-[11px] text-muted-foreground">{m.studio_rules_max_daily()}</Label>
                <Input
                  type="number"
                  min={1}
                  max={12}
                  value={rule.max_daily_hours ?? ""}
                  placeholder="—"
                  class="h-8 text-xs"
                  oninput={(e) =>
                    patchTeacherRule(teacher, {
                      max_daily_hours: parseNullableInt(e.currentTarget.value),
                    })
                  }
                />
              </div>

              <div class="flex flex-col gap-1">
                <Label class="text-[11px] text-muted-foreground">{m.studio_rules_max_consecutive()}</Label>
                <Input
                  type="number"
                  min={1}
                  max={12}
                  value={rule.max_consecutive_hours ?? ""}
                  placeholder="—"
                  class="h-8 text-xs"
                  oninput={(e) =>
                    patchTeacherRule(teacher, {
                      max_consecutive_hours: parseNullableInt(e.currentTarget.value),
                    })
                  }
                />
              </div>

              <div class="flex flex-col gap-1">
                <Label class="text-[11px] text-muted-foreground">{m.studio_rules_from_slot()}</Label>
                <Input
                  type="number"
                  min={minSlotNumber}
                  max={maxSlotNumber}
                  value={rule.min_slot_number ?? ""}
                  placeholder={String(minSlotNumber)}
                  class="h-8 text-xs"
                  oninput={(e) =>
                    patchTeacherRule(teacher, {
                      min_slot_number: parseNullableInt(e.currentTarget.value),
                    })
                  }
                />
              </div>

              <div class="flex flex-col gap-1">
                <Label class="text-[11px] text-muted-foreground">{m.studio_rules_to_slot()}</Label>
                <Input
                  type="number"
                  min={minSlotNumber}
                  max={maxSlotNumber}
                  value={rule.max_slot_number ?? ""}
                  placeholder={String(maxSlotNumber)}
                  class="h-8 text-xs"
                  oninput={(e) =>
                    patchTeacherRule(teacher, {
                      max_slot_number: parseNullableInt(e.currentTarget.value),
                    })
                  }
                />
              </div>
            </div>

            <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
              <span class="text-[11px] text-muted-foreground">{m.studio_rules_preferred_period()}</span>
              <div class="flex items-center gap-1 rounded-md border border-border/60 bg-muted/30 p-0.5">
                {#each [
                  { value: null, label: m.studio_rules_period_any() },
                  { value: "early" as const, label: m.studio_rules_period_early() },
                  { value: "late" as const, label: m.studio_rules_period_late() },
                ] as opt (opt.value ?? "any")}
                  {@const selected = (rule.preferred_period ?? null) === opt.value}
                  <button
                    type="button"
                    class="rounded-sm px-2 py-0.5 text-[11px] transition-colors cursor-pointer {selected
                      ? 'bg-card font-semibold text-primary shadow-2xs'
                      : 'text-muted-foreground hover:text-foreground'}"
                    onclick={() => patchTeacherRule(teacher, { preferred_period: opt.value })}
                  >
                    {opt.label}
                  </button>
                {/each}
              </div>
            </div>

            {#if regularSlots.length > 0}
              {@const blockedCount = unavailableSlots.filter((s) => s.teacher_id === teacher.id).length}
              <details class="rounded-md border border-border/50 bg-muted/20 px-2.5 py-1.5 text-[11px]">
                <summary class="cursor-pointer select-none font-medium text-muted-foreground hover:text-foreground">
                  {m.academics_studio_unavailability_label()} ({blockedCount})
                </summary>
                <div class="mt-2 space-y-1.5">
                  {#each availableDays as day (day)}
                    {@const daySlots = regularSlots
                      .filter((s) => s.day_of_week === day)
                      .sort((a, b) => a.slot_index - b.slot_index)}
                    {#if daySlots.length > 0}
                      <div class="flex flex-wrap items-center gap-1">
                        <span class="w-16 shrink-0 text-[10px] font-medium text-muted-foreground">
                          {dayLabels[day] ?? day}:
                        </span>
                        {#each daySlots as slot (slot.id)}
                          {@const blocked = isSlotUnavailable(teacher.id, day, slot.id)}
                          <button
                            type="button"
                            onclick={() => toggleTeacherUnavailableSlot(teacher.id, day, slot.id)}
                            class="rounded border px-1.5 py-0.5 text-[10px] font-mono transition-colors {blocked
                              ? 'border-destructive/60 bg-destructive/15 text-destructive line-through'
                              : 'border-border/60 bg-background text-foreground hover:bg-muted'}"
                          >
                            {slot.slot_index}
                          </button>
                        {/each}
                      </div>
                    {/if}
                  {/each}
                </div>
              </details>
            {/if}
          </div>
        {/each}
      </div>
    </TabsContent>

    <!-- Quality & Pedagogical Preferences -->
    <TabsContent value="preferences" class="m-0 divide-y divide-border/50">
      <div class="flex items-center justify-between gap-4 px-5 py-3 text-xs">
        <span class="text-foreground">{m.studio_rules_quota_unit()}</span>
        <div class="flex items-center gap-1 rounded-md border border-border/60 bg-muted/30 p-0.5">
          {#each [
            { value: "periods" as const, label: m.studio_rules_quota_periods() },
            { value: "clock_hours" as const, label: m.studio_rules_quota_clock_hours() },
          ] as opt (opt.value)}
            {@const selected = (solverPreferences.quota_unit ?? "periods") === opt.value}
            <button
              type="button"
              class="rounded-sm px-2.5 py-1 text-[11px] transition-colors cursor-pointer {selected
                ? 'bg-card font-semibold text-primary shadow-2xs'
                : 'text-muted-foreground hover:text-foreground'}"
              onclick={() => {
                solverPreferences = {
                  ...solverPreferences,
                  quota_unit: opt.value,
                };
              }}
            >
              {opt.label}
            </button>
          {/each}
        </div>
      </div>

      <label class="flex items-center justify-between gap-4 px-5 py-3 cursor-pointer text-xs">
        <span class="text-foreground">{m.studio_rules_min_teacher_gaps()}</span>
        <Switch bind:checked={solverPreferences.minimize_teacher_gaps} />
      </label>

      <label class="flex items-center justify-between gap-4 px-5 py-3 cursor-pointer text-xs">
        <span class="text-foreground">{m.studio_rules_min_section_gaps()}</span>
        <Switch bind:checked={solverPreferences.minimize_section_gaps} />
      </label>

      <label class="flex items-center justify-between gap-4 px-5 py-3 cursor-pointer text-xs">
        <span class="text-foreground">{m.studio_rules_spread_subjects()}</span>
        <Switch bind:checked={solverPreferences.spread_subject_across_days} />
      </label>

      <label class="flex items-center justify-between gap-4 px-5 py-3 cursor-pointer text-xs">
        <span class="text-foreground">{m.studio_rules_core_morning()}</span>
        <Switch bind:checked={solverPreferences.prefer_core_in_morning} />
      </label>

      <label class="flex items-center justify-between gap-4 px-5 py-3 cursor-pointer text-xs">
        <span class="text-foreground">{m.studio_rules_enforce_lab()}</span>
        <Switch bind:checked={solverPreferences.enforce_room_type_match} />
      </label>

      <label class="flex items-center justify-between gap-4 px-5 py-3 cursor-pointer text-xs">
        <span class="text-foreground">{m.studio_rules_enforce_capacity()}</span>
        <Switch bind:checked={solverPreferences.enforce_room_capacity} />
      </label>

      <div class="flex items-center justify-between gap-4 px-5 py-3">
        <Label for="max_same_subject_per_day" class="text-xs text-foreground">
          {m.studio_rules_max_same_subject()}
        </Label>
        <Input
          id="max_same_subject_per_day"
          type="number"
          min={1}
          max={6}
          bind:value={solverPreferences.max_same_subject_per_day}
          class="h-8 w-20 text-xs"
        />
      </div>

      <div class="flex items-center justify-between gap-4 px-5 py-3">
        <Label for="default_max_daily_hours" class="text-xs text-foreground">
          {m.studio_rules_default_max_daily()}
        </Label>
        <Input
          id="default_max_daily_hours"
          type="number"
          min={1}
          max={12}
          value={solverPreferences.default_max_daily_hours ?? ""}
          class="h-8 w-20 text-xs"
          oninput={(e) => {
            solverPreferences.default_max_daily_hours = parseNullableInt(
              e.currentTarget.value,
            );
          }}
        />
      </div>

      <div class="flex items-center justify-between gap-4 px-5 py-3">
        <Label for="default_max_consecutive_hours" class="text-xs text-foreground">
          {m.studio_rules_default_max_consecutive()}
        </Label>
        <Input
          id="default_max_consecutive_hours"
          type="number"
          min={1}
          max={12}
          value={solverPreferences.default_max_consecutive_hours ?? ""}
          class="h-8 w-20 text-xs"
          oninput={(e) => {
            solverPreferences.default_max_consecutive_hours = parseNullableInt(
              e.currentTarget.value,
            );
          }}
        />
      </div>
    </TabsContent>
  </Tabs>
</div>
