<!--
  @component EmployeeDirectory
  Main workspace for Employee Affairs directory.
  Integrates status stats, dual-panel filters, high-performance OrbisGrid table view,
  search, CSV export, slide-over EmployeeSheet, and unified account lifecycle actions.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import MainViewport from "$lib/shell/main-viewport.svelte";
import SidebarNav from "$lib/shell/sidebar-nav.svelte";
import { Button } from "@orbis/ui/button";
import { Card } from "@orbis/ui/card";
import {
  ArrowPath,
  DocumentChartBar,
  Eye,
  Plus,
  Users,
  XMark,
} from "@orbis/icons";
import { toast } from "@orbis/ui";
import { getLocale } from "$lib/paraglide/runtime";
import { formatNumber, formatDate, l } from "$lib/core/i18n";
import { extractErrorMessage } from "$lib/api";
import { createShowInFolderToastAction } from "$lib/shared/utils/download";
import { exportToCsv } from "$lib/shared/utils/export";
import type { EmployeeDetailDto } from "$lib/api/types";
import {
  createEmployeesInfiniteQuery,
  createEmployeeStatsQuery,
  createUpdateEmployeeStatusMutation,
  createDeleteEmployeeMutation,
} from "./queries";
import EmployeeSheet from "./components/employee-sheet.svelte";
import { api, queryKeys } from "$lib/api";
import { confirmStore } from "$lib/stores";
import { createInfiniteQuery } from "@tanstack/svelte-query";
import {
  OrbisGrid,
  type DataQuery,
  type OrbisColumnDef,
  type GridActionEvent,
  type ActionItem,
} from "@orbis/svelte-grid";

interface Props {
  orgId: string;
}

let { orgId }: Props = $props();

// Filter States
let searchQuery = $state("");
let statusFilter = $state<string>("all");
let typeFilter = $state<string>("all");
let selectedIds = $state<Set<string>>(new Set());

// Multi-mode Employee Sheet State
let sheetOpen = $state(false);
let sheetMode = $state<"preview" | "create" | "edit">("create");
let selectedEmployee = $state<EmployeeDetailDto | null>(null);

let sheetLoad = 0;

async function openEmployeeSheet(
  emp: EmployeeDetailDto | null,
  mode: "preview" | "create" | "edit",
) {
  const request = ++sheetLoad;
  try {
    const detail = emp ? await api.getEmployee(emp.id) : null;
    if (request !== sheetLoad) return;
    selectedEmployee = detail;
    sheetMode = mode;
    sheetOpen = true;
  } catch (error) {
    if (request === sheetLoad) toast.error(extractErrorMessage(error));
  }
}

// Query filter payload
const filterInput = $derived({
  query: searchQuery.trim() || undefined,
  status: statusFilter !== "all" ? statusFilter : undefined,
  employee_type: typeFilter !== "all" ? typeFilter : undefined,
});

// Queries
const employeesQuery = createEmployeesInfiniteQuery(
  () => orgId,
  () => filterInput,
);
const statsQuery = createEmployeeStatsQuery(() => orgId);

// Mutations
const statusMutation = createUpdateEmployeeStatusMutation();
const deleteMutation = createDeleteEmployeeMutation();

// Derived Data
const employees = $derived(
  employeesQuery.data?.pages.flatMap((page) => page.items) ?? [],
);
async function loadMoreEmployees() {
  const result = await employeesQuery.fetchNextPage();
  if (result.isError) throw result.error;
}
const stats = $derived(
  statsQuery.data ?? {
    total: 0,
    active: 0,
    on_leave: 0,
    suspended: 0,
    terminated: 0,
  },
);
const isLoading = $derived(employeesQuery.isLoading || statsQuery.isLoading);
const error = $derived(
  (employeesQuery.data?.pages.length ? undefined : employeesQuery.error) ||
    statsQuery.error,
);

function updateSearch(query: string) {
  searchQuery = query;
}

function setStatusFilter(status: string) {
  statusFilter = status;
}

function setTypeFilter(type: string) {
  typeFilter = type;
}

