<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { getLocale } from "$lib/paraglide/runtime";
import { formatDate } from "$lib/core/i18n";
import SearchableSelect from "$lib/shared/components/searchable-select.svelte";
import type {
  ExamScheduleDto,
  SectionDto,
  SectionSubjectDto,
  SubjectDto,
} from "$lib/api";

let {
  schedules,
  value = $bindable(""),
  sectionSubjects = [],
  subjects = [],
  sections = [],
  id,
  disabled = false,
  size = "sm",
  placeholder,
  searchPlaceholder,
  includeAllOption = false,
  allLabel,
  class: className = "h-8 w-full text-xs",
  onchange,
}: {
  schedules: ExamScheduleDto[];
  value?: string;
  sectionSubjects?: SectionSubjectDto[];
  subjects?: SubjectDto[];
  sections?: SectionDto[];
  id?: string;
  disabled?: boolean;
  size?: "sm" | "default";
  placeholder?: string;
  searchPlaceholder?: string;
  includeAllOption?: boolean;
  allLabel?: string;
  class?: string;
  onchange?: (val: string) => void;
} = $props();

const isAr = $derived(getLocale() === "ar");
const ssMap = $derived(new Map(sectionSubjects.map((s) => [s.id, s])));
const subjectMap = $derived(new Map(subjects.map((s) => [s.id, s])));
const sectionMap = $derived(new Map(sections.map((s) => [s.id, s])));

function getSubjectAndSection(s: ExamScheduleDto): {
  subName: string;
  secName: string;
} {
  const ss = s.section_subject_id ? ssMap.get(s.section_subject_id) : undefined;
  const sub = ss ? subjectMap.get(ss.subject_id) : undefined;
  const sec = ss ? sectionMap.get(ss.section_id) : undefined;

  const subName = sub ? (isAr ? sub.name_ar || sub.name : sub.name) : "";
  const secName = sec ? (isAr ? sec.name_ar || sec.name : sec.name) : "";
  return { subName, secName };
}

function formatScheduleLabel(s: ExamScheduleDto): string {
  const { subName, secName } = getSubjectAndSection(s);
  const base = [subName, secName].filter(Boolean).join(" — ");
  if (base) return base;
  const timeStr = s.start_time ? s.start_time.slice(0, 5) : "";
  return timeStr
    ? `${formatDate(s.exam_date)} (${timeStr})`
    : formatDate(s.exam_date);
}

function formatScheduleSubtitle(s: ExamScheduleDto): string | undefined {
  const { subName, secName } = getSubjectAndSection(s);
  if (!subName && !secName) return undefined;
  const start = s.start_time ? s.start_time.slice(0, 5) : "";
  const end = s.end_time ? s.end_time.slice(0, 5) : "";
  const timePart = start && end ? `${start}–${end}` : start;
  return timePart
    ? `${formatDate(s.exam_date)} · ${timePart}`
    : formatDate(s.exam_date);
}
</script>

<SearchableSelect
  value={value || null}
  items={schedules}
  {id}
  {disabled}
  {size}
  placeholder={placeholder ?? m.exams_select_schedule_placeholder()}
  searchPlaceholder={searchPlaceholder ?? m.exams_select_schedule_search()}
  emptyText={m.exams_schedules_empty()}
  showAllOption={includeAllOption}
  allOptionLabel={allLabel ?? m.exams_select_schedule_all()}
  class={className}
  getItemValue={(s) => s.id}
  getItemLabel={formatScheduleLabel}
  getItemSubtitle={formatScheduleSubtitle}
  onchange={(next) => {
    const str = next ?? "";
    value = str;
    onchange?.(str);
  }}
/>
