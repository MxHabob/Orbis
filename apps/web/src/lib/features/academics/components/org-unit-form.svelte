<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { api, type OrgUnitDto } from "$lib/api";
import { orgUnitInputSchema } from "@orbis/schemas";
import { FormController } from "$lib/shared/forms/form-controller.svelte";
import { FormField } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { l } from "$lib/core/i18n";
import { createOrgUnitsQuery } from "$lib/features/settings/queries";
import { SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectItem,
} from "@orbis/ui/select";
import { EmployeeSelect } from "$lib/features/employees";
import { toast } from "@orbis/ui";
import { untrack } from "svelte";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { suggestLocalTranslation } from "$lib/shared/translation/local-engine";

let {
  orgId,
  unit = null,
  defaultParentId = "",
  rootBranch = false,
  onSuccess,
  onCancel,
}: {
  orgId: string;
  unit?: OrgUnitDto | null;
  defaultParentId?: string;
  rootBranch?: boolean;
  onSuccess: (unit: OrgUnitDto) => void;
  onCancel: () => void;
} = $props();

const isEdit = $derived(!!unit);

const initUnit = untrack(() => unit);
const initParentId = untrack(() => defaultParentId);

const unitsQuery = createOrgUnitsQuery(() => orgId);
const unitsList = $derived(unitsQuery.data ?? []);
const initialParent = untrack(() =>
  unitsList.find((item) => item.id === initParentId),
);
const suggestedChildTypes: Record<string, string> = {
  college: "department",
  building: "facility",
  stage: "section",
  department: "program",
};
const suggestedType = suggestedChildTypes[initialParent?.unit_type ?? ""] ?? "stage";
const root = "__root__";
let showDetails = $state(false);

const eligibleParents = $derived(
  unitsList.filter(
    (candidate) =>
      candidate.id !== unit?.id &&
      (!unit?.path || !candidate.path.startsWith(unit.path)),
  ),
);

const form = new FormController({
  initialValues: {
    name: initUnit?.name || "",
    name_ar: initUnit?.name_ar || "",
    code: initUnit?.code || "",
    unit_type:
      initUnit?.unit_type ||
      (untrack(() => rootBranch) ? "branch" : suggestedType),
    parent_id: initUnit?.parent_id || initParentId || "",
    head_id: initUnit?.head_id || "",
    capacity: initUnit?.capacity ?? null,
    room_number: initUnit?.room_number || "",
    floor: initUnit?.floor ?? null,
    building: initUnit?.building || "",
    data_isolation: initUnit?.data_isolation || "shared",
  },
  schema: orgUnitInputSchema,
  normalize: (values) => ({
    ...values,
    name: values.name.trim() || values.name_ar.trim(),
  }),
});

function fieldError(field: string): string | undefined {
  return form.errors[field]?.[0];
}

const unitTypeOptions = $derived([
  { value: "branch", label: m.common_org_unit_branch() },
  { value: "stage", label: m.common_org_unit_stage() },
  { value: "section", label: m.common_org_unit_section() },
  { value: "college", label: m.common_org_unit_college() },
  { value: "department", label: m.common_org_unit_department() },
  { value: "program", label: m.common_org_unit_program() },
  { value: "building", label: m.common_org_unit_building() },
  { value: "facility", label: m.common_org_unit_facility() },
]);
const isBranch = $derived(["branch", "campus"].includes(form.values.unit_type));
const hasLocation = $derived(
  ["building", "facility"].includes(form.values.unit_type),
);
const parentLocked = $derived(
  rootBranch || (isEdit && Boolean(unit?.children_count)),
);
const selectedParent = $derived(unitsList.find((entry) => entry.id === form.values.parent_id));
const parentPath = $derived.by(() => {
  const ancestors = [];
  const visited = new Set<string>();
  let id = form.values.parent_id;
  while (id && !visited.has(id)) {
    visited.add(id);
    const parent = unitsList.find((item) => item.id === id);
    if (!parent) break;
    ancestors.unshift(l(parent.name_ar, parent.name));
    id = parent.parent_id ?? "";
  }
  return [m.common_org_unit_root(), ...ancestors].join(" / ");
});

