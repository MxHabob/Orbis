<!--
  @component ResultsReview
  Flexible ERP results review and batch certificate printing for a class or selected student group
  across any period (monthly, midterm, term) or full academic year.
-->
<script lang="ts">
import { createQuery } from "@tanstack/svelte-query";
import { openPrintDialog } from "#lib/stores/print.svelte";
import * as m from "#lib/paraglide/messages";
import {
  api,
  extractErrorMessage,
  queryKeys,
  type StudentAnnualReportCard,
  type StudentTermReportCard,
} from "#lib/api";

type StudentPeriodReportCard = Awaited<
  ReturnType<typeof api.getClassPeriodResults>
>[number];
import { toast } from "@orbis/ui";
import { formatDecimal, formatNumber, formatPercent, l } from "#lib/core/i18n";
import {
  academicContext,
  authStore,
  effectiveContext,
  orgContext,
} from "#lib/stores";
import { usePersistedPreference } from "#lib/core/preferences/persisted-state.svelte";
import { Permissions } from "#lib/core/iam";
import {
  createPeriodsQuery,
  createSectionsQuery,
} from "#lib/features/academics";
import { Button } from "@orbis/ui/button";
import { Badge } from "@orbis/ui/badge";
import { Card } from "@orbis/ui/card";
import { Skeleton } from "@orbis/ui/skeleton";
import { LoadingIndicator } from "@orbis/ui";
import SplitActionMenu, {
  type SplitActionItem,
} from "#lib/shared/components/split-action-menu.svelte";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import {
  ChartBar,
  DocumentCheck,
  DocumentDuplicate,
  InfoCircle,
  Printer,
  Refresh,
  Users,
} from "@orbis/icons";
import PeriodSelect from "#lib/features/academics/components/period-select.svelte";
import SectionSelect from "#lib/features/academics/components/section-select.svelte";
import ResultsLifecycleSheet from "#lib/features/academics/components/results-lifecycle-sheet.svelte";
import { type UnifiedPrintConfig } from "#lib/shared/components/print-dialog.svelte";
import PdfReportViewer from "#lib/shared/components/pdf-report-viewer.svelte";
import {
  OrbisGrid,
  selectionColumn,
  type GridActionEvent,
  type OrbisColumnDef,
} from "@orbis/svelte-grid";
import { getLocale } from "#lib/paraglide/runtime";
import { buildExportFilename } from "#lib/shared/utils/export";
import { saveReportOutput } from "#lib/shared/utils/download";

let { orgId }: { orgId: string } = $props();

const isRtl = $derived(getLocale() === "ar");

const prefScope = () => ({ userId: authStore.userId, orgId });
const viewModePref = usePersistedPreference("results.viewMode", prefScope, {
  fallback: () => "period",
});
const periodPref = usePersistedPreference(
  "results.selectedPeriodId",
  prefScope,
  { fallback: () => academicContext.effectivePeriodId || "" },
);
const yearPref = usePersistedPreference("results.selectedYearId", prefScope, {
  fallback: () =>
    academicContext.currentYear?.id || academicContext.allYears[0]?.id || "",
});
const sectionPref = usePersistedPreference(
  "results.selectedSectionId",
  prefScope,
  {
    fallback: () => "",
  },
);

const viewMode = $derived(viewModePref.value);
const selectedPeriodId = $derived(periodPref.value);
const selectedYearId = $derived(yearPref.value);
const selectedSectionId = $derived(sectionPref.value);

let selectedStudentIds = $state<Set<string>>(new Set());

// Printing dialogs
let pdfViewerOpen = $state(false);
let pdfReportCode = $state("rep.academic.student-term-report-card");
let pdfReportTitle = $state("");
let isLifecycleSheetOpen = $state(false);

const canApproveResults = $derived(
  effectiveContext.hasPermission(Permissions.GradeApprove),
);

