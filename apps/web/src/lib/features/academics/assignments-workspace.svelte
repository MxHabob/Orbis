<!--
  @component AssignmentsWorkspace
  Canonical Teacher-Subject Assignment Management workspace.
  Supports standalone page usage (/[orgId]/academics/assignments) and embedded mode inside the Year Planner.
-->
<script lang="ts">
import { untrack } from "svelte";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import { createQuery, useQueryClient } from "@tanstack/svelte-query";
import {
  api,
  extractErrorMessage,
  queryKeys,
  type BatchUpdateSectionSubjectsRequest,
  type SectionSubjectDto,
} from "$lib/api";
import { l } from "$lib/core/i18n";
import { createAllEmployeesQuery } from "$lib/features/employees/queries";
import * as m from "$lib/paraglide/messages";
import { localizeHref } from "$lib/paraglide/runtime";
import SearchableSelect from "$lib/shared/components/searchable-select.svelte";
import SearchableMultiFilter, {
  type SearchableMultiFilterGroup,
} from "$lib/shared/components/searchable-multi-filter.svelte";
import SplitActionMenu, {
  type SplitActionItem,
} from "$lib/shared/components/split-action-menu.svelte";
import { academicContext, authStore, uiStore } from "$lib/stores";
import { confirmStore } from "$lib/stores/confirm.svelte";
import {
  AdjustmentsHorizontal,
  BookOpen,
  Calendar,
  DocumentDuplicate,
  Refresh,
  Search,
  Trash,
  UserBadgeCheck,
  UserMinus,
  UserPlus,
  XMark,
} from "@orbis/icons";
import { toast } from "@orbis/ui";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import {
  Card,
  CardAction,
  CardContent,
  CardHeader,
  CardTitle,
} from "@orbis/ui/card";
import { Checkbox } from "@orbis/ui/checkbox";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@orbis/ui/dialog";
import { Input } from "@orbis/ui/input";
import { Skeleton } from "@orbis/ui/skeleton";
import AssignmentList from "./components/assignment-list.svelte";
import BulkAssignDialog from "./components/bulk-assign-dialog.svelte";
import SectionSubjectSheet from "./components/section-subject-sheet.svelte";
import {
  getTeacherDisplayName,
  getTeacherSubtitle,
} from "./components/teacher-select.svelte";
import { createAssessmentSchemesQuery } from "./queries-assessment";
import {
  createacademicCalendarsQuery,
  createClassesQuery,
  createPeriodsQuery,
  createSubjectsQuery,
} from "./queries";

type BulkScope = "selected" | "unassigned" | "filtered";
type StatusFilter = "all" | "assigned" | "unassigned" | "inactive";

interface Props {
  orgId: string;
  embedded?: boolean;
  selectedYearId?: string;
  selectedPeriodId?: string;
  selectedSectionId?: string;
}

let {
  orgId,
  embedded = false,
  selectedYearId = $bindable(""),
  selectedPeriodId = $bindable(""),
  selectedSectionId = $bindable("all"),
}: Props = $props();

const queryClient = useQueryClient();

// Initialize from URL query parameters or saved UI preferences when standalone
let initializedScopeKey = $state("");
$effect(() => {
  if (embedded) return;
  const userId = authStore.userId;
  if (!userId || !orgId) return;
  const scopeKey = `${userId}:${orgId}`;
  if (initializedScopeKey === scopeKey) return;
  initializedScopeKey = scopeKey;
  const scope = { userId, organizationId: orgId };

  const qpYear = page.url.searchParams.get("yearId");
  const qpPeriod = page.url.searchParams.get("periodId");
  const qpSection = page.url.searchParams.get("sectionId");

  const savedYear = untrack(() =>
    uiStore.getPreference(
      scope,
      "assignments.selectedYearId",
      "",
      (v): v is string => typeof v === "string",
    ),
  );
  const savedPeriod = untrack(() =>
    uiStore.getPreference(
      scope,
      "assignments.selectedPeriodId",
      "",
      (v): v is string => typeof v === "string",
    ),
  );
  const savedSection = untrack(() =>
    uiStore.getPreference(
      scope,
      "assignments.selectedSectionId",
      "all",
      (v): v is string => typeof v === "string",
    ),
  );

  if (qpYear) selectedYearId = qpYear;
  else if (!selectedYearId && savedYear) selectedYearId = savedYear;

  if (qpPeriod) selectedPeriodId = qpPeriod;
  else if (!selectedPeriodId && savedPeriod) selectedPeriodId = savedPeriod;

  if (qpSection) selectedSectionId = qpSection;
  else if (selectedSectionId === "all" && savedSection)
    selectedSectionId = savedSection;
});

$effect(() => {
  if (embedded) return;
  const userId = authStore.userId;
  if (!userId || !orgId || initializedScopeKey !== `${userId}:${orgId}`) {
    return;
  }
  const scope = { userId, organizationId: orgId };
  uiStore.setPreference(scope, "assignments.selectedYearId", selectedYearId);
  uiStore.setPreference(
    scope,
    "assignments.selectedPeriodId",
    selectedPeriodId,
  );
  uiStore.setPreference(
    scope,
    "assignments.selectedSectionId",
    selectedSectionId,
  );
});

// Filters & local selection state
let selectedFilterValues = $state<string[]>([]);
let statusFilter = $state<StatusFilter>("all");
let searchQuery = $state("");
let selectedAssignmentIds = $state<Set<string>>(new Set());
let quickBulkTeacherId = $state<string | null>(null);
let isBulkWorking = $state(false);

const selectedSectionIds = $derived(
  selectedFilterValues
    .filter((v) => v.startsWith("class:"))
    .map((v) => v.slice(6)),
);
const selectedSubjectIds = $derived(
  selectedFilterValues
    .filter((v) => v.startsWith("subject:"))
    .map((v) => v.slice(8)),
);
const selectedTeacherIds = $derived(
  selectedFilterValues
    .filter((v) => v.startsWith("teacher:"))
    .map((v) => v.slice(8)),
);

function toggleTeacherFilter(teacherId: string) {
  const token = `teacher:${teacherId}`;
  selectedFilterValues = selectedFilterValues.includes(token)
    ? selectedFilterValues.filter((v) => v !== token)
    : [...selectedFilterValues, token];
}

