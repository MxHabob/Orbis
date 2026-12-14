<script lang="ts">
import { createQuery, useQueryClient } from "@tanstack/svelte-query";
import * as m from "$lib/paraglide/messages";
import { getLocale } from "$lib/paraglide/runtime";
import { formatDate } from "$lib/core/i18n";
import { LoadingIndicator, FormField, toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Badge } from "@orbis/ui/badge";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { Sheet, SheetContent, SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import {
  OrbisGrid,
  selectionColumn,
  type GridActionEvent,
  type GridRow,
  type GridRowsChangeEvent,
  type OrbisColumnDef,
} from "@orbis/svelte-grid";
import {
  Eye,
  Lock,
  Plus,
  Refresh,
  Search,
  Trash,
  DocumentArrowUp,
} from "@orbis/icons";
import SplitActionMenu, {
  type SplitActionItem,
} from "$lib/shared/components/split-action-menu.svelte";
import {
  api,
  extractErrorMessage,
  queryKeys,
  type AcademicPeriodDto,
  type AssessmentComponent,
  type AssessmentSchemeDto,
  type EnrollmentDto,
  type ExamScheduleDto,
  type SecretDto,
  type SecretGradeEntryDto,
  type SectionDto,
  type SectionSubjectDto,
  type StudentDto,
  type SubjectDto,
} from "$lib/api";
import { createBatchRecordSecretGradesMutation } from "$lib/features/exams/queries";
import {
  parseSheetScore,
  resolveSchemeForPeriod,
} from "$lib/features/exams/section-grade-sheet";
import EmptyState from "$lib/shared/components/empty-state.svelte";
import SecretGradeFileImport from "$lib/features/exams/components/secret-grade-file-import.svelte";
import SecretGenerateSheet from "$lib/features/exams/components/secret-generate-sheet.svelte";
import ExamScheduleSelect from "$lib/features/exams/components/exam-schedule-select.svelte";

type BlindStatus = "present" | "absent" | "excused" | "exempt" | "deprived";

type SecretGradeGridRow = GridRow & {
  row_num: number;
  secret_number: string;
  total: string;
  percentage: string;
  recorded_at: string;
  [compProp: string]: unknown;
};

let {
  schedules,
  period,
  sections = [],
  sectionSubjects,
  subjects,
  enrollments,
  students,
  canWrite,
  canGenerateSecrets,
  canRevealSecrets,
  canApproveImport,
}: {
  schedules: ExamScheduleDto[];
  period?: AcademicPeriodDto;
  sections?: SectionDto[];
  sectionSubjects: SectionSubjectDto[];
  subjects: SubjectDto[];
  enrollments: EnrollmentDto[];
  students: StudentDto[];
  canWrite: boolean;
  canGenerateSecrets: boolean;
  canRevealSecrets: boolean;
  canApproveImport: boolean;
} = $props();

const queryClient = useQueryClient();
const isArabic = $derived(getLocale() === "ar");

let scheduleId = $state("");
let searchQuery = $state("");
let isImportOpen = $state(false);
let isRevealOpen = $state(false);
let isAssignSecretOpen = $state(false);
let isGenerateSecretsOpen = $state(false);
let isAssigningSecret = $state(false);
let assignStudentId = $state("");
let assignSecretNumber = $state("");
let selectedRevealIds = $state<Set<string>>(new Set());
// Map: secret_number -> { [compCode]: string (score or status token) }
let draftEdits = $state<Record<string, Record<string, string>>>({});

const activeScheduleId = $derived(
  scheduleId && schedules.some((s) => s.id === scheduleId)
    ? scheduleId
    : (schedules[0]?.id ?? ""),
);

const selectedSchedule = $derived(
  schedules.find((s) => s.id === activeScheduleId) ?? null,
);

const schemesQuery = createQuery(() => ({
  queryKey: [...queryKeys.academic.all, "assessment-schemes"],
  queryFn: () => api.listAssessmentSchemes(),
  staleTime: 5 * 60 * 1000,
}));
const schemes = $derived<AssessmentSchemeDto[]>(schemesQuery.data ?? []);

const sectionSubjectMap = $derived(
  new Map(sectionSubjects.map((ss) => [ss.id, ss])),
);
const subjectMap = $derived(new Map(subjects.map((s) => [s.id, s])));
const studentMap = $derived(new Map(students.map((s) => [s.id, s])));

const sectionMap = $derived(new Map(sections.map((s) => [s.id, s])));

const activeComponents = $derived.by<AssessmentComponent[]>(() => {
  const offering = selectedSchedule?.section_subject_id
    ? sectionSubjectMap.get(selectedSchedule.section_subject_id)
    : undefined;
  const section = offering ? sectionMap.get(offering.section_id) : undefined;
  const subject = offering ? subjectMap.get(offering.subject_id) : undefined;
  const schemeById = new Map(schemes.map((s) => [s.id, s]));
  const defaultScheme = schemes.find((s) => s.is_default) ?? schemes[0];
  const resolved = resolveSchemeForPeriod(
    period,
    offering?.scheme_id,
    section?.assessment_scheme_id,
    subject?.default_scheme_id,
    schemes,
    schemeById,
    defaultScheme,
  );
  const comps = [...(resolved?.components ?? [])].sort(
    (a, b) => (a.sortOrder ?? 0) - (b.sortOrder ?? 0),
  );
  if (comps.length > 0) return comps;
  return [
    {
      code: "final",
      name: "Final Exam",
      nameAr: "الاختبار النهائي",
      maxScore: "100",
      weight: "100",
      kind: "final_exam",
      isRequired: true,
      sortOrder: 1,
    } as AssessmentComponent,
  ];
});

const secretGradesQuery = createQuery(() => ({
  queryKey: [
    ...queryKeys.exam.all,
    "secret-grades-matrix",
    activeScheduleId,
    activeComponents.map((c) => c.code).join(","),
  ],
  queryFn: async () => {
    const perComponent = await Promise.all(
      activeComponents.map(async (comp) => ({
        code: comp.code,
        entries: await api.listSecretGrades(activeScheduleId, comp.code),
      })),
    );
    return perComponent;
  },
  enabled: !!activeScheduleId && activeComponents.length > 0,
  staleTime: 60 * 1000,
}));

const revealSecretsQuery = createQuery(() => ({
  queryKey: queryKeys.exam.secrets(selectedSchedule?.exam_session_id ?? ""),
  queryFn: () => api.listSecrets(selectedSchedule!.exam_session_id),
  enabled: isRevealOpen && canRevealSecrets && !!selectedSchedule,
  staleTime: 60 * 1000,
}));

const batchMutation = createBatchRecordSecretGradesMutation();

function resolveStatus(entry: SecretGradeEntryDto): BlindStatus {
  if (entry.is_deprived) return "deprived";
  if (entry.is_exempt) return "exempt";
  if (entry.is_excused) return "excused";
  if (entry.is_absent) return "absent";
  return "present";
}

function entryDisplayValue(entry: SecretGradeEntryDto | undefined): string {
  if (!entry) return "";
  if (entry.is_deprived) return "deprived";
  if (entry.is_exempt) return "exempt";
  if (entry.is_excused) return "excused";
  if (entry.is_absent) return "absent";
  return entry.score !== null && entry.score !== undefined
    ? String(entry.score)
    : "";
}

const baseRows: SecretGradeGridRow[] = $derived.by(() => {
  const perComp = secretGradesQuery.data ?? [];
  const bySecret = new Map<
    string,
    { recorded_at: string; comps: Record<string, SecretGradeEntryDto> }
  >();
  for (const { code, entries } of perComp) {
    for (const entry of entries) {
      let bucket = bySecret.get(entry.secret_number);
      if (!bucket) {
        bucket = { recorded_at: entry.recorded_at ?? "", comps: {} };
        bySecret.set(entry.secret_number, bucket);
      }
      bucket.comps[code] = entry;
      if (entry.recorded_at && !bucket.recorded_at) {
        bucket.recorded_at = entry.recorded_at;
      }
    }
  }

  let idx = 0;
  const rows: SecretGradeGridRow[] = [];
  const totalMax = activeComponents.reduce(
    (sum, c) => sum + (Number(c.maxScore) || 0),
    0,
  );

  for (const [secret_number, bucket] of bySecret) {
    idx += 1;
    const patch = draftEdits[secret_number] ?? {};
    const row: SecretGradeGridRow = {
      row_num: idx,
      secret_number,
      total: "0",
      percentage: "0%",
      recorded_at: bucket.recorded_at ? formatDate(bucket.recorded_at) : "—",
    };

    let sumScore = 0;
    let hasNumeric = false;
    for (const comp of activeComponents) {
      const prop = `comp__${comp.code}`;
      const val =
        patch[comp.code] !== undefined
          ? patch[comp.code]
          : entryDisplayValue(bucket.comps[comp.code]);
      row[prop] = val;
      const parsed = parseSheetScore(val, Number(comp.maxScore) || 100);
      if (typeof parsed === "number") {
        sumScore += parsed;
        hasNumeric = true;
      }
    }
    row.total = hasNumeric ? String(Math.round(sumScore * 100) / 100) : "—";
    row.percentage =
      hasNumeric && totalMax > 0
        ? `${Math.round((sumScore / totalMax) * 1000) / 10}%`
        : "—";
    rows.push(row);
  }
  return rows;
});

const visibleRows = $derived.by(() => {
  const q = searchQuery.trim().toLowerCase();
  if (!q) return baseRows;
  return baseRows.filter((r) => r.secret_number.toLowerCase().includes(q));
});

const isDirty = $derived(Object.keys(draftEdits).length > 0);

const toolbarSplitActions = $derived.by<SplitActionItem[]>(() => {
  const items: SplitActionItem[] = [
    {
      id: "refresh",
      label: m.exams_action_refresh(),
      icon: Refresh,
      disabled: !scheduleId || secretGradesQuery.isFetching,
      onSelect: () => secretGradesQuery.refetch(),
    },
  ];
  if (canGenerateSecrets) {
    items.push(
      {
        id: "generate",
        label: m.exams_secret_generate_btn(),
        icon: Lock,
        disabled: !scheduleId,
        onSelect: () => (isGenerateSecretsOpen = true),
      },
      {
        id: "assign-secret",
        label: m.exams_action_assign(),
        icon: Plus,
        disabled: !scheduleId,
        onSelect: () => {
          assignStudentId = "";
          assignSecretNumber = "";
          isAssignSecretOpen = true;
        },
      },
    );
  }
  if (canWrite) {
    items.push({
      id: "import",
      label: m.common_action_import(),
      icon: DocumentArrowUp,
      disabled: !scheduleId,
      onSelect: () => (isImportOpen = true),
    });
  }
  if (canRevealSecrets) {
    items.push({
      id: "reveal",
      label: m.exams_secret_reveal_title(),
      icon: Eye,
      separatorBefore: true,
      disabled: !scheduleId,
      onSelect: () => (isRevealOpen = true),
    });
  }
  return items;
});

const columns: OrbisColumnDef[] = $derived([
  { prop: "row_num", name: "#", size: 56, readonly: true },
  {
    prop: "secret_number",
    name: m.exams_secret_title(),
    size: 140,
    readonly: true,
  },
  ...activeComponents.map(
    (comp): OrbisColumnDef => ({
      prop: `comp__${comp.code}`,
      name: `${isArabic ? comp.nameAr || comp.name : comp.name} (${comp.maxScore})`,
      size: 135,
      readonly: !canWrite,
    }),
  ),
  {
    prop: "total",
    name: m.exams_secret_total_col(),
    size: 95,
    readonly: true,
  },
  {
    prop: "percentage",
    name: "%",
    size: 80,
    readonly: true,
  },
  {
    prop: "recorded_at",
    name: m.exams_col_updated_at(),
    size: 130,
    readonly: true,
  },
]);

const revealColumns: OrbisColumnDef[] = $derived([
  ...(canGenerateSecrets ? [selectionColumn()] : []),
  {
    prop: "secret_number",
    name: m.exams_secret_title(),
    size: 150,
    readonly: true,
  },
  {
    prop: "student_name",
    name: m.exams_col_student(),
    size: 220,
    readonly: true,
  },
  {
    prop: "student_number",
    name: m.exams_student_number_header(),
    size: 140,
    readonly: true,
  },
]);

function handleRevealGridAction(event: GridActionEvent) {
  if (event.actionId === "toggle-select") {
    const next = new Set(selectedRevealIds);
    const id = String(event.row.id);
    if (event.selected) next.add(id);
    else next.delete(id);
    selectedRevealIds = next;
  } else if (event.actionId === "select-all") {
    selectedRevealIds = event.selected
      ? new Set(event.selectedIds ?? [])
      : new Set();
  }
}

async function handleDeleteSelectedSecrets() {
  if (selectedRevealIds.size === 0 || !scheduleId || !selectedSchedule) return;
  try {
    await api.markSecretsDelivered([...selectedRevealIds]);
    selectedRevealIds = new Set();
    await Promise.all([
      queryClient.invalidateQueries({
        queryKey: [...queryKeys.exam.all, "secret-grades", scheduleId],
      }),
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.secrets(
          selectedSchedule.exam_session_id,
          scheduleId,
        ),
      }),
    ]);
    toast.success(m.exams_secrets_handover());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}

