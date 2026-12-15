import { goto } from "$app/navigation";
import { page } from "$app/state";
import * as m from "$lib/paraglide/messages";
import { getLocale, localizeHref } from "$lib/paraglide/runtime";
import { formatDate, formatNumber, l } from "$lib/core/i18n";
import { api, extractErrorMessage } from "$lib/api";
import type { EmployeeDetailDto } from "$lib/api/types";
import { buildExportFilename, exportToExcel } from "$lib/shared/utils/export";
import { confirmStore } from "$lib/stores";
import { openPrintDialog } from "$lib/stores/print.svelte";
import { toast } from "@orbis/ui";
import type {
  ActionItem,
  GridActionEvent,
  OrbisColumnDef,
} from "@orbis/svelte-grid";
import {
  createDeleteEmployeeMutation,
  createEmployeeStatsQuery,
  createEmployeesInfiniteQuery,
  createUpdateEmployeeStatusMutation,
} from "./queries";

export function createEmployeeDirectoryState(getOrgId: () => string) {
  let searchQuery = $state("");
  const statusFilter = $derived(page.url.searchParams.get("status") ?? "all");
  const typeFilter = $derived(page.url.searchParams.get("type") ?? "all");
  let selectedIds = $state<Set<string>>(new Set());

  let sheetOpen = $state(false);
  let sheetMode = $state<"create" | "edit">("create");
  let selectedEmployee = $state<EmployeeDetailDto | null>(null);
  let sheetLoad = 0;
  let isBulkProcessing = $state(false);

  const filterInput = $derived({
    query: searchQuery.trim() || undefined,
    status: statusFilter !== "all" ? statusFilter : undefined,
    employee_type: typeFilter !== "all" ? typeFilter : undefined,
  });

  const employeesQuery = createEmployeesInfiniteQuery(
    getOrgId,
    () => filterInput,
  );
  const statsQuery = createEmployeeStatsQuery(getOrgId);
  const statusMutation = createUpdateEmployeeStatusMutation();
  const deleteMutation = createDeleteEmployeeMutation();

  const employees = $derived(
    employeesQuery.data?.pages.flatMap((p) => p.items) ?? [],
  );
  const stats = $derived.by(() => {
    const raw = statsQuery.data;
    const suspended = Number(raw?.suspended ?? 0);
    const terminated = Number(raw?.terminated ?? 0);
    return {
      total: Number(raw?.total ?? raw?.all ?? 0),
      active: Number(raw?.active ?? 0),
      on_leave: Number(raw?.on_leave ?? 0),
      suspended,
      terminated,
      inactive_total: Number(raw?.inactive_total ?? suspended + terminated),
    };
  });
  const isLoading = $derived(employeesQuery.isLoading || statsQuery.isLoading);
  const error = $derived(
    (employeesQuery.data?.pages.length ? undefined : employeesQuery.error) ||
      statsQuery.error,
  );
  const hasActiveFilters = $derived(
    searchQuery !== "" || statusFilter !== "all" || typeFilter !== "all",
  );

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

  async function openEmployeeSheet(
    emp: EmployeeDetailDto | null,
    mode: "create" | "edit",
  ) {
    const request = ++sheetLoad;
    try {
      const detail = emp ? await api.getEmployee(emp.id) : null;
      if (request !== sheetLoad) return;
      selectedEmployee = detail;
      sheetMode = mode;
      sheetOpen = true;
    } catch (err) {
      if (request === sheetLoad) toast.error(extractErrorMessage(err));
    }
  }

  async function loadMoreEmployees() {
    const result = await employeesQuery.fetchNextPage();
    if (result.isError) throw result.error;
  }

  function updateSearch(query: string) {
    searchQuery = query;
  }

  function clearFilters() {
    searchQuery = "";
    if (statusFilter !== "all" || typeFilter !== "all") {
      void goto(localizeHref(`/${getOrgId()}/employees`), {
        keepFocus: true,
        noScroll: true,
      });
    }
  }

  function toggleSelect(id: string, forcedSelected?: boolean) {
    const next = new Set(selectedIds);
    if (
      forcedSelected === false ||
      (forcedSelected === undefined && next.has(id))
    ) {
      next.delete(id);
    } else {
      next.add(id);
    }
    selectedIds = next;
  }

  function clearSelection() {
    selectedIds = new Set();
  }

  const selectedLabels = $derived(
    [...selectedIds].map((id) => {
      const emp = employees.find((item) => item.id === id);
      return (
        l(emp?.full_name_ar, emp?.full_name) ||
        (emp ? `${emp.first_name} ${emp.last_name}`.trim() : "") ||
        emp?.employee_number ||
        m.export_entity_employees()
      );
    }),
  );

  function openDocumentPrint() {
    const ids = Array.from(selectedIds);
    openPrintDialog("employee", ids, selectedLabels, {
      scopes: [
        ...(ids.length
          ? [
              {
                id: "selected",
                label: m.common_print_multi_up_records_selected(),
                entityIds: ids,
                entityLabels: selectedLabels,
              },
            ]
          : []),
        {
          id: "filtered",
          label: m.common_print_scope(),
          entityIds: [],
          entityLabels: [],
          parameters: {
            employee_filter: filterInput,
          },
        },
      ],
    });
  }

  async function bulkUpdateStatus(targetStatus: string) {
    const ids = [...selectedIds];
    if (ids.length === 0 || isBulkProcessing) return;

    const confirmed = await confirmStore.prompt({
      title: m.ui_copy_confirm_status_change_7af3a189(),
      description: `${formatNumber(ids.length)} — ${getStatusLabel(targetStatus)}`,
      confirmText: m.ui_copy_confirm_change_6cd511d4(),
      cancelText: m.common_action_cancel(),
      variant:
        targetStatus === "suspended" || targetStatus === "terminated"
          ? "destructive"
          : "default",
    });
    if (!confirmed) return;

    isBulkProcessing = true;
    try {
      const results = await Promise.allSettled(
        ids.map((id) =>
          statusMutation.mutateAsync({ id, status: targetStatus }),
        ),
      );
      const failedIds = new Set<string>();
      let firstError: unknown;
      for (let i = 0; i < results.length; i += 1) {
        const res = results[i]!;
        if (res.status === "fulfilled") continue;
        failedIds.add(ids[i]!);
        if (firstError === undefined) firstError = res.reason;
      }
      selectedIds = failedIds;
      if (failedIds.size === 0) {
        toast.success(m.employees_status_updated());
      } else {
        toast.error(extractErrorMessage(firstError));
      }
    } catch (err) {
      toast.error(extractErrorMessage(err));
    } finally {
      isBulkProcessing = false;
    }
  }

  async function bulkDeleteEmployees() {
    const ids = [...selectedIds];
    if (ids.length === 0 || isBulkProcessing) return;

    const confirmed = await confirmStore.prompt({
      title: m.ui_copy_delete_employee_record_0b2d4552(),
      description: `${formatNumber(ids.length)} ${m.export_entity_employees()}`,
      confirmText: m.ui_copy_delete_681d59c5(),
      cancelText: m.common_action_cancel(),
      variant: "destructive",
    });
    if (!confirmed) return;

    isBulkProcessing = true;
    try {
      const results = await Promise.allSettled(
        ids.map((id) => deleteMutation.mutateAsync(id)),
      );
      const failedIds = new Set<string>();
      let firstError: unknown;
      for (let i = 0; i < results.length; i += 1) {
        const res = results[i]!;
        if (res.status === "fulfilled") continue;
        failedIds.add(ids[i]!);
        if (firstError === undefined) firstError = res.reason;
      }
      selectedIds = failedIds;
      if (failedIds.size === 0) {
        toast.success(m.ui_copy_employee_deleted_successfully_d6f925d3());
      } else {
        toast.error(extractErrorMessage(firstError));
      }
    } catch (err) {
      toast.error(extractErrorMessage(err));
    } finally {
      isBulkProcessing = false;
    }
  }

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
      const next = new Set(selectedIds);
      next.delete(emp.id);
      selectedIds = next;
      if (selectedEmployee && selectedEmployee.id === emp.id) {
        sheetOpen = false;
        selectedEmployee = null;
      }
    } catch (err) {
      toast.error(extractErrorMessage(err));
    }
  }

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
        for (let p = 2; p <= firstPage.total_pages; p += 1) {
          const nextPage = await api.listEmployees({ ...filter, page: p });
          dataset.push(...nextPage.items);
        }
      }

      const saved = await exportToExcel(
        buildExportFilename([m.export_filename_employees_roster()]),
        dataset,
        [
          {
            header: m.operations_ui_employee_number(),
            accessor: (e) => e.employee_number || "—",
            align: "center",
          },
          {
            header: m.operations_ui_full_name(),
            accessor: (e) =>
              e.full_name || e.full_name_ar || `${e.first_name} ${e.last_name}`,
          },
          {
            header: m.operations_ui_national_id(),
            accessor: (e) => e.national_id || "—",
            align: "center",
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
            align: "center",
          },
          {
            header: m.operations_ui_user_account(),
            accessor: (e) => e.username || m.operations_ui_not_linked(),
          },
          {
            header: m.operations_ui_hire_date(),
            accessor: (e) =>
              e.hire_date ? formatDate(e.hire_date, "date") : "—",
            align: "center",
          },
          {
            header: m.operations_ui_phone_number(),
            accessor: (e) => e.phone || "—",
            align: "center",
          },
          { header: m.operations_ui_email(), accessor: (e) => e.email || "—" },
        ],
        {
          title: m.export_title_employees_roster(),
          sheetName: m.export_sheet_employees(),
        },
      );
      if (saved) toast.success(m.operations_ui_employee_export_success());
    } catch (err) {
      toast.error(extractErrorMessage(err));
    }
  }

  const employeeActions: ActionItem[] = [
    {
      id: "edit",
      label: m.ui_copy_edit_details_bb482293(),
      icon: "PencilSquare",
    },
    {
      id: "person_details",
      label: m.common_personal_info(),
      icon: "User",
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
    employees.map((emp, i) => ({
      ...emp,
      __idx: i + 1,
      __selected: selectedIds.has(emp.id),
      full_name:
        l(emp.full_name_ar, emp.full_name) ||
        `${emp.first_name} ${emp.last_name}`,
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
    })),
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

  let personSheetOpen = $state(false);
  let selectedPersonId = $state<string | null>(null);

  function openPersonSheet(personId: string | null | undefined) {
    if (!personId) return;
    selectedPersonId = personId;
    personSheetOpen = true;
  }

  function handleGridAction(event: GridActionEvent) {
    const emp = event.row as unknown as EmployeeDetailDto;
    if (!emp) return;

    if (event.actionId === "toggle-select" || event.actionId === "select") {
      toggleSelect(emp.id, event.selected);
    } else if (event.actionId === "select-all") {
      const next = new Set(selectedIds);
      for (const id of event.selectedIds ?? []) {
        if (event.selected) next.add(id);
        else next.delete(id);
      }
      selectedIds = next;
    } else if (event.actionId === "person_details") {
      openPersonSheet(emp.person_id);
    } else if (
      event.actionId === "edit" ||
      event.actionId === "dblclick" ||
      event.actionId === "profile"
    ) {
      void openEmployeeSheet(emp, "edit");
    } else if (event.actionId === "set_active") {
      void promptStatusChange(emp, "active");
    } else if (event.actionId === "set_on_leave") {
      void promptStatusChange(emp, "on_leave");
    } else if (event.actionId === "set_suspended") {
      void promptStatusChange(emp, "suspended");
    } else if (event.actionId === "delete") {
      void promptDelete(emp);
    }
  }

  return {
    get searchQuery() {
      return searchQuery;
    },
    get selectedIds() {
      return selectedIds;
    },
    get isBulkProcessing() {
      return isBulkProcessing;
    },
    clearSelection,
    openDocumentPrint,
    bulkUpdateStatus,
    bulkDeleteEmployees,
    get sheetOpen() {
      return sheetOpen;
    },
    set sheetOpen(value) {
      sheetOpen = value;
    },
    get sheetMode() {
      return sheetMode;
    },
    set sheetMode(value) {
      sheetMode = value;
    },
    get selectedEmployee() {
      return selectedEmployee;
    },
    get employees() {
      return employees;
    },
    get personSheetOpen() {
      return personSheetOpen;
    },
    set personSheetOpen(v: boolean) {
      personSheetOpen = v;
    },
    get selectedPersonId() {
      return selectedPersonId;
    },
    openPersonSheet,
    get stats() {
      return stats;
    },
    get isLoading() {
      return isLoading;
    },
    get error() {
      return error;
    },
    get hasActiveFilters() {
      return hasActiveFilters;
    },
    get hasNextPage() {
      return employeesQuery.hasNextPage ?? false;
    },
    get gridSource() {
      return gridSource;
    },
    get columns() {
      return columns;
    },
    refetch: () => {
      employeesQuery.refetch();
      statsQuery.refetch();
    },
    openEmployeeSheet,
    loadMoreEmployees,
    updateSearch,
    clearFilters,
    handleExport,
    handleGridAction,
  };
}
