<!--
  @component StudioSidebar
  Sidebar aligned with Orbis SidebarNav tokens, using @orbis/ui Button without hover color shifts.
-->
<script lang="ts">
import type {
  AcademicCalendarDto,
  AcademicPeriodDto,
  ClassDto,
  SubjectDto,
} from "$lib/api";
import * as m from "$lib/paraglide/messages";
import { ArrowRight, BookOpen, Calendar, Eye } from "@orbis/icons";
import { Button } from "@orbis/ui/button";
import PeriodSelect from "./period-select.svelte";

export type StudioTab = "overview" | "curriculum" | "schedule";

interface Props {
  orgId: string;
  activeTab: StudioTab;
  years: AcademicCalendarDto[];
  periodsForYear: AcademicPeriodDto[];
  effectiveYearId: string;
  effectiveActivePeriodId: string;
  classes: ClassDto[];
  subjects: SubjectDto[];
  selectedSectionId: string;
  selectedSubjectIds: string[];
  unassignedCount: number;
  hasDraftSolution: boolean;
  totalWeeklyQuota: number;
  scheduledCount: number;
  pendingLessonCount: number;
  teachersCount: number;
  onYearChange: (value: string | null | undefined) => void;
  onPeriodChange: (value: string | null | undefined) => void;
  onSelectClass: (sectionId: string) => void;
  onToggleSubject: (subjectId: string) => void;
  onBack: () => void;
}

let {
  orgId,
  activeTab = $bindable<StudioTab>("overview"),
  years,
  periodsForYear,
  effectiveYearId,
  effectiveActivePeriodId,
  classes,
  subjects,
  selectedSectionId,
  selectedSubjectIds,
  unassignedCount,
  hasDraftSolution,
  totalWeeklyQuota,
  scheduledCount,
  pendingLessonCount,
  teachersCount,
  onYearChange,
  onPeriodChange,
  onSelectClass,
  onToggleSubject,
  onBack,
}: Props = $props();
</script>

