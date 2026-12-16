<script lang="ts">
import { onMount } from "svelte";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import * as m from "$lib/paraglide/messages";
import { getLocale, localizeHref } from "$lib/paraglide/runtime";
import { formatNumber } from "$lib/core/i18n";
import { CheckCircle, Plus, Refresh, Trash } from "@orbis/icons";
import {
  OrbisGrid,
  type ActionItem,
  type DataQuery,
  type GridActionEvent,
  type OrbisColumnDef,
} from "@orbis/svelte-grid";
import { toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import {
  createSectionSubjectsQuery,
  createSubjectsQuery,
} from "$lib/features/academics/queries";
import CourseCreateSheet from "$lib/features/learning/components/course-create-sheet.svelte";
import {
  createLearningCoursesQuery,
  createLearningMutations,
  localizedTitle,
} from "$lib/features/learning/queries";
import SettingsBottomBar from "$lib/shared/components/settings-bottom-bar.svelte";
import ConnectedIntegrationsBar from "$lib/shared/components/connected-integrations-bar.svelte";
import { confirmStore, effectiveContext } from "$lib/stores";

const orgId = $derived(page.params.orgId || "");
const canManageCourses = $derived(
  !effectiveContext.permissionsLoaded ||
    effectiveContext.hasPermission("lms:course:write"),
);

const coursesQuery = createLearningCoursesQuery();
const subjectsQuery = createSubjectsQuery(() => orgId);
const sectionSubjectsQuery = createSectionSubjectsQuery(
  () => orgId,
  () => undefined,
);
const { syncCourseGrades, updateCourse, deleteCourse } =
  createLearningMutations();

const courses = $derived(coursesQuery.data ?? []);
const subjects = $derived(subjectsQuery.data ?? []);
const sectionSubjects = $derived(sectionSubjectsQuery.data ?? []);
const subjectById = $derived(new Map(subjects.map((s) => [s.id, s])));

let searchQuery = $state("");
let selectedIds = $state<Set<string>>(new Set());
let isBulkProcessing = $state(false);
let createSheetOpen = $state(false);
let prefillSubjectId = $state("");
let prefillSectionSubjectId = $state("");

const filteredCourses = $derived.by(() => {
  const q = searchQuery.trim().toLowerCase();
  if (!q) return courses;
  return courses.filter((c) => {
    const subj = c.subject_id ? subjectById.get(c.subject_id) : undefined;
    return (
      c.title.toLowerCase().includes(q) ||
      (c.title_ar ?? "").toLowerCase().includes(q) ||
      (subj?.name ?? "").toLowerCase().includes(q) ||
      (subj?.name_ar ?? "").toLowerCase().includes(q)
    );
  });
});

const gridSource = $derived(
  filteredCourses.map((course, i) => {
    const linkedSubject = course.subject_id
      ? subjectById.get(course.subject_id)
      : undefined;
    return {
      ...course,
      __idx: i + 1,
      __selected: selectedIds.has(course.id),
      title_display: localizedTitle(course.title, course.title_ar),
      subject_display: linkedSubject
        ? localizedTitle(linkedSubject.name, linkedSubject.name_ar)
        : "—",
    };
  }),
);

const courseActions = $derived.by<ActionItem[]>(() => {
  const items: ActionItem[] = [
    {
      id: "open",
      label: m.learning_open_lms(),
      icon: "AcademicCap",
    },
  ];
  if (canManageCourses) {
    items.push(
      {
        id: "publish",
        label: m.learning_publish(),
        icon: "CheckCircle",
      },
      {
        id: "archive",
        label: m.learning_archive(),
        icon: "ArchiveBox",
      },
      {
        id: "sync_grades",
        label: m.learning_sync_grades(),
        icon: "Refresh",
      },
      {
        id: "delete",
        label: m.common_action_delete(),
        icon: "Trash",
        variant: "destructive",
      },
    );
  }
  return items;
});

const columns = $derived.by<OrbisColumnDef[]>(() => {
  const cols: OrbisColumnDef[] = [];
  if (canManageCourses) {
    cols.push({
      id: "__selected",
      prop: "__selected",
      header: "",
      name: "",
      width: 44,
      size: 44,
      type: "boolean",
      align: "center",
      sort: false,
      pin: "left",
    });
  }
  cols.push(
    {
      id: "__idx",
      prop: "__idx",
      header: "#",
      name: "#",
      width: 48,
      size: 48,
      readonly: true,
      align: "center",
      pin: "left",
    },
    {
      id: "title_display",
      prop: "title_display",
      header: m.learning_courses_title(),
      name: "Course",
      width: 260,
      size: 260,
      readonly: true,
      pin: "left",
      cellClass: "font-medium",
    },
    {
      id: "subject_display",
      prop: "subject_display",
      header: m.learning_subject_label(),
      name: "Subject",
      width: 180,
      size: 180,
      type: "badge",
      align: "center",
      readonly: true,
    },
    {
      id: "status",
      prop: "status",
      header: m.common_status(),
      name: "Status",
      width: 120,
      size: 120,
      type: "badge",
      align: "center",
      readonly: true,
    },
    {
      id: "actions",
      prop: "actions",
      header: m.ui_copy_actions_c48127a5(),
      name: "Actions",
      width: 120,
      size: 120,
      type: "action",
      align: "center",
      readonly: true,
      meta: { items: courseActions },
    },
  );
  return cols;
});

function toggleSelect(id: string, selected?: boolean) {
  const next = new Set(selectedIds);
  const shouldSelect = selected ?? !next.has(id);
  if (shouldSelect) next.add(id);
  else next.delete(id);
  selectedIds = next;
}

function clearSelection() {
  selectedIds = new Set();
}

async function handleSyncSingle(courseId: string, hasSectionSubject: boolean) {
  if (!hasSectionSubject) {
    toast.error(m.learning_section_subject_label());
    return;
  }
  try {
    const res = await syncCourseGrades.mutateAsync(courseId);
    toast.success(
      m.learning_grades_synced({ count: String(res.synced_students) }),
    );
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  }
}

async function handleStatusChange(
  courseId: string,
  status: "draft" | "published" | "archived",
) {
  try {
    await updateCourse.mutateAsync({ courseId, data: { status } });
    toast.success(m.common_action_save());
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  }
}

async function handleDeleteCourse(courseId: string, title: string) {
  const confirmed = await confirmStore.prompt({
    title: m.common_action_delete(),
    description: title,
    confirmText: m.common_action_delete(),
    cancelText: m.common_action_cancel(),
    variant: "destructive",
  });
  if (!confirmed) return;
  try {
    await deleteCourse.mutateAsync(courseId);
    const next = new Set(selectedIds);
    next.delete(courseId);
    selectedIds = next;
    toast.success(m.common_action_save());
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  }
}

function handleGridAction(event: GridActionEvent) {
  const row = event.row as
    | {
        id?: string;
        title_display?: string;
        section_subject_id?: string | null;
      }
    | undefined;
  if (!row?.id) return;

  if (event.actionId === "toggle-select" || event.actionId === "select") {
    toggleSelect(row.id, event.selected);
  } else if (event.actionId === "select-all") {
    const next = new Set(selectedIds);
    for (const id of event.selectedIds ?? []) {
      if (event.selected) next.add(id);
      else next.delete(id);
    }
    selectedIds = next;
  } else if (event.actionId === "open" || event.actionId === "dblclick") {
    void goto(localizeHref(`/${orgId}/learning/courses/${row.id}`));
  } else if (event.actionId === "publish") {
    void handleStatusChange(row.id, "published");
  } else if (event.actionId === "archive") {
    void handleStatusChange(row.id, "archived");
  } else if (event.actionId === "sync_grades") {
    void handleSyncSingle(row.id, Boolean(row.section_subject_id));
  } else if (event.actionId === "delete") {
    void handleDeleteCourse(row.id, row.title_display ?? "");
  }
}

async function handleBulkStatus(status: "published" | "archived") {
  const ids = Array.from(selectedIds);
  if (ids.length === 0) return;
  isBulkProcessing = true;
  try {
    for (const courseId of ids) {
      await updateCourse.mutateAsync({ courseId, data: { status } });
    }
    toast.success(m.common_action_save());
    clearSelection();
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  } finally {
    isBulkProcessing = false;
  }
}

async function handleBulkDelete() {
  const ids = Array.from(selectedIds);
  if (ids.length === 0) return;
  const confirmed = await confirmStore.prompt({
    title: m.common_action_delete(),
    description: `${formatNumber(ids.length)} ${m.learning_courses_title()}`,
    confirmText: m.common_action_delete(),
    cancelText: m.common_action_cancel(),
    variant: "destructive",
  });
  if (!confirmed) return;
  isBulkProcessing = true;
  try {
    for (const courseId of ids) {
      await deleteCourse.mutateAsync(courseId);
    }
    toast.success(m.common_action_save());
    clearSelection();
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  } finally {
    isBulkProcessing = false;
  }
}

async function handleBulkSyncGrades() {
  const linked = courses.filter(
    (c) => selectedIds.has(c.id) && Boolean(c.section_subject_id),
  );
  if (linked.length === 0) {
    toast.error(m.learning_section_subject_label());
    return;
  }
  isBulkProcessing = true;
  try {
    let totalStudents = 0;
    for (const c of linked) {
      const res = await syncCourseGrades.mutateAsync(c.id);
      totalStudents += res.synced_students;
    }
    toast.success(m.learning_grades_synced({ count: String(totalStudents) }));
    clearSelection();
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  } finally {
    isBulkProcessing = false;
  }
}

onMount(() => {
  const sp = page.url.searchParams;
  const qSubject = sp.get("subject_id") ?? "";
  const qSectionSubject = sp.get("section_subject_id") ?? "";
  if ((qSubject || qSectionSubject) && canManageCourses) {
    prefillSubjectId = qSubject;
    prefillSectionSubjectId = qSectionSubject;
    createSheetOpen = true;
  }
});
</script>

<svelte:head>
  <title>{m.learning_courses_title()} | {m.learning_title()}</title>
</svelte:head>

<div class="relative flex h-full flex-col overflow-hidden bg-background">
  <div class="px-4 pt-3">
    <ConnectedIntegrationsBar
      {orgId}
      providerIds={["lti-13", "xapi-lrs", "caliper-12"]}
    />
  </div>
  <div class="min-h-0 flex-1 px-4 pb-4 pt-4">
    <OrbisGrid
      {columns}
      source={gridSource}
      selectedRowIds={selectedIds}
      loading={coursesQuery.isLoading}
      height="100%"
      rtl={getLocale() === "ar"}
      clientQuery
      search={searchQuery}
      onquerychange={(query: DataQuery) => (searchQuery = query.search ?? "")}
      readonly
      onaction={handleGridAction}
      emptyTitle={m.learning_no_courses()}
    >
      {#snippet emptyActions()}
        {#if canManageCourses && !searchQuery.trim()}
          <Button size="sm" onclick={() => (createSheetOpen = true)}>
            <Plus size={15} />
            {m.learning_create_course()}
          </Button>
        {/if}
      {/snippet}

      {#snippet toolbarActions()}
        {#if canManageCourses}
          <Button size="sm" onclick={() => (createSheetOpen = true)}>
            <Plus size={15} />
            {m.learning_create_course()}
          </Button>
        {/if}
      {/snippet}
    </OrbisGrid>
  </div>

  {#if canManageCourses}
    <SettingsBottomBar
      visible={selectedIds.size > 0}
      isDirty={selectedIds.size > 0}
      isSaving={isBulkProcessing}
      showReset={false}
      statusVariant="primary"
      message={`${formatNumber(selectedIds.size)} ${m.learning_courses_title()}`}
    >
      {#snippet actions()}
        <Button
          type="button"
          variant="ghost"
          size="sm"
          class="h-7 px-2 text-xs font-medium text-muted-foreground hover:text-foreground"
          onclick={clearSelection}
        >
          {m.common_action_cancel()}
        </Button>
        <Button
          type="button"
          variant="outline"
          size="sm"
          class="h-7 gap-1.5 px-2.5 text-xs"
          disabled={isBulkProcessing}
          onclick={() => void handleBulkStatus("published")}
        >
          <CheckCircle size={13} />
          {m.learning_publish()}
        </Button>
        <Button
          type="button"
          size="sm"
          class="h-7 gap-1.5 px-2.5 text-xs"
          disabled={isBulkProcessing}
          onclick={() => void handleBulkSyncGrades()}
        >
          <Refresh size={13} />
          {m.learning_sync_grades()}
        </Button>
        <Button
          type="button"
          variant="destructive"
          size="sm"
          class="h-7 gap-1.5 px-2.5 text-xs"
          disabled={isBulkProcessing}
          onclick={() => void handleBulkDelete()}
        >
          <Trash size={13} />
          {m.common_action_delete()}
        </Button>
      {/snippet}
    </SettingsBottomBar>
  {/if}
</div>

<CourseCreateSheet
  bind:open={createSheetOpen}
  {subjects}
  {sectionSubjects}
  initialSubjectId={prefillSubjectId}
  initialSectionSubjectId={prefillSectionSubjectId}
  onSuccess={() => void coursesQuery.refetch()}
/>
