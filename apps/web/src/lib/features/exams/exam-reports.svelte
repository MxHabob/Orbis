<script lang="ts">
import { untrack } from "svelte";
import * as m from "$lib/paraglide/messages";
import { createQuery, useQueryClient } from "@tanstack/svelte-query";
import { Button } from "@orbis/ui/button";
import { Skeleton } from "@orbis/ui/skeleton";
import { Card } from "@orbis/ui/card";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectItem,
} from "@orbis/ui/select";
import { toast } from "@orbis/ui";
import { effectiveContext } from "$lib/stores";
import {
  createPeriodsQuery,
  createRoomsQuery,
  createSectionsQuery,
} from "$lib/features/academics";
import {
  createExamSessionsQuery,
  createExamSubjectsQuery,
} from "$lib/features/exams/queries";
import { createReportDefinitionsQuery } from "$lib/features/reporting/queries";
import {
  api,
  extractErrorMessage,
  queryKeys,
  type ExamSessionDto,
  type ReportDefinitionDto,
} from "$lib/api";
import { l } from "$lib/core/i18n";
import { getLocale, localizeHref } from "$lib/paraglide/runtime";
import { openPrintDialog } from "$lib/stores/print.svelte";
import type {
  PrintScopeOption,
  UnifiedPrintConfig,
} from "$lib/shared/components/print-dialog.svelte";
import PeriodSelect from "$lib/features/academics/components/period-select.svelte";
import ExamScheduleSelect, {
  formatExamScheduleLabel,
} from "$lib/features/exams/components/exam-schedule-select.svelte";

let {
  orgId,
  initialSessionId = "",
  initialPeriodId = "",
}: {
  orgId: string;
  initialSessionId?: string;
  initialPeriodId?: string;
} = $props();

// ── Search & Filter State ─────────────────────────────────────────────
let searchQuery = $state("");
let selectedCategory = $state<string>("all");
let selectedCode = $state<string>("");

// ── Parameters State ──────────────────────────────────────────────────
let selectedSessionId = $state<string>(untrack(() => initialSessionId));
let selectedPeriodId = $state<string>(untrack(() => initialPeriodId));
let selectedScheduleId = $state<string>("");
let selectedRoomId = $state<string>("");
let selectedSectionId = $state<string>("");
let selectedDate = $state<string>("");
let extraParameterValues = $state<Record<string, string>>({});

// ── Queries ───────────────────────────────────────────────────────────
const queryClient = useQueryClient();
const periodsQuery = createPeriodsQuery(() => orgId);
const periods = $derived(periodsQuery.data ?? []);

// Active academic year & period
const activePeriod = $derived(
  periods.find(
    (p) =>
      p.status === "active" ||
      p.status === "active_teaching" ||
      p.status === "grade_submission",
  ) || periods[0],
);
const activePeriodId = $derived(
  selectedPeriodId || (activePeriod ? String(activePeriod.id) : ""),
);

// Grade Entry Lock Status
// Dynamic Real Exam Reports from Catalog / Database
const examReportsQuery = createReportDefinitionsQuery(
  () => orgId,
  () => ({ domain: "exam" }),
);
const academicGradeReportsQuery = createReportDefinitionsQuery(
  () => orgId,
  () => ({ domain: "academic" }),
);
const allExamReports = $derived<ReportDefinitionDto[]>(
  [
    ...(examReportsQuery.data ?? []),
    ...(academicGradeReportsQuery.data ?? []).filter(
      (r) => r.code === "rep.academic.teacher-manual-grade-sheet",
    ),
  ].filter(
    (report) =>
      report.is_active &&
      (report.required_permissions ?? []).every((permission) =>
        effectiveContext.hasPermission(
          permission === "exam:read" ? "exam_session:read" : permission,
        ),
      ),
  ),
);

