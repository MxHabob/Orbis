<script lang="ts">
import * as m from "$lib/paraglide/messages";
import type { EditorStore } from "../stores/editor-store.svelte";
import { getLocale } from "$lib/paraglide/runtime";
import type { VariableDefinition } from "@docforge/core";
import SubjectSelect from "$lib/features/academics/components/subject-select.svelte";
import { Input } from "@orbis/ui/input";
import { Button } from "@orbis/ui/button";
import { Badge } from "@orbis/ui/badge";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import {
  Tooltip,
  TooltipTrigger,
  TooltipContent,
  TooltipProvider,
} from "@orbis/ui/tooltip";
import {
  Bars3BottomLeft,
  Calendar,
  CheckCircle,
  Clipboard,
  Code,
  Hashtag,
  ListBullet,
  Photo,
  Plus,
  Search,
  Trash,
} from "@orbis/icons";

let {
  store,
}: {
  store: EditorStore;
} = $props();

let searchQuery = $state("");
let activeCategory = $state<
  "all" | "org" | "student" | "finance" | "report" | "custom"
>("all");
let showAddForm = $state(false);
let newVarName = $state("");
let newVarSource = $state("");
let newVarType = $state<string>("string");
let expandedGroups = $state<Set<string>>(new Set(["all"]));

// ── Derived ──────────────────────────────────────────────────

type PanelVariable = VariableDefinition & {
  isSystem?: boolean;
  columns?: PanelVariable[];
};

function flattenSchema(
  schema: any,
  prefix = "",
): Record<string, PanelVariable> {
  let result: Record<string, PanelVariable> = {};
  if (!schema || typeof schema !== "object") return result;

  // If the schema is an object with a `properties` map, unwrap its properties directly
  const props =
    schema.properties && typeof schema.properties === "object"
      ? schema.properties
      : schema;

  for (const [key, value] of Object.entries(props)) {
    // Skip JSON Schema structural keywords
    if (
      props === schema &&
      [
        "type",
        "label",
        "properties",
        "required",
        "$schema",
        "description",
      ].includes(key)
    ) {
      continue;
    }

    const fullPath = prefix ? `${prefix}.${key}` : key;
    const rawLabel = (value as any)?.label;
    const resolvedLabel =
      typeof rawLabel === "function" ? rawLabel() : rawLabel || fullPath;
    const resolvedLabelAr = (value as any)?.labelAr || resolvedLabel;

    if (
      value &&
      typeof value === "object" &&
      (value as any).type === "object" &&
      (value as any).properties
    ) {
      result = {
        ...result,
        ...flattenSchema((value as any).properties, fullPath),
      };
    } else if (
      value &&
      typeof value === "object" &&
      (value as any).type === "array"
    ) {
      result[fullPath] = {
        source: fullPath,
        type: "array",
        columns: Object.values(
          flattenSchema(
            (value as { items?: { properties?: unknown } }).items?.properties,
          ),
        ),
        label: resolvedLabel,
        labelAr: resolvedLabelAr,
        isSystem: true,
      };
    } else {
      result[fullPath] = {
        source: fullPath,
        type: (value as any)?.type || "string",
        label: resolvedLabel,
        labelAr: resolvedLabelAr,
        isSystem: true,
      };
    }
  }
  return result;
}

const systemVariables = $derived.by(() => {
  const baseSchemas = store.systemSchemas || {};
  const schemas: Record<string, any> = { ...baseSchemas };

  // Ensure both org and $org namespaces exist
  if (schemas.$org && !schemas.org) {
    schemas.org = schemas.$org;
  }
  if (schemas.org && !schemas.$org) {
    schemas.$org = schemas.org;
  }

  return flattenSchema(schemas);
});

const variables = $derived.by(() => {
  const result: Record<string, PanelVariable> = {};
  for (const [key, variable] of Object.entries(systemVariables)) {
    // Avoid showing duplicate `org.*` when `$org.*` is already listed
    if (key.startsWith("org.") && systemVariables[`$${key}`]) continue;
    result[key] = variable;
  }
  for (const [key, variable] of Object.entries(store.document.variables)) {
    result[key] = { ...result[key], ...variable };
  }
  return result;
});

function matchesCategory(key: string, v: PanelVariable): boolean {
  if (activeCategory === "all") return true;
  if (activeCategory === "custom") return !v.isSystem;
  if (activeCategory === "org") {
    return key.startsWith("$org.") || key.startsWith("org.");
  }
  if (activeCategory === "finance") {
    return key.startsWith("receipt.") || key.startsWith("voucher.");
  }
  if (activeCategory === "student") {
    return (
      key.startsWith("student.") ||
      key.startsWith("academic.") ||
      key.startsWith("summary.") ||
      key.startsWith("exam.") ||
      key.startsWith("employee.")
    );
  }
  return (
    key.startsWith("report.") ||
    key.startsWith("schedule.") ||
    key.startsWith("sheet.") ||
    key.startsWith("period.") ||
    key.startsWith("section.") ||
    key.startsWith("$system.") ||
    key.startsWith("AcademicCalendar.") ||
    key === "matrix"
  );
}

