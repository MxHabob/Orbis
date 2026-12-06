<!--
  @component StudentGrades
  Single-student view-only grades matrix using loadClassGradeSheet + OrbisGrid.
  Flips the ExamControl axes so Rows = Subjects and Columns = Assessment Components + Totals,
  filling the screen cleanly with zero horizontal bloat.
-->
<script lang="ts">
import { api, extractErrorMessage, type AcademicPeriodDto } from "$lib/api";
import { formatDecimal, formatNumber, formatPercent } from "$lib/core/i18n";
import { loadClassGradeSheet } from "$lib/features/exams/class-grade-sheet";
import { scoreToGradeLetter } from "$lib/features/exams/grade-helpers";
import { createStudentQuery } from "$lib/features/students/queries";
import PeriodSelect from "$lib/features/academics/components/period-select.svelte";
import * as m from "$lib/paraglide/messages";
import { getLocale } from "$lib/paraglide/runtime";
import PdfReportViewer from "$lib/shared/components/pdf-report-viewer.svelte";
import PrintDialog from "$lib/shared/components/print-dialog.svelte";
import SearchableSelect from "$lib/shared/components/searchable-select.svelte";
import SplitActionMenu from "$lib/shared/components/split-action-menu.svelte";
import { academicContext, authStore, uiStore } from "$lib/stores";
import { AcademicCap, DocumentCheck, InfoCircle, Printer } from "@orbis/icons";
import { OrbisGrid, type OrbisColumnDef } from "@orbis/svelte-grid";
import { LoadingIndicator } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Label } from "@orbis/ui/label";
import { createQuery } from "@tanstack/svelte-query";
import { untrack } from "svelte";

let {
  orgId,
  studentId,
  classId,
}: {
  orgId: string;
  studentId: string;
  classId?: string;
} = $props();

const isRtl = $derived(getLocale() === "ar");
const periods = $derived(academicContext.allPeriods);

let selectedPeriodId = $state<string | null>(
  untrack(
    () =>
      uiStore.getPreference(
        { userId: authStore.userId, organizationId: orgId },
        "exams.selectedPeriodId",
        "",
        (value): value is string => typeof value === "string",
      ) ||
      academicContext.effectivePeriodId ||
      academicContext.allPeriods[0]?.id ||
      null,
  ),
);
let selectedSubjectId = $state<string | null>("all");
let showPrintDialog = $state(false);
let showTemplatesDialog = $state(false);
let pdfTemplateId = $state("rep.academic.student-term-report-card");
let pdfReportTitle = $state(m.student_grades_term_report_print_title());

function openPdfReport(templateId: string, title: string) {
  pdfTemplateId = templateId;
  pdfReportTitle = title;
  showPrintDialog = true;
}

$effect(() => {
  if (selectedPeriodId) {
    uiStore.setPreference(
      { userId: authStore.userId, organizationId: orgId },
      "exams.selectedPeriodId",
      selectedPeriodId,
    );
  }
});

function periodLabel(item: AcademicPeriodDto): string {
  const parent = periods.find((p) => p.id === item.parent_id);
  const name = (isRtl && item.name_ar) || item.name;
  return parent
    ? ((isRtl && parent.name_ar) || parent.name) + " / " + name
    : name;
}

const studentQuery = createStudentQuery(() => studentId);
const actualStudentId = $derived(studentQuery.data?.student?.id || studentId);
const yearId = $derived(academicContext.currentYear?.id || "");
const studentDisplayName = $derived.by(() => {
  const p = studentQuery.data?.person;
  if (!p) return actualStudentId;
  return isRtl
    ? p.full_name_ar || p.display_name || p.full_name || actualStudentId
    : p.full_name || p.display_name || p.full_name_ar || actualStudentId;
});