const lifecycleActions = $derived<SplitActionItem[]>([
  {
    id: "manage-results-lifecycle",
    label: m.academics_results_manage_lifecycle(),
    icon: DocumentCheck,
    onSelect: () => (isLifecycleSheetOpen = true),
  },
]);

const activeResultType = $derived(
  viewMode === "annual" ? "annual_report_card" : "term_report_card",
);

const snapshotsQuery = createQuery(() => {
  const annual = viewMode === "annual";
  const id = annual ? selectedYearId : selectedPeriodId;
  const type = activeResultType;
  return {
    queryKey: [
      ...queryKeys.assessment.all,
      "result-snapshots",
      orgId,
      type,
      id,
    ] as const,
    enabled: Boolean(orgId && id),
    queryFn: () =>
      api.listResultSnapshots({
        period_id: annual ? undefined : id,
        calendar_id: annual ? id : undefined,
        result_type: type,
      }),
  };
});
const snapshots = $derived(snapshotsQuery.data ?? []);

async function loadSnapshots() {
  if (viewMode === "annual" ? selectedYearId : selectedPeriodId) {
    await snapshotsQuery.refetch();
  }
}

const scopedSnapshots = $derived.by(() => {
  if (!selectedSectionId) return snapshots;
  if (activeResults.length === 0) return [];
  const classStudentIds = new Set(activeResults.map((r) => r.student_id));
  return snapshots.filter((s) => classStudentIds.has(s.learner_id));
});

const snapshotSummary = $derived.by(() => {
  if (scopedSnapshots.length === 0) return null;
  let approvedCount = 0;
  let publishedCount = 0;
  let maxRevision = 0;
  for (const s of scopedSnapshots) {
    const st = String(s.state ?? "").toLowerCase();
    if (st === "approved") approvedCount++;
    else if (st === "published") publishedCount++;
    if (s.revision > maxRevision) maxRevision = s.revision;
  }
  const expectedCount = selectedSectionId
    ? activeResults.length
    : scopedSnapshots.length;
  const state: "draft" | "approved" | "published" =
    publishedCount === expectedCount
      ? "published"
      : approvedCount + publishedCount === expectedCount
        ? "approved"
        : "draft";
  return { state, maxRevision, count: scopedSnapshots.length };
});

const isRevisionOpen = $derived(
  snapshotSummary?.state === "draft" && snapshotSummary.maxRevision > 1,
);

const periodsQuery = createPeriodsQuery(() => orgId);
const sectionsQuery = createSectionsQuery(() => orgId);
const sections = $derived(sectionsQuery.data ?? []);
const isLoading = $derived(periodsQuery.isLoading || sectionsQuery.isLoading);
const printDisabled = $derived(
  sections.length === 0 ||
    !(viewMode === "period" ? selectedPeriodId : selectedYearId),
);

const selectedPeriodObj = $derived(
  viewMode === "period"
    ? ((periodsQuery.data ?? []).find((p) => p.id === selectedPeriodId) ??
        academicContext.allPeriods.find((p) => p.id === selectedPeriodId))
    : undefined,
);

const isMonthlyPeriod = $derived.by(() => {
  if (viewMode !== "period" || !selectedPeriodObj) return false;
  const pType = String(selectedPeriodObj.period_type ?? "").toLowerCase();
  const role = String(
    (selectedPeriodObj as { assessment_role?: string }).assessment_role ?? "",
  ).toLowerCase();
  return (
    pType === "month" ||
    pType === "monthly" ||
    role === "monthly_assessment" ||
    role === "monthly_exam"
  );
});

const printDocumentType = $derived(
  viewMode === "annual"
    ? "ANNUAL_CERTIFICATE"
    : isMonthlyPeriod
      ? "MONTHLY_CERTIFICATE"
      : "MIDTERM_CERTIFICATE",
);

const yearNames = $derived(
  new Map(
    academicContext.allYears.map((y) => [
      y.id,
      isRtl ? y.name_ar || y.name : y.name,
    ]),
  ),
);