async function handleAssignSecretSubmit(event: SubmitEvent) {
  event.preventDefault();
  if (!selectedSchedule) return;
  isAssigningSecret = true;
  try {
    await api.generateSecrets({
      exam_session_id: selectedSchedule.exam_session_id,
      scope: "session",
      conflict_mode: "skip_existing",
    });
    isAssignSecretOpen = false;
    await Promise.all([
      queryClient.invalidateQueries({
        queryKey: [...queryKeys.exam.all, "secret-grades", scheduleId],
      }),
      canRevealSecrets
        ? queryClient.invalidateQueries({
            queryKey: queryKeys.exam.secrets(selectedSchedule.exam_session_id),
          })
        : Promise.resolve(),
    ]);
    toast.success(m.common_grades_save_success());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isAssigningSecret = false;
  }
}

const revealRows = $derived.by(() => {
  const list = (revealSecretsQuery.data ?? []) as SecretDto[];
  return list.map((item) => {
    const st = studentMap.get(item.student_id);
    const fullNameAr = st?.full_name_ar || st?.name_ar;
    return {
      id: item.id,
      secret_number: item.secret_number,
      student_name: st
        ? isArabic
          ? fullNameAr || st.full_name
          : st.full_name
        : item.student_id,
      student_number: st?.student_number ?? "—",
    };
  });
});