const printActions = $derived([
  {
    id: "multi-templates",
    label: m.common_print_templates(),
    icon: Printer,
    onSelect: () => (showTemplatesDialog = true),
  },
  {
    id: "term-report",
    label: m.student_grades_print_term_report(),
    icon: DocumentCheck,
    onSelect: () =>
      openPdfReport(
        "rep.academic.student-term-report-card",
        m.student_grades_term_report_print_title(),
      ),
  },
  {
    id: "academic-cert",
    label: m.student_layout_print_official_academic_certificate(),
    icon: AcademicCap,
    onSelect: () =>
      openPdfReport(
        "academic.student-certificate-yemeni",
        m.student_grades_certificate_print_title(),
      ),
  },
  {
    id: "enrollment-cert",
    label: m.ui_copy_print_enrollment_certificate_d360ef39(),
    icon: Printer,
    onSelect: () =>
      openPdfReport(
        "administration.enrollment-certificate",
        m.shared_ui_student_enrollment_certificate_title(),
      ),
  },
]);

const enrollmentsQuery = createQuery(() => ({
  queryKey: ["student-enrollments", studentId],
  queryFn: () =>
    api.listEnrollments({
      student_id: studentId,
      page_size: 100,
    }),
  enabled: !!studentId && !studentQuery.data?.enrollment,
  staleTime: 2 * 60 * 1000,
}));

const effectiveSectionId = $derived.by(() => {
  if (classId) return classId;
  if (studentQuery.data?.enrollment?.section_id) {
    return studentQuery.data.enrollment.section_id;
  }
  const list = enrollmentsQuery.data ?? [];
  const active =
    list.find(
      (e) =>
        e.period_id === selectedPeriodId &&
        (e.status === "active" || e.status === "pending_approval"),
    ) ??
    list.find(
      (e) => e.status === "active" || e.status === "pending_approval",
    ) ??
    list[0];
  return active?.section_id ?? "";
});

const sheetQuery = createQuery(() => ({
  queryKey: [
    "student-grade-sheet",
    orgId,
    effectiveSectionId,
    selectedPeriodId ?? "",
  ],
  queryFn: () =>
    loadClassGradeSheet(effectiveSectionId, selectedPeriodId!, periods),
  enabled: !!effectiveSectionId && !!selectedPeriodId,
  staleTime: 2 * 60 * 1000,
}));

const configuredSubjects = $derived(
  (sheetQuery.data?.subjects ?? []).filter((s) => s.components.length > 0),
);

const studentRow = $derived(
  (sheetQuery.data?.rows ?? []).find((r) => r.student_id === studentId),
);

// Unique assessment component definitions across all subjects
const uniqueComponents = $derived.by(() => {
  const map = new Map<string, { code: string; label: string }>();
  for (const subj of configuredSubjects) {
    for (const comp of subj.components) {
      if (!map.has(comp.code)) {
        map.set(comp.code, {
          code: comp.code,
          label: isRtl ? comp.name_ar || comp.name : comp.name,
        });
      }
    }
  }
  return Array.from(map.values());
});

// Flip matrix: Rows = Subjects, Columns = Components + Totals
const subjectRows = $derived.by(() => {
  return configuredSubjects.map((subj) => {
    const row: Record<string, unknown> = {
      id: subj.id,
      subject_id: subj.id,
      subject: isRtl ? subj.name_ar || subj.name : subj.name,
    };

    let total = 0;
    let maxScore = 0;
    let hasAnyScore = false;

    for (const comp of uniqueComponents) {
      row[`comp_${comp.code}`] = "—";
    }

    for (const comp of subj.components) {
      const val = studentRow?.[comp.field];
      maxScore += Number(comp.max_score || 0);
      if (typeof val === "number" && Number.isFinite(val)) {
        row[`comp_${comp.code}`] = Number(val.toFixed(1));
        total += val;
        hasAnyScore = true;
      } else if (typeof val === "string" && val.trim() !== "") {
        row[`comp_${comp.code}`] = val;
        hasAnyScore = true;
      } else {
        row[`comp_${comp.code}`] = "—";
      }
    }

    const pct = maxScore > 0 ? (total / maxScore) * 100 : 0;
    row.total = hasAnyScore ? Number(total.toFixed(1)) : "—";
    row.max_score = Number(maxScore.toFixed(1));
    row.percentage = hasAnyScore ? Number(pct.toFixed(1)) : "—";
    row.letter_grade = hasAnyScore ? scoreToGradeLetter(pct) : "—";
    row.status = !hasAnyScore ? "—" : pct >= 50 ? "passed" : "failed";
    return row;
  });
});