const resultsQuery = createQuery(() => {
  const sectionId = selectedSectionId;
  const mode =
    viewMode === "annual" ? "annual" : isMonthlyPeriod ? "month" : "term";
  const scopeId = mode === "annual" ? selectedYearId : selectedPeriodId;
  return {
    queryKey: [
      ...queryKeys.assessment.classResults,
      orgId,
      sectionId,
      mode,
      scopeId,
    ] as const,
    enabled: Boolean(orgId && sectionId && scopeId),
    queryFn: async (): Promise<{
      period: StudentPeriodReportCard[];
      term: StudentTermReportCard[];
      annual: StudentAnnualReportCard[];
    }> => ({
      period:
        mode === "month"
          ? await api.getClassPeriodResults(sectionId, scopeId)
          : [],
      term:
        mode === "term"
          ? await api.getClassTermResults(sectionId, scopeId)
          : [],
      annual:
        mode === "annual"
          ? await api.getClassAnnualResults(sectionId, scopeId)
          : [],
    }),
  };
});

const periodResults = $derived(resultsQuery.data?.period ?? []);
const termResults = $derived(resultsQuery.data?.term ?? []);
const annualResults = $derived(resultsQuery.data?.annual ?? []);
const activeResults = $derived(
  viewMode === "period"
    ? isMonthlyPeriod
      ? periodResults
      : termResults
    : annualResults,
);
const canManageLifecycle = $derived(
  canApproveResults &&
    Boolean((selectedSectionId && activeResults.length > 0) || snapshotSummary),
);
const isLoadingResults = $derived(resultsQuery.isLoading);
const resultError = $derived(
  resultsQuery.error ? extractErrorMessage(resultsQuery.error) : null,
);

async function loadResults() {
  if (
    !selectedSectionId ||
    !(viewMode === "annual" ? selectedYearId : selectedPeriodId)
  )
    return;
  await resultsQuery.refetch();
}

$effect(() => {
  void selectedSectionId;
  void viewMode;
  void selectedPeriodId;
  void selectedYearId;
  selectedStudentIds = new Set();
});

// ── Summary stats ───────────────────────────────────────────
const totalStudents = $derived(activeResults.length);
const passedStudents = $derived(
  activeResults.filter(
    (r) => r.status === "passed" || r.status === "passed_with_honors",
  ).length,
);
const failedStudents = $derived(
  activeResults.filter((r) => r.status === "failed").length,
);
const avgPercentage = $derived(
  totalStudents > 0
    ? Math.round(
        activeResults.reduce(
          (sum, r) => sum + Number(r.overall_percentage),
          0,
        ) / totalStudents,
      )
    : 0,
);
const passRate = $derived(
  totalStudents > 0 ? Math.round((passedStudents / totalStudents) * 100) : 0,
);

// Dynamic term columns for annual view (driven by actual terms in annualResults / academic calendar)
const annualTermColumns = $derived.by(() => {
  if (viewMode !== "annual") return [];
  const seen = new Map<string, { key: string; label: string }>();
  for (const card of annualResults) {
    for (const subj of card.subjects ?? []) {
      for (const tr of subj.term_results ?? []) {
        const key = tr.term_id ? String(tr.term_id) : tr.term_code;
        if (!seen.has(key)) {
          seen.set(key, {
            key,
            label: isRtl ? tr.term_name_ar || tr.term_name : tr.term_name,
          });
        }
      }
    }
  }
  if (seen.size === 0 && selectedYearId) {
    const yearTerms = (periodsQuery.data ?? []).filter(
      (p) =>
        p.year_id === selectedYearId &&
        ["semester", "trimester", "quarter"].includes(
          String(p.period_type ?? "").toLowerCase(),
        ),
    );
    for (const term of yearTerms) {
      seen.set(term.id, {
        key: term.id,
        label: isRtl ? term.name_ar || term.name : term.name,
      });
    }
  }
  return Array.from(seen.values());
});

