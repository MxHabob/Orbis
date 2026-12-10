<!--
  @component BulkAssignDialog
  Bulk update dialog for teacher-subject assignments.
  Allows batch changes to teachers, scheme, weekly hours, and active status.
-->
<script lang="ts">
import { l } from "$lib/core/i18n";
import * as m from "$lib/paraglide/messages";
import { Button } from "@orbis/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@orbis/ui/dialog";
import { Input } from "@orbis/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import TeacherSelect from "./teacher-select.svelte";

type BulkFieldAction = "keep" | "set" | "clear";
type BulkActiveAction = "keep" | "activate" | "deactivate";

interface ScopeOption {
  id: "selected" | "unassigned" | "filtered";
  label: string;
  count: number;
  disabled?: boolean;
}

interface SchemeItem {
  id: string;
  name?: string;
  name_ar?: string;
}

interface Props {
  open: boolean;
  orgId: string;
  teachers: any[];
  schemes: SchemeItem[];
  scopeOptions: ScopeOption[];
  initialTeacherId?: string | null;
  initialScope?: "selected" | "unassigned" | "filtered";
  isWorking?: boolean;
  onsubmit: (
    patch: Record<string, any>,
    targetScope: "selected" | "unassigned" | "filtered",
  ) => void;
  onclose: () => void;
}

let {
  open = $bindable(false),
  orgId,
  teachers,
  schemes,
  scopeOptions,
  initialTeacherId = null,
  initialScope,
  isWorking = false,
  onsubmit,
  onclose,
}: Props = $props();

let scope = $state<"selected" | "unassigned" | "filtered">("filtered");
let primaryAction = $state<BulkFieldAction>("keep");
let primaryTeacherId = $state<string | null>(null);
let assistantAction = $state<BulkFieldAction>("keep");
let assistantTeacherId = $state<string | null>(null);
let substituteAction = $state<BulkFieldAction>("keep");
let substituteTeacherId = $state<string | null>(null);
let schemeAction = $state<BulkFieldAction>("keep");
let schemeId = $state<string>("");
let weeklyHoursText = $state<string>("");
let activeAction = $state<BulkActiveAction>("keep");

const activeScope = $derived(
  scopeOptions.find((s) => s.id === scope) ?? scopeOptions[0],
);
const targetCount = $derived(activeScope?.count ?? 0);

function getSchemeName(id?: string | null): string {
  if (!id) return m.common_cs_assessment_default();
  const s = schemes.find((s) => s.id === id);
  return s ? l(s.name_ar, s.name) || id : id;
}

// Reset state when opened
$effect(() => {
  if (open) {
    const defaultScope =
      initialScope ??
      scopeOptions.find((s) => s.id === "selected" && s.count > 0)?.id ??
      scopeOptions.find((s) => s.id === "unassigned" && s.count > 0)?.id ??
      "filtered";
    scope = defaultScope;
    primaryAction = "keep";
    primaryTeacherId = initialTeacherId;
    assistantAction = "keep";
    assistantTeacherId = null;
    substituteAction = "keep";
    substituteTeacherId = null;
    schemeAction = "keep";
    schemeId = schemes[0]?.id ?? "";
    weeklyHoursText = "";
    activeAction = "keep";
  }
});