const visibleRows = $derived(
  !selectedSubjectId || selectedSubjectId === "all"
    ? subjectRows
    : subjectRows.filter((r) => r.subject_id === selectedSubjectId),
);

const summaryTotals = $derived.by(() => {
  let total = 0;
  let max = 0;
  for (const r of visibleRows) {
    if (typeof r.total === "number") total += r.total;
    if (typeof r.max_score === "number") max += r.max_score;
  }
  const pct = max > 0 ? (total / max) * 100 : 0;
  return { total, max, pct };
});

const columns = $derived<OrbisColumnDef[]>([
  {
    id: "subject",
    prop: "subject",
    header: m.student_grades_subject(),
    name: m.student_grades_subject(),
    width: 200,
    size: 200,
    pin: "colPinStart",
    cellClass: "font-semibold text-foreground",
  },
  ...uniqueComponents.map(
    (comp): OrbisColumnDef => ({
      id: `comp_${comp.code}`,
      prop: `comp_${comp.code}`,
      header: comp.label,
      name: comp.label,
      width: 105,
      size: 105,
      align: "end",
      cellClass: "font-mono",
    }),
  ),
  {
    id: "total",
    prop: "total",
    header: m.student_grades_total(),
    name: m.student_grades_total(),
    width: 105,
    size: 105,
    align: "end",
    type: "number",
    aggregate: "sum",
    cellClass: "font-mono font-bold text-foreground",
  },
  {
    id: "max_score",
    prop: "max_score",
    header: m.student_grades_maximum_score(),
    name: m.student_grades_maximum_score(),
    width: 110,
    size: 110,
    align: "end",
    type: "number",
    aggregate: "sum",
    cellClass: "font-mono text-muted-foreground",
  },
  {
    id: "percentage",
    prop: "percentage",
    header: m.student_grades_percentage(),
    name: m.student_grades_percentage(),
    width: 95,
    size: 95,
    align: "end",
    cellClass: "font-mono",
  },
  {
    id: "letter_grade",
    prop: "letter_grade",
    header: m.student_grades_grade(),
    name: m.student_grades_grade(),
    width: 85,
    size: 85,
    align: "center",
  },
  {
    id: "status",
    prop: "status",
    header: m.student_grades_status(),
    name: m.student_grades_status(),
    width: 105,
    size: 105,
    type: "badge",
    align: "center",
  },
]);

const isLoading = $derived(
  studentQuery.isLoading || enrollmentsQuery.isLoading || sheetQuery.isLoading,
);
const isBusy = $derived(sheetQuery.isFetching);
const printParameters = $derived<Record<string, unknown>>({
  student_id: actualStudentId,
  enrollment_id: studentId,
  class_id: effectiveSectionId || undefined,
  mode: selectedPeriodId ? "period" : "annual",
  period_id: selectedPeriodId || undefined,
  year_id: yearId || undefined,
  calendar_id: yearId || undefined,
  student_ids: [actualStudentId],
  locale: getLocale(),
});
</script>

<section
  class="flex h-full min-h-[calc(100vh-19rem)] flex-col gap-3 overflow-hidden font-sans text-start"
  aria-label={m.students_detail_tab_grades()}