function clearFilters() {
  searchQuery = "";
  statusFilter = "all";
  typeFilter = "all";
}

const hasActiveFilters = $derived(
  searchQuery !== "" || statusFilter !== "all" || typeFilter !== "all",
);

function toggleSelect(id: string) {
  const next = new Set(selectedIds);
  if (next.has(id)) {
    next.delete(id);
  } else {
    next.add(id);
  }
  selectedIds = next;
}

// Status Change Handler via Global confirmStore
async function promptStatusChange(
  emp: EmployeeDetailDto,
  targetStatus: string,
) {
  const confirmed = await confirmStore.prompt({
    title: m.ui_copy_confirm_status_change_7af3a189(),
    description: m.operations_ui_employee_status_change_confirm({
      employee: emp.full_name || emp.first_name,
      status: getStatusLabel(targetStatus),
    }),
    confirmText: m.ui_copy_confirm_change_6cd511d4(),
    variant:
      targetStatus === "suspended" || targetStatus === "terminated"
        ? "destructive"
        : "default",
  });

  if (!confirmed) return;

  try {
    await statusMutation.mutateAsync({ id: emp.id, status: targetStatus });
    toast.success(m.employees_status_updated());
    if (selectedEmployee && selectedEmployee.id === emp.id) {
      selectedEmployee = { ...selectedEmployee, status: targetStatus };
    }
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}

// Soft Delete Handler via Global confirmStore
async function promptDelete(emp: EmployeeDetailDto) {
  const confirmed = await confirmStore.prompt({
    title: m.ui_copy_delete_employee_record_0b2d4552(),
    description: m.operations_ui_employee_delete_confirm({
      employee: emp.full_name || emp.first_name,
    }),
    confirmText: m.ui_copy_delete_681d59c5(),
    variant: "destructive",
  });

  if (!confirmed) return;

  try {
    await deleteMutation.mutateAsync(emp.id);
    toast.success(m.ui_copy_employee_deleted_successfully_d6f925d3());
    selectedIds.delete(emp.id);
    if (selectedEmployee && selectedEmployee.id === emp.id) {
      sheetOpen = false;
      selectedEmployee = null;
    }
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}

// Export CSV Handler
async function handleExport() {
  try {
    let dataset: EmployeeDetailDto[];
    if (selectedIds.size > 0) {
      dataset = await Promise.all(
        [...selectedIds].map((id) => api.getEmployee(id)),
      );
    } else {
      const filter = {
        query: searchQuery.trim() || undefined,
        status: statusFilter === "all" ? undefined : statusFilter,
        employee_type: typeFilter === "all" ? undefined : typeFilter,
        page_size: 100,
      };
      const firstPage = await api.listEmployees({ ...filter, page: 1 });
      dataset = [...firstPage.items];
      for (let page = 2; page <= firstPage.total_pages; page += 1) {
        const nextPage = await api.listEmployees({ ...filter, page });
        dataset.push(...nextPage.items);
      }
    }

    const openFile = exportToCsv(`Employees_Roster_${orgId}`, dataset, [
      {
        header: m.operations_ui_employee_number(),
        accessor: (e) => e.employee_number || "—",
      },
      {
        header: m.operations_ui_full_name(),
        accessor: (e) =>
          e.full_name || e.full_name_ar || `${e.first_name} ${e.last_name}`,
      },
      {
        header: m.operations_ui_national_id(),
        accessor: (e) => e.national_id || "—",
      },
      {
        header: m.operations_ui_job_title(),
        accessor: (e) => e.job_title || "—",
      },
      {
        header: m.operations_ui_department(),
        accessor: (e) => e.department || "—",
      },
      {
        header: m.operations_ui_employee_category(),
        accessor: (e) => e.employee_type || "—",
      },
      {
        header: m.operations_ui_status(),
        accessor: (e) => e.status || "active",
      },
      {
        header: m.operations_ui_user_account(),
        accessor: (e) => e.username || m.operations_ui_not_linked(),
      },
      {
        header: m.operations_ui_hire_date(),
        accessor: (e) => (e.hire_date ? formatDate(e.hire_date, "date") : "—"),
      },
      {
        header: m.operations_ui_phone_number(),
        accessor: (e) => e.phone || "—",
      },
      { header: m.operations_ui_email(), accessor: (e) => e.email || "—" },
    ]);
    toast.success(m.operations_ui_employee_export_success(), {
      action: openFile ? createShowInFolderToastAction(openFile) : undefined,
    });
  } catch (error) {
    toast.error(extractErrorMessage(error));
  }
}

function getStatusLabel(s: string): string {
  switch (s.toLowerCase()) {
    case "active":
      return m.employees_status_active();
    case "on_leave":
      return m.employees_status_on_leave();
    case "suspended":
      return m.employees_status_suspended();
    case "terminated":
      return m.employees_status_terminated();
    default:
      return s;
  }
}

function getTypeLabel(t: string): string {
  switch (t.toLowerCase()) {
    case "teacher":
      return m.employees_type_teacher();
    case "admin":
    case "administrative":
      return m.employees_type_admin();
    case "support":
      return m.employees_type_support();
    case "specialist":
      return m.employees_type_specialist();
    default:
      return t;
  }
}

// ── OrbisGrid Actions & Columns (Icon-Only Pure Icons) ─────────────────
const employeeActions: ActionItem[] = [
  { id: "preview", label: m.ui_copy_view_dossier_ca7e9625(), icon: "Eye" },
  {
    id: "edit",
    label: m.ui_copy_edit_details_bb482293(),
    icon: "PencilSquare",
  },
  {
    id: "set_active",
    label: m.ui_copy_set_active_7c3b569e(),
    icon: "CheckCircle",
  },
  {
    id: "set_on_leave",
    label: m.ui_copy_set_on_leave_4946e4f1(),
    icon: "BuildingOffice",
  },
  {
    id: "set_suspended",
    label: m.ui_copy_suspend_50430438(),
    icon: "ShieldCheck",
    variant: "destructive",
  },
  {
    id: "delete",
    label: m.ui_copy_delete_employee_ef02f4a9(),
    icon: "Trash",
    variant: "destructive",
  },
];

const gridSource = $derived(
  employees.map((emp, i) => {
    const fullName =
      emp.full_name || emp.full_name_ar || `${emp.first_name} ${emp.last_name}`;
    const isSelected = selectedIds.has(emp.id);
    return {
      ...emp,
      __idx: i + 1,
      __selected: isSelected,
      full_name: fullName,
      job_dept:
        emp.department || emp.org_unit_name
          ? `${emp.job_title || ""} • ${emp.department || emp.org_unit_name || ""}`
          : emp.job_title || "—",
      type_display: getTypeLabel(emp.employee_type),
      status_display: getStatusLabel(emp.status),
      account_display: emp.username || m.ui_copy_not_linked_798eb72b(),
      hire_date_display: emp.hire_date
        ? formatDate(emp.hire_date, "date")
        : "—",
      created_at_display: emp.created_at
        ? formatDate(emp.created_at, "datetime")
        : "—",
      updated_at_display: emp.updated_at
        ? formatDate(emp.updated_at, "datetime")
        : "—",
    };
  }),
);

const columns = $derived.by<OrbisColumnDef[]>(() => [
  {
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
  },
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
    id: "full_name",
    prop: "full_name",
    header: m.ui_copy_employee_f6c1c741(),
    name: "Employee",
    width: 230,
    size: 230,
    type: "avatar",
    readonly: true,
    pin: "left",
  },
  {
    id: "employee_number",
    prop: "employee_number",
    header: m.employees_employee_number(),
    name: "Employee No",
    width: 120,
    size: 120,
    readonly: true,
    cellClass: "font-mono font-medium",
  },
  {
    id: "job_dept",
    prop: "job_dept",
    header: m.employees_job_title(),
    name: "Job / Department",
    width: 200,
    size: 200,
    readonly: true,
  },
  {
    id: "type_display",
    prop: "type_display",
    header: m.employees_filter_type(),
    name: "Category",
    width: 110,
    size: 110,
    readonly: true,
    align: "center",
    type: "badge",
  },
  {
    id: "status",
    prop: "status",
    header: m.employees_filter_status(),
    name: "Status",
    width: 110,
    size: 110,
    type: "badge",
    align: "center",
    readonly: true,
  },
  {
    id: "account_display",
    prop: "account_display",
    header: m.ui_copy_user_account_1f9dba18(),
    name: "Account",
    width: 140,
    size: 140,
    readonly: true,
    cellClass: "font-mono text-xs",
  },
  {
    id: "hire_date_display",
    prop: "hire_date_display",
    header: m.employees_hire_date(),
    name: "Hire Date",
    width: 120,
    size: 120,
    readonly: true,
    cellClass: "font-mono text-xs text-muted-foreground",
  },
  {
    id: "created_at_display",
    prop: "created_at_display",
    header: m.ui_copy_created_at_01f6ea5f(),
    name: "Created At",
    width: 130,
    size: 130,
    readonly: true,
    cellClass: "font-mono text-xs text-muted-foreground",
  },
  {
    id: "updated_at_display",
    prop: "updated_at_display",
    header: m.ui_copy_updated_at_ba0d0a9f(),
    name: "Updated At",
    width: 130,
    size: 130,
    readonly: true,
    cellClass: "font-mono text-xs text-muted-foreground",
  },
  {
    id: "actions",
    prop: "actions",
    header: m.ui_copy_actions_c48127a5(),
    name: "Actions",
    width: 140,
    size: 140,
    type: "action",
    align: "center",
    readonly: true,
    meta: { items: employeeActions },
  },
]);

function handleGridAction(event: GridActionEvent) {
  const emp = event.row as unknown as EmployeeDetailDto;
  if (!emp) return;

  if (event.actionId === "toggle-select" || event.actionId === "select") {
    toggleSelect(emp.id);
  } else if (
    event.actionId === "preview" ||
    event.actionId === "dblclick" ||
    event.actionId === "profile"
  ) {
    openEmployeeSheet(emp, "preview");
  } else if (event.actionId === "edit") {
    openEmployeeSheet(emp, "edit");
  } else if (event.actionId === "set_active") {
    promptStatusChange(emp, "active");
  } else if (event.actionId === "set_on_leave") {
    promptStatusChange(emp, "on_leave");
  } else if (event.actionId === "set_suspended") {
    promptStatusChange(emp, "suspended");
  } else if (event.actionId === "delete") {
    promptDelete(emp);
  }
}
</script>

<div class="h-full w-full flex flex-col overflow-hidden bg-background">
  <MainViewport
    name="employees-workspace"
    leftWidth={{ default: 240, min: 200 }}
  >
    <!-- Left Panel: Filter Navigation -->
    {#snippet left()}
      <SidebarNav
        title={m.employees_nav_title()}
        groups={[
          {
            title: m.employees_filter_status(),
            items: [
              {
                label: m.employees_filter_all(),
                badge: formatNumber(stats.total),
                isActive: statusFilter === "all",
                onclick: () => setStatusFilter("all"),
              },
              {
                label: m.employees_status_active(),
                badge: formatNumber(stats.active),
                isActive: statusFilter === "active",
                onclick: () => setStatusFilter("active"),
              },
              {
                label: m.employees_status_on_leave(),
                badge: formatNumber(stats.on_leave),
                isActive: statusFilter === "on_leave",
                onclick: () => setStatusFilter("on_leave"),
              },
              {
                label: m.employees_status_suspended(),
                badge: formatNumber(stats.suspended),
                isActive: statusFilter === "suspended",
                onclick: () => setStatusFilter("suspended"),
              },
              {
                label: m.employees_status_terminated(),
                badge: formatNumber(stats.terminated),
                isActive: statusFilter === "terminated",
                onclick: () => setStatusFilter("terminated"),
              },
              {
                label: getLocale() === "ar" ? "مستقيل" : "Resigned",
                isActive: statusFilter === "resigned",
                onclick: () => setStatusFilter("resigned"),
              },
            ],
          },
          {
            title: m.employees_filter_type(),
            items: [
              {
                label: m.ui_copy_all_types_f376a2ae(),
                badge: formatNumber(stats.total),
                isActive: typeFilter === "all",
                onclick: () => setTypeFilter("all"),
              },
              {
                label: m.employees_type_teacher(),
                isActive: typeFilter === "teacher",
                onclick: () => setTypeFilter("teacher"),
              },
              {
                label: getLocale() === "ar" ? "مدير مدرسة" : "Principal",
                isActive: typeFilter === "principal",
                onclick: () => setTypeFilter("principal"),
              },
              {
                label: m.employees_type_admin(),
                isActive: typeFilter === "admin",
                onclick: () => setTypeFilter("admin"),
              },
              {
                label: getLocale() === "ar" ? "مشرف" : "Supervisor",
                isActive: typeFilter === "supervisor",
                onclick: () => setTypeFilter("supervisor"),
              },
              {
                label: getLocale() === "ar" ? "محاسب" : "Accountant",
                isActive: typeFilter === "accountant",
                onclick: () => setTypeFilter("accountant"),
              },
              {
                label: getLocale() === "ar" ? "موظف" : "Staff",
                isActive: typeFilter === "staff",
                onclick: () => setTypeFilter("staff"),
              },
              {
                label: getLocale() === "ar" ? "سائق" : "Driver",
                isActive: typeFilter === "driver",
                onclick: () => setTypeFilter("driver"),
              },
              {
                label: getLocale() === "ar" ? "عامل" : "Worker",
                isActive: typeFilter === "worker",
                onclick: () => setTypeFilter("worker"),
              },
            ],
          },
        ]}
      >
        {#snippet headerAction()}
          {#if hasActiveFilters}
            <Button
              variant="ghost"
              size="icon"
              class="size-6 text-muted-foreground hover:text-foreground cursor-pointer"
              onclick={clearFilters}
              title={m.common_filter_clear()}
            >
              <XMark size={14} />
            </Button>
          {/if}
        {/snippet}
      </SidebarNav>
    {/snippet}

    <!-- Middle Panel: Main Datagrid -->
    {#snippet middle()}
      <div class="@container flex h-full min-w-0 flex-col gap-4 overflow-hidden p-3 lg:p-6">
        <!-- Top Stats Row using canonical Card primitive -->
        <div class="grid shrink-0 grid-cols-2 gap-3 @2xl:grid-cols-4">
          <Card class="flex items-center justify-between p-3.5 shadow-2xs">
            <div class="flex flex-col min-w-0 text-start">
              <span class="text-xs font-medium text-muted-foreground">{m.employees_total_count()}</span>
              <span class="font-mono text-lg font-bold text-foreground mt-0.5">{formatNumber(stats.total)}</span>
            </div>
          </Card>

          <Card class="flex items-center justify-between p-3.5 shadow-2xs">
            <div class="flex flex-col min-w-0 text-start">
              <span class="text-xs font-medium text-muted-foreground">{m.employees_active_count()}</span>
              <span class="font-mono text-lg font-bold text-emerald-600 dark:text-emerald-400 mt-0.5">{formatNumber(stats.active)}</span>
            </div>
          </Card>

          <Card class="flex items-center justify-between p-3.5 shadow-2xs">
            <div class="flex flex-col min-w-0 text-start">
              <span class="text-xs font-medium text-muted-foreground">{m.employees_on_leave_count()}</span>
              <span class="font-mono text-lg font-bold text-amber-600 dark:text-amber-400 mt-0.5">{formatNumber(stats.on_leave)}</span>
            </div>
          </Card>

          <Card class="flex items-center justify-between p-3.5 shadow-2xs">
            <div class="flex flex-col min-w-0 text-start">
              <span class="text-xs font-medium text-muted-foreground">{m.employees_suspended_count()}</span>
              <span class="font-mono text-lg font-bold text-rose-600 dark:text-rose-400 mt-0.5">{formatNumber(stats.suspended + stats.terminated)}</span>
            </div>
          </Card>
        </div>

        <!-- Table View with OrbisGrid -->
        <div class="flex-1 min-h-0 flex flex-col">
          {#if error}
            <div class="h-full w-full flex flex-col items-center justify-center p-6 text-center gap-3">
              <p class="text-xs text-destructive font-semibold">{extractErrorMessage(error)}</p>
              <Button variant="outline" size="sm" class="text-xs" onclick={() => employeesQuery.refetch()}>
                {m.common_retry()}
              </Button>
            </div>
          {:else}
            <OrbisGrid
              {columns}
              source={gridSource}
              loading={isLoading}
              height="100%"
              rtl={getLocale() === "ar"}
              clientQuery
              serverQuery
              search={searchQuery}
              searchPlaceholder={m.employees_search_placeholder()}
              onquerychange={(query: DataQuery) => updateSearch(query.search ?? "")}
              readonly
              onaction={handleGridAction}
              hasMore={employeesQuery.hasNextPage ?? false}
              onloadmore={loadMoreEmployees}
              emptyTitle={hasActiveFilters ? m.academics_schedule_no_search_results() : m.ui_copy_no_employees_found_967f15bd()}
              emptyDescription={hasActiveFilters ? m.ui_copy_try_adjusting_your_search_or_filters_2c9b3cb2() : ""}
            >
              {#snippet emptyActions()}
                {#if hasActiveFilters}
                  <Button variant="outline" size="sm" onclick={clearFilters}>{m.common_filter_clear()}</Button>
                {:else}
                  <Button variant="lime" size="sm" onclick={() => openEmployeeSheet(null, "create")}>
                    <Plus size={14} class="me-1.5" />
                    {m.employees_new_title()}
                  </Button>
                {/if}
              {/snippet}
              {#snippet toolbarActions()}
                <Button
                  variant="outline"
                  size="sm"
                  class="h-8 px-3 text-xs"
                  onclick={handleExport}
                >
                  <DocumentChartBar size={14} class="me-1.5" />
                  {m.common_export()}
                </Button>

                <Button
                  variant="lime"
                  size="sm"
                  class="h-8 px-3 text-xs font-semibold"
                  onclick={() => openEmployeeSheet(null, "create")}
                >
                  <Plus size={14} class="me-1.5" />
                  {m.employees_new_title()}
                </Button>
              {/snippet}
            </OrbisGrid>
          {/if}
        </div>
      </div>
    {/snippet}
  </MainViewport>

  <!-- Floating Bottom Action Bar for Selected Rows -->
  {#if selectedIds.size > 0}
    <div
      class="fixed bottom-6 left-1/2 -translate-x-1/2 z-50 w-[calc(100%-2rem)] max-w-md pointer-events-auto select-none"
    >
      <div class="bg-card/95 backdrop-blur-md border border-border shadow-2xl rounded-xl px-4 py-2.5 flex items-center justify-between gap-3 ring-1 ring-black/5 dark:ring-white/10">
        <div class="flex min-w-0 items-center gap-2.5 text-start">
          <span class="flex size-7 shrink-0 items-center justify-center rounded-full bg-primary/15 text-primary">
            <Users size={15} strokeWidth={2.5} />
          </span>
          <span class="truncate text-xs font-bold text-foreground">
            {formatNumber(selectedIds.size)} {m.ui_copy_selected_d87673e9()}
          </span>
        </div>

        <div class="flex shrink-0 items-center gap-2">
          {#if selectedIds.size === 1}
            {@const single = employees.find((e) => selectedIds.has(e.id))}
            {#if single}
              <Button
                type="button"
                variant="outline"
                size="sm"
                class="h-8 px-2.5 text-xs font-medium cursor-pointer gap-1.5"
                onclick={() => openEmployeeSheet(single, "preview")}
              >
                <Eye size={13} />
              </Button>
            {/if}
          {/if}

        </div>
      </div>
    </div>
  {/if}

  <!-- Multi-mode Employee Sheet (Preview / Create / Edit) -->
  <EmployeeSheet
    bind:open={sheetOpen}
    {orgId}
    bind:mode={sheetMode}
    employee={selectedEmployee}
    onSuccess={() => {
      employeesQuery.refetch();
      statsQuery.refetch();
    }}
  />
</div>