function handleSubmit() {
  const patch: Record<string, any> = {};
  let hasChange = false;

  if (primaryAction === "set" && primaryTeacherId) {
    patch.instructor_id = primaryTeacherId;
    hasChange = true;
  } else if (primaryAction === "clear") {
    patch.instructor_id = null;
    hasChange = true;
  }

  if (assistantAction === "set" && assistantTeacherId) {
    patch.assistant_instructor_id = assistantTeacherId;
    hasChange = true;
  } else if (assistantAction === "clear") {
    patch.assistant_instructor_id = null;
    hasChange = true;
  }

  if (substituteAction === "set" && substituteTeacherId) {
    patch.substitute_instructor_id = substituteTeacherId;
    hasChange = true;
  } else if (substituteAction === "clear") {
    patch.substitute_instructor_id = null;
    hasChange = true;
  }

  if (schemeAction === "set" && schemeId) {
    patch.scheme_id = schemeId;
    hasChange = true;
  } else if (schemeAction === "clear") {
    patch.scheme_id = null;
    hasChange = true;
  }

  const trimmedHours = weeklyHoursText.trim();
  if (trimmedHours !== "") {
    const parsedHours = Number(trimmedHours);
    if (!Number.isInteger(parsedHours) || parsedHours < 0 || parsedHours > 60) {
      return; // parent handles validation toast
    }
    patch.weekly_hours = parsedHours;
    hasChange = true;
  }

  if (activeAction === "activate") {
    patch.is_active = true;
    hasChange = true;
  } else if (activeAction === "deactivate") {
    patch.is_active = false;
    hasChange = true;
  }

  if (!hasChange) return;
  onsubmit(patch, scope);
}
</script>

