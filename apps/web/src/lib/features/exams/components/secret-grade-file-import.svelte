<script lang="ts">
import {
  api,
  extractErrorMessage,
  type AssessmentComponent,
  type ExamScheduleDto,
  type GradeImportDto,
  type SectionSubjectDto,
  type SubjectDto,
} from "$lib/api";
import { getLocale } from "$lib/paraglide/runtime";
import { toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";

let {
  schedules,
  sectionSubjects,
  subjects,
  canWrite,
  canApprove,
  onCommitted,
}: {
  schedules: ExamScheduleDto[];
  sectionSubjects: SectionSubjectDto[];
  subjects: SubjectDto[];
  canWrite: boolean;
  canApprove: boolean;
  onCommitted: () => void | Promise<void>;
} = $props();

let scheduleId = $state("");
let componentCode = $state("");
let availableComponents = $state<AssessmentComponent[]>([]);
let file = $state<File | null>(null);
let jobId = $state("");
let preview = $state<GradeImportDto | null>(null);
let busy = $state(false);
const arabic = $derived(getLocale() === "ar");
const sectionSubjectById = $derived(
  new Map(sectionSubjects.map((entry) => [entry.id, entry])),
);
const subjectById = $derived(
  new Map(subjects.map((entry) => [entry.id, entry])),
);
const schedule = $derived(schedules.find((item) => item.id === scheduleId));
const offering = $derived(
  schedule ? sectionSubjectById.get(schedule.section_subject_id) : undefined,
);
const schemeId = $derived(offering?.scheme_id ?? null);
let schemesPromise: ReturnType<typeof api.listAssessmentSchemes> | null = null;

$effect(() => {
  if (!schedules.some((item) => item.id === scheduleId)) {
    scheduleId = schedules[0]?.id ?? "";
    preview = null;
  }
});

$effect(() => {
  const currentSchemeId = schemeId;
  let active = true;
  availableComponents = [];
  componentCode = "";
  if (offering) {
    schemesPromise ??= api.listAssessmentSchemes();
    void schemesPromise.then((schemes) => {
      if (!active) return;
      const scheme = schemes.find((item) => item.id === currentSchemeId)
        ?? (!currentSchemeId ? schemes.find((item) => item.is_default) : undefined);
      availableComponents = scheme?.components ?? [];
      componentCode = availableComponents[0]?.code ?? "";
    }).catch((error) => {
      schemesPromise = null;
      if (active) toast.error(extractErrorMessage(error));
    });
  }
  return () => { active = false; };
});

function scheduleLabel(item: ExamScheduleDto): string {
  const assignment = sectionSubjectById.get(item.section_subject_id);
  const subject = assignment ? subjectById.get(assignment.subject_id) : undefined;
  return `${arabic ? subject?.name_ar || subject?.name || item.id : subject?.name || item.id} · ${item.exam_date}`;
}

const selectedScheduleLabel = $derived(
  schedule ? scheduleLabel(schedule) : arabic ? "اختر جدول الاختبار" : "Select schedule",
);
const selectedComponentLabel = $derived.by(() => {
  const comp = availableComponents.find((c) => c.code === componentCode);
  if (!comp) return componentCode || (arabic ? "اختر المكوّن" : "Select component");
  return arabic ? comp.nameAr || comp.name : comp.name;
});

async function stage() {
  if (!file || !scheduleId || !componentCode || busy || !canWrite) return;
  busy = true;
  try {
    const result = await api.previewSecretGradeImportFile(scheduleId, {
      file,
      component_code: componentCode,
    });
    preview = result;
    jobId = result.job.id;
  } catch (error) {
    toast.error(extractErrorMessage(error));
  } finally {
    busy = false;
  }
}

async function loadJob() {
  if (!jobId.trim() || busy) return;
  busy = true;
  try {
    const result = await api.getGradeImport(jobId.trim());
    if (!result.job.is_secret_marking || !schedules.some((item) => item.id === result.job.secret_schedule_id)) {
      throw new Error(arabic ? "عملية الرصد لا تخص هذه الدورة" : "This import does not belong to this exam session");
    }
    preview = result;
    scheduleId = result.job.secret_schedule_id ?? "";
  } catch (error) {
    toast.error(extractErrorMessage(error));
  } finally {
    busy = false;
  }
}

async function copyJobId() {
  if (!jobId.trim()) return;
  try {
    await navigator.clipboard.writeText(jobId.trim());
    toast.success(arabic ? "تم نسخ معرّف العملية" : "Import ID copied");
  } catch (error) {
    toast.error(extractErrorMessage(error));
  }
}

async function approve() {
  if (!preview || !canApprove || busy) return;
  busy = true;
  try {
    preview = await api.approveSecretGradeImport(preview.job.id);
    toast.success(arabic ? "تم اعتماد الرصد السري" : "Secret grades approved");
  } catch (error) {
    toast.error(extractErrorMessage(error));
  } finally {
    busy = false;
  }
}

async function commit() {
  if (!preview || !canWrite || busy) return;
  busy = true;
  try {
    const result = await api.commitGradeImport(preview.job.id);
    preview = await api.getGradeImport(result.job.id);
    toast.success(arabic ? `تم حفظ ${result.committed_count} درجة` : `Saved ${result.committed_count} grades`);
    await onCommitted();
  } catch (error) {
    toast.error(extractErrorMessage(error));
  } finally {
    busy = false;
  }
}
</script>

<section class="flex flex-col gap-4 rounded-md border border-border bg-card p-5" aria-label={arabic ? "الرصد السري" : "Secret grade marking"}>
  {#if canWrite}
    <div class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-[1fr_1fr_1fr_auto] lg:items-end">
      <div class="flex flex-col gap-1.5 text-xs">
        <span class="font-medium text-foreground">{arabic ? "جدول الاختبار" : "Exam schedule"}</span>
        <Select
          type="single"
          value={scheduleId}
          onValueChange={(value) => { scheduleId = value ?? ""; preview = null; }}
          disabled={busy}
        >
          <SelectTrigger class="h-9 w-full text-xs">
            {selectedScheduleLabel}
          </SelectTrigger>
          <SelectContent>
            {#each schedules as item (item.id)}
              <SelectItem value={item.id}>{scheduleLabel(item)}</SelectItem>
            {/each}
          </SelectContent>
        </Select>
      </div>

      <div class="flex flex-col gap-1.5 text-xs">
        <span class="font-medium text-foreground">{arabic ? "مكوّن التقييم" : "Assessment component"}</span>
        {#if availableComponents.length > 0}
          <Select
            type="single"
            value={componentCode}
            onValueChange={(value) => { componentCode = value ?? ""; preview = null; }}
            disabled={busy}
          >
            <SelectTrigger class="h-9 w-full text-xs">
              {selectedComponentLabel}
            </SelectTrigger>
            <SelectContent>
              {#each availableComponents as component (component.code)}
                <SelectItem value={component.code}>
                  {arabic ? component.nameAr || component.name : component.name}
                </SelectItem>
              {/each}
            </SelectContent>
          </Select>
        {:else}
          <Input class="h-9 text-xs" bind:value={componentCode} oninput={() => (preview = null)} disabled={busy} placeholder="final_exam" />
        {/if}
      </div>

      <label class="flex flex-col gap-1.5 text-xs">
        <span class="font-medium text-foreground">{arabic ? "ملف CSV أو XLSX أو JSON" : "CSV, XLSX, or JSON file"}</span>
        <input
          type="file"
          accept=".csv,.xlsx,.json"
          class="h-9 w-full cursor-pointer rounded-md border border-border bg-background px-2.5 py-1.5 text-xs text-foreground file:me-2 file:border-0 file:bg-transparent file:text-xs file:font-medium"
          onchange={(event) => { file = event.currentTarget.files?.[0] ?? null; preview = null; }}
          disabled={busy}
        />
      </label>

      <Button size="sm" class="h-9" onclick={stage} disabled={busy || !file || !scheduleId || !componentCode}>
        {arabic ? "معاينة الرصد" : "Preview secret grades"}
      </Button>
    </div>
  {/if}

  <div class="flex flex-wrap items-end gap-2 border-t border-border pt-4">
    <label class="flex min-w-64 flex-1 flex-col gap-1.5 text-xs sm:max-w-xs">
      <span class="font-medium text-foreground">{arabic ? "معرّف عملية الرصد" : "Import job ID"}</span>
      <Input class="h-9 font-mono text-xs" bind:value={jobId} oninput={() => (preview = null)} disabled={busy} />
    </label>
    <Button variant="outline" size="sm" class="h-9" onclick={loadJob} disabled={busy || !jobId.trim()}>
      {arabic ? "فتح العملية" : "Open import"}
    </Button>
    <Button variant="outline" size="sm" class="h-9" onclick={copyJobId} disabled={!jobId.trim()}>
      {arabic ? "نسخ المعرّف" : "Copy ID"}
    </Button>
  </div>

  {#if preview}
    <div class="flex flex-col gap-3 border-t border-border pt-4 text-xs">
      <div class="flex flex-wrap items-center gap-3 text-foreground">
        <span>{arabic ? "الحالة" : "Status"}: <strong class="font-mono">{preview.job.status}</strong></span>
        <span>{arabic ? "صالحة" : "Valid"}: <strong class="font-mono text-success">{preview.job.valid_count}</strong></span>
        <span>{arabic ? "مرفوضة" : "Rejected"}: <strong class="font-mono text-destructive">{preview.job.rejected_count}</strong></span>
      </div>

      {#if preview.job.rejected_count > 0}
        <div class="max-h-48 overflow-auto rounded-md border border-border bg-background p-3" role="alert">
          {#each preview.rows.filter((row) => row.errors.length > 0) as row (row.row_number)}
            <p class="py-0.5 text-destructive">{arabic ? "الصف" : "Row"} {row.row_number} ({row.student_number}): {row.errors.join("، ")}</p>
          {/each}
        </div>
      {/if}

      {#if preview.job.status === "staged" && preview.job.rejected_count === 0 && canApprove}
        <div>
          <Button size="sm" onclick={approve} disabled={busy}>{arabic ? "اعتماد الرصد" : "Approve import"}</Button>
        </div>
      {:else if preview.job.status === "approved" && canWrite}
        <div>
          <Button size="sm" onclick={commit} disabled={busy}>{arabic ? "حفظ الدرجات" : "Commit grades"}</Button>
        </div>
      {/if}
    </div>
  {/if}
</section>
