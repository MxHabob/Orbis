<script lang="ts">
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import SearchableSelect from "#lib/shared/components/searchable-select.svelte";
import PeriodSelect from "#lib/features/academics/components/period-select.svelte";
import SectionSelect from "#lib/features/academics/components/section-select.svelte";
import StudentSelect from "#lib/features/students/components/student-select.svelte";
import {
  Sheet,
  SheetContent,
  SheetHeader,
  SheetTitle,
  SheetFooter,
} from "@orbis/ui/sheet";
import * as m from "#lib/paraglide/messages";
import { l } from "#lib/core/i18n";
import type {
  AcademicPeriodDto,
  ClassDto,
  ExamScheduleDto,
  ExamSessionDto,
  ReportDefinitionDto,
  StudentDetailDto,
} from "#lib/api";

interface Props {
  open: boolean;
  selectedDefinition: ReportDefinitionDto | null;
  periods: AcademicPeriodDto[];
  classes: ClassDto[];
  students?: StudentDetailDto[];
  examSessions?: ExamSessionDto[];
  examSchedules?: ExamScheduleDto[];
  selectedFormat: "PDF" | "XLSX" | "CSV" | "HTML";
  selectedPeriodId: string;
  selectedSectionId: string;
  selectedStudentId?: string;
  selectedExamSessionId?: string;
  selectedExamScheduleId?: string;
  dateFrom: string;
  dateTo: string;
  isGenerating: boolean;
  jobStatus: string;
  onExecute: () => void;
}

let {
  open = $bindable(false),
  selectedDefinition,
  periods,
  classes,
  students = [],
  examSessions = [],
  examSchedules = [],
  selectedFormat = $bindable<"PDF" | "HTML">("PDF"),
  selectedPeriodId = $bindable(""),
  selectedSectionId = $bindable(""),
  selectedStudentId = $bindable(""),
  selectedExamSessionId = $bindable(""),
  selectedExamScheduleId = $bindable(""),
  dateFrom = $bindable(""),
  dateTo = $bindable(""),
  isGenerating,
  jobStatus,
  onExecute,
}: Props = $props();

const domain = $derived((selectedDefinition?.domain ?? "").toLowerCase());
const paramKeys = $derived(
  new Set((selectedDefinition?.parameters ?? []).map((p) => p.key)),
);
const needsExamSession = $derived(
  domain === "exam" || domain === "exams" || paramKeys.has("exam_session_id"),
);
const needsExamSchedule = $derived(paramKeys.has("exam_schedule_id"));
const needsAcademicFilters = $derived(
  [
    "academic",
    "student",
    "students",
    "exam",
    "exams",
    "attendance",
    "behavior",
  ].includes(domain),
);
const supportsStudentFilter = $derived(
  [
    "academic",
    "student",
    "students",
    "attendance",
    "behavior",
    "finance",
  ].includes(domain),
);
const needsDateRange = $derived(
  ["attendance", "behavior", "finance", "administration", "system"].includes(
    domain,
  ),
);
</script>