// Exam Sessions Query
const examSessionsQuery = createExamSessionsQuery(() => activePeriodId);
const examSessions = $derived<ExamSessionDto[]>(examSessionsQuery.data ?? []);
const schedulesQuery = createExamSubjectsQuery(() => selectedSessionId);
const schedules = $derived(schedulesQuery.data ?? []);
const offeringLabelsQuery = createQuery(() => ({
  queryKey: ["exam-report-offering-labels", orgId, activePeriodId],
  queryFn: async () => {
    const [offerings, subjects] = await Promise.all([
      api.listSectionSubjects(undefined, activePeriodId),
      api.listSubjects(),
    ]);
    return { offerings, subjects };
  },
  enabled: Boolean(orgId && activePeriodId && selectedSessionId),
  staleTime: 5 * 60 * 1000,
}));
const offeringById = $derived(
  new Map(
    (offeringLabelsQuery.data?.offerings ?? []).map((offering) => [
      offering.id,
      offering,
    ]),
  ),
);
const subjectById = $derived(
  new Map(
    (offeringLabelsQuery.data?.subjects ?? []).map((subject) => [
      subject.id,
      subject,
    ]),
  ),
);

// Rooms & Sections Queries
const roomsQuery = createRoomsQuery(() => orgId);
const rooms = $derived(roomsQuery.data ?? []);

const sectionsQuery = createSectionsQuery(() => orgId);
const sections = $derived(sectionsQuery.data ?? []);

const sectionMap = $derived(new Map(sections.map((item) => [item.id, item])));
const isArabic = $derived(getLocale() === "ar");

function scheduleLabel(
  schedule: (typeof schedules)[number],
  maps = {
    ssMap: offeringById,
    subjectMap: subjectById,
    sectionMap,
    isAr: isArabic,
  },
): string {
  return formatExamScheduleLabel(schedule, maps);
}

const isLoading = $derived(
  periodsQuery.isLoading ||
    examReportsQuery.isLoading ||
    examSessionsQuery.isLoading,
);

const error = $derived(
  periodsQuery.error || examReportsQuery.error || examSessionsQuery.error,
);

// Categories
const categoryTabs = [
  { id: "all", label: () => m.exam_reports_category_all() },
  { id: "seating", label: () => m.exam_reports_category_seating() },
  { id: "halls", label: () => m.exam_reports_category_halls() },
  { id: "proctors", label: () => m.exam_reports_category_proctors() },
  { id: "control", label: () => m.exam_reports_category_control() },
];

// Filtered Reports
const filteredReports = $derived.by(() => {
  return allExamReports.filter((report) => {
    const q = searchQuery.toLowerCase().trim();
    const matchesSearch =
      !q ||
      report.name.toLowerCase().includes(q) ||
      (report.name_ar && report.name_ar.toLowerCase().includes(q)) ||
      (report.description && report.description.toLowerCase().includes(q)) ||
      (report.description_ar &&
        report.description_ar.toLowerCase().includes(q)) ||
      report.code.toLowerCase().includes(q);

    const matchesCat =
      selectedCategory === "all" ||
      report.category.toLowerCase() === selectedCategory.toLowerCase();

    return matchesSearch && matchesCat;
  });
});

const effectiveCode = $derived(
  selectedCode && filteredReports.some((r) => r.code === selectedCode)
    ? selectedCode
    : (filteredReports[0]?.code ?? ""),
);

const selectedReport = $derived<ReportDefinitionDto | null>(
  allExamReports.find((r) => r.code === effectiveCode) ??
    (filteredReports[0] || null),
);
const selectedParameters = $derived(selectedReport?.parameters ?? []);

function handleSelectReport(code: string) {
  selectedCode = code;
  extraParameterValues = {};
}

const parameterValues = $derived<Record<string, string>>({
  ...extraParameterValues,
  exam_session_id: selectedSessionId,
  exam_schedule_id: selectedScheduleId,
  period_id: activePeriodId,
  class_id: selectedSectionId,
  section_id: selectedSectionId,
  room_id: selectedRoomId,
  date: selectedDate,
});
const missingParameters = $derived(
  selectedParameters.filter(
    (parameter) => parameter.required && !parameterValues[parameter.key],
  ),
);