// ── Grid columns & source ───────────────────────────────────
const columns = $derived.by<OrbisColumnDef[]>(() => {
  const cols: OrbisColumnDef[] = [
    selectionColumn(),
    {
      id: "__rowIndex",
      prop: "__rowIndex",
      header: "#",
      name: "#",
      width: 48,
      size: 48,
      readonly: true,
      pin: "left",
      align: "center",
      sort: false,
    },
    {
      id: "student_name",
      prop: "student_name",
      header: m.common_word_student(),
      name: m.common_word_student(),
      width: 200,
      size: 200,
      readonly: true,
      pin: "left",
    },
    ...annualTermColumns.map(
      (term): OrbisColumnDef => ({
        id: `term_${term.key}`,
        prop: `term_${term.key}`,
        header: term.label,
        name: term.label,
        width: 110,
        size: 110,
        type: "number",
        align: "end",
        readonly: true,
      }),
    ),
    {
      id: "total_score",
      prop: "total_score",
      header: m.common_grades_col_total(),
      name: m.common_grades_col_total(),
      width: 95,
      size: 95,
      type: "number",
      align: "end",
      readonly: true,
    },
    {
      id: "overall_percentage",
      prop: "overall_percentage",
      header: "%",
      name: "%",
      width: 80,
      size: 80,
      type: "percentage",
      align: "end",
      readonly: true,
    },
  ];

  const showGpaColumn =
    Boolean(academicContext.entityProfile?.grading.gpa_enabled) ||
    termResults.some((c) => c.gpa != null) ||
    annualResults.some((c) => c.cumulative_gpa != null);
  if (showGpaColumn) {
    cols.push({
      id: "gpa",
      prop: "gpa",
      header: viewMode === "annual" ? "CGPA" : "GPA",
      name: viewMode === "annual" ? "CGPA" : "GPA",
      width: 80,
      size: 80,
      type: "number",
      align: "end",
      readonly: true,
    });
  }

  cols.push(
    {
      id: "rank_in_class",
      prop: "rank_in_class",
      header: m.student_grades_rank_in_class(),
      name: m.student_grades_rank_in_class(),
      width: 85,
      size: 85,
      type: "number",
      align: "center",
      readonly: true,
    },
    {
      id: "status",
      prop: "status",
      header: m.student_grades_status(),
      name: m.student_grades_status(),
      width: 110,
      size: 110,
      type: "badge",
      align: "center",
      readonly: true,
    },
  );
  return cols;
});

function formatResultStatus(status?: string | null): string {
  switch ((status ?? "").trim().toLowerCase()) {
    case "passed":
      return m.student_grades_status_passed();
    case "passed_with_honors":
    case "honors":
      return m.student_grades_status_honors();
    case "failed":
      return m.student_grades_status_failed();
    case "conditional_pass":
      return m.student_grades_status_conditional_pass();
    case "conditional":
    case "conditional_retake":
    case "retake":
      return m.student_grades_status_conditional_retake();
    case "pending":
      return m.student_grades_status_pending();
    case "resit_eligible":
      return m.student_grades_status_conditional_retake();
    case "absent":
      return m.student_grades_status_absent();
    case "deprived":
      return m.student_grades_status_deprived();
    case "incomplete":
      return m.student_grades_status_incomplete();
    default:
      return status || "—";
  }
}