// Sheet & dialogs
let isAssignmentSheetOpen = $state(false);
let editingAssignment = $state<SectionSubjectDto | null>(null);

let isCopyPeriodDialogOpen = $state(false);
let copySourcePeriodId = $state("");
let copyIncludeTeachers = $state(true);
let isCopyingPeriod = $state(false);

let isBulkDialogOpen = $state(false);
let bulkInitialScope = $state<BulkScope | undefined>(undefined);

// Queries (using shared canonical query keys for instant cache hits)
const yearsQuery = createacademicCalendarsQuery(() => orgId);
const periodsQuery = createPeriodsQuery(() => orgId);
const classesQuery = createClassesQuery(() => orgId);
const subjectsQuery = createSubjectsQuery(() => orgId);

const schemesQuery = createAssessmentSchemesQuery(() => orgId);

const teachersQuery = createAllEmployeesQuery(
  () => orgId,
  () => ({ employee_type: "teacher", status: "active" }),
);

const years = $derived(yearsQuery.data ?? []);
const periods = $derived(periodsQuery.data ?? []);
const allClasses = $derived(classesQuery.data ?? []);
const subjects = $derived(subjectsQuery.data ?? []);
const schemes = $derived(schemesQuery.data ?? []);
const teachers = $derived(teachersQuery.data?.items ?? []);

const mappedSchemes = $derived(
  schemes.map((s) => ({
    id: s.id,
    name: s.name,
    name_ar: s.name_ar ?? undefined,
  })),
);

const effectiveYearId = $derived(
  (years.some((y) => y.id === selectedYearId) ? selectedYearId : "") ||
    periods.find((p) => p.id === selectedPeriodId)?.year_id ||
    academicContext.currentYear?.id ||
    years.find((y) => y.is_active)?.id ||
    years[0]?.id ||
    "",
);

const periodsForYear = $derived(
  periods.filter((p) => p.year_id === effectiveYearId),
);

const effectivePeriodId = $derived(
  periodsForYear.some((p) => p.id === selectedPeriodId)
    ? selectedPeriodId
    : periodsForYear.some((p) => p.id === academicContext.effectivePeriodId)
      ? academicContext.effectivePeriodId
      : (periodsForYear.find((p) => p.status === "active")?.id ??
        periodsForYear[0]?.id ??
        ""),
);

const activeYear = $derived(years.find((y) => y.id === effectiveYearId));
const activePeriod = $derived(periods.find((p) => p.id === effectivePeriodId));

const classesForPeriod = $derived(
  allClasses.filter(
    (c) =>
      c.is_active &&
      (!effectivePeriodId || !c.period_id || c.period_id === effectivePeriodId),
  ),
);

const sectionSubjectsQuery = createQuery(() => ({
  queryKey: ["all-class-subjects-matrix", orgId, effectivePeriodId],
  queryFn: () =>
    effectivePeriodId
      ? api.listSectionSubjects(undefined, effectivePeriodId)
      : Promise.resolve([]),
  enabled: !!orgId && !!effectivePeriodId,
  staleTime: 30 * 1000,
}));

const lessonsQuery = createQuery(() => ({
  queryKey: queryKeys.scheduling.lessons({ periodId: effectivePeriodId }),
  queryFn: () =>
    effectivePeriodId
      ? api.listScheduledLessons({ periodId: effectivePeriodId })
      : Promise.resolve([]),
  enabled: !!orgId && !!effectivePeriodId,
  staleTime: 30 * 1000,
}));

const allAssignments = $derived(sectionSubjectsQuery.data ?? []);
const lessons = $derived(lessonsQuery.data ?? []);

const isLoading = $derived(
  (!effectivePeriodId && (yearsQuery.isLoading || periodsQuery.isLoading)) ||
    (!!effectivePeriodId && sectionSubjectsQuery.isLoading),
);
const loadError = $derived(
  yearsQuery.error ||
    periodsQuery.error ||
    classesQuery.error ||
    subjectsQuery.error ||
    sectionSubjectsQuery.error,
);

// Index maps for O(1) lookups
const classById = $derived(new Map(allClasses.map((c) => [c.id, c])));
const classOrderIndex = $derived(
  new Map(allClasses.map((c, idx) => [c.id, idx])),
);
const subjectById = $derived(new Map(subjects.map((s) => [s.id, s])));
const subjectOrderIndex = $derived(
  new Map(subjects.map((s, idx) => [s.id, idx])),
);
const teachersById = $derived(
  new Map(teachers.map((t: any) => [String(t.id), t])),
);

const scheduledCountByAssignment = $derived.by(() => {
  const map = new Map<string, number>();
  for (const lesson of lessons) {
    map.set(
      lesson.section_subject_id,
      (map.get(lesson.section_subject_id) ?? 0) + 1,
    );
  }
  return map;
});

const activeAssignments = $derived(
  allAssignments.filter((item) => item.is_active),
);
const assignedCount = $derived(
  activeAssignments.filter((item) => Boolean(item.instructor_id)).length,
);
const unassignedCount = $derived(
  activeAssignments.filter((item) => !item.instructor_id).length,
);
const inactiveCount = $derived(
  allAssignments.filter((item) => !item.is_active).length,
);
const totalWeeklyHours = $derived(
  activeAssignments.reduce(
    (sum, item) => sum + Math.max(0, Number(item.weekly_hours) || 0),
    0,
  ),
);
const totalScheduledLessons = $derived(lessons.length);

// Ordered assignments following class order then backend subject sort_order
const orderedAssignments = $derived.by(() =>
  [...allAssignments].sort((a, b) => {
    const classDiff =
      (classOrderIndex.get(a.section_id) ?? Number.MAX_SAFE_INTEGER) -
      (classOrderIndex.get(b.section_id) ?? Number.MAX_SAFE_INTEGER);
    if (classDiff !== 0) return classDiff;
    const subjA = subjectById.get(a.subject_id);
    const subjB = subjectById.get(b.subject_id);
    const sortDiff =
      (subjA?.sort_order ?? subjectOrderIndex.get(a.subject_id) ?? 0) -
      (subjB?.sort_order ?? subjectOrderIndex.get(b.subject_id) ?? 0);
    if (sortDiff !== 0) return sortDiff;
    return getSubjectName(a.subject_id).localeCompare(
      getSubjectName(b.subject_id),
    );
  }),
);

