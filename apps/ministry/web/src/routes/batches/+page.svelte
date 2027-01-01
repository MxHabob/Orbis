<script lang="ts">
import { toast } from "@orbis/ui";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Card } from "@orbis/ui/card";
import { Input } from "@orbis/ui/input";
import { OrbisGrid, type OrbisColumnDef } from "@orbis/svelte-grid";
import { ArrowUpTray, Check, Download, Search, XMark } from "@orbis/icons";
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import { ministryApi } from "#lib/api/ministry";
import { useMinistryOffice } from "#lib/features/ministry/office-state.svelte";

const office = useMinistryOffice();
let statusFilter = $state<"all" | "pending" | "approved" | "rejected">("all");
let searchQuery = $state("");
let isForwarding = $state(false);

const isApprovedStatus = (s: string) =>
  s === "approved" || s === "office_approved";

async function handleForwardUpstream(batchId: string) {
  if (isForwarding) return;
  isForwarding = true;
  try {
    const res = await ministryApi.forwardUpstream(batchId);
    await office.openBatch(batchId);
    await office.loadAll();
    if (res.ok) {
      toast.success(m.ministry_upstream_synced_toast());
    } else {
      toast.info(m.ministry_upstream_queued_toast());
    }
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err));
  } finally {
    isForwarding = false;
  }
}

async function handleExportUpstream(batchId: string) {
  try {
    const res = await ministryApi.exportUpstreamBundle(batchId);
    const bin = atob(res.zip_base64);
    const bytes = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
    const blob = new Blob([bytes], { type: "application/zip" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = res.filename;
    a.click();
    URL.revokeObjectURL(url);
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err));
  }
}

const filteredBatches = $derived(
  office.batches.filter((b) => {
    if (statusFilter === "approved" && !isApprovedStatus(b.status))
      return false;
    if (statusFilter === "rejected" && b.status !== "rejected") return false;
    if (
      statusFilter === "pending" &&
      (isApprovedStatus(b.status) || b.status === "rejected")
    )
      return false;
    const q = searchQuery.trim().toLowerCase();
    if (!q) return true;
    return (
      b.school_name_ar.toLowerCase().includes(q) ||
      b.school_code.toLowerCase().includes(q) ||
      (b.source_office_name_ar ?? "").toLowerCase().includes(q) ||
      b.period_name.toLowerCase().includes(q)
    );
  }),
);

const gradeColumns: OrbisColumnDef[] = [
  {
    id: "student_number",
    prop: "student_number",
    header: m.ministry_col_student_no(),
    name: "ID",
    width: 120,
    readonly: true,
    cellClass: "font-mono",
  },
  {
    id: "student_name_ar",
    prop: "student_name_ar",
    header: m.ministry_col_student(),
    name: "Student",
    width: 220,
    readonly: true,
    cellClass: "font-medium",
  },
  {
    id: "section_name",
    prop: "section_name",
    header: m.ministry_col_section(),
    name: "Section",
    width: 130,
    readonly: true,
  },
  {
    id: "subject_name",
    prop: "subject_name",
    header: m.ministry_col_subject(),
    name: "Subject",
    width: 150,
    readonly: true,
  },
  {
    id: "score",
    prop: "score",
    header: m.ministry_col_score(),
    name: "Score",
    width: 100,
    type: "number",
    align: "center",
    readonly: true,
  },
];
</script>