<Dialog bind:open onOpenChange={(val) => { if (!val) onclose(); }}>
  <DialogContent class="max-h-[90vh] max-w-lg overflow-y-auto text-start">
    <DialogHeader>
      <DialogTitle class="text-base font-bold text-foreground">
        {m.academics_studio_bulk_dialog_title()}
      </DialogTitle>
      <DialogDescription class="text-xs text-muted-foreground">
        {m.academics_studio_bulk_dialog_desc()}
      </DialogDescription>
    </DialogHeader>

    <div class="space-y-4 py-2 text-xs">
      <!-- Scope -->
      <div class="space-y-1.5">
        <p class="font-semibold text-foreground">
          {m.academics_studio_bulk_scope()}
        </p>
        <div class="grid grid-cols-1 gap-1.5">
          {#each scopeOptions.filter((s) => s.id !== "selected" || s.count > 0) as option (option.id)}
            <button
              type="button"
              disabled={option.disabled || option.count === 0}
              class="flex min-h-[38px] items-center rounded-md border px-3 py-2 text-start disabled:opacity-50 {scope === option.id
                ? 'border-primary bg-primary/10 font-semibold text-primary'
                : 'border-border text-foreground hover:bg-muted/30'}"
              onclick={() => (scope = option.id)}
            >
              {option.label}
            </button>
          {/each}
        </div>
      </div>

      <!-- Primary Teacher -->
      {@render teacherField(
        m.academics_studio_assigned_teacher(),
        primaryAction,
        (v) => (primaryAction = v),
        primaryTeacherId,
        (v) => (primaryTeacherId = v),
      )}

      <!-- Assistant Teacher -->
      {@render teacherField(
        m.academics_studio_assistant_teacher(),
        assistantAction,
        (v) => (assistantAction = v),
        assistantTeacherId,
        (v) => (assistantTeacherId = v),
      )}

      <!-- Substitute Teacher -->
      {@render teacherField(
        m.academics_studio_substitute_teacher(),
        substituteAction,
        (v) => (substituteAction = v),
        substituteTeacherId,
        (v) => (substituteTeacherId = v),
      )}

      <!-- Hours & Status -->
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <div class="space-y-1.5">
          <label for="bulk-weekly-hours" class="font-semibold text-foreground">
            {m.academics_studio_weekly_hours()}
          </label>
          <Input
            id="bulk-weekly-hours"
            type="number"
            min={0}
            max={60}
            class="h-9 font-mono text-xs"
            placeholder={m.academics_studio_keep_unchanged()}
            bind:value={weeklyHoursText}
          />
        </div>
        <div class="space-y-1.5">
          <span class="block font-semibold text-foreground">
            {m.academics_studio_status()}
          </span>
          <Select
            type="single"
            value={activeAction}
            onValueChange={(val) => (activeAction = (val as BulkActiveAction) ?? "keep")}
          >
            <SelectTrigger class="h-9 w-full bg-background text-xs">
              <span>
                {activeAction === "keep"
                  ? m.academics_studio_keep_unchanged()
                  : activeAction === "activate"
                    ? m.academics_studio_activate()
                    : m.academics_studio_deactivate()}
              </span>
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="keep" class="text-xs">{m.academics_studio_keep_unchanged()}</SelectItem>
              <SelectItem value="activate" class="text-xs">{m.academics_studio_activate()}</SelectItem>
              <SelectItem value="deactivate" class="text-xs">{m.academics_studio_deactivate()}</SelectItem>
            </SelectContent>
          </Select>
        </div>
      </div>

      <!-- Scheme -->
      {#if schemes.length > 0}
        <div class="space-y-1.5 rounded-md border border-border p-3">
          <div class="flex items-center justify-between gap-2">
            <span class="font-semibold text-foreground">
              {m.academics_studio_scheme()}
            </span>
            <Select
              type="single"
              value={schemeAction}
              onValueChange={(val) => (schemeAction = (val as BulkFieldAction) ?? "keep")}
            >
              <SelectTrigger class="h-7 w-40 bg-background text-[11px]">
                <span>
                  {schemeAction === "keep"
                    ? m.academics_studio_keep_unchanged()
                    : schemeAction === "clear"
                      ? m.common_cs_assessment_default()
                      : m.academics_studio_scheme()}
                </span>
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="keep" class="text-xs">{m.academics_studio_keep_unchanged()}</SelectItem>
                <SelectItem value="set" class="text-xs">{m.academics_studio_scheme()}</SelectItem>
                <SelectItem value="clear" class="text-xs">{m.common_cs_assessment_default()}</SelectItem>
              </SelectContent>
            </Select>
          </div>
          {#if schemeAction === "set"}
            <Select
              type="single"
              value={schemeId}
              onValueChange={(val) => (schemeId = val ?? "")}
            >
              <SelectTrigger class="h-8 w-full bg-background text-xs">
                <span class="truncate">{getSchemeName(schemeId)}</span>
              </SelectTrigger>
              <SelectContent class="[--orbis-overlay-max-height:15rem] text-start">
                {#each schemes as scheme (scheme.id)}
                  <SelectItem value={scheme.id} class="text-xs">
                    {l(scheme.name_ar, scheme.name)}
                  </SelectItem>
                {/each}
              </SelectContent>
            </Select>
          {/if}
        </div>
      {/if}
    </div>

    <DialogFooter class="gap-2">
      <Button variant="outline" size="sm" onclick={() => (open = false)}>
        {m.common_action_cancel()}
      </Button>
      <Button
        size="sm"
        disabled={targetCount === 0 || isWorking}
        onclick={handleSubmit}
      >
        {m.academics_studio_apply_bulk()} ({targetCount})
      </Button>
    </DialogFooter>
  </DialogContent>
</Dialog>

{#snippet teacherField(
  label: string,
  action: BulkFieldAction,
  onActionChange: (v: BulkFieldAction) => void,
  teacherId: string | null,
  onTeacherChange: (v: string | null) => void,
)}
  <div class="space-y-1.5 rounded-md border border-border p-3">
    <div class="flex items-center justify-between gap-2">
      <span class="font-semibold text-foreground">{label}</span>
      <Select
        type="single"
        value={action}
        onValueChange={(val) => onActionChange((val as BulkFieldAction) ?? "keep")}
      >
        <SelectTrigger class="h-7 w-40 bg-background text-[11px]">
          <span>
            {action === "keep"
              ? m.academics_studio_keep_unchanged()
              : action === "clear"
                ? m.academics_studio_clear_teacher()
                : label}
          </span>
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="keep" class="text-xs">{m.academics_studio_keep_unchanged()}</SelectItem>
          <SelectItem value="set" class="text-xs">{label}</SelectItem>
          <SelectItem value="clear" class="text-xs">{m.academics_studio_clear_teacher()}</SelectItem>
        </SelectContent>
      </Select>
    </div>
    {#if action === "set"}
      <TeacherSelect
        {orgId}
        items={teachers}
        value={teacherId}
        size="sm"
        onchange={onTeacherChange}
      />
    {/if}
  </div>
{/snippet}