function buildParameters(): Record<string, string> {
  const base = Object.fromEntries(
    selectedParameters
      .map(
        (parameter) => [parameter.key, parameterValues[parameter.key]] as const,
      )
      .filter((entry): entry is readonly [string, string] => Boolean(entry[1])),
  );
  if (selectedSessionId && !base.exam_session_id) {
    base.exam_session_id = selectedSessionId;
  }
  if (selectedScheduleId && !base.exam_schedule_id) {
    base.exam_schedule_id = selectedScheduleId;
  }
  if (activePeriodId && !base.period_id) {
    base.period_id = activePeriodId;
  }
  return base;
}

function toUnifiedParameters(
  params: Record<string, string>,
): NonNullable<UnifiedPrintConfig["parameters"]> {
  const out: NonNullable<UnifiedPrintConfig["parameters"]> = {};
  for (const [key, value] of Object.entries(params)) {
    if (!value) continue;
    const paramDef = selectedParameters.find((p) => p.key === key);
    const isId = key.endsWith("_id") || paramDef?.param_type === "uuid";
    const isDate = key === "date" || paramDef?.param_type === "date";
    out[key] = {
      type: isId ? "id" : isDate ? "date" : "text",
      value,
    };
  }
  return out;
}

async function handlePrintTemplate() {
  if (!selectedReport || missingParameters.length) return;
  const defaultTemplateCode = (
    selectedReport as ReportDefinitionDto & {
      default_template_code?: string | null;
    }
  ).default_template_code;
  const rawParams = buildParameters();
  const baseScope = selectedSectionId
    ? ({ kind: "section", section_id: selectedSectionId } as const)
    : ({ kind: "organization" } as const);

  const labelsData =
    offeringLabelsQuery.data ??
    (activePeriodId
      ? await queryClient.ensureQueryData({
          queryKey: ["exam-report-offering-labels", orgId, activePeriodId],
          queryFn: async () => {
            const [offerings, subjects] = await Promise.all([
              api.listSectionSubjects(undefined, activePeriodId),
              api.listSubjects(),
            ]);
            return { offerings, subjects };
          },
          staleTime: 5 * 60 * 1000,
        })
      : undefined) ?? { offerings: [], subjects: [] };
  const localSsMap = new Map(labelsData.offerings.map((o) => [o.id, o]));
  const localSubjectMap = new Map(labelsData.subjects.map((s) => [s.id, s]));
  const localMaps = {
    ssMap: localSsMap,
    subjectMap: localSubjectMap,
    sectionMap,
    isAr: isArabic,
  };

  const scopes: PrintScopeOption[] = schedules.map((schedule) => ({
    id: `schedule:${schedule.id}`,
    category: "subject",
    label: scheduleLabel(schedule, localMaps),
    scope: baseScope,
    parameters: { ...rawParams, exam_schedule_id: schedule.id },
    unifiedParameters: {
      exam_schedule_id: { type: "id", value: schedule.id },
    },
    xlsxBundle: "auto",
  }));

  if (scopes.length === 0) {
    const seenSubjects = new Set<string>();
    for (const offering of labelsData.offerings) {
      if (seenSubjects.has(offering.subject_id)) continue;
      seenSubjects.add(offering.subject_id);
      const subject = localSubjectMap.get(offering.subject_id);
      if (!subject) continue;
      scopes.push({
        id: `subject:${subject.id}`,
        category: "subject",
        label: l(subject.name_ar, subject.name) || subject.name,
        scope: baseScope,
        parameters: { ...rawParams, subject_id: subject.id },
        unifiedParameters: { subject_id: { type: "id", value: subject.id } },
        xlsxBundle: "zip",
      });
    }
  }

  const offeringsByTeacher = new Map<
    string,
    typeof labelsData.offerings
  >();
  for (const offering of labelsData.offerings) {
    if (!offering.instructor_id) continue;
    const list = offeringsByTeacher.get(offering.instructor_id) ?? [];
    list.push(offering);
    offeringsByTeacher.set(offering.instructor_id, list);
  }

  if (offeringsByTeacher.size > 0) {
    const teacherResults = await Promise.allSettled(
      [...offeringsByTeacher.keys()].map((id) =>
        queryClient.ensureQueryData({
          queryKey: queryKeys.employee.detail(id),
          queryFn: () => api.getEmployee(id),
          staleTime: 60_000,
        }),
      ),
    );
    [...offeringsByTeacher].forEach(([teacherId, assignments], index) => {
      const result = teacherResults[index];
      const teacher = result?.status === "fulfilled" ? result.value : undefined;
      const name =
        l(teacher?.full_name_ar, teacher?.full_name) ||
        assignments
          .map((assignment) => {
            const sub = localSubjectMap.get(assignment.subject_id);
            return l(sub?.name_ar, sub?.name) || sub?.name || "";
          })
          .filter(Boolean)
          .join(" / ");
      if (!name) return;
      scopes.push({
        id: `teacher:${teacherId}`,
        category: "teacher",
        label: m.academics_teacher_sheet_teacher_in_section({ name }),
        scope: baseScope,
        parameters: { ...rawParams, teacher_id: teacherId },
        unifiedParameters: { teacher_id: { type: "id", value: teacherId } },
        xlsxBundle: assignments.length > 1 ? "zip" : "auto",
      });
    });
  }

  openPrintDialog("exam", [], [selectedReport.name_ar || selectedReport.name], {
    defaultTemplateCode: defaultTemplateCode ?? undefined,
    reportCode: selectedReport.code,
    parameters: rawParams,
    scopes: scopes.length > 0 ? scopes : undefined,
    sectionSelection: {
      initialSectionId: selectedSectionId || undefined,
      xlsxBundle: "zip",
      options: sections
        .filter((section) => section.is_active !== false)
        .map((section) => ({
          id: String(section.id),
          label: l(section.name_ar, section.name) || section.name,
          xlsxBundle: "zip",
        })),
    },
    unifiedReport: {
      reportCode: selectedReport.code,
      scope: baseScope,
      parameters: toUnifiedParameters(rawParams),
      filenameBase: selectedReport.code,
      preferBatchPrint: true,
    },
  });
}
</script>

