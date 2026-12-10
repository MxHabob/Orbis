<!--
  @component StudentDirectory
  Main workspace for students directory. Integrates filters, table, and batch actions.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import MainViewport from "$lib/shell/main-viewport.svelte";
import { Button } from "@orbis/ui/button";
import { ArrowUpTray, DocumentChartBar, Plus, XMark } from "@orbis/icons";
import StudentsTableSkeleton from "$lib/shared/skeletons/students-table-skeleton.svelte";
import PrintDialog from "$lib/shared/components/print-dialog.svelte";
import SettingsBottomBar from "$lib/shared/components/settings-bottom-bar.svelte";
import SidebarNav from "$lib/shell/sidebar-nav.svelte";
import StudentTable from "$lib/features/students/student-table.svelte";
import StudentTransferDialog from "$lib/features/students/student-transfer-dialog.svelte";
import { toast } from "@orbis/ui";
import { confirmStore, tabsStore } from "$lib/stores";
import { getStudyModeOptions } from "./study-mode";
import { getRouteTitle } from "$lib/shell/route-titles";
import { extractErrorMessage } from "$lib/api";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import SplitActionMenu from "$lib/shared/components/split-action-menu.svelte";
import { getLocale, localizeHref } from "$lib/paraglide/runtime";
import { formatNumber, l } from "$lib/core/i18n";
import {
  createDeleteStudentsMutation,
  createStudentDirectoryQuery,
} from "$lib/features/students";

let { orgId }: { orgId: string } = $props();
const directory = createStudentDirectoryQuery(() => orgId);
const deleteStudentsMutation = createDeleteStudentsMutation();
const allStudents = $derived(
  directory.studentsQuery.data?.pages.flatMap((page) => page.items) ?? [],
);
const enrollments = $derived(directory.enrollmentsQuery.data ?? []);
const classes = $derived(directory.classesQuery.data ?? []);

const initialEnrollmentStatus = page.url.searchParams.get("enrollmentStatus");
const initialSectionId = page.url.searchParams.get("sectionId");
if (initialSectionId && !directory.selectedSectionId) {
  directory.setSectionFilter(initialSectionId);
}
if (
  initialEnrollmentStatus === "pending_approval" &&
  directory.enrollmentStatusFilter !== "pending_approval"
) {
  directory.setStatusFilter("all");
  directory.setEnrollmentStatusFilter("pending_approval");
}
let studyModeFilter = $state<string>("all");

const studentStudyModeById = $derived.by(() => {
  const map = new Map<string, string>();
  for (const e of enrollments) {
    if (!e.study_mode) continue;
    if (e.status === "active" || !map.has(e.student_id)) {
      map.set(e.student_id, e.study_mode);
    }
  }
  return map;
});

const pendingStudentIds = $derived(
  new Set([
    ...enrollments
      .filter((e) => e.status === "pending_approval")
      .map((e) => e.student_id),
    ...allStudents
      .filter((row) => row.enrollment?.status === "pending_approval")
      .map((row) => row.student?.id)
      .filter((id): id is string => Boolean(id)),
  ]),
);

const students = $derived.by(() => {
  let list = allStudents;
  if (directory.enrollmentStatusFilter === "pending_approval") {
    list = list.filter(
      (row) =>
        row.enrollment?.status === "pending_approval" ||
        pendingStudentIds.has(row.student?.id ?? ""),
    );
  }
  if (studyModeFilter !== "all") {
    list = list.filter((row) => {
      const id = row.student?.id ?? "";
      const mode = studentStudyModeById.get(id) ?? row.enrollment?.study_mode;
      return mode === studyModeFilter;
    });
  }
  return list;
});
const isArabic = $derived(getLocale() === "ar");

let printDialogOpen = $state(false);
let isDeletingStudents = $state(false);
let transferDialogOpen = $state(false);
let selectedStudentIds = $state<Set<string>>(new Set());
const selectedStudent = $derived(
  selectedStudentIds.size === 1
    ? students.find((student) =>
        selectedStudentIds.has(student.student?.id || student.person?.id),
      )
    : undefined,
);
const selectedStudentLabels = $derived(
  [...selectedStudentIds].map((id) => {
    const row = students.find(
      (student) => (student.student?.id || student.person?.id) === id,
    );
    return (
      l(row?.person?.full_name_ar, row?.person?.full_name) ||
      row?.person?.first_name ||
      row?.student?.student_number ||
      m.operations_ui_student_fallback()
    );
  }),
);