const gridSource = $derived(
  activeResults.map((r, i) => {
    const termTotals: Record<string, number> = {};
    if (viewMode === "annual" && "subjects" in r) {
      for (const term of annualTermColumns) {
        let sum = 0;
        let hasValue = false;
        for (const subj of (r as StudentAnnualReportCard).subjects ?? []) {
          const match = (subj.term_results ?? []).find(
            (tr) =>
              (tr.term_id ? String(tr.term_id) : tr.term_code) === term.key,
          );
          if (match) {
            sum += Number(
              match.result?.term_total ?? match.weighted_contribution ?? 0,
            );
            hasValue = true;
          }
        }
        if (hasValue) {
          termTotals[`term_${term.key}`] = Math.round(sum * 100) / 100;
        }
      }
    }
    return {
      id: r.student_id,
      __rowIndex: i + 1,
      student_id: r.student_id,
      student_name:
        l(
          (r as { student_name_ar?: string | null }).student_name_ar,
          r.student_name,
        ) || r.student_name,
      student_number: r.student_number,
      ...termTotals,
      total_score: Number(r.total_score),
      max_possible_score: Number(r.max_possible_score),
      overall_percentage: Number(r.overall_percentage),
      gpa:
        "gpa" in r && r.gpa != null
          ? Number(r.gpa)
          : "cumulative_gpa" in r && r.cumulative_gpa != null
            ? Number(r.cumulative_gpa)
            : "—",
      rank_in_class: r.rank_in_class ?? "—",
      status: formatResultStatus(r.status),
    };
  }),
);

function handleGridAction(event: GridActionEvent) {
  if (event.actionId === "toggle-select" || event.actionId === "select") {
    const id = String(event.row?.id || "");
    if (!id) return;
    const next = new Set(selectedStudentIds);
    if (
      event.selected === false ||
      (event.selected === undefined && next.has(id))
    ) {
      next.delete(id);
    } else {
      next.add(id);
    }
    selectedStudentIds = next;
  } else if (event.actionId === "select-all") {
    const next = new Set(selectedStudentIds);
    for (const id of event.selectedIds ?? []) {
      if (event.selected) next.add(id);
      else next.delete(id);
    }
    selectedStudentIds = next;
  }
}

const targetStudentIds = $derived(
  selectedStudentIds.size > 0
    ? [...selectedStudentIds]
    : activeResults.map((r) => r.student_id),
);

const studentNameById = $derived(
  new Map(
    activeResults.map((r) => [
      r.student_id,
      l(
        (r as { student_name_ar?: string | null }).student_name_ar,
        r.student_name,
      ) || r.student_name,
    ]),
  ),
);

const targetStudentLabels = $derived(
  targetStudentIds.map((id) => studentNameById.get(id) ?? id),
);

const printActionLabel = $derived(
  selectedStudentIds.size > 0
    ? m.academics_results_print_selected({
        count: formatNumber(selectedStudentIds.size),
      })
    : m.academics_results_print_certificates(),
);

function openClassPdfReport() {
  pdfReportCode =
    viewMode === "annual"
      ? "rep.academic.student-certificate"
      : "rep.academic.student-term-report-card";
  pdfReportTitle =
    viewMode === "annual"
      ? m.academics_results_class_annual_certificates()
      : m.academics_results_class_period_reports();
  pdfViewerOpen = true;
}

const certificateReportCode = $derived(
  viewMode === "annual"
    ? "rep.academic.student-certificate"
    : "rep.academic.student-term-report-card",
);

const resultsUnifiedZipConfig = $derived<UnifiedPrintConfig>({
  reportCode: certificateReportCode,
  scope: { kind: "organization" },
  parameters: {
    ...(viewMode === "period" && selectedPeriodId
      ? { period_id: { type: "id", value: selectedPeriodId } }
      : {}),
    ...(viewMode === "annual" && selectedYearId
      ? { year_id: { type: "id", value: selectedYearId } }
      : {}),
  },
  filenameBase: m.common_print_certificates_filename(),
  extraActions: [
    {
      id: "zip-by-student",
      label: m.common_print_certificates_zip_by_student(),
      format: "pdf",
      bundle: "zip",
    },
    {
      id: "zip-by-section",
      label: m.academics_results_certificates_zip_by_section(),
      format: "pdf",
      bundle: "zip",
      parameters: { certificate_grouping: { type: "enum", value: "section" } },
    },
  ],
});

