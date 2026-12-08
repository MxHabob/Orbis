<script lang="ts">
import { onMount } from "svelte";
import {
  api,
  extractErrorMessage,
  type CostCenterDto,
  type OrgUnitDto,
} from "$lib/api";
import { isAr, l } from "$lib/core/i18n";
import * as m from "$lib/paraglide/messages";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { toast, LoadingIndicator } from "@orbis/ui";
import { Plus, Refresh, Search, XMark } from "@orbis/icons";
import {
  OrbisGrid,
  type GridActionEvent,
  type OrbisColumnDef,
} from "@orbis/svelte-grid";
import FinanceInlineFormCard from "./components/finance-inline-form-card.svelte";
import SearchableSelect from "$lib/shared/components/searchable-select.svelte";
import { confirmStore } from "$lib/stores";

let { orgId }: { orgId: string } = $props();

let items = $state<CostCenterDto[]>([]);
let orgUnits = $state<OrgUnitDto[]>([]);
let isLoading = $state(true);
let isSubmitting = $state(false);
let showForm = $state(false);
let formError = $state("");
let searchQuery = $state("");

let code = $state("");
let name = $state("");
let nameAr = $state("");
let centerType = $state("department");
let parentId = $state<string | null>(null);
let orgUnitId = $state<string | null>(null);

const centerTypeOptions = $derived([
  { value: "department", label: m.finance_ui_cc_type_department() },
  { value: "branch", label: m.finance_ui_cc_type_branch() },
  { value: "program", label: m.finance_ui_cc_type_program() },
  { value: "project", label: m.finance_ui_cc_type_project() },
  { value: "general", label: m.finance_ui_cc_type_general() },
]);

const branches = $derived(
  orgUnits.filter((u) => u.is_active && u.unit_type === "branch"),
);
const orgUnitsById = $derived(new Map(orgUnits.map((u) => [u.id, u])));

onMount(() => {
  void loadData();
});

async function loadData() {
  isLoading = true;
  try {
    const [ccList, units] = await Promise.all([
      api.listCostCenters(),
      api.listOrgUnits().catch(() => []),
    ]);
    items = ccList;
    orgUnits = units;
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isLoading = false;
  }
}

function clearForm() {
  code = "";
  name = "";
  nameAr = "";
  centerType = "department";
  parentId = null;
  orgUnitId = null;
  formError = "";
}

async function handleSave(continueEntry: boolean) {
  if (isSubmitting) return;
  formError = "";
  if (!code.trim() || !name.trim()) {
    formError = m.finance_ui_cc_code_name_required();
    return;
  }
  isSubmitting = true;
  try {
    await api.createCostCenter({
      code: code.trim(),
      name: name.trim(),
      name_ar: nameAr.trim() || null,
      center_type: centerType,
      parent_id: parentId || null,
      org_unit_id: orgUnitId || null,
    });
    toast.success(m.finance_ui_cc_saved());
    clearForm();
    if (!continueEntry) showForm = false;
    await loadData();
  } catch (err) {
    formError = extractErrorMessage(err);
  } finally {
    isSubmitting = false;
  }
}

