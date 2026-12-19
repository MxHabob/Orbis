<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import { Card } from "@orbis/ui/card";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Badge } from "@orbis/ui/badge";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { OrbisGrid, type OrbisColumnDef } from "@orbis/svelte-grid";
import { CheckCircle, Info, ShieldCheck } from "@orbis/icons";
import { toast } from "@orbis/ui";
import type {
  ExamScheduleDto,
  ExamSessionDto,
  SectionDto,
  SectionSubjectDto,
  SubjectDto,
} from "#lib/api";
import ExamScheduleSelect from "./exam-schedule-select.svelte";
import {
  createControlReconciliationQuery,
  createApproveControlGradesMutation,
  createRecordExamCustodyMutation,
  createExamCustodyQuery,
} from "../queries";

let {
  session,
  schedules = [],
  sectionSubjects = [],
  subjects = [],
  sections = [],
  canApprove = true,
}: {
  session: ExamSessionDto;
  schedules?: ExamScheduleDto[];
  sectionSubjects?: SectionSubjectDto[];
  subjects?: SubjectDto[];
  sections?: SectionDto[];
  canApprove?: boolean;
} = $props();

const isAr = $derived(getLocale() === "ar");
const reconQuery = createControlReconciliationQuery(() => session.id);
const custodyQuery = createExamCustodyQuery(() => session.id);
const approveMut = createApproveControlGradesMutation();
const custodyMut = createRecordExamCustodyMutation();

let discrepancyNotes = $state("");
let custodyScheduleId = $state("");
let custodyEventType = $state<
  "envelope_open" | "envelope_close" | "control_receive" | "grading_handover"
>("envelope_close");
let custodyEnvelopeCode = $state("");
let custodyPaperCount = $state(0);
let custodyAbsentCount = $state(0);

const effectiveScheduleId = $derived(
  custodyScheduleId || schedules[0]?.id || "",
);
const summary = $derived(reconQuery.data);
const custodyLogs = $derived(custodyQuery.data ?? []);

const reconRows = $derived(
  (summary?.schedules ?? []).map((row, idx) => ({
    ...row,
    id: `${row.exam_schedule_id ?? row.exam_date}-${idx}`,
  })),
);

const reconColumns = $derived<OrbisColumnDef[]>([
  {
    id: "exam_date",
    header: m.exams_audit_col_date(),
    accessor: (row) => row.exam_date,
    width: 140,
  },
  {
    id: "total_candidates",
    header: m.exams_audit_col_candidates(),
    accessor: (row) => row.total_candidates,
    width: 110,
    align: "center",
  },
  {
    id: "present_count",
    header: m.exams_audit_col_present(),
    accessor: (row) => row.present_count,
    width: 100,
    align: "center",
  },
  {
    id: "absent_count",
    header: m.exams_audit_col_absent(),
    accessor: (row) => row.absent_count,
    width: 100,
    align: "center",
  },
  {
    id: "custody_paper_count",
    header: m.exams_audit_col_papers(),
    accessor: (row) => row.custody_paper_count,
    width: 115,
    align: "center",
  },
  {
    id: "graded_count",
    header: m.exams_audit_col_graded(),
    accessor: (row) => row.graded_count,
    width: 100,
    align: "center",
  },
  {
    id: "passed_count",
    header: m.exams_audit_col_passed(),
    accessor: (row) => row.passed_count,
    width: 100,
    align: "center",
  },
  {
    id: "failed_count",
    header: m.exams_audit_col_failed(),
    accessor: (row) => row.failed_count,
    width: 100,
    align: "center",
  },
]);

function eventLabel(ev: string): string {
  switch (ev) {
    case "envelope_open":
      return m.exams_custody_envelope_open();
    case "envelope_close":
      return m.exams_custody_envelope_close();
    case "control_receive":
      return m.exams_custody_control_receive();
    case "grading_handover":
      return m.exams_custody_grading_handover();
    default:
      return ev;
  }
}

async function handleApprove() {
  try {
    await approveMut.mutateAsync({
      sessionId: session.id,
      data: { discrepancy_notes: discrepancyNotes.trim() || undefined },
    });
    toast.success(m.exams_audit_approved_toast());
  } catch (e: any) {
    toast.error(e?.message ?? "Approval failed");
  }
}