function openDocumentPrint() {
  openPrintDialog("student", targetStudentIds, targetStudentLabels, {
    documentType: printDocumentType,
    reportCode: certificateReportCode,
    parameters: {
      mode: viewMode,
      period_id: viewMode === "period" ? selectedPeriodId : undefined,
      year_id: viewMode === "annual" ? selectedYearId : undefined,
    },
    sectionSelection: {
      options: sections
        .filter((section) => section.is_active)
        .map((section) => ({
          id: section.id,
          label: isRtl ? section.name_ar || section.name : section.name,
        })),
      initialSectionId: sections.some(
        (section) => section.id === selectedSectionId && section.is_active,
      )
        ? selectedSectionId
        : undefined,
      initialSectionStudentIds: activeResults.map(
        (student) => student.student_id,
      ),
      selectedStudents:
        selectedStudentIds.size > 0
          ? {
              ids: targetStudentIds,
              label: m.academics_results_print_selected({
                count: formatNumber(targetStudentIds.length),
              }),
            }
          : undefined,
    },
    unifiedReport: {
      reportCode: resultsUnifiedZipConfig.reportCode,
      scope: resultsUnifiedZipConfig.scope,
      parameters: resultsUnifiedZipConfig.parameters,
      filenameBase: resultsUnifiedZipConfig.filenameBase,
      preferBatchPrint: true,
      extraActions: resultsUnifiedZipConfig.extraActions,
    },
  });
}
</script>