// Pre-indexed search text for instant filtering
const searchTextById = $derived.by(() => {
  const map = new Map<string, string>();
  for (const item of orderedAssignments) {
    const text = [
      getClassName(item.section_id),
      getSubjectName(item.subject_id),
      subjectById.get(item.subject_id)?.code ?? "",
      getTeacherName(item.instructor_id),
      item.assistant_instructor_id
        ? getTeacherName(item.assistant_instructor_id)
        : "",
      item.substitute_instructor_id
        ? getTeacherName(item.substitute_instructor_id)
        : "",
    ]
      .join(" ")
      .toLocaleLowerCase();
    map.set(item.id, text);
  }
  return map;
});

const filterGroups = $derived<SearchableMultiFilterGroup[]>([
  {
    id: "classes",
    label: m.common_search_group_classes(),
    options: allClasses.map((c) => ({
      value: `class:${c.id}`,
      label: l(c.name_ar, c.name) || c.code || c.id,
    })),
  },
  {
    id: "subjects",
    label: m.common_search_group_subjects(),
    options: subjects.map((s) => ({
      value: `subject:${s.id}`,
      label: l(s.name_ar, s.name) || s.name || s.code || s.id,
    })),
  },
  {
    id: "teachers",
    label: m.academics_overview_kpi_total_teachers(),
    options: teachers.map((t) => ({
      value: `teacher:${t.id}`,
      label: getTeacherDisplayName(t),
    })),
  },
]);

const filteredAssignments = $derived.by(() => {
  const query = searchQuery.trim().toLocaleLowerCase();
  const classSet = new Set(
    selectedSectionId !== "all"
      ? [selectedSectionId, ...selectedSectionIds]
      : selectedSectionIds,
  );
  const subjectSet = new Set(selectedSubjectIds);
  const teacherSet = new Set(selectedTeacherIds);

  return orderedAssignments.filter((item) => {
    if (classSet.size > 0 && !classSet.has(item.section_id)) {
      return false;
    }
    if (subjectSet.size > 0 && !subjectSet.has(item.subject_id)) {
      return false;
    }
    if (
      teacherSet.size > 0 &&
      (!item.instructor_id || !teacherSet.has(item.instructor_id)) &&
      (!item.assistant_instructor_id ||
        !teacherSet.has(item.assistant_instructor_id)) &&
      (!item.substitute_instructor_id ||
        !teacherSet.has(item.substitute_instructor_id))
    ) {
      return false;
    }
    if (statusFilter === "inactive") {
      if (item.is_active) return false;
    } else {
      if (!item.is_active) return false;
      if (statusFilter === "assigned" && !item.instructor_id) return false;
      if (statusFilter === "unassigned" && item.instructor_id) return false;
    }
    if (!query) return true;
    return searchTextById.get(item.id)?.includes(query) ?? false;
  });
});

const matchingUnassignedAssignments = $derived(
  filteredAssignments.filter((item) => item.is_active && !item.instructor_id),
);

const allVisibleSelected = $derived(
  filteredAssignments.length > 0 &&
    filteredAssignments.every((item) => selectedAssignmentIds.has(item.id)),
);

const hasActiveFilters = $derived(
  selectedSectionId !== "all" ||
    selectedFilterValues.length > 0 ||
    statusFilter !== "all" ||
    searchQuery.trim().length > 0,
);

const copyableSourcePeriods = $derived(
  periods.filter((p) => p.id !== effectivePeriodId),
);

const teacherWorkloadEntries = $derived.by(() => {
  const stats = new Map<
    string,
    { teacherId: string; courses: number; hours: number }
  >();
  for (const item of activeAssignments) {
    if (!item.instructor_id) continue;
    const prev = stats.get(item.instructor_id) ?? {
      teacherId: item.instructor_id,
      courses: 0,
      hours: 0,
    };
    prev.courses += 1;
    prev.hours += Math.max(0, Number(item.weekly_hours) || 0);
    stats.set(item.instructor_id, prev);
  }
  return [...stats.values()].sort((a, b) => b.hours - a.hours);
});

const splitActions = $derived.by<SplitActionItem[]>(() => {
  const list: SplitActionItem[] = [
    {
      id: "bulk-assign",
      label: m.academics_studio_bulk_assign(),
      icon: AdjustmentsHorizontal,
      disabled: !effectivePeriodId || allAssignments.length === 0,
      onSelect: () => openBulkDialog(),
    },
    {
      id: "copy-period",
      label: m.academics_studio_copy_period(),
      icon: Calendar,
      disabled: !effectivePeriodId || copyableSourcePeriods.length === 0,
      onSelect: openCopyPeriodDialog,
    },
    {
      id: "bulk-import-export",
      label: m.academics_studio_bulk_import_export(),
      icon: DocumentDuplicate,
      onSelect: openBulkImportExport,
    },
    {
      id: "refresh",
      label: m.operations_ui_refresh(),
      icon: Refresh,
      separatorBefore: true,
      onSelect: () => {
        void invalidateAssignments();
      },
    },
  ];
  if (embedded) {
    list.push({
      id: "standalone",
      label: m.academics_studio_open_standalone(),
      icon: UserBadgeCheck,
      separatorBefore: true,
      onSelect: openStandalonePage,
    });
  }
  return list;
});

// Display helpers
function getClassName(sectionId: string): string {
  const section = classById.get(sectionId);
  if (!section) return sectionId;
  return l(section.name_ar, section.name) || section.code || sectionId;
}

function getSubjectName(subjectId: string): string {
  const subj = subjectById.get(subjectId);
  if (!subj) return m.academics_studio_unknown_subject();
  return l(subj.name_ar, subj.name) || subj.code || subjectId;
}

function getSubjectMeta(subjectId: string) {
  return subjectById.get(subjectId);
}

function getTeacherName(teacherId?: string | null): string {
  if (!teacherId) return m.academics_studio_unassigned();
  return (
    getTeacherDisplayName(teachersById.get(teacherId)) ||
    m.academics_studio_unassigned()
  );
}