<aside class="flex h-full w-full shrink-0 flex-col overflow-y-auto scrollbar-hide select-none border-b border-border/60 bg-background @min-[52rem]/workspace:w-64 @min-[52rem]/workspace:border-e @min-[52rem]/workspace:border-b-0">
  <!-- Header matching SidebarNav -->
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
  </div>

  <!-- Navigation Groups matching SidebarNav -->
  <div class="flex flex-col gap-3 p-3 text-xs">
    <div class="flex flex-col gap-1">
      {#each [
        { id: "overview" as const, step: "١", label: m.academics_studio_overview_tab(), icon: Calendar, badge: hasDraftSolution ? m.studio_draft_badge() : null },
        { id: "curriculum" as const, step: "٢", label: m.academics_studio_quotas(), icon: BookOpen, badge: unassignedCount > 0 ? unassignedCount : null },
        { id: "schedule" as const, step: "٣", label: m.academics_studio_schedule_tab(), icon: Eye, badge: hasDraftSolution ? m.studio_draft_badge() : null },
      ] as item (item.id)}
        {@const active = activeTab === item.id}
        <Button
          type="button"
          variant="ghost"
          class="w-full justify-start gap-2 rounded-lg border px-3 py-2 text-start text-xs hover:bg-transparent {active
            ? 'border-primary/20 bg-primary/5 font-medium text-primary hover:bg-primary/5 hover:text-primary'
            : 'border-transparent text-foreground'}"
          aria-current={active ? "page" : undefined}
          onclick={() => (activeTab = item.id)}
        >
          <item.icon size={14} class="shrink-0" />
          <span class="truncate">{item.step}. {item.label}</span>
          {#if item.badge != null}
            <span class="ms-auto shrink-0 rounded-md border border-border/40 bg-muted/80 px-1.5 py-0.5 font-mono text-[10px] font-bold text-muted-foreground tabular-nums">
              {item.badge}
            </span>
          {/if}
        </Button>
      {/each}
    </div>

    <div class="mx-1 h-px bg-border/60"></div>

    <!-- Year & Period Selectors -->
    <div class="flex flex-col gap-2">
      <PeriodSelect
        {orgId}
        items={years}
        value={effectiveYearId || null}
        placeholder={m.academics_studio_manage_years()}
        size="sm"
        class="h-8 bg-card text-xs"
        onchange={onYearChange}
      />
      <PeriodSelect
        {orgId}
        items={periodsForYear}
        value={effectiveActivePeriodId || null}
        placeholder={m.academics_studio_select_period()}
        size="sm"
        class="h-8 bg-card text-xs"
        onchange={onPeriodChange}
      />
    </div>

    {#if classes.length > 0}
      <div class="mx-1 h-px bg-border/60"></div>
      <div class="flex flex-col gap-1.5">
        <span class="px-1 text-[11px] font-semibold uppercase tracking-wider text-muted-foreground rtl:tracking-normal">
          {m.academics_studio_classes()}
        </span>
        <div class="flex flex-wrap gap-1.5">
          <Button
            type="button"
            variant={selectedSectionId === "all" ? "secondary" : "outline"}
            size="xs"
            class="h-7 px-2.5 text-[11px] {selectedSectionId === 'all'
              ? 'border-primary/25 bg-primary/10 text-primary hover:bg-primary/10'
              : 'hover:bg-card'}"
            onclick={() => onSelectClass("all")}
          >
            {m.academics_studio_all_sections()}
          </Button>
          {#each classes as cls (cls.id)}
            {@const isSelected = selectedSectionId === cls.id}
            <Button
              type="button"
              variant={isSelected ? "secondary" : "outline"}
              size="xs"
              class="h-7 px-2.5 text-[11px] {isSelected
                ? 'border-primary/25 bg-primary/10 text-primary hover:bg-primary/10'
                : 'hover:bg-card'}"
              onclick={() => onSelectClass(isSelected ? "all" : cls.id)}
            >
              {cls.name_ar || cls.name || cls.code}
            </Button>
          {/each}
        </div>
      </div>
    {/if}

    {#if subjects.length > 0}
      <div class="mx-1 h-px bg-border/60"></div>
      <div class="flex flex-col gap-1.5">
        <span class="px-1 text-[11px] font-semibold uppercase tracking-wider text-muted-foreground rtl:tracking-normal">
          {m.academics_studio_subject_filter()}
        </span>
        <div class="flex flex-col gap-1">
          {#each subjects as subject (subject.id)}
            {@const active = selectedSubjectIds.length === 0 || selectedSubjectIds.includes(subject.id)}
            {@const color = subject.color || "var(--color-primary)"}
            <Button
              type="button"
              variant="ghost"
              class="h-8 w-full justify-start gap-2 rounded-lg border px-2.5 text-start text-xs hover:bg-transparent {active
                ? 'font-medium text-foreground'
                : 'border-transparent text-muted-foreground/60 hover:text-muted-foreground/60'}"
              style={active
                ? `background-color: color-mix(in oklch, ${color} 12%, transparent); border-color: color-mix(in oklch, ${color} 28%, transparent);`
                : ""}
              onclick={() => onToggleSubject(subject.id)}
            >
              <span
                class="size-2.5 shrink-0 rounded-full {active ? 'opacity-100' : 'opacity-35'}"
                style={`background-color: ${color};`}
              ></span>
              <span class="min-w-0 flex-1 truncate">{subject.name_ar || subject.name}</span>
            </Button>
          {/each}
        </div>
      </div>
    {/if}

    <div class="mx-1 h-px bg-border/60"></div>

    <!-- Compact Summary -->
    <div class="space-y-1.5 px-1 text-[11px]">
      <div class="flex items-center justify-between gap-2">
        <span class="text-muted-foreground">{m.academics_studio_weekly_hours()}</span>
        <strong class="font-mono text-foreground">{totalWeeklyQuota}</strong>
      </div>
      <div class="flex items-center justify-between gap-2">
        <span class="text-muted-foreground">{m.academics_studio_current_schedule({ count: scheduledCount })}</span>
        <strong class="font-mono text-foreground">{scheduledCount}</strong>
      </div>
      <div class="flex items-center justify-between gap-2">
        <span class="text-muted-foreground">{m.academics_studio_pending_hours()}</span>
        <strong class="font-mono text-primary">{pendingLessonCount}</strong>
      </div>
      <div class="flex items-center justify-between gap-2">
        <span class="text-muted-foreground">{m.academics_studio_teachers()}</span>
        <strong class="font-mono text-foreground">{teachersCount}</strong>
      </div>
    </div>
  </div>
</aside>