const variableEntries = $derived(
  Object.entries(variables)
    .filter(([key, v]) => {
      if (!matchesCategory(key, v)) return false;
      if (!searchQuery) return true;
      const q = searchQuery.toLowerCase();
      return (
        key.toLowerCase().includes(q) ||
        v.source.toLowerCase().includes(q) ||
        (v.label?.toLowerCase().includes(q) ?? false) ||
        (v.labelAr?.toLowerCase().includes(q) ?? false)
      );
    })
    .sort((a, b) => {
      const aCustom = a[1].isSystem ? 1 : 0;
      const bCustom = b[1].isSystem ? 1 : 0;
      if (aCustom !== bCustom) return aCustom - bCustom;
      return a[0].localeCompare(b[0]);
    }),
);

const certificateRows = $derived(
  Object.keys(store.document.variables ?? {})
    .flatMap((key) => {
      const match = /^((?:subjectSlots|ministry)\.row(\d+))\.annual$/.exec(key);
      return match ? [{ key: match[1], number: Number(match[2]) + 1 }] : [];
    })
    .sort((a, b) => a.number - b.number),
);

function bindCertificateSubject(row: string, subjectId: string | null) {
  const previous = store.document.variables;
  const variables = { ...previous };
  if (subjectId) {
    variables[row] = { type: "string", source: subjectId };
  } else {
    delete variables[row];
  }
  store.executeCommand({
    type: "update-variables",
    description: m.template_certificate_subject_rows(),
    descriptionAr: m.template_certificate_subject_rows(),
    execute: (doc) => ({ ...doc, variables }),
    undo: (doc) => ({ ...doc, variables: previous }),
  });
}

// ── Actions ──────────────────────────────────────────────────

function insertVariable(varName: string) {
  const selectedNode = store.selectedNode;
  if (selectedNode && selectedNode.type === "Text") {
    const currentContent = (selectedNode as any).props?.content || "";
    store.updateSelectedProps({
      props: {
        ...(selectedNode as any).props,
        content: currentContent + `{{${varName}}}`,
      },
    } as any);
  }
}

function copyVariableTag(varName: string) {
  navigator.clipboard.writeText(`{{${varName}}}`);
}

function addVariable() {
  if (!newVarName.trim() || !newVarSource.trim()) return;
  const previousVariables = { ...store.document.variables };
  const updatedVars = {
    ...previousVariables,
    [newVarName.trim()]: {
      source: newVarSource.trim(),
      type: newVarType as any,
      label: newVarName.trim(),
    },
  };
  store.executeCommand({
    type: "update-variables",
    description: m.shared_ui_add_variable({ name: newVarName }),
    descriptionAr: m.shared_ui_add_variable({ name: newVarName }),
    execute: (doc) => ({ ...doc, variables: updatedVars }),
    undo: (doc) => ({ ...doc, variables: previousVariables }),
  });
  newVarName = "";
  newVarSource = "";
  newVarType = "string";
  showAddForm = false;
}

function removeVariable(varName: string) {
  const prevVars = { ...store.document.variables };
  const { [varName]: _, ...remaining } = prevVars;
  store.executeCommand({
    type: "remove-variable",
    description: m.shared_ui_remove_variable({ name: varName }),
    descriptionAr: m.shared_ui_remove_variable({ name: varName }),
    execute: (doc) => ({ ...doc, variables: remaining }),
    undo: (doc) => ({ ...doc, variables: prevVars }),
  });
}

function getTypeIcon(type: string) {
  switch (type) {
    case "string":
      return Bars3BottomLeft;
    case "number":
      return Hashtag;
    case "date":
      return Calendar;
    case "boolean":
      return CheckCircle;
    case "image":
      return Photo;
    case "array":
      return ListBullet;
    default:
      return Code;
  }
}

function getTypeBadgeVariant(type: string): any {
  switch (type) {
    case "string":
      return "secondary";
    case "number":
      return "brand";
    case "date":
      return "success";
    case "boolean":
      return "outline";
    case "image":
      return "ghost";
    case "array":
      return "destructive";
    default:
      return "secondary";
  }

  function getTypeLabel(type: string): string {
    switch (type) {
      case "string":
        return m.shared_ui_type_string();
      case "number":
        return m.shared_ui_type_number();
      case "date":
        return m.shared_ui_type_date();
      case "boolean":
        return m.shared_ui_type_boolean();
      case "image":
        return m.shared_ui_type_image();
      case "array":
        return m.shared_ui_type_array();
      default:
        return type;
    }
  }
}

