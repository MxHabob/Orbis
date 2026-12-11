<script lang="ts">
import {
  api,
  extractErrorMessage,
  queryKeys,
  type BulkStudentFeeRequest,
  type FeeTemplateDto,
} from "$lib/api";
import * as m from "$lib/paraglide/messages";
import { untrack } from "svelte";
import { createQuery } from "@tanstack/svelte-query";
import { Button } from "@orbis/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@orbis/ui/dialog";
import { Label } from "@orbis/ui/label";
import SearchableSelect from "$lib/shared/components/searchable-select.svelte";
import { toast } from "@orbis/ui";
import { operationStore } from "$lib/stores/operation-store.svelte";
import { l, formatCurrency } from "$lib/core/i18n";

let {
  open = $bindable(false),
  orgId,
  templates,
  initialTemplateId = "",
}: {
  open?: boolean;
  orgId: string;
  templates: FeeTemplateDto[];
  initialTemplateId?: string;
} = $props();

const sectionsQuery = createQuery(() => ({
  queryKey: [...queryKeys.finance.all, orgId, "bulk-fee-sections"],
  queryFn: () => api.listBulkFeeSections(),
}));
const sections = $derived(sectionsQuery.data ?? []);
const levels = $derived(
  [
    ...new Set(
      sections.flatMap((section) => (section.level ? [section.level] : [])),
    ),
  ].sort((left, right) =>
    left.localeCompare(right, undefined, { numeric: true }),
  ),
);
const activeTemplates = $derived(
  templates.filter((template) => template.is_active),
);

let templateId = $state(untrack(() => initialTemplateId));
let level = $state("");
let sectionId = $state("");
let approved = $state<string[] | null>(null);
let approvedScope = $state<BulkStudentFeeRequest | null>(null);
let busy = $state(false);
let error = $state("");
let jobId = $state<string | null>(null);

function clearPreview() {
  approved = null;
  approvedScope = null;
  jobId = null;
  error = "";
}

async function preview() {
  const template = activeTemplates.find((item) => item.id === templateId);
  if (!template || busy) return;
  clearPreview();
  const scope = {
    template_id: template.id,
    template_revision: template.updated_at,
    level: level || undefined,
    section_id: sectionId || undefined,
  };
  busy = true;
  try {
    const result = await api.bulkStudentFee(scope);
    if (!("enrollment_ids" in result))
      throw new Error(m.finance_bulk_fee_error());
    approved = result.enrollment_ids;
    approvedScope = scope;
  } catch (cause) {
    error = extractErrorMessage(cause) || m.finance_bulk_fee_error();
  } finally {
    busy = false;
  }
}

async function apply() {
  if (!approvedScope || !approved?.length || busy) return;
  const id = (jobId ??= crypto.randomUUID());
  busy = true;
  error = "";
  try {
    const result = await api.bulkStudentFee({
      ...approvedScope,
      enrollment_ids: approved,
      job_id: id,
    });
    if (!("job_id" in result)) throw new Error(m.finance_bulk_fee_error());
    operationStore.trackBulkFee(result.job_id, orgId, approved.length);
    toast.success(m.finance_bulk_fee_queued());
    open = false;
  } catch (cause) {
    error = extractErrorMessage(cause) || m.finance_bulk_fee_error();
  } finally {
    busy = false;
  }
}
</script>

<Dialog open={open} onOpenChange={(value) => { if (!busy) open = value; }}>
  <DialogContent showCloseButton={!busy} escapeKeydownBehavior={busy ? "ignore" : "close"} interactOutsideBehavior={busy ? "ignore" : "close"}>
    <DialogHeader>
      <DialogTitle>{m.finance_bulk_fee_title()}</DialogTitle>
      <DialogDescription>{m.finance_bulk_fee_description()}</DialogDescription>
    </DialogHeader>
    <div class="space-y-3">
      <div class="space-y-1">
        <Label for="bulk-fee-template">{m.finance_ui_fee_template()}</Label>
        <SearchableSelect id="bulk-fee-template" items={activeTemplates} value={templateId}
          disabled={busy} placeholder={m.finance_ui_fee_template()}
          getItemValue={(item) => item.id}
          getItemLabel={(item) => `${l(item.name_ar, item.name)} · ${formatCurrency(Number(item.default_amount), item.currency)}`
          }
          onchange={(value) => { templateId = value || ""; clearPreview(); }} />
      </div>
      <div class="grid grid-cols-2 gap-3">
        <div class="space-y-1">
          <Label for="bulk-fee-level">{m.finance_bulk_fee_level()}</Label>
          <SearchableSelect id="bulk-fee-level" items={levels.map((id) => ({ id }))} value={level || null}
            disabled={busy || sectionsQuery.isLoading} allowClear
            placeholder={m.finance_bulk_fee_all_levels()}
            getItemValue={(item) => item.id} getItemLabel={(item) => item.id}
            onchange={(value) => { level = value || ""; sectionId = ""; clearPreview(); }} />
        </div>
        <div class="space-y-1">
          <Label for="bulk-fee-section">{m.finance_bulk_fee_section()}</Label>
          <SearchableSelect id="bulk-fee-section" items={sections.filter((section) => !level || section.level === level)} value={sectionId || null}
            disabled={busy || sectionsQuery.isLoading} allowClear
            placeholder={m.finance_bulk_fee_all_sections()}
            getItemValue={(item) => item.id} getItemLabel={(item) => {
              const name = l(item.name_ar, item.name) || item.name;
              return !level && item.level ? `${name} · ${item.level}` : name;
            }}
            onchange={(value) => { sectionId = value || ""; clearPreview(); }} />
        </div>
      </div>
      {#if sectionsQuery.isError}
        <p role="alert" class="text-sm text-destructive">{m.finance_bulk_fee_sections_error()}</p>
      {/if}
      {#if approved}
        <p role="status" class="text-sm">{m.finance_bulk_fee_preview({ count: approved.length })}</p>

      {/if}
      {#if error}<p role="alert" class="text-sm text-destructive">{error}</p>{/if}
    </div>
    <DialogFooter>
      <Button type="button" variant="outline" disabled={busy} onclick={() => (open = false)}>{m.common_action_close()}</Button>
      {#if approved}
        <Button type="button" disabled={busy || !approved.length} onclick={apply}>{m.finance_bulk_fee_apply()}</Button>
      {:else if !approved}
        <Button type="button" disabled={busy || !templateId || sectionsQuery.isError || sectionsQuery.isLoading} onclick={preview}>{m.finance_bulk_fee_preview_action()}</Button>
      {/if}
    </DialogFooter>
  </DialogContent>
</Dialog>