async function handleDelete(cc: CostCenterDto) {
  const ok = await confirmStore.prompt({
    title: m.finance_ui_cc_delete_title(),
    description: `${cc.code} — ${l(cc.name_ar, cc.name)}`,
    confirmText: m.finance_ui_delete(),
    cancelText: m.finance_ui_cancel(),
    variant: "destructive",
  });
  if (!ok) return;
  try {
    await api.deleteCostCenter(cc.id);
    toast.success(m.finance_ui_cc_deleted());
    await loadData();
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}

const gridSource = $derived(
  items.map((cc, idx) => {
    const branch = cc.org_unit_id
      ? orgUnitsById.get(cc.org_unit_id)
      : undefined;
    return {
      ...cc,
      __idx: idx + 1,
      name_display: l(cc.name_ar, cc.name) || "—",
      type_display:
        centerTypeOptions.find((t) => t.value === cc.center_type)?.label ??
        cc.center_type,
      branch_display: branch ? l(branch.name_ar, branch.name) : "—",
    };
  }),
);

const columns = $derived<OrbisColumnDef[]>([
  {
    id: "__idx",
    prop: "__idx",
    header: "#",
    name: "#",
    width: 55,
    size: 55,
    readonly: true,
  },
  {
    id: "code",
    prop: "code",
    header: m.finance_ui_cc_code(),
    name: "code",
    width: 130,
    size: 130,
    readonly: true,
  },
  {
    id: "name_display",
    prop: "name_display",
    header: m.finance_ui_cc_name(),
    name: "name",
    minWidth: 200,
    readonly: true,
  },
  {
    id: "type_display",
    prop: "type_display",
    header: m.finance_ui_cc_type(),
    name: "type",
    width: 130,
    size: 130,
    readonly: true,
  },
  {
    id: "branch_display",
    prop: "branch_display",
    header: m.finance_ui_cc_branch(),
    name: "branch",
    width: 160,
    size: 160,
    readonly: true,
  },
  {
    id: "actions",
    prop: "id",
    header: "",
    name: "actions",
    width: 72,
    size: 72,
    type: "action",
    meta: {
      items: [
        {
          id: "delete",
          label: m.finance_ui_delete(),
          variant: "destructive",
        },
      ],
    },
    readonly: true,
  },
]);

function handleGridAction(event: GridActionEvent) {
  if (event.actionId === "delete") {
    const cc = items.find((item) => item.id === event.row?.id);
    if (cc) void handleDelete(cc);
  }
}
</script>

<div class="flex h-full min-h-0 w-full flex-col overflow-hidden p-6 font-sans bg-background/50">
  <div class="flex min-h-0 w-full flex-1 flex-col gap-4">
    <header class="flex shrink-0 items-center justify-between gap-4">
      <Button
        variant={showForm ? "secondary" : "default"}
        size="sm"
        class="h-8 px-3 text-xs font-bold shrink-0 gap-1.5"
        onclick={() => { showForm = !showForm; }}
      >
        {#if showForm}
          <XMark size={14} />
          <span>{m.finance_ui_cancel()}</span>
        {:else}
          <Plus size={14} />
          <span>{m.finance_ui_cc_new()}</span>
        {/if}
      </Button>

      <div class="flex items-center gap-2">
        <div class="relative w-48 sm:w-64">
          <Search size={14} class="absolute inset-s-2.5 top-1/2 -translate-y-1/2 text-muted-foreground pointer-events-none" />
          <Input
            type="text"
            placeholder={m.finance_ui_cc_search_placeholder()}
            bind:value={searchQuery}
            class="h-8 ps-8 text-xs bg-card border-border/60"
          />
        </div>
        <Button variant="ghost" size="icon-sm" onclick={loadData} disabled={isLoading}>
          {#if isLoading}<LoadingIndicator size={14} />{:else}<Refresh size={14} />{/if}
        </Button>
      </div>
    </header>

    {#if showForm}
      <FinanceInlineFormCard
        title={m.finance_ui_cc_add()}
        busy={isSubmitting}
        errorMessage={formError}
        repeatable
        onsave={handleSave}
        onclose={() => { showForm = false; formError = ""; }}
      >
        <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <div>
            <Label class="text-xs font-semibold mb-1 block">{m.finance_ui_cc_code()}</Label>
            <Input bind:value={code} placeholder="CC-100" class="h-8 text-xs font-mono" />
          </div>
          <div>
            <Label class="text-xs font-semibold mb-1 block">{m.finance_ui_cc_name_en()}</Label>
            <Input bind:value={name} placeholder="Academic Operations" class="h-8 text-xs" />
          </div>
          <div>
            <Label class="text-xs font-semibold mb-1 block">{m.finance_ui_cc_name_ar()}</Label>
            <Input bind:value={nameAr} placeholder={m.finance_ui_cc_name_ar_placeholder()} class="h-8 text-xs" />
          </div>
          <div>
            <Label class="text-xs font-semibold mb-1 block">{m.finance_ui_cc_type()}</Label>
            <Select type="single" bind:value={centerType}>
              <SelectTrigger class="h-8 w-full text-xs">
                <span>{centerTypeOptions.find((t) => t.value === centerType)?.label ?? centerType}</span>
              </SelectTrigger>
              <SelectContent>
                {#each centerTypeOptions as opt (opt.value)}
                  <SelectItem value={opt.value}>{opt.label}</SelectItem>
                {/each}
              </SelectContent>
            </Select>
          </div>
          <div>
            <Label class="text-xs font-semibold mb-1 block">{m.finance_ui_cc_parent()}</Label>
            <SearchableSelect
              size="sm"
              bind:value={parentId}
              {items}
              allowClear
              placeholder={m.finance_ui_cc_root_placeholder()}
              getItemValue={(cc) => cc.id}
              getItemLabel={(cc) => `${cc.code} · ${l(cc.name_ar, cc.name) ?? ""}`}
            />
          </div>
          <div>
            <Label class="text-xs font-semibold mb-1 block">{m.finance_ui_cc_linked_branch()}</Label>
            <SearchableSelect
              size="sm"
              bind:value={orgUnitId}
              items={branches}
              allowClear
              placeholder={m.finance_ui_cc_general_placeholder()}
              getItemValue={(b) => b.id ?? ""}
              getItemLabel={(b) => l(b.name_ar, b.name) ?? ""}
            />
          </div>
        </div>

        {#snippet actions(continueButton)}
          <div class="flex justify-end gap-2">
            <Button type="button" variant="ghost" size="sm" class="h-8 text-xs" onclick={clearForm}>
              {m.finance_ui_clear()}
            </Button>
            <Button type="submit" size="sm" class="h-8 text-xs font-bold px-4" disabled={isSubmitting}>
              {isSubmitting ? m.finance_ui_saving() : m.finance_ui_save()}
            </Button>
            {@render continueButton?.()}
          </div>
        {/snippet}
      </FinanceInlineFormCard>
    {/if}

    <div class="flex-1 min-h-0 overflow-hidden">
      <OrbisGrid
        {columns}
        source={gridSource}
        loading={isLoading}
        clientQuery
        showSearch={false}
        search={searchQuery}
        onaction={handleGridAction}
        rtl={isAr()}
        readonly
        emptyTitle={m.finance_ui_cc_empty()}
      />
    </div>
  </div>
</div>
