<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { api, extractErrorMessage } from "$lib/api";
import type {
  OrganizationSettingsDto,
  RoleDto,
  WorkflowApprovalPolicyRuleDto,
  WorkflowPolicyCatalogItemDto,
} from "$lib/api/types";
import { l } from "$lib/core/i18n";
import RoleSelect from "$lib/shared/components/role-select.svelte";
import { LoadingIndicator, toast } from "@orbis/ui";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import * as Sheet from "@orbis/ui/sheet";
import { createQuery, useQueryClient } from "@tanstack/svelte-query";
import { AdjustmentsHorizontal, XMark } from "@orbis/icons";

let {
  open = $bindable(false),
  orgId,
}: {
  open?: boolean;
  orgId: string;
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

$effect(() => {
  if (open) {
    void loadPolicies();
  }
});

function addRole(
  key: string,
  scope: "unit_roles" | "org_roles",
  roleId: string | null,
) {
  if (!roleId) return;
  const current = policies[key] ?? {
    unit_roles: [],
    org_roles: [],
    expires_days: null,
  };
  const list = current[scope];
  if (list.includes(roleId)) return;
  policies[key] = {
    ...current,
    [scope]: [...list, roleId],
  };
}

function removeRole(
  key: string,
  scope: "unit_roles" | "org_roles",
  roleId: string,
) {
  const current = policies[key];
  if (!current) return;
  policies[key] = {
    ...current,
    [scope]: current[scope].filter((r) => r !== roleId),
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

async function handleSave() {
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
    open = false;
  } catch (error: unknown) {
    toast.error(extractErrorMessage(error));
  } finally {
    isSaving = false;
  }
}
</script>

<Sheet.Root bind:open>
  <Sheet.Content
    side="end"
    class="flex h-full w-full flex-col gap-0 p-0 sm:max-w-xl"
  >
    <Sheet.Header class="border-b border-border/60 px-5 py-4 text-start">
      <div class="flex items-center gap-2">
        <AdjustmentsHorizontal size={18} class="text-primary" />
        <Sheet.Title class="text-base font-bold">
          {m.approvals_policies_title()}
        </Sheet.Title>
      </div>
      <Sheet.Description class="text-xs leading-relaxed text-muted-foreground">
        {m.approvals_policies_desc()}
      </Sheet.Description>
    </Sheet.Header>

    <div class="min-h-0 flex-1 overflow-y-auto px-5 py-4">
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
            <div class="flex flex-col gap-3 py-4 first:pt-0">
              <div class="flex items-center justify-between gap-2">
                <div class="flex items-center gap-2 min-w-0">
                  <h4 class="text-xs font-semibold text-foreground">
                    {getTypeLabel(key)}
                  </h4>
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
              <div class="flex flex-col gap-1.5">
                <span class="text-[11px] font-medium text-muted-foreground">
                  {m.approvals_policies_branch_roles()}
                </span>
                <div class="flex flex-wrap items-center gap-1.5">
                  {#if rule.unit_roles.length === 0}
                    {#each item.default_unit_roles as r (r)}
                      <Badge variant="secondary" class="text-[11px] opacity-70">
                        {roleLabel(r)}
                      </Badge>
                    {/each}
                  {:else}
                    {#each rule.unit_roles as r, i (r)}
                      <Badge variant="default" class="gap-1 pe-1 text-[11px]">
                        <span class="font-mono text-[10px] opacity-75">{i + 1}.</span>
                        <span>{roleLabel(r)}</span>
                        <button
                          type="button"
                          class="rounded-full p-0.5 hover:bg-background/20 cursor-pointer"
                          aria-label={m.common_action_delete()}
                          onclick={() => removeRole(key, "unit_roles", r)}
                        >
                          <XMark size={11} />
                        </button>
                      </Badge>
                    {/each}
                  {/if}
                </div>
                <RoleSelect
                  size="sm"
                  placeholder={m.approvals_policies_add_role()}
                  onchange={(val) => addRole(key, "unit_roles", val)}
                />
              </div>

              <!-- Org-wide Roles -->
              <div class="flex flex-col gap-1.5">
                <span class="text-[11px] font-medium text-muted-foreground">
                  {m.approvals_policies_org_roles()}
                </span>
                <div class="flex flex-wrap items-center gap-1.5">
                  {#if rule.org_roles.length === 0}
                    {#each item.default_org_roles as r (r)}
                      <Badge variant="secondary" class="text-[11px] opacity-70">
                        {roleLabel(r)}
                      </Badge>
                    {/each}
                  {:else}
                    {#each rule.org_roles as r, i (r)}
                      <Badge variant="default" class="gap-1 pe-1 text-[11px]">
                        <span class="font-mono text-[10px] opacity-75">{i + 1}.</span>
                        <span>{roleLabel(r)}</span>
                        <button
                          type="button"
                          class="rounded-full p-0.5 hover:bg-background/20 cursor-pointer"
                          aria-label={m.common_action_delete()}
                          onclick={() => removeRole(key, "org_roles", r)}
                        >
                          <XMark size={11} />
                        </button>
                      </Badge>
                    {/each}
                  {/if}
                </div>
                <RoleSelect
                  size="sm"
                  placeholder={m.approvals_policies_add_role()}
                  onchange={(val) => addRole(key, "org_roles", val)}
                />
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

    <Sheet.Footer class="flex-row gap-2 border-t border-border/60 px-5 py-3">
      <Button
        variant="outline"
        class="flex-1"
        disabled={isSaving}
        onclick={() => { open = false; }}
      >
        {m.common_action_cancel()}
      </Button>
      <Button
        class="flex-1"
        disabled={isLoading || isSaving}
        onclick={() => void handleSave()}
      >
        {#if isSaving}
          <LoadingIndicator size={14} />
        {/if}
        {m.common_action_save()}
      </Button>
    </Sheet.Footer>
  </Sheet.Content>
</Sheet.Root>