// Navigation & Filter handlers
function handleYearSelect(value: string | null) {
  selectedYearId = value ?? "";
  selectedSectionId = "all";
  const yearPeriods = periods.filter((p) => p.year_id === selectedYearId);
  selectedPeriodId =
    yearPeriods.find((p) => p.status === "active")?.id ??
    yearPeriods[0]?.id ??
    "";
  selectedAssignmentIds = new Set();
}

function handlePeriodSelect(value: string | null) {
  selectedPeriodId = value ?? "";
  selectedSectionId = "all";
  selectedAssignmentIds = new Set();
}

function clearAllFilters() {
  selectedSectionId = "all";
  selectedFilterValues = [];
  statusFilter = "all";
  searchQuery = "";
}

async function invalidateAssignments() {
  await Promise.all([
    queryClient.invalidateQueries({
      queryKey: ["all-class-subjects-matrix"],
      refetchType: "all",
    }),
    queryClient.invalidateQueries({
      queryKey: ["class-subjects"],
      refetchType: "all",
    }),
    queryClient.invalidateQueries({
      queryKey: ["period-schedule"],
      refetchType: "all",
    }),
    queryClient.invalidateQueries({
      queryKey: queryKeys.scheduling.all,
      refetchType: "all",
    }),
  ]);
}

function openCreateAssignment() {
  editingAssignment = null;
  isAssignmentSheetOpen = true;
}

function openEditAssignment(item: SectionSubjectDto) {
  editingAssignment = item;
  isAssignmentSheetOpen = true;
}

function openBulkImportExport() {
  goto(localizeHref(`/${orgId}/settings/bulk-input/teacher-subjects`));
}

function openStandalonePage() {
  const params = new URLSearchParams();
  if (effectiveYearId) params.set("yearId", effectiveYearId);
  if (effectivePeriodId) params.set("periodId", effectivePeriodId);
  if (selectedSectionId !== "all") params.set("sectionId", selectedSectionId);
  const qs = params.toString();
  goto(localizeHref(`/${orgId}/academics/assignments${qs ? `?${qs}` : ""}`));
}

// Mutations
async function handleTeacherChange(
  item: SectionSubjectDto,
  value: string | null,
) {
  const nextInstructorId = value || null;
  try {
    await api.updateSectionSubject(item.id, {
      instructor_id: nextInstructorId,
    });
    toast.success(
      nextInstructorId
        ? m.academics_studio_assigned_teacher()
        : m.academics_studio_teacher_unassigned_toast(),
    );
    await invalidateAssignments();
  } catch (error) {
    toast.error(extractErrorMessage(error));
  }
}

async function handleSchemeChange(item: SectionSubjectDto, value: string) {
  const nextSchemeId = value === "__default__" || !value ? null : value;
  try {
    await api.updateSectionSubject(item.id, { scheme_id: nextSchemeId });
    toast.success(m.academics_studio_bulk_updated({ count: 1 }));
    await invalidateAssignments();
  } catch (error) {
    toast.error(extractErrorMessage(error));
  }
}

async function handleQuotaChange(item: SectionSubjectDto, value: string) {
  const weeklyHours = Number(value);
  if (!Number.isInteger(weeklyHours) || weeklyHours < 0 || weeklyHours > 60) {
    toast.error(m.academics_studio_invalid_weekly_hours());
    await invalidateAssignments();
    return;
  }
  try {
    await api.updateSectionSubject(item.id, { weekly_hours: weeklyHours });
    toast.success(m.academics_studio_weekly_hours());
    await invalidateAssignments();
  } catch (error) {
    toast.error(extractErrorMessage(error));
  }
}

async function handleToggleActive(item: SectionSubjectDto) {
  try {
    await api.updateSectionSubject(item.id, { is_active: !item.is_active });
    toast.success(m.academics_studio_bulk_updated({ count: 1 }));
    await invalidateAssignments();
  } catch (error) {
    toast.error(extractErrorMessage(error));
  }
}

async function handleDeleteAssignment(item: SectionSubjectDto) {
  const confirmed = await confirmStore.prompt({
    title: m.academics_studio_delete_assignment(),
    description: m.academics_studio_delete_confirm(),
    confirmText: m.academics_studio_delete_assignment(),
    variant: "destructive",
  });
  if (!confirmed) return;
  try {
    await api.deleteSectionSubject(item.id);
    if (selectedAssignmentIds.has(item.id)) {
      const next = new Set(selectedAssignmentIds);
      next.delete(item.id);
      selectedAssignmentIds = next;
    }
    toast.success(m.academics_studio_bulk_deleted({ count: 1 }));
    await invalidateAssignments();
  } catch (error) {
    toast.error(extractErrorMessage(error));
  }
}

function toggleSelection(id: string) {
  const next = new Set(selectedAssignmentIds);
  if (next.has(id)) next.delete(id);
  else next.add(id);
  selectedAssignmentIds = next;
}

function toggleAllVisible() {
  const next = new Set(selectedAssignmentIds);
  if (allVisibleSelected) {
    for (const item of filteredAssignments) next.delete(item.id);
  } else {
    for (const item of filteredAssignments) next.add(item.id);
  }
  selectedAssignmentIds = next;
}

function clearSelection() {
  selectedAssignmentIds = new Set();
  quickBulkTeacherId = null;
}

async function executeBatchUpdate(
  ids: string[],
  patch: Omit<BatchUpdateSectionSubjectsRequest, "ids">,
) {
  if (ids.length === 0) return;
  isBulkWorking = true;
  try {
    await api.batchUpdateSectionSubjects({ ids, ...patch });
    toast.success(m.academics_studio_bulk_updated({ count: ids.length }));
    clearSelection();
    await invalidateAssignments();
  } catch (error) {
    toast.error(extractErrorMessage(error));
  } finally {
    isBulkWorking = false;
  }
}