<div class="flex h-full w-full flex-col gap-4 overflow-hidden p-4 sm:p-6">
  <h1 class="shrink-0 text-xl font-semibold text-foreground">
    {m.ministry_batches_title()}
  </h1>

  <div class="grid min-h-0 flex-1 grid-cols-1 gap-4 lg:grid-cols-12">
    <Card class="flex min-h-0 flex-col gap-3 p-3 lg:col-span-4">
      <div class="relative">
        <Search class="pointer-events-none absolute top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground ltr:left-2.5 rtl:right-2.5" />
        <Input
          bind:value={searchQuery}
          placeholder={m.ministry_search_batches_placeholder()}
          class="h-8 text-xs ltr:pl-8 rtl:pr-8"
        />
      </div>

      <div class="flex flex-wrap gap-1">
        {#each [
          ["all", m.ministry_filter_all()],
          ["pending", m.ministry_filter_pending()],
          ["approved", m.ministry_filter_approved()],
          ["rejected", m.ministry_filter_rejected()],
        ] as [id, label]}
          <button
            type="button"
            onclick={() => (statusFilter = id as typeof statusFilter)}
            class="rounded-md border px-2.5 py-1 text-[11px] font-medium transition-colors {statusFilter === id
              ? 'border-primary bg-primary text-primary-foreground'
              : 'border-border bg-muted/40 text-muted-foreground hover:bg-muted'}"
          >
            {label}
          </button>
        {/each}
      </div>

      <div class="flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto">
        {#if filteredBatches.length === 0}
          <p class="py-12 text-center text-xs text-muted-foreground">{m.ministry_no_batches_yet()}</p>
        {:else}
          {#each filteredBatches as b (b.id)}
            <button
              type="button"
              onclick={() => office.openBatch(b.id)}
              class="rounded-md border p-3 text-start transition-colors {office.selectedDetails?.batch.id === b.id
                ? 'border-primary bg-primary/5'
                : 'border-border bg-card hover:bg-muted/40'}"
            >
              <div class="flex items-center justify-between gap-2">
                <span class="truncate text-xs font-semibold text-foreground">{b.school_name_ar}</span>
                <Badge
                  variant={isApprovedStatus(b.status)
                    ? "default"
                    : b.status === "rejected"
                      ? "destructive"
                      : "secondary"}
                >
                  {b.status === "office_approved"
                    ? m.ministry_status_office_approved()
                    : b.status === "approved"
                      ? m.ministry_filter_approved()
                      : b.status === "rejected"
                        ? m.ministry_filter_rejected()
                        : m.ministry_filter_pending()}
                </Badge>
              </div>
              <p class="mt-1 text-[11px] text-muted-foreground">
                {#if b.source_office_name_ar}
                  {b.source_office_name_ar} •
                {/if}
                {b.period_name} • {b.grades_count} • {b.reports_count}
              </p>
            </button>
          {/each}
        {/if}
      </div>
    </Card>

    <Card class="flex min-h-0 flex-col gap-3 p-4 lg:col-span-8">
      {#if !office.selectedDetails}
        <div class="flex flex-1 items-center justify-center text-xs text-muted-foreground">
          {m.ministry_select_batch_prompt()}
        </div>
      {:else}
        <div class="flex flex-wrap items-center justify-between gap-3 border-b border-border pb-3">
          <div>
            <h2 class="text-sm font-bold text-foreground">{office.selectedDetails.batch.school_name_ar}</h2>
            <p class="text-[11px] text-muted-foreground">
              {office.selectedDetails.batch.period_name} • {m.ministry_verification_hash()}:
              <span class="font-mono">{office.selectedDetails.batch.payload_hash.slice(0, 16)}...</span>
            </p>
          </div>
          <div class="flex flex-wrap items-center gap-2">
            {#if isApprovedStatus(office.selectedDetails.batch.status)}
              {#if office.settings.upstream_url}
                <Button
                  variant="outline"
                  size="sm"
                  disabled={isForwarding}
                  onclick={() => void handleForwardUpstream(office.selectedDetails!.batch.id)}
                >
                  <ArrowUpTray size={13} />
                  {m.ministry_forward_upstream_btn()}
                </Button>
              {/if}
              <Button
                variant="outline"
                size="sm"
                onclick={() => void handleExportUpstream(office.selectedDetails!.batch.id)}
              >
                <Download size={13} />
                {m.ministry_export_upstream_btn()}
              </Button>
            {/if}
            <Button variant="outline" size="sm" onclick={() => office.reviewBatch("rejected")}>
              <XMark size={13} />
              {m.ministry_reject_batch()}
            </Button>
            <Button variant="lime" size="sm" onclick={() => office.reviewBatch("approved")}>
              <Check size={13} />
              {m.ministry_approve_batch()}
            </Button>
          </div>
        </div>

        <Input
          bind:value={office.reviewNotes}
          placeholder={m.ministry_review_notes_placeholder()}
          class="h-8 text-xs"
        />

        {#if office.selectedDetails.reports.length > 0}
          <div class="flex flex-wrap items-center gap-2">
            <span class="text-xs font-medium text-muted-foreground">{m.ministry_attached_reports()}:</span>
            {#each office.selectedDetails.reports as rep (rep.id)}
              <Button variant="outline" size="sm" onclick={() => office.downloadReportPdf(rep)}>
                <Download size={12} />
                {rep.title_ar}
              </Button>
            {/each}
          </div>
        {/if}

        <div class="min-h-0 flex-1 w-full overflow-hidden">
          <OrbisGrid
            source={office.selectedDetails.grades}
            columns={gradeColumns}
            toolbar={false}
            rtl={getLocale() === "ar"}
            readonly
          />
        </div>
      {/if}
    </Card>
  </div>
</div>
