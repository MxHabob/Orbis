<!--
@component ApprovalPoliciesForm
Form for configuring workflow approval chains and expiration windows.
Separated from ApprovalPoliciesSheet following the standard Orbis Sheet/Form pattern.
-->
<script lang="ts">
import { onMount } from "svelte";
import * as m from "$lib/paraglide/messages";
import { api, extractErrorMessage } from "$lib/api";
import type {
  OrganizationSettingsDto,
  RoleDto,
  WorkflowApprovalPolicyRuleDto,
  WorkflowPolicyCatalogItemDto,
} from "$lib/api/types";
import { l } from "$lib/core/i18n";
import { LoadingIndicator, toast } from "@orbis/ui";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@orbis/ui/dropdown-menu";
import { Input } from "@orbis/ui/input";
import { SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import { createQuery, useQueryClient } from "@tanstack/svelte-query";
import { AdjustmentsHorizontal, ChevronRight, Plus, XMark } from "@orbis/icons";

let {
  orgId,
  onSuccess,
  onCancel,
}: {
  orgId: string;
  onSuccess: () => void;
  onCancel: () => void;
} = $props();

const queryClient = useQueryClient();

function getTypeLabel(type: string): string {
  switch (type) {
    case "password_recovery":
      return m.auth_recovery_approval();
    case "admission_approval":
      return m.settings_ui_approval_admission();
    case "capacity_override":
      return m.settings_ui_approval_capacity_override();
    case "grade_change":
      return m.settings_ui_approval_locked_grade_change();
    case "prerequisite_bypass":
      return m.settings_ui_approval_prerequisite_bypass();
    case "late_enrollment":
      return m.settings_ui_approval_late_enrollment();
    case "discount_override":
      return m.settings_ui_approval_discount_override();
    default:
      return type.replace(/_/g, " ");
  }
}

const rolesQuery = createQuery<RoleDto[]>(() => ({
  queryKey: ["roles"],
  queryFn: () => api.listRoles(),
  staleTime: 30 * 1000,
}));

const roleLabels = $derived.by(() => {
  const map = new Map<string, string>();
  for (const r of rolesQuery.data ?? []) {
    const label = l(r.name_ar, r.name) || r.name || String(r.id || "");
    if (r.id) map.set(String(r.id).toLowerCase(), label);
  }
  return map;
});

function roleLabel(roleId: string): string {
  return roleLabels.get(roleId.toLowerCase()) || roleId;
}

let isLoading = $state(false);
let isSaving = $state(false);
let baseSettings = $state<OrganizationSettingsDto | null>(null);
let catalog = $state<WorkflowPolicyCatalogItemDto[]>([]);
let policies = $state<Record<string, WorkflowApprovalPolicyRuleDto>>({});

async function loadPolicies() {
  if (!orgId) return;
  isLoading = true;
  try {
    const [settings, items] = await Promise.all([
      api.getSettings(),
      api.getOverridePolicies(),
    ]);
    baseSettings = settings;
    catalog = items;

    const draft: Record<string, WorkflowApprovalPolicyRuleDto> = {};
    for (const item of items) {
      draft[item.override_type] = {
        unit_roles: [...item.unit_roles],
        org_roles: [...item.org_roles],
        expires_days: item.expires_days ?? null,
      };
    }
    policies = draft;
  } catch (error: unknown) {
    toast.error(extractErrorMessage(error));
  } finally {
    isLoading = false;
  }
}

onMount(() => {
  void loadPolicies();
});

function effectiveList(
  item: WorkflowPolicyCatalogItemDto,
  scope: "unit_roles" | "org_roles",
): string[] {
  const current = policies[item.override_type];
  const list = current?.[scope] ?? [];
  if (list.length > 0) return list;
  return scope === "unit_roles"
    ? item.default_unit_roles
    : item.default_org_roles;
}

function addRole(
  item: WorkflowPolicyCatalogItemDto,
  scope: "unit_roles" | "org_roles",
  roleId: string | null,
) {
  if (!roleId) return;
  const key = item.override_type;
  const current = policies[key] ?? {
    unit_roles: [],
    org_roles: [],
    expires_days: null,
  };
  const list = effectiveList(item, scope);
  if (list.includes(roleId)) return;
  policies[key] = {
    ...current,
    [scope]: [...list, roleId],
  };
}

function removeRole(
  item: WorkflowPolicyCatalogItemDto,
  scope: "unit_roles" | "org_roles",
  roleId: string,
) {
  const key = item.override_type;
  const current = policies[key] ?? {
    unit_roles: [],
    org_roles: [],
    expires_days: null,
  };
  const next = effectiveList(item, scope).filter((r) => r !== roleId);
  policies[key] = {
    ...current,
    [scope]: next,
  };
}

function moveRole(
  item: WorkflowPolicyCatalogItemDto,
  scope: "unit_roles" | "org_roles",
  index: number,
  delta: -1 | 1,
) {
  const key = item.override_type;
  const current = policies[key] ?? {
    unit_roles: [],
    org_roles: [],
    expires_days: null,
  };
  const list = [...effectiveList(item, scope)];
  const target = index + delta;
  if (target < 0 || target >= list.length) return;
  [list[index], list[target]] = [list[target], list[index]];
  policies[key] = {
    ...current,
    [scope]: list,
  };
}

function setExpiresDays(key: string, raw: string) {
  const current = policies[key] ?? {
    unit_roles: [],
    org_roles: [],
    expires_days: null,
  };
  const trimmed = raw.trim();
  if (!trimmed) {
    policies[key] = { ...current, expires_days: null };
    return;
  }
  const parsed = Number.parseInt(trimmed, 10);
  if (Number.isFinite(parsed)) {
    policies[key] = {
      ...current,
      expires_days: Math.max(1, Math.min(90, parsed)),
    };
  }
}

function resetPolicy(key: string) {
  policies[key] = {
    unit_roles: [],
    org_roles: [],
    expires_days: null,
  };
}

async function handleSubmit(e: SubmitEvent) {
  e.preventDefault();
  if (!baseSettings || isSaving) return;
  isSaving = true;
  try {
    const cleaned: Record<string, WorkflowApprovalPolicyRuleDto> = {};
    for (const [key, rule] of Object.entries(policies)) {
      if (
        rule.unit_roles.length > 0 ||
        rule.org_roles.length > 0 ||
        rule.expires_days != null
      ) {
        cleaned[key] = {
          unit_roles: rule.unit_roles,
          org_roles: rule.org_roles,
          ...(rule.expires_days != null
            ? { expires_days: rule.expires_days }
            : {}),
        };
      }
    }

    const updated = await api.updateSettings({
      ...baseSettings,
      workflow: { policies: cleaned },
    });
    baseSettings = updated;
    await queryClient.invalidateQueries({ queryKey: ["settings"] });
    toast.success(m.approvals_policies_saved());
    onSuccess();
  } catch (error: unknown) {
    toast.error(extractErrorMessage(error));
  } finally {
    isSaving = false;
  }
}
</script>

<form
  onsubmit={handleSubmit}
  class="flex flex-col h-full overflow-hidden gap-0"
>
  <SheetHeader class="shrink-0 px-5 py-4 border-b border-border/60 text-start">
    <SheetTitle class="text-sm font-semibold flex items-center gap-2">
      <AdjustmentsHorizontal size={16} class="text-primary shrink-0" />
      <span>{m.approvals_policies_title()}</span>
    </SheetTitle>
  </SheetHeader>

  <div class="flex-1 min-h-0 overflow-y-auto scrollbar-hide px-5 py-4">
    {#if isLoading}
      <div class="flex min-h-48 items-center justify-center">
        <LoadingIndicator size={22} />
      </div>
    {:else}
      <div class="flex flex-col divide-y divide-border/60">
        {#each catalog as item (item.override_type)}
          {@const key = item.override_type}
          {@const rule = policies[key] ?? { unit_roles: [], org_roles: [], expires_days: null }}
          {@const hasCustom = rule.unit_roles.length > 0 || rule.org_roles.length > 0 || rule.expires_days != null}
          {@const unitRoles = effectiveList(item, "unit_roles")}
          {@const orgRoles = effectiveList(item, "org_roles")}
          <div class="flex flex-col gap-3 py-4 first:pt-0">
            <div class="flex items-center justify-between gap-2">
              <div class="flex items-center gap-2 min-w-0">
                <span class="text-xs font-semibold text-foreground">
                  {getTypeLabel(key)}
                </span>
                {#if !hasCustom}
                  <Badge variant="outline" class="text-[10px]">
                    {m.approvals_policies_default_active()}
                  </Badge>
                {/if}
              </div>
              {#if hasCustom}
                <Button
                  type="button"
                  variant="ghost"
                  size="xs"
                  class="h-7 text-[11px] text-muted-foreground hover:text-foreground"
                  onclick={() => resetPolicy(key)}
                >
                  {m.approvals_policies_reset()}
                </Button>
              {/if}
            </div>

            <!-- Branch / Unit Roles -->
            <div class="flex flex-col gap-1.5 text-start">
              <span class="text-[11px] font-medium text-muted-foreground">
                {m.approvals_policies_branch_roles()}
              </span>
              <div class="flex flex-wrap items-center gap-1.5">
                {#each unitRoles as r, i (r)}
                  <Badge
                    variant={rule.unit_roles.length > 0 ? "default" : "secondary"}
                    class="gap-1 px-2 py-0.5 text-[11px] {rule.unit_roles.length === 0 ? 'opacity-85' : ''}"
                  >
                    <span class="font-mono text-[10px] opacity-75">{i + 1}.</span>
                    <span>{roleLabel(r)}</span>
                    {#if i > 0}
                      <button
                        type="button"
                        class="rounded-full p-0.5 hover:bg-background/20 cursor-pointer"
                        onclick={() => moveRole(item, "unit_roles", i, -1)}
                      >
                        <ChevronRight size={10} class="rotate-180 rtl:rotate-0" />
                      </button>
                    {/if}
                    {#if i < unitRoles.length - 1}
                      <button
                        type="button"
                        class="rounded-full p-0.5 hover:bg-background/20 cursor-pointer"
                        onclick={() => moveRole(item, "unit_roles", i, 1)}
                      >
                        <ChevronRight size={10} class="rtl:rotate-180" />
                      </button>
                    {/if}
                    {#if unitRoles.length > 1}
                      <button
                        type="button"
                        class="rounded-full p-0.5 hover:bg-background/20 cursor-pointer"
                        aria-label={m.common_action_delete()}
                        onclick={() => removeRole(item, "unit_roles", r)}
                      >
                        <XMark size={11} />
                      </button>
                    {/if}
                  </Badge>
                {/each}
                <DropdownMenu>
                  <DropdownMenuTrigger
                    type="button"
                    class="inline-flex h-6 items-center gap-1 rounded-md border border-border/60 bg-background px-2 text-[11px] font-medium text-foreground hover:bg-accent cursor-pointer"
                  >
                    <Plus size={11} />
                    <span>{m.approvals_policies_add_role()}</span>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent class="[--orbis-overlay-max-height:15rem] overflow-y-auto scrollbar-hide">
                    {#each (rolesQuery.data ?? []).filter((r) => r.id && !unitRoles.includes(String(r.id))) as role (role.id)}
                      <DropdownMenuItem
                        class="text-xs cursor-pointer"
                        onclick={() => addRole(item, "unit_roles", String(role.id))}
                      >
                        {l(role.name_ar, role.name) || role.name || role.id}
                      </DropdownMenuItem>
                    {/each}
                  </DropdownMenuContent>
                </DropdownMenu>
              </div>
            </div>

            <!-- Org-wide Roles -->
            <div class="flex flex-col gap-1.5 text-start">
              <span class="text-[11px] font-medium text-muted-foreground">
                {m.approvals_policies_org_roles()}
              </span>
              <div class="flex flex-wrap items-center gap-1.5">
                {#each orgRoles as r, i (r)}
                  <Badge
                    variant={rule.org_roles.length > 0 ? "default" : "secondary"}
                    class="gap-1 px-2 py-0.5 text-[11px] {rule.org_roles.length === 0 ? 'opacity-85' : ''}"
                  >
                    <span class="font-mono text-[10px] opacity-75">{i + 1}.</span>
                    <span>{roleLabel(r)}</span>
                    {#if i > 0}
                      <button
                        type="button"
                        class="rounded-full p-0.5 hover:bg-background/20 cursor-pointer"
                        onclick={() => moveRole(item, "org_roles", i, -1)}
                      >
                        <ChevronRight size={10} class="rotate-180 rtl:rotate-0" />
                      </button>
                    {/if}
                    {#if i < orgRoles.length - 1}
                      <button
                        type="button"
                        class="rounded-full p-0.5 hover:bg-background/20 cursor-pointer"
                        onclick={() => moveRole(item, "org_roles", i, 1)}
                      >
                        <ChevronRight size={10} class="rtl:rotate-180" />
                      </button>
                    {/if}
                    {#if orgRoles.length > 1}
                      <button
                        type="button"
                        class="rounded-full p-0.5 hover:bg-background/20 cursor-pointer"
                        aria-label={m.common_action_delete()}
                        onclick={() => removeRole(item, "org_roles", r)}
                      >
                        <XMark size={11} />
                      </button>
                    {/if}
                  </Badge>
                {/each}
                <DropdownMenu>
                  <DropdownMenuTrigger
                    type="button"
                    class="inline-flex h-6 items-center gap-1 rounded-md border border-border/60 bg-background px-2 text-[11px] font-medium text-foreground hover:bg-accent cursor-pointer"
                  >
                    <Plus size={11} />
                    <span>{m.approvals_policies_add_role()}</span>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent class="[--orbis-overlay-max-height:15rem] overflow-y-auto scrollbar-hide">
                    {#each (rolesQuery.data ?? []).filter((r) => r.id && !orgRoles.includes(String(r.id))) as role (role.id)}
                      <DropdownMenuItem
                        class="text-xs cursor-pointer"
                        onclick={() => addRole(item, "org_roles", String(role.id))}
                      >
                        {l(role.name_ar, role.name) || role.name || role.id}
                      </DropdownMenuItem>
                    {/each}
                  </DropdownMenuContent>
                </DropdownMenu>
              </div>
            </div>

            <!-- Expiration -->
            <div class="flex items-center justify-between gap-3">
              <span class="text-[11px] font-medium text-muted-foreground">
                {m.approvals_policies_expires_days()}
              </span>
              <Input
                type="number"
                min="1"
                max="90"
                placeholder={String(item.default_expires_days)}
                value={rule.expires_days ?? ""}
                onchange={(e) => setExpiresDays(key, (e.currentTarget as HTMLInputElement).value)}
                class="h-8 w-24 text-xs font-mono"
              />
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>

  <div class="shrink-0 flex items-center gap-2 border-t border-border/60 px-5 py-3">
    <Button
      type="button"
      variant="outline"
      class="flex-1"
      disabled={isSaving}
      onclick={onCancel}
    >
      {m.common_action_cancel()}
    </Button>
    <Button
      type="submit"
      class="flex-1"
      disabled={isLoading || isSaving}
    >
      {#if isSaving}
        <LoadingIndicator size={14} />
      {/if}
      {m.common_action_save()}
    </Button>
  </div>
</form>
