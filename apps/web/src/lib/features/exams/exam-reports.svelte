<script lang="ts">
import { saveReportOutput } from "#lib/shared/utils/download";
import { Download, Lock } from "@orbis/icons";
import {
  Sheet,
  SheetContent,
  SheetFooter,
  SheetHeader,
  SheetTitle,
} from "@orbis/ui/sheet";
import { untrack } from "svelte";
import { SvelteSet } from "svelte/reactivity";
import * as m from "#lib/paraglide/messages";
import { createQuery } from "@tanstack/svelte-query";
import { toast } from "@orbis/ui";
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
import { createAllEmployeesQuery } from "#lib/features/employees/queries";
import { effectiveContext } from "#lib/stores";
import {
  createPeriodsQuery,
  createRoomsQuery,
  createSectionsQuery,
} from "#lib/features/academics";
import {
  createExamCommitteesQuery,
  createExamSeatingQuery,
  createExamSessionsQuery,
  createExamSubjectsQuery,
} from "#lib/features/exams/queries";
import { createReportDefinitionsQuery } from "#lib/features/reporting/queries";
import {
  api,
  extractErrorMessage,
  type ExamSessionDto,
  type ReportDefinitionDto,
} from "#lib/api";
import { l } from "#lib/core/i18n";
import { getLocale, localizeHref } from "#lib/paraglide/runtime";
import { openPrintDialog } from "#lib/stores/print.svelte";
import type { UnifiedPrintConfig } from "#lib/shared/components/print-dialog.svelte";
import PeriodSelect from "#lib/features/academics/components/period-select.svelte";
import ExamScheduleSelect from "#lib/features/exams/components/exam-schedule-select.svelte";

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
      report.category.toLowerCase() === selectedCategory.toLowerCase() ||
      (selectedCategory === "control" &&
        report.code === "rep.academic.teacher-manual-grade-sheet");

    return matchesSearch && matchesCat;
  });
});

const effectiveCode = $derived(
  selectedCode && filteredReports.some((r) => r.code === selectedCode)
    ? selectedCode
    : (filteredReports[0]?.code ?? ""),
);

const selectedReport = $derived<ReportDefinitionDto | null>(
  filteredReports.find((r) => r.code === effectiveCode) ?? null,
);
const selectedParameters = $derived(selectedReport?.parameters ?? []);
const scheduleReport = $derived(
  selectedReport?.code === "rep.exam.schedule-sheet",
);
let scheduleView = $state("shared");
const scheduleViews = [
  {
    id: "shared",
    title: m.exam_reports_shared_view,
    description: m.exam_reports_shared_hint,
  },
  {
    id: "subject",
    title: m.exam_reports_subject_view,
    description: m.exam_reports_subject_hint,
  },
  {
    id: "detailed",
    title: m.exam_reports_detailed_view,
    description: m.exam_reports_detailed_hint,
  },
];

const manualTeacherSheet = $derived(
  selectedReport?.code === "rep.academic.teacher-manual-grade-sheet",
);

async function loadOfferingLabels(periodId: string) {
  const [direct, subjects] = await Promise.all([
    api.listSectionSubjects(undefined, periodId || undefined),
    api.listSubjects(),
  ]);
  return { offerings: direct, subjects };
}