>
  <!-- Filters -->
  <div class="grid shrink-0 grid-cols-1 gap-3 sm:grid-cols-2">
    <div class="flex min-w-0 flex-col gap-1.5">
      <Label for="student-grades-period" class="text-xs font-medium">
        {m.common_lesson_label_period()}
      </Label>
      <PeriodSelect
        {orgId}
        id="student-grades-period"
        bind:value={selectedPeriodId}
        items={periods}
        disabled={isBusy}
        placeholder={m.student_grades_select_term()}
        class="w-full"
      />
    </div>

    <div class="flex min-w-0 flex-col gap-1.5">
      <Label for="student-grades-subject" class="text-xs font-medium">
        {m.exams_grade_sheet_subject()}
      </Label>
      <SearchableSelect
        id="student-grades-subject"
        bind:value={selectedSubjectId}
        items={subjectRows.map((r) => ({ id: String(r.subject_id), label: String(r.subject) }))}
        disabled={subjectRows.length === 0}
        showAllOption
        allOptionLabel={m.shared_ui_all_subjects()}
        getItemValue={(item) => item.id}
        getItemLabel={(item) => item.label}
      />
    </div>
  </div>

  <!-- Summary & Actions Strip -->
  <div class="flex shrink-0 flex-wrap items-center gap-2">
    <div class="me-auto flex flex-wrap items-center gap-3 text-xs text-muted-foreground">
      <span>
        {m.common_search_group_subjects()}:
        <strong class="font-mono text-foreground">{formatNumber(visibleRows.length)}</strong>
      </span>
      {#if summaryTotals.max > 0}
        <span class="opacity-35">•</span>
        <span>
          {m.student_grades_total_score()}:
          <strong class="font-mono text-foreground">
            {formatDecimal(summaryTotals.total, 1)} / {formatNumber(summaryTotals.max)}
          </strong>
        </span>
        <span class="opacity-35">•</span>
        <span>
          {m.student_grades_percentage()}:
          <strong class="font-mono text-foreground">{formatPercent(summaryTotals.pct)}</strong>
        </span>
      {/if}
    </div>

    <Button
      variant="outline"
      size="sm"
      class="h-8 text-xs"
      onclick={() => void sheetQuery.refetch()}
      disabled={isBusy || !effectiveSectionId || !selectedPeriodId}
    >
      {#if isBusy}<LoadingIndicator size={12} />{/if}
      {m.common_control_refresh()}
    </Button>

    <SplitActionMenu
      label={m.common_print_templates()}
      menuLabel={m.operations_ui_actions()}
      icon={Printer}
      variant="outline"
      actions={printActions}
      onprimary={() => (showTemplatesDialog = true)}
    />
  </div>

  <!-- Subject-as-Rows Matrix (View-Only) -->
  <div class="min-h-[420px] flex-1 overflow-hidden rounded-md border border-border/80 bg-card">
    {#if sheetQuery.error}
      <div class="flex h-full min-h-56 flex-col items-center justify-center gap-2 p-6 text-center text-destructive">
        <InfoCircle class="h-6 w-6 opacity-80" />
        <p class="text-xs font-semibold">{m.common_load_error()}</p>
        <p class="text-[11px] text-muted-foreground">{extractErrorMessage(sheetQuery.error)}</p>
        <Button variant="outline" size="sm" class="mt-1 h-8 text-xs" onclick={() => void sheetQuery.refetch()}>
          {m.common_retry()}
        </Button>
      </div>
    {:else}
      <OrbisGrid
        {columns}
        source={visibleRows}
        loading={isLoading}
        height="100%"
        rowSize={36}
        headerRowSize={34}
        rtl={isRtl}
        clientQuery
        readonly
        emptyTitle={m.academics_grades_empty_title()}
        emptyDescription={m.academics_grades_empty_subtitle()}
      />
    {/if}
  </div>
</section>

<PdfReportViewer
  bind:open={showPrintDialog}
  templateId={pdfTemplateId}
  parameters={printParameters}
  reportTitle={pdfReportTitle}
/>

<PrintDialog
  bind:open={showTemplatesDialog}
  entityType="student"
  entityIds={[actualStudentId]}
  entityLabels={[studentDisplayName]}
  parameters={printParameters}
/>