async function handleSubmit(e: SubmitEvent) {
  e.preventDefault();
  let saved: OrgUnitDto | undefined;
  const submitted = await form.submit(async (values) => {
    const payload = {
      ...values,
      ...(!isEdit && !hasLocation && !isBranch
        ? {
            capacity: undefined,
            floor: undefined,
            building: undefined,
            room_number: undefined,
          }
        : {}),
      name: values.name.trim() || values.name_ar?.trim() || "",
      name_ar: values.name_ar?.trim() || values.name.trim(),
      parent_id: values.parent_id || undefined,
      head_id: values.head_id || undefined,
    };
    if (isEdit && unit) {
      saved = await api.updateOrgUnit(unit.id, payload);
      toast.success(m.common_org_unit_update_success());
    } else {
      saved = await api.createOrgUnit(payload);
      toast.success(m.common_org_unit_create_success());
    }
  });
  if (submitted && saved) onSuccess(saved);
  else if (!form.formError && Object.keys(form.errors).length > 0)
    toast.error(m.common_org_unit_error_name_required());
}
</script>

<form onsubmit={handleSubmit} class="flex h-full flex-col overflow-hidden text-start">
  <SheetHeader class="shrink-0 border-b px-5 py-4 text-start">
    <SheetTitle class="text-base font-semibold">
      {isEdit ? m.common_org_unit_edit_title() : rootBranch ? m.ui_copy_add_branch_bbb91ff4() : defaultParentId ? m.settings_ui_add_subunit() : m.common_org_unit_add_title()}
    </SheetTitle>
  </SheetHeader>

  <div class="flex-1 space-y-4 overflow-y-auto p-5">
    <BilingualNameFields
      arId="unit_name_ar"
      enId="unit_name_en"
      arLabel={m.common_org_unit_name_ar()}
      enLabel={m.common_org_unit_name_en()}
      bind:arValue={form.values.name_ar}
      bind:enValue={form.values.name}
      arPlaceholder={m.common_org_unit_name_ar_placeholder()}
      enPlaceholder={m.common_org_unit_name_en_placeholder()}
      arError={fieldError("name_ar")}
      enError={fieldError("name")}
      kind="label"
      showEnglish={showDetails}
      requestSuggestion={suggestLocalTranslation}
      arRequired={!isEdit}
      disabled={form.isSubmitting}
      loadingMessage={m.bilingual_entry_loading()}
      failureMessage={m.bilingual_entry_failure()}
    />

    <div class="grid gap-3 sm:grid-cols-2">
      <FormField id="unit-type" label={m.common_org_unit_type()} error={fieldError("unit_type")} required>
        {#snippet children()}
          <Select type="single" value={form.values.unit_type} disabled={rootBranch || form.isSubmitting}
            onValueChange={(value) => { if (value) form.setField("unit_type", value); }}>
            <SelectTrigger id="unit-type" class="w-full">
              {unitTypeOptions.find((option) => option.value === form.values.unit_type)?.label ?? form.values.unit_type}
            </SelectTrigger>
            <SelectContent>
              {#each unitTypeOptions as option (option.value)}
                <SelectItem value={option.value}>{option.label}</SelectItem>
              {/each}
            </SelectContent>
          </Select>
        {/snippet}
      </FormField>
      <FormField id="unit-parent" label={m.common_org_unit_parent()} error={fieldError("parent_id")}>
        {#snippet children()}
          {#if parentLocked}
            <div class="flex min-h-8 items-center rounded-md border px-2 text-sm">{parentPath}</div>
          {:else}
            <Select type="single" value={form.values.parent_id || root} disabled={form.isSubmitting || unitsQuery.isPending || unitsQuery.isError}
              onValueChange={(value) => { if (value) form.setField("parent_id", value === root ? "" : value); }}>
              <SelectTrigger id="unit-parent" class="w-full">
                {selectedParent ? l(selectedParent.name_ar, selectedParent.name) : !form.values.parent_id ? m.common_org_unit_root() : unitsQuery.isPending ? m.common_loading() : m.common_unassigned()}
              </SelectTrigger>
              <SelectContent>
                {#if !isEdit || !unit?.parent_id}
                  <SelectItem value={root}>{m.common_org_unit_root()}</SelectItem>
                {/if}
                {#each eligibleParents as item (item.id)}
                  <SelectItem value={item.id}>{l(item.name_ar, item.name)}</SelectItem>
                {/each}
              </SelectContent>
            </Select>
          {/if}
        {/snippet}
      </FormField>
    </div>

    {#if unitsQuery.isError && !rootBranch}
      <Button type="button" variant="outline" size="sm" onclick={() => unitsQuery.refetch()}>{m.common_retry()}</Button>
    {/if}
    {#if !isEdit && !parentLocked}
      <p class="text-xs text-muted-foreground">
        {parentPath}{form.values.name_ar.trim() ? ` / ${form.values.name_ar.trim()}` : ""}
      </p>
    {/if}

    {#if isBranch}
      {@render access()}
    {/if}
    {#if hasLocation}
      {@render location()}
    {/if}

    <Button type="button" variant="ghost" size="sm" aria-expanded={showDetails}
      onclick={() => { showDetails = !showDetails; }}>{m.common_org_unit_more_details()}</Button>

    {#if showDetails}
    <!-- Code & Head of Unit -->
    <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
      <FormField id="unit_code" label={m.common_org_unit_code()} error={fieldError("code")}>
        {#snippet children()}
        <Input
          id="unit_code"
          type="text"
          bind:value={form.values.code}
          placeholder={m.common_org_unit_code()}
          disabled={form.isSubmitting}
          class="text-xs font-mono h-9"
        />
        {/snippet}
      </FormField>

      <FormField label={m.common_org_unit_head()} error={fieldError("head_id")}>
        {#snippet children()}
        <EmployeeSelect
          bind:value={form.values.head_id}
          {orgId}
          placeholder={m.common_org_unit_none()}
        />
        {/snippet}
      </FormField>
    </div>

      {#if !isBranch}{@render access()}{/if}
      {#if !hasLocation && (isEdit || isBranch)}{@render location()}{/if}
    {/if}

    {#snippet access()}
    <!-- Data Isolation -->
    <FormField id="unit-isolation" label={m.common_org_unit_isolation()} error={fieldError("data_isolation")} required>
      {#snippet children()}
      <Select type="single" value={form.values.data_isolation} disabled={form.isSubmitting}
        onValueChange={(value) => { if (value) form.setField("data_isolation", value); }}>
        <SelectTrigger id="unit-isolation" class="h-9 text-xs w-full">
          {form.values.data_isolation === "isolated" ? m.common_org_unit_isolated() : form.values.data_isolation === "read_only" ? m.common_org_unit_read_only() : m.common_org_unit_shared()}
        </SelectTrigger>
        <SelectContent class="text-xs">
          <SelectItem value="shared">{m.common_org_unit_shared()}</SelectItem>
          <SelectItem value="isolated">{m.common_org_unit_isolated()}</SelectItem>
          <SelectItem value="read_only">{m.common_org_unit_read_only()}</SelectItem>
        </SelectContent>
      </Select>
      {/snippet}
    </FormField>

    {/snippet}

    {#snippet location()}
    <div class="border-t border-border/30 pt-3 flex flex-col gap-3">
      <h2 class="text-sm font-semibold">{m.common_org_unit_location()}</h2>
      <div class="grid grid-cols-2 md:grid-cols-4 gap-3">
        <FormField id="unit_bld" label={m.common_org_unit_building()} error={fieldError("building")}>
          {#snippet children()}<Input id="unit_bld" type="text" bind:value={form.values.building} placeholder={m.common_org_unit_building_placeholder()} disabled={form.isSubmitting} class="text-xs h-8" />{/snippet}
        </FormField>
        <FormField id="unit_floor" label={m.common_rooms_label_floor()} error={fieldError("floor")}>
          {#snippet children()}<Input id="unit_floor" type="number" bind:value={form.values.floor} placeholder="1" disabled={form.isSubmitting} class="text-xs h-8" />{/snippet}
        </FormField>
        <FormField id="unit_room" label={m.common_org_unit_room()} error={fieldError("room_number")}>
          {#snippet children()}<Input id="unit_room" type="text" bind:value={form.values.room_number} placeholder={m.common_org_unit_room_placeholder()} disabled={form.isSubmitting} class="text-xs h-8" />{/snippet}
        </FormField>
        <FormField id="unit_cap" label={m.common_org_unit_capacity()} error={fieldError("capacity")}>
          {#snippet children()}<Input id="unit_cap" type="number" bind:value={form.values.capacity} placeholder={m.common_org_unit_capacity_placeholder()} disabled={form.isSubmitting} class="text-xs h-8" />{/snippet}
        </FormField>
      </div>
    </div>
    {/snippet}

    {#if form.formError}<p role="alert" class="text-sm text-destructive">{form.formError}</p>{/if}
  </div>

  <!-- Actions -->
  <div class="px-6 py-3 border-t border-border/40 flex items-center justify-end gap-2 shrink-0 bg-muted/20">
    <Button
      type="button"
      variant="ghost"
      size="sm"
      onclick={onCancel}
      disabled={form.isSubmitting}
      class="text-xs cursor-pointer"
    >
      {m.common_action_cancel()}
    </Button>
    <Button
      type="submit"
      variant="default"
      size="sm"
      class="font-semibold px-6 text-xs cursor-pointer"
      disabled={form.isSubmitting || Boolean(form.values.parent_id && !selectedParent)}
    >
      {form.isSubmitting ? m.common_state_saving() : isEdit ? m.common_org_unit_update() : m.common_org_unit_create()}
    </Button>
  </div>
</form>