async function handleRecordCustody() {
  if (!effectiveScheduleId) return;
  try {
    await custodyMut.mutateAsync({
      exam_session_id: session.id,
      exam_schedule_id: effectiveScheduleId,
      event_type: custodyEventType,
      envelope_code: custodyEnvelopeCode.trim() || undefined,
      paper_count: Number(custodyPaperCount) || 0,
      absent_count: Number(custodyAbsentCount) || 0,
    });
    custodyEnvelopeCode = "";
    toast.success(m.exams_custody_recorded_toast());
  } catch (e: any) {
    toast.error(e?.message ?? "Failed to record custody");
  }
}
</script>

<div class="space-y-4 p-4">
  <div class="flex flex-wrap items-center justify-between gap-3">
    <h2 class="text-base font-semibold text-foreground">{m.exams_audit_title()}</h2>
    {#if summary?.is_approved}
      <Badge class="gap-1 bg-success text-success-foreground">
        <CheckCircle size={13} />
        {m.exams_audit_approved_badge()}
      </Badge>
    {/if}
  </div>

  {#if summary}
    {#if summary.discrepancies.length > 0}
      <div class="space-y-1.5 rounded-md border border-warning/40 bg-warning/10 p-3">
        {#each summary.discrepancies as d}
          <div class="flex items-center gap-2 text-xs font-medium text-warning">
            <Info size={14} />
            <span>{d}</span>
          </div>
        {/each}
      </div>
    {/if}

    <Card class="overflow-hidden">
      <div class="h-64 w-full">
        <OrbisGrid
          columns={reconColumns}
          source={reconRows}
          rowIdKey="id"
          height="100%"
          rowSize={36}
          headerRowSize={34}
          rtl={isAr}
          readonly
          fixedRows
          toolbar={false}
        />
      </div>
    </Card>
  {/if}

  <Card class="p-4 space-y-3">
    <h3 class="text-sm font-medium text-foreground">
      {m.exams_custody_title()}
    </h3>
    <div class="grid grid-cols-1 gap-2 sm:grid-cols-6 items-end">
      <div class="sm:col-span-2">
        <ExamScheduleSelect
          {schedules}
          {sectionSubjects}
          {subjects}
          {sections}
          value={effectiveScheduleId}
          onchange={(v) => (custodyScheduleId = v)}
        />
      </div>
      <div>
        <Select type="single" bind:value={custodyEventType}>
          <SelectTrigger class="h-8 text-xs">
            {eventLabel(custodyEventType)}
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="envelope_open">{eventLabel("envelope_open")}</SelectItem>
            <SelectItem value="envelope_close">{eventLabel("envelope_close")}</SelectItem>
            <SelectItem value="control_receive">{eventLabel("control_receive")}</SelectItem>
            <SelectItem value="grading_handover">{eventLabel("grading_handover")}</SelectItem>
          </SelectContent>
        </Select>
      </div>
      <Input class="h-8" placeholder={m.exams_custody_envelope_placeholder()} bind:value={custodyEnvelopeCode} />
      <Input class="h-8" type="number" min={0} placeholder={m.exams_custody_papers_placeholder()} bind:value={custodyPaperCount} />
      <Button type="button" size="sm" onclick={handleRecordCustody} disabled={custodyMut.isPending}>
        {m.exams_custody_record_btn()}
      </Button>
    </div>

    {#if custodyLogs.length > 0}
      <div class="divide-y divide-border rounded-md border border-border text-xs">
        {#each custodyLogs.slice(0, 8) as log}
          <div class="flex items-center justify-between px-3 py-1.5">
            <span>{eventLabel(log.event_type)} {log.envelope_code ? `(${log.envelope_code})` : ""}</span>
            <span class="text-muted-foreground">
              {m.exams_custody_papers_label()} {log.paper_count} | {m.exams_custody_absent_label()} {log.absent_count}
            </span>
          </div>
        {/each}
      </div>
    {/if}
  </Card>

  {#if canApprove && !summary?.is_approved}
    <Card class="p-4 space-y-3">
      <h3 class="text-sm font-medium text-foreground">
        {m.exams_audit_final_title()}
      </h3>
      <Input
        placeholder={m.exams_audit_notes_placeholder()}
        bind:value={discrepancyNotes}
      />
      <Button type="button" onclick={handleApprove} disabled={approveMut.isPending}>
        <ShieldCheck size={15} class="me-1.5" />
        {m.exams_audit_approve()}
      </Button>
    </Card>
  {/if}
</div>