// ── Drag Data ────────────────────────────────────────────────

function handleDragStart(e: DragEvent, varName: string) {
  e.dataTransfer?.setData("text/plain", `{{${varName}}}`);
  e.dataTransfer?.setData("application/x-docforge-variable", varName);
  if (e.dataTransfer) e.dataTransfer.effectAllowed = "copy";
}
</script>

<TooltipProvider delayDuration={300}>
<div class="flex flex-col h-full text-start">
  <!-- Header -->
  <div class="px-3 py-2.5 border-b border-border flex items-center justify-between">
    <div class="flex items-center gap-2">
      <Code size={15} class="text-muted-foreground" />
      <h3 class="text-sm font-semibold text-foreground">{m.template_panel_variables()}</h3>
    </div>
    <div class="flex items-center gap-1">
      <Badge variant="outline" class="text-[10px]">{variableEntries.length}</Badge>
      <Tooltip>
        <TooltipTrigger>
          <Button variant="ghost" size="icon-sm" class="cursor-pointer" onclick={() => showAddForm = !showAddForm}>
            <Plus size={14} />
          </Button>
        </TooltipTrigger>
        <TooltipContent>{m.template_btn_add_var()}</TooltipContent>
      </Tooltip>
    </div>
  </div>

  {#if certificateRows.length}
    <details class="shrink-0 border-b border-border px-3 py-2 text-sm">
      <summary class="cursor-pointer font-medium">{m.template_certificate_subject_rows()}</summary>
      <div class="mt-2 max-h-64 space-y-2 overflow-y-auto">
        {#each certificateRows as row (row.key)}
          <div class="space-y-1">
            <label for={row.key} class="text-xs">{m.template_certificate_subject_row({ row: row.number })}</label>
            <SubjectSelect
              id={row.key}
              value={store.document.variables?.[row.key]?.source ?? null}
              showAllOption
              allOptionLabel={m.common_unassigned()}
              onchange={(subjectId) => bindCertificateSubject(row.key, subjectId)}
            />
          </div>
        {/each}
      </div>
    </details>
  {/if}

  <!-- Search & Category Filter -->
      <div class="px-3 pb-2 pt-2 space-y-2 shrink-0 border-b border-border/60">
        <div class="relative flex items-center">
          <Search
            class="absolute inset-s-2.5 size-3.5 text-muted-foreground pointer-events-none"
          />
          <Input
            placeholder={m.common_header_search()}
            bind:value={searchQuery}
            class="h-8 text-xs ps-8"
          />
        </div>
        <div class="flex flex-wrap gap-1">
          {#each [
            { id: "all", label: m.template_vars_cat_all() },
            { id: "custom", label: m.template_vars_cat_template() },
            { id: "org", label: m.template_vars_cat_org() },
            { id: "student", label: m.template_vars_cat_academic() },
            { id: "finance", label: m.template_vars_cat_finance() },
            { id: "report", label: m.template_vars_cat_report() },
          ] as cat}
            <button
              type="button"
              onclick={() => { activeCategory = cat.id as typeof activeCategory; }}
              class="px-2 py-0.5 rounded text-[10px] font-medium cursor-pointer transition-colors {activeCategory === cat.id ? 'bg-primary text-primary-foreground' : 'bg-muted/60 text-muted-foreground hover:bg-muted hover:text-foreground'}"
            >{cat.label}</button>
          {/each}
        </div>
      </div>

  <!-- Add Variable Form -->
  {#if showAddForm}
    <div class="px-3 py-3 border-b border-border bg-muted/30 flex flex-col gap-2">
      <Input
        type="text"
        placeholder=m.template_var_name()
        bind:value={newVarName}
        class="h-9 text-xs"
      />
      <Input
        type="text"
        placeholder=m.template_var_source()
        bind:value={newVarSource}
        class="h-9 text-xs font-mono"
      />
      <div class="flex items-center gap-1.5">
        <Select type="single" bind:value={newVarType}>
          <SelectTrigger class="h-9 min-w-0 grow rounded-md px-2 text-xs">
            {#if newVarType === "number"}
              {m.shared_ui_type_number()}
            {:else if newVarType === "date"}
              {m.shared_ui_type_date()}
            {:else if newVarType === "boolean"}
              {m.shared_ui_type_boolean()}
            {:else if newVarType === "image"}
              {m.shared_ui_type_image()}
            {:else if newVarType === "array"}
              {m.shared_ui_type_array()}
            {:else}
              {m.shared_ui_type_string()}
            {/if}
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="string">{m.shared_ui_type_string()}</SelectItem>
            <SelectItem value="number">{m.shared_ui_type_number()}</SelectItem>
            <SelectItem value="date">{m.shared_ui_type_date()}</SelectItem>
            <SelectItem value="boolean">{m.shared_ui_type_boolean()}</SelectItem>
            <SelectItem value="image">{m.shared_ui_type_image()}</SelectItem>
            <SelectItem value="array">{m.shared_ui_type_array()}</SelectItem>
          </SelectContent>
        </Select>
        <Button variant="default" size="sm" class="cursor-pointer" onclick={addVariable}>
          {m.template_btn_add()}
        </Button>
      </div>
    </div>
  {/if}

  <!-- Variable List -->
  <div class="grow overflow-y-auto scrollbar-hide">
    {#if variableEntries.length === 0}
      <div class="flex flex-col items-center justify-center py-8 px-4 gap-2">
        <Code size={20} class="text-muted-foreground/30" />
        <p class="text-xs text-muted-foreground text-center">
          {searchQuery ? m.template_msg_no_results() : m.template_msg_no_vars()}
        </p>
      </div>
    {:else}
      <div class="py-1">
        {#each variableEntries as [varName, varDef] (varName)}
          {@const TypeIconComp = getTypeIcon(varDef.type)}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="flex items-center gap-2 px-2.5 py-2 mx-1 rounded-md hover:bg-muted/60 cursor-grab group transition-colors"
            draggable="true"
            ondragstart={(e) => handleDragStart(e, varName)}
          >
            <!-- Type icon -->
            <TypeIconComp size={14} class="shrink-0 text-muted-foreground" />

            <!-- Variable info -->
            <div class="flex flex-col grow min-w-0">
              <div class="flex items-center gap-1">
                <span class="text-xs font-medium text-foreground truncate">{(getLocale() === "ar" ? varDef.labelAr : varDef.label) || varDef.label || varName}</span>
                <!-- <Badge variant={getTypeBadgeVariant(varDef.type)} class="text-[7px] h-3 px-1">{getTypeLabel(varDef.type)}</Badge> -->
              </div>
              <span class="text-[10px] text-muted-foreground font-mono truncate">
                {`{{${varName}}}`}
              </span>
              {#if varDef.columns?.length}
                <ul class="list-none space-y-0.5 pt-1 text-[10px] text-muted-foreground">
                  {#each varDef.columns as column (column.source)}
                    <li class="truncate" title={column.source}>
                      {(getLocale() === "ar" ? column.labelAr : column.label) || column.source}
                      <code dir="ltr">{column.source}</code>
                    </li>
                  {/each}
                </ul>
              {/if}
            </div>

            <!-- Actions (on hover) -->
            <div class="flex items-center gap-1 opacity-0 group-hover:opacity-100 transition-opacity shrink-0">
              <Tooltip>
                <TooltipTrigger>
                  <button type="button" class="rounded p-1 hover:bg-accent cursor-pointer" onclick={() => insertVariable(varName)}>
                    <Plus size={13} class="text-primary" />
                  </button>
                </TooltipTrigger>
                <TooltipContent>{m.template_tooltip_insert_var()}</TooltipContent>
              </Tooltip>

              <Tooltip>
                <TooltipTrigger>
                  <button type="button" class="rounded p-1 hover:bg-accent cursor-pointer" onclick={() => copyVariableTag(varName)}>
                    <Clipboard size={13} class="text-muted-foreground" />
                  </button>
                </TooltipTrigger>
                <TooltipContent>{m.template_tooltip_copy_tag()}</TooltipContent>
              </Tooltip>

              {#if !(varDef as any).isSystem}
                <Tooltip>
                  <TooltipTrigger>
                    <button type="button" class="rounded p-1 hover:bg-accent cursor-pointer" onclick={() => removeVariable(varName)}>
                      <Trash size={13} class="text-destructive" />
                    </button>
                  </TooltipTrigger>
                  <TooltipContent>{m.template_tooltip_delete()}</TooltipContent>
                </Tooltip>
              {:else}
                <Badge variant="outline" class="text-[9px] px-1.5 h-5 font-normal text-muted-foreground">{m.shared_ui_system()}</Badge>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>

  <!-- Footer hint -->
  <div class="px-3 py-2 border-t border-border">
    <p class="text-[10px] text-muted-foreground text-center">
      {m.template_msg_var_drag()}
    </p>
  </div>
</div>
</TooltipProvider>
