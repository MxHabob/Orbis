<!-- Margins standardized per UI fix (2026-11-30) -->
<!--
@component BranchForm
Form for creating or editing an organizational branch / campus.
Follows the standard Orbis Settings Sheet design system and shared UI components.
-->
<script lang="ts">
import { untrack } from "svelte";
import * as m from "$lib/paraglide/messages";
import { api, type OrgUnitDto, extractErrorMessage } from "$lib/api";
import { FormField } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { Checkbox } from "@orbis/ui/checkbox";
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectItem,
} from "@orbis/ui/select";
import { SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import { EmployeeSelect } from "$lib/features/employees";
import { toast } from "@orbis/ui";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { suggestLocalTranslation } from "$lib/shared/translation/local-engine";

let {
  orgId,
  branch = null,
  onSuccess,
  onCancel,
}: {
  orgId: string;
  branch?: OrgUnitDto | null;
  onSuccess: (unit: OrgUnitDto) => void;
  onCancel: () => void;
} = $props();

const isEdit = $derived(!!branch);
const initialBranch = untrack(() => branch);

// Form Fields
let nameAr = $state(initialBranch?.name_ar || "");
let nameEn = $state(initialBranch?.name || "");
let code = $state(initialBranch?.code || "");
let headId = $state<string | null>(initialBranch?.head_id || null);
let dataIsolation = $state<string>(initialBranch?.data_isolation || "shared");
let capacity = $state<number | null>(initialBranch?.capacity ?? null);
let building = $state(initialBranch?.building || "");
let floor = $state<number | null>(initialBranch?.floor ?? null);
let roomNumber = $state(initialBranch?.room_number || "");
let isActive = $state(initialBranch ? initialBranch.is_active : true);

let isSubmitting = $state(false);
let showDetails = $state(false);
let errors = $state<Record<string, string>>({});

function validate(): boolean {
  errors = {};
  if (!nameAr.trim() && !nameEn.trim()) {
    errors.nameAr = m.ui_copy_branch_name_is_required_6a82e12f();
  }
  return Object.keys(errors).length === 0;
}

async function handleSubmit(e: SubmitEvent) {
  e.preventDefault();
  if (isSubmitting || !validate()) return;

  isSubmitting = true;
  try {
    const finalNameAr = nameAr.trim() || nameEn.trim();
    const finalNameEn = nameEn.trim() || nameAr.trim();

    let saved: OrgUnitDto;
    if (isEdit && branch) {
      saved = await api.updateOrgUnit(branch.id, {
        name: finalNameEn,
        name_ar: finalNameAr,
        code: code.trim() || undefined,
        unit_type: branch.unit_type,
        head_id: headId?.trim() || undefined,
        capacity: capacity ?? undefined,
        building: building.trim() || undefined,
        floor: floor ?? undefined,
        room_number: roomNumber.trim() || undefined,
        data_isolation: dataIsolation,
        is_active: isActive,
      });
      toast.success(m.ui_copy_branch_updated_successfully_b1250bdb());
    } else {
      saved = await api.createOrgUnit({
        name: finalNameEn,
        name_ar: finalNameAr,
        code: code.trim() || undefined,
        unit_type: "branch",
        head_id: headId?.trim() || undefined,
        capacity: capacity ?? undefined,
        building: building.trim() || undefined,
        floor: floor ?? undefined,
        room_number: roomNumber.trim() || undefined,
        data_isolation: dataIsolation,
        is_active: isActive,
      });
      toast.success(m.ui_copy_branch_created_successfully_7eab8b34());
    }
    onSuccess(saved);
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isSubmitting = false;
  }
}
</script>

<form onsubmit={handleSubmit} class="flex flex-col h-full overflow-hidden text-start">
  <!-- Sheet Header -->
  <SheetHeader class="px-6 py-4 border-b border-border/40 shrink-0">
    <SheetTitle class="text-base font-bold text-foreground">
      {isEdit ? m.ui_copy_edit_branch_8fab4955() : m.ui_copy_add_branch_bbb91ff4()}
    </SheetTitle>
  </SheetHeader>

  <!-- Form Body -->
  <div class="flex-1 overflow-y-auto p-6 space-y-4 scrollbar-hide">
    <BilingualNameFields
      arId="branch_name_ar"
      enId="branch_name_en"
      arLabel={m.ui_copy_branch_name_arabic_008219c2()}
      enLabel={m.ui_copy_branch_name_english_533d70f3()}
      bind:arValue={nameAr}
      bind:enValue={nameEn}
      arPlaceholder={m.ui_copy_e_g_main_branch_riyadh_7bbe0d3f()}
      enPlaceholder={m.settings_ui_branch_name_example()}
      arError={errors.nameAr}
      kind="label"
      showEnglish={showDetails}
      requestSuggestion={suggestLocalTranslation}
      arRequired
      disabled={isSubmitting}
      loadingMessage={m.bilingual_entry_loading()}
      failureMessage={m.bilingual_entry_failure()}
    />

    {#if !isEdit}
      <p class="text-xs text-muted-foreground">{m.common_org_unit_root()}{nameAr.trim() ? ` / ${nameAr.trim()}` : ""}</p>
    {/if}

    <!-- Data Isolation Selector -->
    <FormField id="branch_isolation" label={m.ui_copy_data_isolation_scope_a497a98b()} required>
      {#snippet children()}
      <Select type="single" value={dataIsolation} onValueChange={(v) => (dataIsolation = v ?? "shared")} disabled={isSubmitting}>
        <SelectTrigger class="h-9 text-sm w-full">
          {dataIsolation === "isolated" ? m.ui_copy_strict_isolated_05b9e70c() : dataIsolation === "read_only" ? m.ui_copy_read_only_23a7a348() : m.ui_copy_shared_9692d50d()}
        </SelectTrigger>
        <SelectContent class="text-sm">
          <SelectItem value="shared">{m.ui_copy_shared_9692d50d()}</SelectItem>
          <SelectItem value="isolated">{m.ui_copy_strict_isolated_05b9e70c()}</SelectItem>
          <SelectItem value="read_only">{m.ui_copy_read_only_23a7a348()}</SelectItem>
        </SelectContent>
      </Select>
      {/snippet}
    </FormField>

    <Button type="button" variant="ghost" size="sm" aria-expanded={showDetails}
      onclick={() => { showDetails = !showDetails; }}>{m.common_org_unit_more_details()}</Button>

    {#if showDetails}
    <!-- Code & Capacity Grid -->
    <div class="grid grid-cols-2 gap-4">
      <FormField id="branch_code" label={m.ui_copy_branch_code_4ed70f95()}>
        {#snippet children()}
        <Input
          id="branch_code"
          type="text"
          bind:value={code}
          placeholder="BR-01"
          disabled={isSubmitting}
          class="h-9 text-sm font-mono uppercase"
        />
        {/snippet}
      </FormField>

      <FormField id="branch_capacity" label={m.ui_copy_capacity_6432d6d2()}>
        {#snippet children()}
        <Input
          id="branch_capacity"
          type="number"
          min="0"
          bind:value={capacity}
          placeholder="500"
          disabled={isSubmitting}
          class="h-9 text-sm"
        />
        {/snippet}
      </FormField>
    </div>

    <!-- Branch Manager Selector (Using EmployeeSelect) -->
    <FormField id="branch_head" label={m.ui_copy_branch_manager_f6ad9d5a()}>
      {#snippet children()}
      <EmployeeSelect
        bind:value={headId}
        {orgId}
        placeholder={m.ui_copy_select_branch_manager_from_employees_859e6d36()}
        disabled={isSubmitting}
      />
      {/snippet}
    </FormField>

    <!-- Location details Grid -->
    <div class="grid grid-cols-3 gap-3 pt-1">
      <FormField id="branch_building" label={m.common_rooms_label_building()}>
        {#snippet children()}
        <Input
          id="branch_building"
          type="text"
          bind:value={building}
          placeholder={m.ui_copy_hall_a_394d4980()}
          disabled={isSubmitting}
          class="h-9 text-sm"
        />
        {/snippet}
      </FormField>

      <FormField id="branch_floor" label={m.common_rooms_label_floor()}>
        {#snippet children()}
        <Input
          id="branch_floor"
          type="number"
          bind:value={floor}
          placeholder="1"
          disabled={isSubmitting}
          class="h-9 text-sm"
        />
        {/snippet}
      </FormField>

      <FormField id="branch_room" label={m.ui_copy_office_2a64e5ec()}>
        {#snippet children()}
        <Input
          id="branch_room"
          type="text"
          bind:value={roomNumber}
          placeholder="101"
          disabled={isSubmitting}
          class="h-9 text-sm"
        />
        {/snippet}
      </FormField>
    </div>

    <!-- Active status checkbox -->
    <div class="flex items-center gap-2 pt-2">
      <Checkbox
        id="branch_is_active"
        checked={isActive}
        onCheckedChange={(val) => (isActive = !!val)}
        disabled={isSubmitting}
      />
      <Label for="branch_is_active" class="text-xs font-medium cursor-pointer">
        {m.ui_copy_activate_branch_for_academic_operations_b394f284()}
      </Label>
    </div>
    {/if}
  </div>

  <!-- Sheet Footer Actions -->
  <div class="px-6 py-3 border-t border-border/40 flex gap-2 shrink-0 bg-background/50">
    <Button
      type="button"
      variant="ghost"
      onclick={onCancel}
      disabled={isSubmitting}
      class="flex-1 h-9 text-sm cursor-pointer"
    >
      {m.common_action_cancel()}
    </Button>
    <Button
      type="submit"
      variant="default"
      disabled={isSubmitting}
      class="flex-1 h-9 text-sm font-semibold cursor-pointer"
    >
      {isSubmitting ? m.common_state_saving() : m.common_action_save()}
    </Button>
  </div>
</form>