<div class="flex h-full min-h-0 w-full flex-col overflow-hidden bg-background p-3 font-sans text-start select-none sm:p-4 lg:p-6">
  {#if isLoading}
    <div class="grid min-h-0 flex-1 grid-cols-1 gap-3 lg:grid-cols-2">
      <Skeleton class="h-full min-h-36 w-full rounded-xl" />
      <Skeleton class="h-full min-h-36 w-full rounded-xl" />
    </div>
  {:else if error}
    <div class="flex min-h-0 flex-1 flex-col items-center justify-center gap-3 rounded-xl border border-border/60 bg-card p-8 text-center">
      <p class="text-sm text-destructive">{extractErrorMessage(error)}</p>
      <Button variant="outline" class="h-9 px-4 text-xs" onclick={() => examReportsQuery.refetch()}>
        {m.common_retry()}
      </Button>
    </div>
  {:else}
    <div class="grid min-h-0 flex-1 w-full grid-cols-1 grid-rows-[minmax(0,0.8fr)_minmax(0,1.2fr)] items-stretch gap-3 overflow-hidden lg:grid-cols-[minmax(0,1.15fr)_minmax(18rem,0.85fr)] lg:grid-rows-1 lg:gap-4">
      
      <Card class="flex min-h-0 flex-col gap-3 overflow-hidden p-3 shadow-xs sm:p-4">
        
        <div class="shrink-0">
          <Input
            type="text"
            bind:value={searchQuery}
            placeholder={m.exam_reports_search_placeholder()}
            class="h-9 border-border/60 bg-background text-xs"
          />
        </div>

        <!-- Category filter pills -->
        <div class="flex shrink-0 items-center gap-1.5 overflow-x-auto pb-1 scrollbar-hide">
          {#each categoryTabs as tab}
            <button
              type="button"
              onclick={() => (selectedCategory = tab.id)}
              class="px-2.5 py-1 rounded-md text-[10px] font-semibold transition-colors duration-150 whitespace-nowrap cursor-pointer border {selectedCategory === tab.id ? 'bg-primary text-primary-foreground border-primary' : 'bg-muted/40 text-muted-foreground border-border/40 hover:bg-muted/70 hover:text-foreground'}"
            >
              {tab.label()}
            </button>
          {/each}
        </div>

        <!-- Reports list -->
        <div class="flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto pe-1 scrollbar-hide">
          {#if filteredReports.length === 0}
            <div class="rounded-lg border border-dashed border-border/60 px-4 py-10 text-center text-sm text-muted-foreground">
              {m.exam_reports_no_matches()}
            </div>
          {:else}
            {#each filteredReports as report (report.code)}
              <button
                type="button"
                onclick={() => handleSelectReport(report.code)}
                class="w-full min-w-0 rounded-lg border px-3 py-3 text-start transition-colors
                  {effectiveCode === report.code ? 'border-primary/40 bg-primary/5' : 'border-transparent hover:border-border/60 hover:bg-muted/40'}"
              >
                <span class="block truncate text-sm font-medium text-foreground">
                  {report.name_ar || report.name}
                </span>
              </button>
            {/each}
          {/if}
        </div>
      </Card>

      <Card class="flex min-h-0 flex-col gap-4 overflow-y-auto p-4 scrollbar-hide shadow-xs sm:p-5">
        
        {#if selectedReport}
          <div class="flex flex-col gap-4">
            <span class="text-sm font-semibold text-foreground">{selectedReport.name_ar || selectedReport.name}</span>

            <div class="flex flex-col gap-3">
              <div class="space-y-1">
                <Label class="text-xs font-medium text-muted-foreground">{m.common_metrics_period()}</Label>
                <PeriodSelect
                  value={activePeriodId || null}
                  {orgId}
                  onchange={(periodId) => {
                    selectedPeriodId = periodId || "";
                    selectedSessionId = "";
                    selectedScheduleId = "";
                  }}
                />
              </div>
              <!-- Session Selector -->
              {#if selectedParameters.some((parameter) => parameter.key === "exam_session_id" || parameter.key === "exam_schedule_id")}
                <div class="space-y-1">
                  <Label class="text-xs font-medium text-muted-foreground">{m.exam_reports_session_label()} *</Label>
                  <Select type="single" value={selectedSessionId} onValueChange={(v) => { selectedSessionId = v ?? ""; selectedScheduleId = ""; }}>
                    <SelectTrigger class="h-8 text-xs bg-background/50">
                      <span>{examSessions.find((s) => String(s.id) === selectedSessionId)?.name_ar || examSessions.find((s) => String(s.id) === selectedSessionId)?.name || m.exam_reports_all_sessions()}</span>
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="" class="text-xs">{m.exam_reports_all_sessions()}</SelectItem>
                      {#each examSessions as sess (sess.id)}
                        <SelectItem value={String(sess.id)} class="text-xs">{sess.name_ar || sess.name}</SelectItem>
                      {/each}
                    </SelectContent>
                  </Select>
                </div>
              {/if}

              {#if selectedParameters.some((parameter) => parameter.key === "exam_schedule_id")}
                <div class="space-y-1">
                  <Label class="text-xs font-medium text-muted-foreground">{m.common_exams_detail_schedule()} *</Label>
                  <ExamScheduleSelect
                    {schedules}
                    sectionSubjects={offeringLabelsQuery.data?.offerings ?? []}
                    subjects={offeringLabelsQuery.data?.subjects ?? []}
                    {sections}
                    bind:value={selectedScheduleId}
                    placeholder={m.common_exams_detail_schedule()}
                    class="h-8 w-full bg-background/50 text-xs"
                  />
                  {#if schedulesQuery.isLoading}<p class="text-xs text-muted-foreground">{m.common_loading()}</p>{/if}
                </div>
              {/if}

              <!-- Room / Hall Selector -->
              {#if rooms.length > 0 && selectedParameters.some((parameter) => parameter.key === "room_id")}
                <div class="space-y-1">
                  <Label class="text-xs font-medium text-muted-foreground">{m.exam_reports_room_committee()}</Label>
                  <Select type="single" value={selectedRoomId} onValueChange={(v) => (selectedRoomId = v ?? "")}>
                    <SelectTrigger class="h-8 text-xs bg-background/50">
                      <span>{rooms.find((r) => String(r.id) === selectedRoomId)?.name_ar || rooms.find((r) => String(r.id) === selectedRoomId)?.name || m.exam_reports_all_rooms_committees()}</span>
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="" class="text-xs">{m.exam_reports_all_rooms_committees()}</SelectItem>
                      {#each rooms as rm (rm.id)}
                        <SelectItem value={String(rm.id)} class="text-xs">{rm.name_ar || rm.name}</SelectItem>
                      {/each}
                    </SelectContent>
                  </Select>
                </div>
              {/if}

              <!-- Section / Class Selector -->
              {#if sections.length > 0 && selectedParameters.some((parameter) => parameter.key === "class_id" || parameter.key === "section_id")}
                <div class="space-y-1">
                  <Label class="text-xs font-medium text-muted-foreground">{m.exam_reports_class_section()}</Label>
                  <Select type="single" value={selectedSectionId} onValueChange={(v) => (selectedSectionId = v ?? "")}>
                    <SelectTrigger class="h-8 text-xs bg-background/50">
                      <span>{sections.find((s) => String(s.id) === selectedSectionId)?.name_ar || sections.find((s) => String(s.id) === selectedSectionId)?.name || m.exam_reports_all_classes_sections()}</span>
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="" class="text-xs">{m.exam_reports_all_classes_sections()}</SelectItem>
                      {#each sections as sec (sec.id)}
                        <SelectItem value={String(sec.id)} class="text-xs">{sec.name_ar || sec.name}</SelectItem>
                      {/each}
                    </SelectContent>
                  </Select>
                </div>
              {/if}

              <!-- Date Filter -->
              {#if selectedParameters.some((parameter) => parameter.key === "date")}
              <div class="space-y-1">
                <Label class="text-xs font-medium text-muted-foreground">{m.exam_reports_session_date()}</Label>
                <Input
                  type="date"
                  bind:value={selectedDate}
                  class="h-8 text-xs bg-background/50 font-mono"
                />
              </div>
              {/if}
              {#each selectedParameters.filter((parameter) => !["exam_session_id", "exam_schedule_id", "period_id", "class_id", "section_id", "room_id", "date"].includes(parameter.key)) as parameter (parameter.key)}
                <label class="space-y-1 text-xs">
                  <span class="block font-medium text-muted-foreground">{getLocale() === "ar" ? parameter.label_ar || parameter.label : parameter.label}{parameter.required ? " *" : ""}</span>
                  <input
                    type={parameter.param_type === "date" ? "date" : "text"}
                    value={extraParameterValues[parameter.key] ?? ""}
                    oninput={(event) => (extraParameterValues = { ...extraParameterValues, [parameter.key]: event.currentTarget.value })}
                    class="h-8 w-full rounded-md border bg-background px-2 text-xs"
                  />
                </label>
              {/each}
            </div>

            {#if missingParameters.length}
              <p class="text-xs text-muted-foreground">{missingParameters.map((parameter) => getLocale() === "ar" ? parameter.label_ar || parameter.label : parameter.label).join("، ")}</p>
            {/if}

            <!-- Action Buttons -->
            <div class="pt-3 border-t border-border/40 flex flex-col gap-2">
              <Button
                variant="lime"
                size="sm"
                class="h-9 w-full justify-center text-xs font-semibold"
                onclick={handlePrintTemplate}
                disabled={missingParameters.length > 0}
              >
                {m.shared_ui_print()}
              </Button>
            </div>
          </div>
        {/if}

      </Card>

    </div>
  {/if}
</div>