async function handleBulkDelete(ids: string[]) {
  if (ids.length === 0) return;
  const confirmed = await confirmStore.prompt({
    title: m.academics_studio_delete_selected(),
    description: m.academics_studio_delete_selected_confirm({
      count: ids.length,
    }),
    confirmText: m.academics_studio_delete_selected(),
    variant: "destructive",
  });
  if (!confirmed) return;

  isBulkWorking = true;
  try {
    const results = await Promise.allSettled(
      ids.map((id) => api.deleteSectionSubject(id)),
    );
    const succeeded = results.filter((r) => r.status === "fulfilled").length;
    const failed = results.find(
      (r): r is PromiseRejectedResult => r.status === "rejected",
    );
    if (succeeded > 0) {
      toast.success(m.academics_studio_bulk_deleted({ count: succeeded }));
      clearSelection();
      await invalidateAssignments();
    }
    if (failed) {
      toast.error(extractErrorMessage(failed.reason));
    }
  } finally {
    isBulkWorking = false;
  }
}

function openBulkDialog(initialScope?: BulkScope) {
  bulkInitialScope = initialScope;
  isBulkDialogOpen = true;
}

function openCopyPeriodDialog() {
  copySourcePeriodId = copyableSourcePeriods[0]?.id ?? "";
  copyIncludeTeachers = true;
  isCopyPeriodDialogOpen = true;
}

async function handleCopyPeriod() {
  if (!copySourcePeriodId || !effectivePeriodId) return;
  isCopyingPeriod = true;
  try {
    const result = await api.copyPeriodSectionSubjects({
      source_period_id: copySourcePeriodId,
      target_period_id: effectivePeriodId,
      section_ids: selectedSectionId !== "all" ? [selectedSectionId] : null,
      include_teachers: copyIncludeTeachers,
    });
    toast.success(
      m.academics_studio_copy_success({
        copied: result.copied_count,
        skipped: result.skipped_count,
      }),
    );
    isCopyPeriodDialogOpen = false;
    await invalidateAssignments();
  } catch (error) {
    toast.error(extractErrorMessage(error));
  } finally {
    isCopyingPeriod = false;
  }
}
</script>

<div
  class="w-full min-w-0 flex flex-col font-sans text-start {embedded
    ? 'gap-4'
    : 'h-full min-h-0 overflow-y-auto overscroll-contain p-3 @lg/workspace:p-6 gap-5 [scrollbar-gutter:stable]'}"
  data-testid="assignments-workspace"
