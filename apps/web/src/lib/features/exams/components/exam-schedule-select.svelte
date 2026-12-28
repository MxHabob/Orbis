<script module lang="ts">
import { formatDate } from "#lib/core/i18n";
import type {
  ExamScheduleDto,
  SectionDto,
  SectionSubjectDto,
  SubjectDto,
} from "#lib/api";

export function formatExamScheduleParts(
  s: ExamScheduleDto,
  maps: {
    ssMap: ReadonlyMap<string, SectionSubjectDto>;
    subjectMap: ReadonlyMap<string, SubjectDto>;
    sectionMap: ReadonlyMap<string, SectionDto>;
    isAr: boolean;
  },
): { subName: string; secName: string } {
  const ss = s.section_subject_id
    ? maps.ssMap.get(s.section_subject_id)
    : undefined;
  const sub = maps.subjectMap.get(s.subject_id ?? ss?.subject_id ?? "");
  const sec = maps.sectionMap.get(s.section_id ?? ss?.section_id ?? "");

  const subName = sub ? (maps.isAr ? sub.name_ar || sub.name : sub.name) : "";
  const secName = sec ? (maps.isAr ? sec.name_ar || sec.name : sec.name) : "";
  return { subName, secName };
}

export function formatExamScheduleLabel(
  s: ExamScheduleDto,
  maps: {
    ssMap: ReadonlyMap<string, SectionSubjectDto>;
    subjectMap: ReadonlyMap<string, SubjectDto>;
    sectionMap: ReadonlyMap<string, SectionDto>;
    isAr: boolean;
  },
): string {
  const { subName, secName } = formatExamScheduleParts(s, maps);
  const base = [subName, secName].filter(Boolean).join(" — ");
  if (base) return base;
  const timeStr = s.start_time ? s.start_time.slice(0, 5) : "";
  return timeStr
    ? `${formatDate(s.exam_date)} (${timeStr})`
    : formatDate(s.exam_date);
}

export function formatExamScheduleSubtitle(
  s: ExamScheduleDto,
  maps: {
    ssMap: ReadonlyMap<string, SectionSubjectDto>;
    subjectMap: ReadonlyMap<string, SubjectDto>;
    sectionMap: ReadonlyMap<string, SectionDto>;
    isAr: boolean;
  },
): string | undefined {
  const { subName, secName } = formatExamScheduleParts(s, maps);
  if (!subName && !secName) return undefined;
  const start = s.start_time ? s.start_time.slice(0, 5) : "";
  const end = s.end_time ? s.end_time.slice(0, 5) : "";
  const timePart = start && end ? `${start}–${end}` : start;
  return timePart
    ? `${formatDate(s.exam_date)} · ${timePart}`
    : formatDate(s.exam_date);
}
</script>

<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import SearchableSelect from "#lib/shared/components/searchable-select.svelte";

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
const labelMaps = $derived({ ssMap, subjectMap, sectionMap, isAr });

function formatScheduleLabel(s: ExamScheduleDto): string {
  return formatExamScheduleLabel(s, labelMaps);
}

function formatScheduleSubtitle(s: ExamScheduleDto): string | undefined {
  return formatExamScheduleSubtitle(s, labelMaps);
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