const offeringLabelsQuery = createQuery(() => ({
  queryKey: ["exam-report-offering-labels", orgId, activePeriodId],
  queryFn: () => loadOfferingLabels(activePeriodId),
  enabled: Boolean(
    orgId && activePeriodId && (selectedSessionId || manualTeacherSheet),
  ),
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

const accepts = (key: string) => selectedParameters.some((p) => p.key === key);
const scheduleRequired = $derived(
  selectedParameters.some((p) => p.key === "exam_schedule_id" && p.required),
);
// Rooms & Sections Queries
const roomsQuery = createRoomsQuery(() => (accepts("room_id") ? orgId : ""));
const rooms = $derived(roomsQuery.data ?? []);

const sectionsQuery = createSectionsQuery(() =>
  accepts("section_id") || accepts("class_id") || accepts("exam_schedule_id")
    ? orgId
    : "",
);
const sections = $derived(sectionsQuery.data ?? []);

const committeesQuery = createExamCommitteesQuery(() =>
  accepts("committee_id") ? selectedSessionId : "",
);
const teachersQuery = createAllEmployeesQuery(
  () => orgId,
  undefined,
  () =>
    Boolean((selectedSessionId || manualTeacherSheet) && accepts("teacher_id")),
);

const choices = $derived.by(() => {
  const subjectIds = new SvelteSet<string>();
  const teacherIds = new SvelteSet<string>();
  if (manualTeacherSheet) {
    for (const offering of offeringById.values()) {
      if (selectedSectionId && offering.section_id !== selectedSectionId)
        continue;
      subjectIds.add(offering.subject_id);
      if (
        offering.instructor_id &&
        (!extraParameterValues.subject_id ||
          extraParameterValues.subject_id === offering.subject_id)
      ) {
        teacherIds.add(offering.instructor_id);
      }
    }
  }
  for (const schedule of manualTeacherSheet ? [] : schedules) {
    const offering = offeringById.get(schedule.section_subject_id ?? "");
    if (selectedScheduleId && selectedScheduleId !== schedule.id) continue;
    if (
      selectedSectionId &&
      selectedSectionId !== (schedule.section_id ?? offering?.section_id)
    )
      continue;
    if (selectedDate && selectedDate !== schedule.exam_date) continue;
    const subjectId = schedule.subject_id ?? offering?.subject_id;
    if (subjectId) subjectIds.add(subjectId);
    if (
      offering?.instructor_id &&
      (!extraParameterValues.subject_id ||
        extraParameterValues.subject_id === subjectId)
    ) {
      teacherIds.add(offering.instructor_id);
    }
  }
  return new Map([
    [
      "subject_id",
      [...subjectById.values()]
        .filter((subject) => subjectIds.has(subject.id))
        .map((subject) => ({
          id: subject.id,
          label: l(subject.name_ar, subject.name) || subject.name,
        })),
    ],
    [
      "teacher_id",
      (teachersQuery.data?.items ?? [])
        .filter(
          (teacher) =>
            selectedReport?.code === "rep.exam.proctor-roster" ||
            teacherIds.has(teacher.id),
        )
        .map((teacher) => ({
          id: teacher.id,
          label:
            l(teacher.full_name_ar, teacher.full_name) ||
            teacher.employee_number ||
            "",
        })),
    ],
    [
      "committee_id",
      (committeesQuery.data ?? [])
        .filter((committee) => committee.exam_session_id === selectedSessionId)
        .map((committee) => ({
          id: committee.id,
          label: [committee.code, l(committee.name_ar, committee.name)].join(
            " — ",
          ),
        })),
    ],
  ]);
});

function resetFilters() {
  selectedScheduleId = "";
  selectedSectionId = "";
  selectedRoomId = "";
  selectedDate = "";
  extraParameterValues = {};
}

function handleSelectReport(code: string) {
  selectedCode = code;
  resetFilters();
}

const parameterValues = $derived<Record<string, string>>({
  ...extraParameterValues,
  schedule_view: scheduleView,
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
  return Object.fromEntries(
    selectedParameters
      .map(
        (parameter) => [parameter.key, parameterValues[parameter.key]] as const,
      )
      .filter((entry): entry is readonly [string, string] => Boolean(entry[1])),
  );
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

function handlePrintTemplate() {
  if (!selectedReport || missingParameters.length) return;
  const defaultTemplateCode = selectedReport.default_template_code;
  const rawParams = buildParameters();
  if (scheduleReport) rawParams.schedule_view = scheduleView;
  const baseScope =
    rawParams.section_id && manualTeacherSheet
      ? ({ kind: "section", section_id: rawParams.section_id } as const)
      : ({ kind: "organization" } as const);

  openPrintDialog("exam", [], [selectedReport.name_ar || selectedReport.name], {
    defaultTemplateCode: defaultTemplateCode ?? undefined,
    reportCode: selectedReport.code,
    parameters: rawParams,
    unifiedReport: {
      reportCode: selectedReport.code,
      scope: baseScope,
      parameters: toUnifiedParameters(rawParams),
      filenameBase: selectedReport.code,
      preferBatchPrint:
        manualTeacherSheet ||
        selectedReport.code === "rep.exam.student-exam-card" ||
        selectedReport.code === "rep.exam.committee-door-sign",
      extraActions: [
        {
          id: "xlsx",
          label: m.academics_teacher_sheet_export_xlsx(),
          format: "xlsx",
          bundle: manualTeacherSheet && !rawParams.section_id ? "zip" : "auto",
        },
        ...(manualTeacherSheet
          ? ([
              {
                id: "zip-teacher",
                label: m.academics_teacher_sheet_zip_by_teacher(),
                format: "pdf",
                bundle: "zip",
                parameters: { group_by: { type: "text", value: "teacher" } },
              },
              {
                id: "zip-section",
                label: m.academics_teacher_sheet_zip_by_section(),
                format: "pdf",
                bundle: "zip",
                parameters: { group_by: { type: "text", value: "section" } },
              },
            ] as const)
          : []),
      ],
    },
  });
}
let packageOpen = $state(false);
let packaging = $state(false);
let restricted = $state(false);
let packageGroup = $state("all");
const packageSession = $derived(
  examSessions.find((entry) => entry.id === selectedSessionId),
);
const packageSeating = createExamSeatingQuery(() =>
  packageOpen && packageSession?.control_policy.use_seating_numbers
    ? selectedSessionId
    : "",
);
const checkingPackage = $derived(
  schedulesQuery.isLoading ||
    (packageSession?.control_policy.use_seating_numbers &&
      packageSeating.isLoading),
);
const packageReady = $derived(
  !schedulesQuery.error &&
    schedules.length > 0 &&
    (!packageSession?.control_policy.use_seating_numbers ||
      (packageSeating.data?.length ?? 0) > 0),
);
const canExportControl = $derived(
  effectiveContext.hasPermission("exam_session:read") &&
    effectiveContext.hasPermission("exam_schedule:read") &&
    (effectiveContext.hasPermission("data:export") ||
      effectiveContext.hasPermission("template:generate_single") ||
      effectiveContext.hasPermission("finance:report")),
);
const canExportStaff = $derived(effectiveContext.hasPermission("proctor:read"));
const canIncludeRestricted = $derived(
  effectiveContext.hasPermission("grade:read") &&
    effectiveContext.hasPermission("secret_number:reveal") &&
    (!packageSession?.control_policy.use_secret_numbers ||
      effectiveContext.hasPermission("grade:write")),
);
const packageOptions = $derived([
  ...(canExportStaff
    ? [
        {
          key: "all",
          name: m.exams_package_all(),
          detail: m.exams_package_all_desc(),
        },
      ]
    : []),
  {
    key: "school",
    name: m.exams_package_school(),
    detail: m.exams_package_school_desc(),
  },
  ...(packageSession?.control_policy.use_committees
    ? [
        {
          key: "committees",
          name: m.exams_package_committees(),
          detail: m.exams_package_committees_desc(),
        },
      ]
    : []),
  ...(canExportStaff
    ? [
        {
          key: "staff",
          name: m.exams_package_staff(),
          detail: m.exams_package_staff_desc(),
        },
      ]
    : []),
  {
    key: "control",
    name: m.exams_package_control(),
    detail: m.exams_package_control_desc(),
  },
]);
const includeRestricted = $derived(
  restricted &&
    canIncludeRestricted &&
    (packageGroup === "control" || packageGroup === "all"),
);

function showControlPackage() {
  packageGroup = canExportStaff ? "all" : "school";
  restricted = false;
  packageOpen = true;
}

async function downloadControlPackage() {
  if (
    !packageSession ||
    packaging ||
    !packageReady ||
    !canExportControl ||
    !packageOptions.some((option) => option.key === packageGroup)
  )
    return;
  const id = packageSession.id;
  const sensitive = includeRestricted;
  const group = packageGroup;
  const requestedOrg = orgId;
  packaging = true;
  try {
    const bytes = await api.executeReport({
      reportCode: "rep.exam.control-package",
      scope: { kind: "organization" },
      parameters: {
        exam_session_id: { type: "id", value: id },
        package_group: { type: "text", value: group },
        include_restricted: { type: "text", value: sensitive ? "yes" : "no" },
      },
      format: "pdf",
      delivery: "sync",
      bundle: "zip",
      locale: getLocale() === "ar" ? "ar" : "en",
    });
    if (
      requestedOrg !== orgId ||
      packageSession?.id !== id ||
      !canExportControl ||
      (sensitive && !canIncludeRestricted)
    )
      return;
    // A failed proxy or transport should never be saved with a ZIP extension.
    if (
      bytes[0] !== 0x50 ||
      bytes[1] !== 0x4b ||
      bytes[2] !== 0x03 ||
      bytes[3] !== 0x04
    ) {
      throw new Error(m.exams_package_invalid());
    }
    const filename = [
      "control",
      id.slice(0, 8),
      group,
      sensitive ? "restricted" : "standard",
    ].join("-");
    if (await saveReportOutput(bytes, filename + ".zip", "zip")) {
      packageOpen = false;
      toast.success(m.exams_package_saved());
    }
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    packaging = false;
    restricted = false;
  }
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
      {#if canExportControl}
        <div class="flex shrink-0 flex-wrap items-center justify-between gap-2">
          <span class="min-w-0 truncate text-sm font-semibold">
            {packageSession?.name_ar || packageSession?.name || m.exam_reports_session_label()}
          </span>
          <Button
            variant="outline"
            size="sm"
            class="h-9 gap-2 rounded-lg px-3 text-xs font-semibold"
            onclick={showControlPackage}
            disabled={packaging}
          >
            <Download size={16} />
            {packaging ? m.exams_package_progress() : m.exams_package_title()}
          </Button>
        </div>
      {/if}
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
          {#each categoryTabs as tab (tab.id)}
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
                    resetFilters();
                  }}
                />
              </div>
              {#if scheduleReport}
                <fieldset class="space-y-2">
                  <legend class="text-xs font-medium text-foreground">{m.exam_reports_schedule_view()}</legend>
                  <div class="grid grid-cols-3 gap-1 rounded-lg bg-muted p-1">
                    {#each scheduleViews as view (view.id)}
                      <label class="flex min-h-10 cursor-pointer items-center justify-center rounded-md px-1 text-center text-xs font-medium text-muted-foreground has-[:checked]:bg-background has-[:checked]:text-foreground has-[:checked]:shadow-sm has-[:focus-visible]:ring-2 has-[:focus-visible]:ring-primary">
                        <input class="sr-only" type="radio" name="schedule-view" value={view.id} bind:group={scheduleView} />
                        {view.title()}
                      </label>
                    {/each}
                  </div>
                  <p class="text-xs leading-relaxed text-muted-foreground" aria-live="polite">
                    {scheduleViews.find((view) => view.id === scheduleView)?.description()}
                  </p>
                </fieldset>
              {/if}
              <!-- Session Selector -->
              {#if selectedParameters.some((parameter) => parameter.key === "exam_session_id" || parameter.key === "exam_schedule_id")}
                <div class="space-y-1">
                  <Label class="text-xs font-medium text-muted-foreground">{m.exam_reports_session_label()} *</Label>
                  <Select type="single" value={selectedSessionId} onValueChange={(v) => { selectedSessionId = v ?? ""; resetFilters(); }}>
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
                  <Label class="text-xs font-medium text-muted-foreground">{m.common_exams_detail_schedule()}{scheduleRequired ? " *" : ""}</Label>
                  <ExamScheduleSelect
                    {schedules}
                    includeAllOption={!scheduleRequired}
                    sectionSubjects={offeringLabelsQuery.data?.offerings ?? []}
                    subjects={offeringLabelsQuery.data?.subjects ?? []}
                    {sections}
                    bind:value={selectedScheduleId}
                    onchange={() => {
                      extraParameterValues = {};
                      selectedSectionId = "";
                      selectedDate = "";
                    }}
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
                  <Select type="single" value={selectedSectionId} onValueChange={(v) => { selectedSectionId = v ?? ""; extraParameterValues = {}; }}>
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
                  oninput={() => { extraParameterValues = {}; selectedScheduleId = ""; }}
                  class="h-8 text-xs bg-background/50 font-mono"
                />
              </div>
              {/if}
              {#each selectedParameters.filter((parameter) => !["schedule_view", "exam_session_id", "exam_schedule_id", "period_id", "class_id", "section_id", "room_id", "date"].includes(parameter.key)) as parameter (parameter.key)}
                {@const options = choices.get(parameter.key)}
                <label class="space-y-1 text-xs">
                  <span class="block font-medium text-muted-foreground">{getLocale() === "ar" ? parameter.label_ar || parameter.label : parameter.label}{parameter.required ? " *" : ""}</span>
                  {#if options}
                    <Select type="single" value={extraParameterValues[parameter.key] ?? ""}
                      onValueChange={(value) => {
                        if (parameter.key === "subject_id" && selectedReport?.code !== "rep.exam.proctor-roster") extraParameterValues.teacher_id = "";
                        extraParameterValues[parameter.key] = value ?? "";
                      }}>
                      <SelectTrigger class="h-8 w-full text-xs">
                        <span class="truncate">{options.find((entry) => entry.id === extraParameterValues[parameter.key])?.label || m.common_filter_all()}</span>
                      </SelectTrigger>
                      <SelectContent>
                        <SelectItem value="">{m.common_filter_all()}</SelectItem>
                        {#each options as option (option.id)}
                          <SelectItem value={option.id}>{option.label}</SelectItem>
                        {/each}
                      </SelectContent>
                    </Select>
                  {:else}
                  <input
                    type={parameter.param_type === "date" ? "date" : "text"}
                    value={extraParameterValues[parameter.key] ?? ""}
                    oninput={(event) => (extraParameterValues = { ...extraParameterValues, [parameter.key]: event.currentTarget.value })}
                    class="h-8 w-full rounded-md border bg-background px-2 text-xs"
                  />
                  {/if}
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

    {#if canExportControl}
      <Sheet bind:open={packageOpen}>
        <SheetContent
          contentClass="data-[side=end]:sm:!max-w-lg"
          class="flex h-full flex-col gap-0 overflow-hidden p-0 text-start"
        >
          <SheetHeader class="shrink-0 border-b border-border px-5 py-4">
            <SheetTitle class="text-base font-semibold">{m.exams_package_title()}</SheetTitle>

          </SheetHeader>
          <div class="min-h-0 flex-1 space-y-5 overflow-y-auto p-5">
            <p class="text-sm leading-6 text-muted-foreground">{m.exams_package_hint()}</p>
            <div class="space-y-1.5">
              <Label class="text-xs font-medium">{m.exam_reports_session_label()}</Label>
              <Select type="single" value={selectedSessionId} disabled={packaging}
                onValueChange={(value) => {
                  selectedSessionId = value ?? "";
                  resetFilters();
                  restricted = false;
                  packageGroup = canExportStaff ? "all" : "school";
                }}>
                <SelectTrigger class="h-10 w-full text-sm">
                  <span class="truncate">{packageSession?.name_ar || packageSession?.name || m.exam_reports_session_label()}</span>
                </SelectTrigger>
                <SelectContent>
                  {#each examSessions as exam (exam.id)}
                    <SelectItem value={exam.id}>{exam.name_ar || exam.name}</SelectItem>
                  {/each}
                </SelectContent>
              </Select>
            </div>
            {#if checkingPackage}
              <p role="status" class="text-xs text-muted-foreground">{m.common_loading()}</p>
            {:else if packageSession && !packageReady}
              <p role="status" class="rounded-lg bg-muted px-3 py-2 text-sm">
                {schedules.length ? m.exams_package_need_seats() : m.exams_package_need_schedule()}
              </p>
            {/if}
            <fieldset disabled={packaging} class="space-y-2">
              <legend class="sr-only">{m.exams_package_title()}</legend>
              {#each packageOptions as group (group.key)}
                <label class="flex cursor-pointer items-start gap-3 rounded-xl border border-border p-3 transition-colors hover:bg-muted/50 has-[:checked]:border-primary has-[:checked]:bg-primary/5">
                  <input type="radio" name="control-package" value={group.key} bind:group={packageGroup} onchange={() => (restricted = false)} class="mt-1 size-4 shrink-0 accent-primary" />
                  <span class="min-w-0">
                    <span class="block text-sm font-semibold">{group.name}</span>
                    <span class="mt-1 block text-xs leading-5 text-muted-foreground">{group.detail}</span>
                  </span>
                </label>
              {/each}
            </fieldset>
            {#if packageGroup === "all" || packageGroup === "control"}
              <label class="flex items-start gap-3 border-t border-border pt-4 text-sm">
                <input type="checkbox" bind:checked={restricted} disabled={packaging || !canIncludeRestricted} class="mt-1 size-4 shrink-0 accent-primary" />
                <span>
                  <span class="flex items-center gap-1 font-semibold"><Lock size={14} />{m.exams_package_sensitive()}</span>
                  <span class="mt-1 block text-xs leading-5 text-muted-foreground">
                    {canIncludeRestricted ? m.exams_package_sensitive_hint() : m.exams_package_restricted_access()}
                  </span>
                </span>
              </label>
            {/if}
          </div>
          <SheetFooter class="shrink-0 border-t border-border p-4">
            <Button class="h-11 w-full gap-2" onclick={downloadControlPackage} disabled={packaging || !packageSession || !packageReady || checkingPackage}>
              <Download size={16} />
              {packaging ? m.exams_package_progress() : m.exams_package_download()}
            </Button>
          </SheetFooter>
        </SheetContent>
      </Sheet>
    {/if}