function normalizeStatusInput(raw: unknown): BlindStatus {
  const v = String(raw ?? "present")
    .trim()
    .toLowerCase();
  if (
    v === "absent" ||
    v === "excused" ||
    v === "exempt" ||
    v === "deprived" ||
    v === "present"
  ) {
    return v;
  }
  return "present";
}

function handleRowsChange(event: GridRowsChangeEvent) {
  if (!canWrite) return;
  const changed = event.changedRows ?? [];
  const next = { ...draftEdits };
  for (const row of changed) {
    const key = String(row.secret_number ?? "").trim();
    if (!key) continue;
    const compPatches: Record<string, string> = { ...(next[key] ?? {}) };
    for (const comp of activeComponents) {
      const prop = `comp__${comp.code}`;
      if (row[prop] !== undefined) {
        compPatches[comp.code] = String(row[prop]);
      }
    }
    next[key] = compPatches;
  }
  draftEdits = next;
}

function cellStyle(row: GridRow): string {
  const key = String(row.secret_number ?? "");
  return draftEdits[key] ? "background-color: var(--color-muted);" : "";
}

async function handleSave() {
  if (!scheduleId || !isDirty) return;
  const compMap = new Map(activeComponents.map((c) => [c.code, c]));
  const byComp = new Map<
    string,
    Array<{
      secret_number: string;
      score: string;
      max_score?: string;
      is_absent: boolean;
      is_excused: boolean;
      is_exempt: boolean;
      is_deprived: boolean;
    }>
  >();

  for (const [secret_number, compEdits] of Object.entries(draftEdits)) {
    for (const [compCode, rawVal] of Object.entries(compEdits)) {
      const comp = compMap.get(compCode);
      const maxNum = Number(comp?.maxScore) || 100;
      const trimmed = rawVal.trim();
      const lower = trimmed.toLowerCase();
      if (trimmed === "" && !comp) continue;

      const isDeprived = lower === "deprived";
      const parsed = isDeprived ? null : parseSheetScore(trimmed, maxNum);
      if (!isDeprived && parsed === undefined) {
        toast.error(
          isArabic
            ? `قيمة غير صالحة للرقم السري ${secret_number} (${comp?.nameAr || compCode}): ${trimmed}`
            : `Invalid score for ${secret_number} (${compCode}): ${trimmed}`,
        );
        return;
      }

      const isAbsent = parsed === "absent" || lower === "absent";
      const isExcused = parsed === "excused" || lower === "excused";
      const isExempt = parsed === "exempt" || lower === "exempt";
      const numericScore = typeof parsed === "number" ? parsed : 0;

      const list = byComp.get(compCode) ?? [];
      list.push({
        secret_number,
        score: String(numericScore),
        max_score: String(maxNum),
        is_absent: isAbsent,
        is_excused: isExcused,
        is_exempt: isExempt,
        is_deprived: isDeprived,
      });
      byComp.set(compCode, list);
    }
  }

  try {
    let totalAccepted = 0;
    for (const [compCode, entries] of byComp) {
      if (entries.length === 0) continue;
      const receipt = await batchMutation.mutateAsync({
        scheduleId,
        data: {
          component_code: compCode,
          entries,
        },
      });
      totalAccepted += receipt.accepted ?? entries.length;
    }
    draftEdits = {};
    await queryClient.invalidateQueries({
      queryKey: [...queryKeys.exam.all, "secret-grades-matrix", scheduleId],
    });
    toast.success(
      m.exams_secret_saved_count({
        count: String(totalAccepted),
      }),
    );
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}

async function handleSecretsGenerated() {
  if (!selectedSchedule) return;
  await queryClient.invalidateQueries({
    queryKey: [...queryKeys.exam.all, "secret-grades", selectedSchedule.id],
  });
  if (canRevealSecrets) {
    await queryClient.invalidateQueries({
      queryKey: queryKeys.exam.secrets(selectedSchedule.exam_session_id),
    });
  }
}
</script>

<div class="flex h-full flex-col gap-3">
  <!-- Compact Control Grid Toolbar (matching ControlGrid /academics/grades) -->
  <div class="flex flex-wrap items-center justify-between gap-2 rounded-md border border-border/80 bg-card p-2.5">
    <div class="flex flex-wrap items-center gap-2">
      <div class="w-72">
        <ExamScheduleSelect
          {schedules}
          {sectionSubjects}
          {subjects}
          {sections}
          value={activeScheduleId}
          placeholder={m.exams_secret_select_schedule()}
          onchange={(next) => {
            scheduleId = next;
            draftEdits = {};
          }}
        />
      </div>

      <div class="relative w-48">
        <Search class="pointer-events-none absolute top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground ltr:left-2.5 rtl:right-2.5" />
        <Input
          bind:value={searchQuery}
          placeholder={m.exams_secret_title()}
          class="h-8 text-xs ltr:pl-8 rtl:pr-8"
        />
      </div>

      <Badge variant="outline" class="tabular-nums">
        {visibleRows.length}
      </Badge>
    </div>

    <div class="flex shrink-0 items-center gap-2">
      <SplitActionMenu
        label={m.exams_action_refresh()}
        menuLabel={m.operations_ui_actions()}
        icon={Refresh}
        variant="outline"
        size="sm"
        disabled={!scheduleId}
        actions={toolbarSplitActions}
        onprimary={() => secretGradesQuery.refetch()}
      />

      {#if canWrite}
        <Button
          variant="lime"
          size="sm"
          onclick={handleSave}
          disabled={!isDirty || batchMutation.isPending}
        >
          {#if batchMutation.isPending}
            <LoadingIndicator size={12} />
          {/if}
          {m.common_action_save()}
        </Button>
      {/if}
    </div>
  </div>

  <!-- Blind Grading Spreadsheet Grid -->
  <div class="min-h-[440px] flex-1 overflow-hidden rounded-md border border-border/80 bg-card">
    {#if !scheduleId}
      <EmptyState
        title={m.exams_secret_select_schedule()}
        description={m.exams_seating_empty_no_schedules()}
      />
    {:else if secretGradesQuery.isPending}
      <div class="flex h-full flex-col items-center justify-center gap-2 p-6 text-sm text-muted-foreground">
        <LoadingIndicator size={20} />
        <p>{m.common_control_loading()}</p>
      </div>
    {:else if secretGradesQuery.isError}
      <div class="flex h-full flex-col items-center justify-center gap-3 p-6 text-sm text-destructive">
        <p>{extractErrorMessage(secretGradesQuery.error)}</p>
        <Button variant="outline" size="sm" onclick={() => secretGradesQuery.refetch()}>
          {m.common_action_retry()}
        </Button>
      </div>
    {:else if baseRows.length === 0}
      <EmptyState
        title={m.exams_secret_empty()}
        description={m.exams_secret_generate_btn()}
        actionLabel={canGenerateSecrets ? m.exams_secret_generate_btn() : ""}
        onaction={canGenerateSecrets ? () => (isGenerateSecretsOpen = true) : undefined}
      />
    {:else}
      {#key `${activeScheduleId}:${activeComponents.map((c) => c.code).join(",")}`}
        <OrbisGrid
          {columns}
          source={visibleRows}
          rowIdKey="secret_number"
          height="100%"
          rowSize={34}
          headerRowSize={32}
          rtl={isArabic}
          readonly={!canWrite || batchMutation.isPending}
          fixedRows
          toolbar={false}
          {cellStyle}
          onrowschange={handleRowsChange}
        />
      {/key}
    {/if}
  </div>
</div>

<!-- Side Sheet: Secret Grade File Import -->
<Sheet bind:open={isImportOpen}>
  <SheetContent
    contentClass="data-[side=end]:sm:!max-w-xl"
    class="flex h-full flex-col overflow-hidden"
  >
    <SheetHeader class="select-none border-b border-border/40 pb-4 text-start">
      <SheetTitle class="text-lg font-bold text-foreground">
        {m.exams_secret_title()}
      </SheetTitle>
    </SheetHeader>
    <div class="flex-1 overflow-y-auto px-1 py-4">
      <SecretGradeFileImport
        {schedules}
        {sectionSubjects}
        {subjects}
        {canWrite}
        canApprove={canApproveImport}
        onCommitted={async () => {
          isImportOpen = false;
          await queryClient.invalidateQueries({
            queryKey: [...queryKeys.exam.all, "secret-grades", scheduleId],
          });
        }}
      />
    </div>
  </SheetContent>
</Sheet>

{#if selectedSchedule}
  <SecretGenerateSheet
    bind:open={isGenerateSecretsOpen}
    sessionId={selectedSchedule.exam_session_id}
    onGenerated={handleSecretsGenerated}
  />
{/if}

<!-- Side Sheet: Protected Secret Number Reveal -->
{#if canRevealSecrets}
  <Sheet bind:open={isRevealOpen}>
    <SheetContent
      contentClass="data-[side=end]:sm:!max-w-xl"
      class="flex h-full flex-col overflow-hidden"
    >
      <SheetHeader class="flex flex-row items-center justify-between select-none border-b border-border/40 pb-4 text-start">
        <SheetTitle class="text-lg font-bold text-foreground">
          {m.exams_secret_reveal_title()}
        </SheetTitle>
        {#if canGenerateSecrets && selectedRevealIds.size > 0}
          <Button
            variant="destructive"
            size="sm"
            onclick={handleDeleteSelectedSecrets}
          >
            <Trash class="size-3.5" />
            {m.common_action_delete()} ({selectedRevealIds.size})
          </Button>
        {/if}
      </SheetHeader>
      <div class="flex-1 overflow-hidden py-4">
        <div class="h-full overflow-hidden rounded-md border border-border/80">
          {#if revealSecretsQuery.isPending}
            <div class="flex h-full items-center justify-center">
              <LoadingIndicator size={20} />
            </div>
          {:else if revealSecretsQuery.isError}
            <div class="p-4 text-sm text-destructive">
              {extractErrorMessage(revealSecretsQuery.error)}
            </div>
          {:else}
            <OrbisGrid
              columns={revealColumns}
              source={revealRows}
              rowIdKey="id"
              height="100%"
              rowSize={34}
              headerRowSize={32}
              rtl={isArabic}
              readonly
              fixedRows
              selectedRowIds={selectedRevealIds}
              toolbar={false}
              onaction={handleRevealGridAction}
            />
          {/if}
        </div>
      </div>
    </SheetContent>
  </Sheet>
{/if}

<!-- Side Sheet: Manual Secret Number Assignment -->
<Sheet bind:open={isAssignSecretOpen}>
  <SheetContent
    contentClass="data-[side=end]:sm:!max-w-md"
    class="flex h-full flex-col overflow-hidden"
  >
    <SheetHeader class="select-none border-b border-border/40 pb-4 text-start">
      <SheetTitle class="text-lg font-bold text-foreground">
        {m.exams_action_assign()} — {m.exams_secret_title()}
      </SheetTitle>
    </SheetHeader>
    <form
      onsubmit={handleAssignSecretSubmit}
      class="flex flex-1 flex-col justify-between gap-4 overflow-hidden py-4"
    >
      <div class="flex flex-col gap-4 px-1">
        <FormField id="secret-student" label={m.exams_col_student()} required>
          {#snippet children()}
            <Select type="single" bind:value={assignStudentId}>
              <SelectTrigger id="secret-student" class="text-sm">
                {assignStudentId
                  ? (() => {
                      const st = studentMap.get(assignStudentId);
                      const fullNameAr = st?.full_name_ar || st?.name_ar;
                      return st ? (isArabic ? fullNameAr || st.full_name : st.full_name) : assignStudentId;
                    })()
                  : m.exams_col_student()}
              </SelectTrigger>
              <SelectContent>
                {#each students as st (st.id)}
                  {@const fullNameAr = st.full_name_ar || st.name_ar}
                  <SelectItem value={st.id}>
                    {isArabic ? fullNameAr || st.full_name : st.full_name}
                  </SelectItem>
                {/each}
              </SelectContent>
            </Select>
          {/snippet}
        </FormField>

        <FormField id="secret-number-input" label={m.exams_secret_title()} required>
          {#snippet children()}
            <Input
              id="secret-number-input"
              bind:value={assignSecretNumber}
              placeholder="SEC-1001"
              required
            />
          {/snippet}
        </FormField>
      </div>

      <div class="flex items-center justify-end gap-2 border-t border-border/40 pt-4">
        <Button
          type="button"
          variant="outline"
          onclick={() => (isAssignSecretOpen = false)}
        >
          {m.common_action_cancel()}
        </Button>
        <Button type="submit" disabled={isAssigningSecret || !assignStudentId || !assignSecretNumber.trim()}>
          {#if isAssigningSecret}
            <LoadingIndicator size={12} />
          {/if}
          {m.common_action_save()}
        </Button>
      </div>
    </form>
  </SheetContent>
</Sheet>

{#if selectedSchedule}
  <SecretGenerateSheet
    bind:open={isGenerateSecretsOpen}
    sessionId={selectedSchedule.exam_session_id}
    onGenerated={handleSecretsGenerated}
  />
{/if}