async function deleteSelectedStudents() {
  const studentIds = [...selectedStudentIds];
  if (studentIds.length === 0 || isDeletingStudents) return;

  isDeletingStudents = true;
  try {
    const confirmed = await confirmStore.prompt({
      title: m.common_action_delete(),
      description: m.common_confirm_delete_record(),
      confirmText: m.common_action_delete(),
      cancelText: m.common_action_cancel(),
      variant: "destructive",
    });
    if (!confirmed) return;

    const results = await deleteStudentsMutation.mutateAsync(studentIds);
    const failedIds = new Set<string>();
    let firstError: unknown;
    for (let index = 0; index < results.length; index++) {
      const result = results[index]!;
      if (result.status === "fulfilled" && result.value) continue;
      failedIds.add(studentIds[index]!);
      if (result.status === "rejected" && firstError === undefined) {
        firstError = result.reason;
      }
    }

    selectedStudentIds = failedIds;
    if (failedIds.size > 0) {
      toast.error(
        firstError === undefined
          ? "Some selected students could not be deleted."
          : extractErrorMessage(firstError),
      );
    }
  } catch (error) {
    toast.error(extractErrorMessage(error));
  } finally {
    isDeletingStudents = false;
  }
}
</script>

<div class="h-full w-full flex flex-col overflow-hidden bg-background">
  <MainViewport
    name="students-workspace"
    leftWidth={{ default: 240, min: 200 }}
  >
    <!-- Left Panel: Sidebar Filters -->
    {#snippet left()}
      <SidebarNav
        title={m.students_filter_panel()}
        groups={[
          {
            title: m.common_filter_academic_status(),
            items: [
              {
                label: m.common_filter_all(),
                isActive: directory.statusFilter === 'all' && directory.enrollmentStatusFilter === 'all',
                onclick: () => {
                  directory.setEnrollmentStatusFilter('all');
                  directory.setStatusFilter('all');
                }
              },
              {
                label: m.common_filter_active(),
                isActive: directory.statusFilter === 'active' && directory.enrollmentStatusFilter === 'all',
                onclick: () => {
                  directory.setEnrollmentStatusFilter('all');
                  directory.setStatusFilter('active');
                }
              },
              {
                label: m.students_enrollment_pending_approval(),
                isActive: directory.enrollmentStatusFilter === "pending_approval",
                onclick: () => {
                  directory.setStatusFilter('all');
                  directory.setEnrollmentStatusFilter("pending_approval");
                }
              },
              {
                label: m.operations_ui_inactive(),
                isActive: directory.statusFilter === 'inactive' && directory.enrollmentStatusFilter === 'all',
                onclick: () => {
                  directory.setEnrollmentStatusFilter('all');
                  directory.setStatusFilter('inactive');
                }
              },
              {
                label: m.common_filter_withdrawn(),
                isActive: directory.statusFilter === 'withdrawn' && directory.enrollmentStatusFilter === 'all',
                onclick: () => {
                  directory.setEnrollmentStatusFilter('all');
                  directory.setStatusFilter('withdrawn');
                }
              }
            ]
          },
          {
            title: m.bulk_entry_localized_study_mode(),
            items: [
              {
                label: m.common_filter_all(),
                isActive: studyModeFilter === "all",
                onclick: () => {
                  studyModeFilter = "all";
                },
              },
              ...getStudyModeOptions().map((opt) => ({
                label: opt.label,
                isActive: studyModeFilter === opt.value,
                onclick: () => {
                  studyModeFilter = opt.value;
                },
              })),
            ],
          },
          {
            title: m.common_filter_classes(),
            items: [
              {
                label: m.common_filter_all_classes(),
                isActive: directory.selectedSectionId === null,
                onclick: () => directory.setSectionFilter(null)
              },
              ...classes.map(c => ({
                key: String(c.id),
                label: String(l(c.name_ar, c.name) || c.name || c.id),
                isActive: directory.selectedSectionId === c.id,
                onclick: () => directory.setSectionFilter(String(c.id))
              }))
            ]
          }
        ]}
      >
        {#snippet headerAction()}
          <Button
            variant="ghost"
            size="icon"
            aria-label={m.common_filter_clear()}
            title={m.common_filter_clear()}
            onclick={() => {
              studyModeFilter = "all";
              directory.setEnrollmentStatusFilter("all");
              directory.clearFilters();
            }}
            disabled={!directory.hasActiveFilters && studyModeFilter === "all"}
          >
            <XMark size={14} />
          </Button>
        {/snippet}
      </SidebarNav>
    {/snippet}

    <!-- Middle Panel: Directory datagrid -->
    {#snippet middle()}
      <div class="flex h-full min-w-0 flex-col gap-4 overflow-hidden p-3 lg:p-6">
        <!-- Student Grid -->
        <div class="flex-1 min-h-0 flex flex-col">
          {#if directory.classesQuery.isLoading || (directory.studentsQuery.isLoading && !directory.hasActiveFilters && !directory.search && students.length === 0)}
            <StudentsTableSkeleton />
          {:else if directory.error}
            <div class="h-full w-full flex flex-col items-center justify-center p-6 text-center gap-3 bg-card border border-border rounded-lg">
              <p class="text-xs text-destructive font-semibold">{directory.errorMessage}</p>
              <Button variant="outline" class="text-xs" onclick={directory.retry}>{m.common_retry()}</Button>
            </div>
          {:else}
            <StudentTable
              {students}
              enrollments={directory.enrollmentsQuery.data ?? []}
              {classes}
              loading={directory.studentsQuery.isLoading}
              enableSelection={true}
              bind:selectedIds={selectedStudentIds}
              search={directory.search}
              onsearchchange={directory.updateSearch}
              hasDirectoryFilters={directory.hasActiveFilters || studyModeFilter !== "all"}
              onClearDirectoryFilters={() => {
                studyModeFilter = "all";
                directory.setEnrollmentStatusFilter("all");
                directory.clearFilters();
              }}
              hasMore={directory.hasMore}
              onloadmore={directory.loadMoreStudents}
              {orgId}
            >
              {#snippet extraToolbarActions()}
                {#if directory.enrollmentStatusFilter === "pending_approval" && (pendingStudentIds.size > 0 || students.length > 0)}
                  <Button
                    href={localizeHref(`/${orgId}/approvals`)}
                    variant="outline"
                    size="sm"
                  >
                    {m.students_review_approvals()}
                  </Button>
                {/if}
                <SplitActionMenu
                  label={m.common_new()}
                  menuLabel={m.operations_ui_actions()}
                  icon={Plus}
                  actions={[
                    {
                      id: "bulk-input",
                      label: m.common_bulk_hub_title(),
                      icon: ArrowUpTray,
                      onSelect: () => goto(localizeHref(`/${orgId}/settings/bulk-input`)),
                    },
                    {
                      id: "export",
                      label: m.common_export(),
                      icon: DocumentChartBar,
                      onSelect: () => directory.exportStudents(selectedStudentIds),
                    },
                  ]}
                  onprimary={() => {
                    const path = `/${orgId}/students/new`;
                    tabsStore.openNewTab(orgId, path, getRouteTitle({ pathname: path, orgId }), true);
                  }}
                >
                  {#snippet primary()}
                    <Button
                      size="sm"
                      class="rounded-e-none gap-1.5"
                      onclick={() => {
                        const path = `/${orgId}/students/new`;
                        tabsStore.openNewTab(orgId, path, getRouteTitle({ pathname: path, orgId }), true);
                      }}
                    >
                      <Plus class="size-4" />
                      <span>{m.common_new()}</span>
                    </Button>
                  {/snippet}
                </SplitActionMenu>
              {/snippet}
            </StudentTable>
          {/if}
        </div>
      </div>
    {/snippet}
  </MainViewport>

  <SettingsBottomBar
    visible={selectedStudentIds.size > 0}
    isDirty={selectedStudentIds.size > 0}
    isSaving={isDeletingStudents}
    showReset={false}
    statusVariant="primary"
    message={m.operations_ui_students_selected({ count: formatNumber(selectedStudentIds.size) })}
  >
    {#snippet actions()}
      <Button
        type="button"
        variant="ghost"
        size="sm"
        class="h-7 px-2 text-xs font-medium text-muted-foreground hover:text-foreground"
        onclick={() => selectedStudentIds = new Set()}
      >
        {m.common_action_cancel()}
      </Button>

      <Button
        type="button"
        variant="outline"
        size="sm"
        class="h-7 px-2.5 text-xs font-medium"
        onclick={() => (transferDialogOpen = true)}
      >
        {m.common_student_layout_transfer_class()}
      </Button>

      <Button
        type="button"
        variant="destructive"
        size="sm"
        class="h-7 px-2.5 text-xs font-medium"
        disabled={isDeletingStudents}
        onclick={deleteSelectedStudents}
      >
        {m.common_action_delete()}
      </Button>

      <Button
        type="button"
        variant="default"
        size="sm"
        class="h-7 px-2.5 text-xs font-semibold"
        onclick={() => printDialogOpen = true}
      >
        {m.common_print_templates()}
      </Button>
    {/snippet}
  </SettingsBottomBar>

  <StudentTransferDialog
    bind:open={transferDialogOpen}
    studentIds={selectedStudentIds}
    enrollments={directory.enrollmentsQuery.data ?? []}
    {classes}
    onsuccess={() => {
      selectedStudentIds = new Set();
      directory.retry();
    }}
  />

  <PrintDialog
    bind:open={printDialogOpen}
    entityType="student"
    entityIds={Array.from(selectedStudentIds)}
    entityLabels={selectedStudentLabels}
    scopes={[
      {
        id: "selected",
        label: m.common_print_multi_up_records_selected(),
        scope: {
          kind: "student_group",
          student_ids: Array.from(selectedStudentIds),
        },
        entityIds: Array.from(selectedStudentIds),
        entityLabels: selectedStudentLabels,
      },
      {
        id: "filtered",
        label: m.common_print_scope(),
        entityIds: students.map((s) => String(s.id)),
        entityLabels: students.map((s) => String(s.full_name ?? s.id)),
      },
    ]}
  />

</div>