>
  <!-- Compact KPI Summary Strip -->
  {#if isLoading}
    <div class="grid grid-cols-2 gap-3 lg:grid-cols-4" aria-busy="true">
      {#each Array(4) as _, i (i)}
        <Card class="p-4 flex flex-col gap-2.5">
          <Skeleton class="h-3 w-20" />
          <Skeleton class="h-7 w-14" />
        </Card>
      {/each}
    </div>
  {:else}
    {@const coveragePct = activeAssignments.length > 0 ? Math.round((assignedCount / activeAssignments.length) * 100) : 0}
    <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
      <Card class="flex flex-col justify-between gap-2 p-4">
        <span class="text-xs font-medium text-muted-foreground">
          {m.academics_studio_filter_all()}
        </span>
        <div class="flex items-baseline justify-between gap-2">
          <span class="font-mono text-2xl font-bold text-foreground leading-none">
            {activeAssignments.length}
          </span>
          <span class="font-mono text-xs text-muted-foreground">
            {coveragePct}%
          </span>
        </div>
        <div class="h-1.5 w-full rounded-full bg-muted overflow-hidden">
          <div
            class="h-full rounded-full bg-primary transition-all duration-300"
            style:width="{coveragePct}%"
          ></div>
        </div>
      </Card>

      <Card class="flex flex-col justify-between gap-2 p-4">
        <span class="text-xs font-medium text-muted-foreground">
          {m.academics_studio_active_teachers_count()}
        </span>
        <span class="font-mono text-2xl font-bold text-success leading-none">
          {assignedCount}
        </span>
        <div class="h-1.5 w-full rounded-full bg-muted overflow-hidden">
          <div
            class="h-full rounded-full bg-emerald-500 transition-all duration-300"
            style:width="{coveragePct}%"
          ></div>
        </div>
      </Card>

      <button
        type="button"
        class="w-full text-start cursor-pointer"
        onclick={() =>
          (statusFilter = statusFilter === "unassigned" ? "all" : "unassigned")
        }
      >
        <Card
          class="flex h-full flex-col justify-between gap-2 p-4 transition-colors {statusFilter === 'unassigned'
            ? 'border-warning/60 bg-warning/5'
            : 'hover:border-primary/40'}"
        >
          <span class="text-xs font-medium text-muted-foreground">
            {m.academics_studio_filter_unassigned()}
          </span>
          <span
            class="font-mono text-2xl font-bold leading-none {unassignedCount > 0
              ? 'text-warning'
              : 'text-foreground'}"
          >
            {unassignedCount}
          </span>
          <div class="h-1.5 w-full rounded-full bg-muted overflow-hidden">
            <div
              class="h-full rounded-full {unassignedCount > 0 ? 'bg-amber-500' : 'bg-muted-foreground/30'} transition-all duration-300"
              style:width="{activeAssignments.length > 0 ? Math.round((unassignedCount / activeAssignments.length) * 100) : 0}%"
            ></div>
          </div>
        </Card>
      </button>

      <Card class="flex flex-col justify-between gap-2 p-4">
        <span class="text-xs font-medium text-muted-foreground">
          {m.academics_studio_total_hours()}
        </span>
        <div class="flex items-baseline gap-1.5">
          <span class="font-mono text-2xl font-bold text-foreground leading-none">
            {totalWeeklyHours}
          </span>
          <span class="font-mono text-xs text-muted-foreground">
            ({totalScheduledLessons})
          </span>
        </div>
        <div class="h-1.5 w-full rounded-full bg-muted overflow-hidden">
          <div
            class="h-full rounded-full bg-chart-2 transition-all duration-300"
            style:width="{totalWeeklyHours > 0 ? Math.min(100, Math.round((totalScheduledLessons / totalWeeklyHours) * 100)) : 0}%"
          ></div>
        </div>
      </Card>
    </div>
  {/if}

  <!-- Split Workspace: Main Assignments Table + Live Teacher Workload Rail -->
  <div class="grid grid-cols-1 {!embedded && teacherWorkloadEntries.length > 0 ? 'xl:grid-cols-12' : ''} gap-4 items-start">
  <Card class="flex shrink-0 flex-col overflow-hidden {!embedded && teacherWorkloadEntries.length > 0 ? 'xl:col-span-9' : ''}">
    <CardHeader class="flex flex-row items-center justify-between gap-3 border-b border-border/60 px-4 py-3 shrink-0">
      <div class="flex min-w-0 flex-wrap items-center gap-2">
        <CardTitle class="text-sm font-semibold text-foreground">
          {embedded ? m.academics_studio_quotas() : m.academics_assignments_title()}
        </CardTitle>
        {#if !embedded && (activeYear || activePeriod)}
          <Badge variant="outline" class="text-[11px] font-normal">
            {[
              l(activeYear?.name_ar, activeYear?.name),
              l(activePeriod?.name_ar, activePeriod?.name),
            ]
              .filter(Boolean)
              .join(" · ")}
          </Badge>
        {/if}
      </div>

      <CardAction class="flex items-center gap-1.5">
        <SplitActionMenu
          label={m.academics_studio_new_assignment()}
          menuLabel={m.academics_studio_actions()}
          icon={UserPlus}
          actions={splitActions}
          onprimary={openCreateAssignment}
          disabled={!effectivePeriodId}
        />
      </CardAction>
    </CardHeader>

    <CardContent class="flex flex-col gap-4 p-4">
      <!-- Compact Nested Filters Toolbar -->
      <div class="space-y-2.5">
        <div class="flex flex-wrap items-center gap-2">
          <div class="relative flex-1 min-w-[200px]">
            <Search
              size={13}
              class="pointer-events-none absolute start-2.5 top-1/2 -translate-y-1/2 text-muted-foreground"
            />
            <Input
              class="h-8 ps-8 pe-7 text-xs"
              bind:value={searchQuery}
              placeholder={m.academics_studio_search_assignments()}
            />
            {#if searchQuery}
              <button
                type="button"
                class="absolute end-2 top-1/2 -translate-y-1/2 text-muted-foreground hover:text-foreground cursor-pointer"
                aria-label={m.shared_ui_clear_search()}
                onclick={() => (searchQuery = "")}
              >
                <XMark size={12} />
              </button>
            {/if}
          </div>

          <SearchableMultiFilter
            groups={filterGroups}
            bind:selectedValues={selectedFilterValues}
            placeholder={m.reports_metrics_filters()}
          />

          {#if !embedded}
            <div class="w-40">
              <SearchableSelect
                items={years}
                value={effectiveYearId || null}
                size="sm"
                placeholder={m.academics_studio_academic_year()}
                getItemValue={(y) => y.id}
                getItemLabel={(y) => l(y.name_ar, y.name) || y.id}
                onchange={handleYearSelect}
              />
            </div>

            <div class="w-40">
              <SearchableSelect
                items={periodsForYear}
                value={effectivePeriodId || null}
                size="sm"
                placeholder={m.academics_studio_select_period()}
                getItemValue={(p) => p.id}
                getItemLabel={(p) => l(p.name_ar, p.name) || p.id}
                onchange={handlePeriodSelect}
              />
            </div>
          {/if}
        </div>

        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex flex-wrap items-center gap-1.5">
            {#each [
              { id: "all" as const, label: m.academics_studio_filter_all(), count: activeAssignments.length },
              { id: "assigned" as const, label: m.academics_studio_filter_assigned(), count: assignedCount },
              { id: "unassigned" as const, label: m.academics_studio_filter_unassigned(), count: unassignedCount },
              { id: "inactive" as const, label: m.academics_studio_filter_inactive(), count: inactiveCount },
            ] as filterTab (filterTab.id)}
              <Button
                variant={statusFilter === filterTab.id ? "default" : "outline"}
                size="sm"
                class="h-7 gap-1.5 rounded-md text-[11px]"
                onclick={() => (statusFilter = filterTab.id)}
              >
                <span>{filterTab.label}</span>
                <span class="rounded bg-background/20 px-1 font-mono text-[10px]">
                  {filterTab.count}
                </span>
              </Button>
            {/each}
          </div>

          {#if hasActiveFilters}
            <Button
              variant="ghost"
              size="sm"
              class="h-7 gap-1 text-[11px] text-muted-foreground"
              onclick={clearAllFilters}
            >
              <XMark size={13} />
              {m.academics_studio_clear_filters()}
            </Button>
          {/if}
        </div>
      </div>

      <!-- Bulk Selection Action Bar -->
      {#if selectedAssignmentIds.size > 0}
        <div class="flex flex-wrap items-center gap-2 rounded-lg border border-primary/30 bg-primary/5 p-2.5">
          <Badge variant="default" class="text-xs">
            {m.academics_studio_selected_count({ count: selectedAssignmentIds.size })}
          </Badge>
          <div class="min-w-[200px] max-w-xs flex-1">
            <SearchableSelect
              items={teachers}
              bind:value={quickBulkTeacherId}
              size="sm"
              disabled={isBulkWorking}
              placeholder={m.common_cs_form_select_teacher()}
              searchPlaceholder={m.shared_ui_search()}
              emptyText={m.common_cs_form_no_teachers()}
              getItemValue={(t) => String(t?.id ?? "")}
              getItemLabel={getTeacherDisplayName}
              getItemSubtitle={getTeacherSubtitle}
            />
          </div>
          <Button
            size="sm"
            class="h-8 gap-1.5 text-xs"
            disabled={isBulkWorking || !quickBulkTeacherId}
            onclick={() =>
              quickBulkTeacherId &&
              executeBatchUpdate([...selectedAssignmentIds], {
                instructor_id: quickBulkTeacherId,
              })}
          >
            <UserPlus size={13} />
            {m.academics_studio_assign_teacher_selected()}
          </Button>
          <Button
            variant="outline"
            size="sm"
            class="h-8 gap-1.5 text-xs"
            disabled={isBulkWorking}
            onclick={() => openBulkDialog("selected")}
          >
            <AdjustmentsHorizontal size={13} />
            {m.academics_studio_bulk_assign()}
          </Button>
          <Button
            variant="outline"
            size="sm"
            class="h-8 gap-1.5 text-xs"
            disabled={isBulkWorking}
            onclick={() =>
              executeBatchUpdate([...selectedAssignmentIds], {
                instructor_id: null,
              })}
          >
            <UserMinus size={13} />
            {m.academics_studio_unassign_selected()}
          </Button>
          <Button
            variant="outline"
            size="sm"
            class="h-8 text-xs"
            disabled={isBulkWorking}
            onclick={() =>
              executeBatchUpdate([...selectedAssignmentIds], {
                is_active: statusFilter === "inactive",
              })}
          >
            {statusFilter === "inactive"
              ? m.academics_studio_activate()
              : m.academics_studio_deactivate()}
          </Button>
          <Button
            variant="destructive"
            size="sm"
            class="h-8 gap-1.5 text-xs"
            disabled={isBulkWorking}
            onclick={() => handleBulkDelete([...selectedAssignmentIds])}
          >
            <Trash size={13} />
            {m.academics_studio_delete_selected()}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            class="ms-auto h-8 gap-1 text-xs"
            onclick={clearSelection}
          >
            <XMark size={13} />
            {m.common_action_cancel()}
          </Button>
        </div>
      {/if}

      <!-- State Lifecycle -->
      {#if loadError}
        <div class="flex flex-col items-center justify-center gap-3 rounded-lg border border-destructive/30 bg-destructive/5 p-8 text-center">
          <p class="text-sm font-semibold text-destructive">
            {m.academics_studio_load_error()}
          </p>
          <p class="max-w-md text-xs text-muted-foreground">
            {extractErrorMessage(loadError)}
          </p>
          <Button
            variant="outline"
            size="sm"
            class="gap-1.5 text-xs"
            onclick={() => invalidateAssignments()}
          >
            <Refresh size={14} />
            {m.academics_studio_retry()}
          </Button>
        </div>
      {:else if !effectivePeriodId && !periodsQuery.isLoading}
        <div class="flex flex-col items-center justify-center gap-2 rounded-lg border border-border p-10 text-center">
          <Calendar size={28} class="text-muted-foreground" />
          <p class="text-sm font-semibold text-foreground">
            {m.academics_studio_no_period_selected()}
          </p>
          <p class="max-w-md text-xs text-muted-foreground">
            {m.academics_studio_no_period_selected_desc()}
          </p>
        </div>
      {:else if isLoading}
        <div class="space-y-3 rounded-lg border border-border p-4" aria-busy="true">
          {#each Array(6) as _, rowIdx (rowIdx)}
            <div class="flex items-center gap-3">
              <Skeleton class="h-4 w-4 rounded" />
              <Skeleton class="h-4 w-28 rounded" />
              <Skeleton class="h-4 w-32 rounded" />
              <Skeleton class="h-8 flex-1 rounded" />
              <Skeleton class="h-8 w-20 rounded" />
            </div>
          {/each}
        </div>
      {:else if filteredAssignments.length === 0}
        <div class="flex flex-col items-center justify-center gap-3 rounded-lg border border-border p-10 text-center">
          <BookOpen size={28} class="text-muted-foreground" />
          <p class="text-sm font-medium text-foreground">
            {allAssignments.length === 0
              ? m.academics_studio_no_curriculum()
              : m.academics_studio_no_matching_assignments()}
          </p>
          <div class="flex flex-wrap items-center justify-center gap-2">
            {#if allAssignments.length === 0}
              <Button size="sm" class="gap-1.5 text-xs" onclick={openCreateAssignment}>
                <UserPlus size={14} />
                {m.academics_studio_new_assignment()}
              </Button>
              {#if copyableSourcePeriods.length > 0}
                <Button
                  variant="outline"
                  size="sm"
                  class="gap-1.5 text-xs"
                  onclick={openCopyPeriodDialog}
                >
                  <Calendar size={14} />
                  {m.academics_studio_copy_period()}
                </Button>
              {/if}
              <Button
                variant="outline"
                size="sm"
                class="gap-1.5 text-xs"
                onclick={openBulkImportExport}
              >
                <DocumentDuplicate size={14} />
                {m.academics_studio_bulk_import_export()}
              </Button>
            {:else}
              <Button
                variant="outline"
                size="sm"
                class="gap-1.5 text-xs"
                onclick={clearAllFilters}
              >
                <XMark size={14} />
                {m.academics_studio_clear_filters()}
              </Button>
            {/if}
          </div>
        </div>
      {:else}
        <AssignmentList
          assignments={filteredAssignments}
          {teachers}
          schemes={mappedSchemes}
          selectedIds={selectedAssignmentIds}
          {allVisibleSelected}
          {scheduledCountByAssignment}
          {getClassName}
          {getSubjectName}
          {getSubjectMeta}
          {getTeacherName}
          onToggleAll={toggleAllVisible}
          onToggleOne={toggleSelection}
          onTeacherChange={handleTeacherChange}
          onSchemeChange={handleSchemeChange}
          onQuotaChange={handleQuotaChange}
          onEdit={openEditAssignment}
          onToggleActive={handleToggleActive}
          onDelete={handleDeleteAssignment}
        />
      {/if}

      <!-- Compact Teacher Workload Strip (only in embedded mode; standalone uses side rail) -->
      {#if embedded && teacherWorkloadEntries.length > 0}
        <div class="space-y-2.5 border-t border-border/60 pt-4">
          <div class="flex items-center justify-between gap-2">
            <span class="text-xs font-semibold text-muted-foreground">
              {m.academics_studio_teacher_loads()}
            </span>
            <Badge variant="secondary" class="font-mono text-[10px]">
              {teacherWorkloadEntries.length}
            </Badge>
          </div>
          <div class="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
            {#each teacherWorkloadEntries as entry (entry.teacherId)}
              {@const isSelected = selectedTeacherIds.includes(entry.teacherId)}
              <button
                type="button"
                class="flex min-h-10 items-center justify-between gap-2 rounded-md border px-3 py-1.5 text-start transition-colors cursor-pointer {isSelected
                  ? 'border-primary bg-primary/10'
                  : 'border-border bg-card hover:bg-muted/40'}"
                onclick={() => toggleTeacherFilter(entry.teacherId)}
              >
                <span class="truncate text-xs font-medium text-foreground">
                  {getTeacherName(entry.teacherId)}
                </span>
                <div class="flex shrink-0 items-center gap-1.5">
                  <Badge variant="outline" class="font-mono text-[10px]">
                    {entry.courses}
                  </Badge>
                  <Badge variant="secondary" class="font-mono text-[10px]">
                    {entry.hours} {m.academics_studio_hours()}
                  </Badge>
                </div>
              </button>
            {/each}
          </div>
        </div>
      {/if}
    </CardContent>
  </Card>

  <!-- Live Teacher Workload Side Rail (Standalone Mode) -->
  {#if !embedded && teacherWorkloadEntries.length > 0}
    {@const maxTeacherHours = Math.max(...teacherWorkloadEntries.map((e) => e.hours), 1)}
    <Card class="xl:col-span-3 flex flex-col overflow-hidden xl:sticky xl:top-0">
      <CardHeader class="flex flex-row items-center justify-between border-b border-border/60 px-4 py-3">
        <CardTitle class="text-xs font-semibold text-foreground">
          {m.academics_studio_teacher_loads()}
        </CardTitle>
        <Badge variant="secondary" class="font-mono text-[10px]">
          {teacherWorkloadEntries.length}
        </Badge>
      </CardHeader>
      <CardContent class="p-3 flex flex-col gap-2 max-h-[620px] overflow-y-auto scrollbar-hide">
        {#each teacherWorkloadEntries as entry (entry.teacherId)}
          {@const isSelected = selectedTeacherIds.includes(entry.teacherId)}
          {@const loadPct = Math.min(100, Math.round((entry.hours / maxTeacherHours) * 100))}
          <button
            type="button"
            class="flex flex-col gap-2 rounded-md border p-3 text-start transition-colors cursor-pointer {isSelected
              ? 'border-primary bg-primary/10'
              : 'border-border/70 bg-background/40 hover:border-primary/40 hover:bg-muted/30'}"
            onclick={() => toggleTeacherFilter(entry.teacherId)}
          >
            <div class="flex items-center justify-between gap-2 w-full">
              <span class="truncate text-xs font-semibold text-foreground">
                {getTeacherName(entry.teacherId)}
              </span>
              <span class="font-mono text-[11px] font-medium text-foreground shrink-0">
                {entry.hours} {m.academics_studio_hours()}
              </span>
            </div>
            <div class="flex items-center gap-2 w-full">
              <div class="h-1.5 flex-1 rounded-full bg-muted overflow-hidden">
                <div
                  class="h-full rounded-full transition-all duration-300 {entry.hours > 24 ? 'bg-amber-500' : 'bg-primary'}"
                  style:width="{loadPct}%"
                ></div>
              </div>
              <span class="font-mono text-[10px] text-muted-foreground shrink-0">
                {entry.courses}
              </span>
            </div>
          </button>
        {/each}
      </CardContent>
    </Card>
  {/if}
  </div>

  <!-- Assignment Sheet -->
  <SectionSubjectSheet
    bind:open={isAssignmentSheetOpen}
    {orgId}
    sectionId={selectedSectionId !== "all" ? selectedSectionId : ""}
    periodId={effectivePeriodId}
    editData={editingAssignment}
    onSuccess={() => {
      void invalidateAssignments();
    }}
  />

  <!-- Bulk Assign Dialog -->
  <BulkAssignDialog
    bind:open={isBulkDialogOpen}
    {orgId}
    {teachers}
    schemes={mappedSchemes}
    scopeOptions={[
      { id: "selected", label: m.academics_studio_bulk_scope_selected({ count: selectedAssignmentIds.size }), count: selectedAssignmentIds.size },
      { id: "unassigned", label: m.academics_studio_bulk_scope_unassigned({ count: matchingUnassignedAssignments.length }), count: matchingUnassignedAssignments.length },
      { id: "filtered", label: m.academics_studio_bulk_scope_filtered({ count: filteredAssignments.length }), count: filteredAssignments.length },
    ]}
    initialTeacherId={quickBulkTeacherId}
    initialScope={bulkInitialScope}
    isWorking={isBulkWorking}
    onsubmit={(patch, targetScope) => {
      const ids =
        targetScope === "selected"
          ? [...selectedAssignmentIds]
          : targetScope === "unassigned"
            ? matchingUnassignedAssignments.map((i) => i.id)
            : filteredAssignments.map((i) => i.id);
      executeBatchUpdate(ids, patch);
      isBulkDialogOpen = false;
    }}
    onclose={() => (isBulkDialogOpen = false)}
  />

  <!-- Copy Period Dialog -->
  <Dialog bind:open={isCopyPeriodDialogOpen}>
    <DialogContent class="max-w-md text-start">
      <DialogHeader>
        <DialogTitle class="text-base font-bold text-foreground">
          {m.academics_studio_copy_period()}
        </DialogTitle>
        <DialogDescription class="text-xs text-muted-foreground">
          {m.academics_studio_copy_period_desc()}
        </DialogDescription>
      </DialogHeader>
      <div class="space-y-4 py-2">
        <div class="space-y-1.5">
          <label for="copy-source-period-ws" class="text-xs font-medium text-foreground">
            {m.academics_studio_source_period()}
          </label>
          <SearchableSelect
            id="copy-source-period-ws"
            items={copyableSourcePeriods}
            value={copySourcePeriodId || null}
            placeholder={m.academics_studio_select_period()}
            getItemValue={(p) => p.id}
            getItemLabel={(p) => p.name_ar || p.name || p.id}
            onchange={(val) => (copySourcePeriodId = val ?? "")}
          />
        </div>
        <label class="flex cursor-pointer items-center gap-2 text-xs text-foreground">
          <Checkbox bind:checked={copyIncludeTeachers} />
          <span>{m.academics_studio_include_teachers()}</span>
        </label>
      </div>
      <DialogFooter class="gap-2">
        <Button variant="outline" size="sm" onclick={() => (isCopyPeriodDialogOpen = false)}>
          {m.common_action_cancel()}
        </Button>
        <Button
          size="sm"
          disabled={!copySourcePeriodId || !effectivePeriodId || isCopyingPeriod}
          onclick={handleCopyPeriod}
        >
          {m.academics_studio_copy_period()}
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</div>