<Sheet bind:open>
  {#if selectedDefinition}
    <SheetContent
      side="end"
      contentClass="data-[side=end]:w-[min(32rem,calc(100dvw-1rem))] data-[side=end]:sm:max-w-[min(32rem,calc(100dvw-1rem))]"
      class="flex h-full flex-col gap-0 overflow-hidden p-0 text-start"
    >
      <SheetHeader class="shrink-0 border-b border-border/40 px-6 py-4 text-start">
        <SheetTitle class="text-base font-bold leading-snug text-foreground">
          {m.operations_ui_generate_report_named({ name: selectedDefinition.name_ar || selectedDefinition.name })}
        </SheetTitle>
      </SheetHeader>

      <div class="min-h-0 flex-1 overflow-y-auto p-6 scrollbar-hide">
        <div class="space-y-5">
          {#if needsAcademicFilters}
            <div class="space-y-1.5">
              <Label class="text-xs font-semibold">{m.operations_ui_academic_term()}</Label>
              <PeriodSelect
                value={selectedPeriodId}
                items={periods}
                placeholder={m.operations_ui_select_academic_term()}
                onchange={(v) => (selectedPeriodId = v ?? "")}
                class="w-full"
              />
            </div>

            <div class="space-y-1.5">
              <Label class="text-xs font-semibold">{m.operations_ui_filter_by_class_optional()}</Label>
              <SectionSelect
                value={selectedSectionId || "all"}
                items={classes}
                showAllOption
                allOptionLabel={m.operations_ui_all_classes_sections()}
                onchange={(v) => (selectedSectionId = !v || v === "all" ? "" : v)}
                class="w-full"
              />
            </div>
          {/if}

          {#if needsExamSession}
            <div class="space-y-1.5">
              <Label class="text-xs font-semibold">{m.exam_reports_session_label()}</Label>
              <SearchableSelect
                value={selectedExamSessionId}
                items={examSessions}
                getItemValue={(s) => String(s.id)}
                getItemLabel={(s) => l(s.name_ar, s.name) || s.name}
                onchange={(v) => {
                  selectedExamSessionId = v ?? "";
                  selectedExamScheduleId = "";
                }}
                class="w-full"
              />
            </div>
          {/if}

          {#if needsExamSchedule}
            <div class="space-y-1.5">
              <Label class="text-xs font-semibold">{m.common_exams_detail_schedule()}</Label>
              <SearchableSelect
                value={selectedExamScheduleId}
                items={examSchedules}
                getItemValue={(s) => String(s.id)}
                getItemLabel={(s) =>
                  s.exam_date
                    ? `${s.exam_date}${s.start_time ? ` · ${s.start_time.slice(0, 5)}` : ""}`
                    : String(s.id)}
                onchange={(v) => (selectedExamScheduleId = v ?? "")}
                class="w-full"
              />
            </div>
          {/if}

          {#if supportsStudentFilter && students.length > 0}
            <div class="space-y-1.5">
              <Label class="text-xs font-semibold">{m.operations_ui_filter_by_student_optional()}</Label>
              <StudentSelect
                value={selectedStudentId || "all"}
                items={students}
                showAllOption
                allOptionLabel={m.operations_ui_all_students_general_report()}
                onchange={(v) => (selectedStudentId = !v || v === "all" ? "" : v)}
                class="w-full"
              />
            </div>
          {/if}

          {#if needsDateRange}
            <div class="grid grid-cols-2 gap-3">
              <div class="space-y-1.5">
                <Label class="text-xs font-semibold">{m.operations_ui_date_from()}</Label>
                <Input type="date" bind:value={dateFrom} class="h-9 text-xs" />
              </div>
              <div class="space-y-1.5">
                <Label class="text-xs font-semibold">{m.operations_ui_date_to()}</Label>
                <Input type="date" bind:value={dateTo} class="h-9 text-xs" />
              </div>
            </div>
          {/if}

          <div class="space-y-1.5">
            <Label class="text-xs font-semibold">{m.operations_ui_file_format()}</Label>
            <div class="grid grid-cols-2 gap-2">
              {#each (() => {
                const normalized = (selectedDefinition?.supported_formats ?? [])
                  .map((f) => String(f).trim().toUpperCase())
                  .filter((f) => ["PDF", "XLSX", "CSV", "HTML"].includes(f));
                return normalized.length > 0
                  ? Array.from(new Set(normalized))
                  : ["PDF", "XLSX", "CSV", "HTML"];
              })() as fmt (fmt)}
                <Button
                  type="button"
                  variant={selectedFormat === fmt ? "default" : "outline"}
                  onclick={() => (selectedFormat = fmt as "PDF" | "XLSX" | "CSV" | "HTML")}
                  aria-pressed={selectedFormat === fmt}
                  class="h-auto min-h-10 w-full whitespace-normal px-3 py-2 text-xs font-semibold"
                >
                  {fmt === "PDF"
                    ? m.operations_ui_print_ready_pdf()
                    : fmt === "XLSX"
                      ? m.operations_ui_xlsx_spreadsheets()
                      : fmt === "CSV"
                        ? m.operations_ui_csv_files()
                        : m.operations_ui_interactive_html()}
                </Button>
              {/each}
            </div>
          </div>

          {#if isGenerating}
            <div class="rounded-lg border border-primary/20 bg-primary/5 p-4">
              <div class="text-xs text-primary font-semibold">{jobStatus}</div>
            </div>
          {/if}
        </div>
      </div>

      <SheetFooter class="mt-0 shrink-0 flex-row items-center justify-end gap-2 border-t border-border/40 bg-muted/20 px-6 py-3">
        <Button
          variant="outline"
          size="sm"
          onclick={() => (open = false)}
          disabled={isGenerating}
          class="h-9 px-4 text-xs font-semibold"
        >
          {m.common_action_cancel()}
        </Button>
        <Button
          variant="default"
          size="sm"
          onclick={onExecute}
          disabled={isGenerating}
          class="h-9 px-4 text-xs font-semibold cursor-pointer"
        >
          {isGenerating ? m.operations_ui_report_generating() : m.operations_ui_start_generate_preview()}
        </Button>
      </SheetFooter>
    </SheetContent>
  {/if}
</Sheet>