<div class="@container flex h-full min-h-0 w-full flex-col gap-4 overflow-hidden p-4 lg:p-6 font-sans text-start select-none">
  <!-- Filters & Lifecycle Actions Bar -->
  <div class="grid shrink-0 grid-cols-1 gap-2 xl:grid-cols-[minmax(0,1fr)_auto] xl:items-center">
    <div class="grid min-w-0 grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-[auto_minmax(0,14rem)_minmax(0,14rem)] lg:items-center">
      <div class="col-span-full inline-flex w-fit rounded-md border border-border bg-muted/30 p-0.5 sm:col-span-2 lg:col-span-1">
        <button
          type="button"
          onclick={() => (viewModePref.value = "period")}
          class={`rounded px-3 py-1 text-xs font-medium transition-colors ${
            viewMode === "period"
              ? "bg-background text-foreground shadow-xs font-semibold"
              : "text-muted-foreground hover:text-foreground"
          }`}
        >
          {m.academics_results_mode_period()}
        </button>
        <button
          type="button"
          onclick={() => (viewModePref.value = "annual")}
          class={`rounded px-3 py-1 text-xs font-medium transition-colors ${
            viewMode === "annual"
              ? "bg-background text-foreground shadow-xs font-semibold"
              : "text-muted-foreground hover:text-foreground"
          }`}
        >
          {m.academics_results_mode_annual()}
        </button>
      </div>

      {#if viewMode === "period"}
        <div class="w-full min-w-0">
          <PeriodSelect
            bind:value={periodPref.value}
            placeholder={m.student_grades_select_period()}
            class="h-8 w-full text-xs"
          />
        </div>
      {:else}
        <div class="w-full min-w-0">
          <Select
            type="single"
            value={selectedYearId}
            onValueChange={(val) => {
              if (val) yearPref.value = val;
            }}
          >
            <SelectTrigger class="h-8 w-full text-xs">
              {yearNames.get(selectedYearId) ??
                m.student_grades_select_academic_year()}
            </SelectTrigger>
            <SelectContent class="text-xs">
              {#each academicContext.allYears as year (year.id)}
                <SelectItem value={year.id}>
                  {isRtl ? year.name_ar || year.name : year.name}
                </SelectItem>
              {/each}
            </SelectContent>
          </Select>
        </div>
      {/if}

      <div class="w-full min-w-0">
        <SectionSelect
          bind:value={sectionPref.value}
          disabled={viewMode === "period" ? !selectedPeriodId : !selectedYearId}
          placeholder={m.common_control_select_class()}
          class="h-8 w-full text-xs"
        />
      </div>
    </div>

    <div class="flex min-w-0 flex-wrap items-center justify-end gap-2">
      {#if snapshotSummary}
        <Badge
          variant={snapshotSummary.state === "published"
            ? "default"
            : snapshotSummary.state === "approved"
              ? "secondary"
              : "outline"}
          class={`text-[11px] font-medium ${
            isRevisionOpen
              ? "border-warning/40 bg-warning/10 text-warning"
              : ""
          }`}
        >
          {snapshotSummary.state === "published"
            ? m.academics_results_state_published()
            : snapshotSummary.state === "approved"
              ? m.academics_results_state_approved()
              : isRevisionOpen
                ? m.academics_results_state_revision_open()
                : m.academics_results_state_draft()}
          · v{snapshotSummary.maxRevision}
        </Badge>
      {/if}

      {#if canManageLifecycle}
        <SplitActionMenu
          label={printActionLabel}
          menuLabel={m.operations_ui_actions()}
          icon={Printer}
          actions={lifecycleActions}
          onprimary={openDocumentPrint}
          disabled={printDisabled}
        />
      {:else}
        <Button
          variant="default"
          size="sm"
          class="h-8 gap-1.5 text-xs font-semibold"
          disabled={printDisabled}
          onclick={openDocumentPrint}
        >
          <Printer size={13} />
          <span>{printActionLabel}</span>
        </Button>
      {/if}
    </div>
  </div>

    {#if (viewMode === "period" && !selectedPeriodId) || (viewMode === "annual" && !selectedYearId)}
      <Card class="flex flex-col items-center justify-center gap-3 rounded-md border-border/60 bg-card py-16">
        <InfoCircle size={32} class="text-muted-foreground opacity-40" />
        <p class="text-xs text-muted-foreground">
          {viewMode === "period"
            ? m.student_grades_select_period()
            : m.student_grades_select_academic_year()}
        </p>
      </Card>
    {:else if !selectedSectionId}
      <!-- Overview mode: show all sections immediately without N+1 calculation bottleneck -->
      {#if isLoading}
        <div class="grid min-h-0 flex-1 grid-cols-1 content-start gap-3 overflow-y-auto md:grid-cols-2 lg:grid-cols-3">
          {#each Array(6) as _, i (i)}
            <Skeleton class="h-24 w-full rounded-md" />
          {/each}
        </div>
      {:else if sections.length === 0}
        <Card class="flex flex-col items-center justify-center gap-3 rounded-md border-border/60 bg-card py-16">
          <Users size={32} class="text-muted-foreground opacity-40" />
          <p class="text-xs text-muted-foreground">
            {m.academics_results_no_sections()}
          </p>
        </Card>
      {:else}
        <div class="grid min-h-0 flex-1 grid-cols-1 content-start gap-3 overflow-y-auto md:grid-cols-2 lg:grid-cols-3">
          {#each sections as section (section.id)}
            <button
              type="button"
              class="text-start"
              onclick={() => {
                sectionPref.value = String(section.id);
              }}
            >
              <Card class="cursor-pointer rounded-md border-border p-4 transition-colors hover:border-primary/40">
                <div class="flex items-center justify-between gap-2">
                  <span class="truncate text-xs font-semibold text-foreground">
                    {isRtl ? section.name_ar || section.name : section.name}
                  </span>
                  <Badge variant="outline" class="h-5 rounded px-2 text-[10px] font-medium">
                    {m.academics_results_view_results()}
                  </Badge>
                </div>
              </Card>
            </button>
          {/each}
        </div>
      {/if}
    {:else}
      <!-- Detail mode: show results for selected class -->
      <div class="flex min-h-0 flex-1 flex-col gap-4">
        {#if isLoadingResults}
          <div class="flex flex-1 items-center justify-center py-16">
            <LoadingIndicator size="lg" label={m.common_control_loading()} />
          </div>
        {:else if resultError}
          <Card class="flex flex-col items-center justify-center gap-3 rounded-md border-destructive/20 bg-destructive/5 p-6 py-12">
            <InfoCircle size={28} class="text-destructive opacity-80" />
            <p class="text-xs font-medium text-destructive">{resultError}</p>
            <Button
              variant="outline"
              size="sm"
              class="h-8 gap-1.5 text-xs font-semibold"
              onclick={() => void loadResults()}
            >
              <Refresh size={13} />
              <span>{m.common_retry()}</span>
            </Button>
          </Card>
        {:else if activeResults.length === 0}
          <Card class="flex flex-col items-center justify-center gap-3 rounded-md border-border/60 bg-card py-16">
            <DocumentCheck size={32} class="text-muted-foreground opacity-40" />
            <p class="text-xs text-muted-foreground">
              {m.academics_results_empty_section()}
            </p>
          </Card>
        {:else}
          <!-- Unified Summary Strip -->
          <div class="grid shrink-0 grid-cols-2 divide-y divide-border rounded-md border border-border bg-card sm:grid-cols-4 sm:divide-x sm:divide-y-0 rtl:sm:divide-x-reverse">
            <div class="px-4 py-3">
              <p class="text-[11px] text-muted-foreground">
                {m.academics_results_stat_total_students()}
              </p>
              <p class="mt-1 text-base font-bold tabular-nums text-foreground">
                {formatNumber(totalStudents)}
              </p>
            </div>
            <div class="px-4 py-3">
              <p class="text-[11px] text-muted-foreground">
                {m.academics_results_stat_pass_rate()}
              </p>
              <p class="mt-1 text-base font-bold tabular-nums text-foreground">
                {formatPercent(passRate)}
              </p>
            </div>
            <div class="px-4 py-3">
              <p class="text-[11px] text-muted-foreground">
                {m.academics_results_stat_average()}
              </p>
              <p class="mt-1 text-base font-bold tabular-nums text-foreground">
                {formatPercent(avgPercentage)}
              </p>
            </div>
            <div class="px-4 py-3">
              <p class="text-[11px] text-muted-foreground">
                {m.academics_results_stat_failed()}
              </p>
              <p
                class="mt-1 text-base font-bold tabular-nums"
                class:text-destructive={failedStudents > 0}
                class:text-foreground={failedStudents === 0}
              >
                {formatNumber(failedStudents)}
              </p>
            </div>
          </div>

          <!-- Results grid with multi-selection & built-in search/filter/export/column-toggle -->
          <div class="min-h-0 flex-1 overflow-hidden">
            <OrbisGrid
              source={gridSource}
              {columns}
              loading={isLoadingResults || resultsQuery.isFetching}
              clientQuery
              showRefresh
              onrefresh={() => {
                if (selectedSectionId) void loadResults();
                else void sectionsQuery.refetch();
                void loadSnapshots();
              }}
              selectedRowIds={selectedStudentIds}
              onaction={handleGridAction}
              rtl={isRtl}
              readonly
            />
          </div>
        {/if}
      </div>
    {/if}
</div>


<PdfReportViewer
  bind:open={pdfViewerOpen}
  templateId={pdfReportCode}
  parameters={{
    class_id: selectedSectionId,
    period_id: viewMode === "period" ? selectedPeriodId : undefined,
    year_id: selectedYearId,
    calendar_id: selectedYearId,
  }}
  reportTitle={pdfReportTitle}
/>

<ResultsLifecycleSheet
  bind:open={isLifecycleSheetOpen}
  {viewMode}
  {selectedSectionId}
  {selectedPeriodId}
  {selectedYearId}
  {activeResultType}
  {totalStudents}
  {snapshotSummary}
  onSuccess={async (reloadResults) => {
    await Promise.all([
      reloadResults && selectedSectionId ? loadResults() : Promise.resolve(),
      loadSnapshots(),
    ]);
  }}
/>
