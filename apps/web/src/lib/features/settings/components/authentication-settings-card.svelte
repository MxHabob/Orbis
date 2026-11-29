<script lang="ts">
import { untrack } from "svelte";
import * as m from "$lib/paraglide/messages";
import { toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@orbis/ui/card";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { Switch } from "@orbis/ui/switch";
import { Badge } from "@orbis/ui/badge";
import { Computer, GlobeAlt, Lock, ShieldCheck, Refresh } from "@orbis/icons";
import {
  extractErrorMessage,
  type ClientPlatform,
  type OrganizationSettingsDto,
  type PlatformSessionPolicy,
  type SecuritySettings,
  type SessionConcurrencyStrategy,
} from "$lib/api";
import SettingsBottomBar from "$lib/shared/components/settings-bottom-bar.svelte";
import SettingsRow from "$lib/shared/components/settings-row.svelte";
import { createUpdateOrgSettingsMutation } from "../queries";

let {
  orgId: _orgId,
  settings,
}: { orgId: string; settings: OrganizationSettingsDto } = $props();

type ResolvedSecuritySettings = SecuritySettings & {
  web: PlatformSessionPolicy;
  desktop: PlatformSessionPolicy;
  mobile: PlatformSessionPolicy;
};

const RECOMMENDED_SECURITY: ResolvedSecuritySettings = {
  max_failed_login_attempts: 5,
  lockout_duration_minutes: 15,
  require_mfa_for_admins: false,
  allow_password_login: true,
  allow_google_sso: true,
  max_concurrent_sessions_per_user: 5,
  concurrency_strategy: "evict_oldest",
  refresh_rotation_grace_seconds: 10,
  idle_activity_touch_interval_seconds: 60,
  web: {
    access_token_ttl_minutes: 15,
    idle_timeout_minutes: 30,
    absolute_lifetime_hours: 12,
    warning_before_expiry_seconds: 120,
    remember_trusted_device_days: 14,
    allow_stay_signed_in: true,
  },
  desktop: {
    access_token_ttl_minutes: 30,
    idle_timeout_minutes: 120,
    absolute_lifetime_hours: 168,
    warning_before_expiry_seconds: 300,
    remember_trusted_device_days: 30,
    allow_stay_signed_in: true,
  },
  mobile: {
    access_token_ttl_minutes: 15,
    idle_timeout_minutes: 10080,
    absolute_lifetime_hours: 720,
    warning_before_expiry_seconds: 300,
    remember_trusted_device_days: 30,
    allow_stay_signed_in: true,
  },
};

function mergeSecurity(
  raw?: SecuritySettings | null,
): ResolvedSecuritySettings {
  return {
    ...RECOMMENDED_SECURITY,
    ...(raw ?? {}),
    web: { ...RECOMMENDED_SECURITY.web, ...(raw?.web ?? {}) },
    desktop: { ...RECOMMENDED_SECURITY.desktop, ...(raw?.desktop ?? {}) },
    mobile: { ...RECOMMENDED_SECURITY.mobile, ...(raw?.mobile ?? {}) },
  };
}

let baseline = $state<ResolvedSecuritySettings>(
  untrack(() => mergeSecurity(settings.security)),
);
let form = $state<ResolvedSecuritySettings>(
  untrack(() => mergeSecurity(settings.security)),
);
let activePlatform = $state<ClientPlatform>("web");

const updateMutation = createUpdateOrgSettingsMutation();

const isDirty = $derived(JSON.stringify(form) !== JSON.stringify(baseline));

const platformTabs: Array<{
  id: ClientPlatform;
  label: () => string;
  desc: () => string;
  badge: () => string;
}> = [
  {
    id: "web",
    label: m.settings_auth_platform_web_label,
    desc: m.settings_auth_platform_web_desc,
    badge: m.settings_auth_platform_web_badge,
  },
  {
    id: "desktop",
    label: m.settings_auth_platform_desktop_label,
    desc: m.settings_auth_platform_desktop_desc,
    badge: m.settings_auth_platform_desktop_badge,
  },
  {
    id: "mobile",
    label: m.settings_auth_platform_mobile_label,
    desc: m.settings_auth_platform_mobile_desc,
    badge: m.settings_auth_platform_mobile_badge,
  },
];

function currentPolicy(): PlatformSessionPolicy {
  return form[activePlatform];
}

function updatePolicyField<K extends keyof PlatformSessionPolicy>(
  key: K,
  value: PlatformSessionPolicy[K],
) {
  form = {
    ...form,
    [activePlatform]: {
      ...form[activePlatform],
      [key]: value,
    },
  };
}

function toInt(value: string, fallback: number): number {
  const n = Number.parseInt(value, 10);
  return Number.isFinite(n) && n >= 0 ? n : fallback;
}

function handleResetDefaults() {
  form = mergeSecurity(RECOMMENDED_SECURITY);
}

function handleDiscard() {
  form = mergeSecurity(baseline);
}

async function handleSave() {
  if (!form.allow_password_login && !form.allow_google_sso) {
    toast.error(m.settings_auth_min_one_method_error());
    return;
  }

  try {
    const updated = await updateMutation.mutateAsync({
      ...settings,
      security: form,
    });
    const next = mergeSecurity(updated.security ?? form);
    baseline = next;
    form = mergeSecurity(next);
    toast.success(m.settings_auth_saved_success());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}
</script>

<div class="flex flex-col gap-6 pb-20 text-start">
  <!-- Header Summary -->
  <div class="flex flex-wrap items-start justify-between gap-4">
    <div>
      <h2 class="text-lg font-semibold text-foreground">
        {m.settings_auth_title()}
      </h2>
      <p class="mt-1 text-xs text-muted-foreground">
        {m.settings_auth_subtitle()}
      </p>
    </div>
    <Button
      type="button"
      variant="outline"
      size="sm"
      class="h-8 gap-1.5 text-xs"
      onclick={handleResetDefaults}
      disabled={updateMutation.isPending}
    >
      <Refresh size={13} />
      <span>{m.settings_auth_restore_recommended()}</span>
    </Button>
  </div>

  <!-- Card 1: Authentication Methods & Lockout Policy -->
  <Card>
    <CardHeader>
      <CardTitle class="flex items-center gap-2 text-sm font-semibold">
        <Lock size={16} class="text-primary" />
        <span>
          {m.settings_auth_lockout_card_title()}
        </span>
      </CardTitle>
      <CardDescription class="text-xs">
        {m.settings_auth_lockout_card_desc()}
      </CardDescription>
    </CardHeader>
    <CardContent class="flex flex-col">
      <SettingsRow
        title={m.settings_auth_password_login_title()}
        description={m.settings_auth_password_login_desc()}
      >
        <Switch bind:checked={form.allow_password_login} />
      </SettingsRow>

      <SettingsRow
        title={m.settings_auth_google_sso_title()}
        description={m.settings_auth_google_sso_desc()}
      >
        <Switch bind:checked={form.allow_google_sso} />
      </SettingsRow>

      <SettingsRow
        title={m.settings_auth_mfa_admins_title()}
        description={m.settings_auth_mfa_admins_desc()}
      >
        <Switch bind:checked={form.require_mfa_for_admins} />
      </SettingsRow>

      <SettingsRow
        title={m.settings_auth_max_failed_title()}
        description={m.settings_auth_max_failed_desc()}
      >
        <div class="flex items-center gap-2">
          <Input
            type="number"
            min="0"
            max="25"
            value={String(form.max_failed_login_attempts)}
            oninput={(e) =>
              (form.max_failed_login_attempts = toInt(
                (e.currentTarget as HTMLInputElement).value,
                5,
              ))
            }
            class="h-8 w-24 text-center font-mono text-xs"
          />
          <span class="text-xs text-muted-foreground">
            {m.settings_auth_unit_attempts()}
          </span>
        </div>
      </SettingsRow>

      <SettingsRow
        title={m.settings_auth_lockout_duration_title()}
        description={m.settings_auth_lockout_duration_desc()}
      >
        <div class="flex items-center gap-2">
          <Input
            type="number"
            min="0"
            max="1440"
            value={String(form.lockout_duration_minutes)}
            oninput={(e) =>
              (form.lockout_duration_minutes = toInt(
                (e.currentTarget as HTMLInputElement).value,
                15,
              ))
            }
            class="h-8 w-24 text-center font-mono text-xs"
          />
          <span class="text-xs text-muted-foreground">
            {m.settings_auth_unit_minutes()}
          </span>
        </div>
      </SettingsRow>

      <SettingsRow
        title={m.settings_auth_max_sessions_title()}
        description={m.settings_auth_max_sessions_desc()}
      >
        <div class="flex items-center gap-2">
          <Input
            type="number"
            min="0"
            max="50"
            value={String(form.max_concurrent_sessions_per_user)}
            oninput={(e) =>
              (form.max_concurrent_sessions_per_user = toInt(
                (e.currentTarget as HTMLInputElement).value,
                5,
              ))
            }
            class="h-8 w-24 text-center font-mono text-xs"
          />
          <span class="text-xs text-muted-foreground">
            {m.settings_auth_unit_sessions()}
          </span>
        </div>
      </SettingsRow>

      <SettingsRow
        title={m.settings_auth_overflow_title()}
        description={m.settings_auth_overflow_desc()}
        last
      >
        <select
          class="h-8 rounded-md border border-input bg-background px-2.5 text-xs text-foreground"
          value={form.concurrency_strategy}
          onchange={(e) =>
            (form.concurrency_strategy = (
              e.currentTarget as HTMLSelectElement
            ).value as SessionConcurrencyStrategy)
          }
        >
          <option value="evict_oldest">
            {m.settings_auth_overflow_evict()}
          </option>
          <option value="reject_new">
            {m.settings_auth_overflow_reject()}
          </option>
          <option value="unlimited">
            {m.settings_auth_overflow_unlimited()}
          </option>
        </select>
      </SettingsRow>
    </CardContent>
  </Card>

  <!-- Card 2: Per-Platform Session Policies (Web / Desktop / Mobile) -->
  <Card>
    <CardHeader>
      <CardTitle class="flex items-center gap-2 text-sm font-semibold">
        <ShieldCheck size={16} class="text-primary" />
        <span>
          {m.settings_auth_platform_card_title()}
        </span>
      </CardTitle>
      <CardDescription class="text-xs">
        {m.settings_auth_platform_card_desc()}
      </CardDescription>
    </CardHeader>
    <CardContent class="flex flex-col gap-5">
      <!-- Platform Selector -->
      <div class="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
        {#each platformTabs as tab (tab.id)}
          {@const selected = activePlatform === tab.id}
          <button
            type="button"
            onclick={() => (activePlatform = tab.id)}
            class={`flex flex-col gap-1 rounded-lg border p-3 text-start transition-colors cursor-pointer ${
              selected
                ? "border-primary bg-primary/5"
                : "border-border bg-card hover:bg-muted/40"
            }`}
          >
            <div class="flex items-center justify-between gap-2">
              <div class="flex items-center gap-2 text-xs font-semibold text-foreground">
                {#if tab.id === "web"}
                  <GlobeAlt size={14} class="text-primary" />
                {:else}
                  <Computer size={14} class="text-primary" />
                {/if}
                <span>{tab.label()}</span>
              </div>
              <Badge
                variant={selected ? "default" : "secondary"}
                class="h-4.5 px-1.5 text-[10px]"
              >
                {tab.badge()}
              </Badge>
            </div>
            <p class="text-[11px] leading-snug text-muted-foreground">
              {m.settings_auth_platform_summary({
                idle: form[tab.id].idle_timeout_minutes ?? 0,
                max: form[tab.id].absolute_lifetime_hours ?? 0,
              })}
            </p>
          </button>
        {/each}
      </div>

      {@const activeTabInfo = platformTabs.find((t) => t.id === activePlatform)!}
      {@const policy = currentPolicy()}

      <div class="rounded-md border border-border/70 bg-muted/30 px-3.5 py-2.5 text-xs text-muted-foreground">
        {activeTabInfo.desc()}
      </div>

      <div class="flex flex-col">
        <SettingsRow
          title={m.settings_auth_access_ttl_title()}
          description={m.settings_auth_access_ttl_desc()}
        >
          <div class="flex items-center gap-2">
            <Input
              type="number"
              min="5"
              max="240"
              value={String(policy.access_token_ttl_minutes)}
              oninput={(e) =>
                updatePolicyField(
                  "access_token_ttl_minutes",
                  toInt((e.currentTarget as HTMLInputElement).value, 15),
                )
              }
              class="h-8 w-24 text-center font-mono text-xs"
            />
            <span class="text-xs text-muted-foreground">
              {m.settings_auth_unit_minutes()}
            </span>
          </div>
        </SettingsRow>

        <SettingsRow
          title={m.settings_auth_idle_timeout_title()}
          description={m.settings_auth_idle_timeout_desc()}
        >
          <div class="flex items-center gap-2">
            <Input
              type="number"
              min="0"
              max="43200"
              value={String(policy.idle_timeout_minutes)}
              oninput={(e) =>
                updatePolicyField(
                  "idle_timeout_minutes",
                  toInt((e.currentTarget as HTMLInputElement).value, 30),
                )
              }
              class="h-8 w-24 text-center font-mono text-xs"
            />
            <span class="text-xs text-muted-foreground">
              {m.settings_auth_unit_minutes()}
            </span>
          </div>
        </SettingsRow>

        <SettingsRow
          title={m.settings_auth_absolute_title()}
          description={m.settings_auth_absolute_desc()}
        >
          <div class="flex items-center gap-2">
            <Input
              type="number"
              min="1"
              max="2160"
              value={String(policy.absolute_lifetime_hours)}
              oninput={(e) =>
                updatePolicyField(
                  "absolute_lifetime_hours",
                  toInt((e.currentTarget as HTMLInputElement).value, 12),
                )
              }
              class="h-8 w-24 text-center font-mono text-xs"
            />
            <span class="text-xs text-muted-foreground">
              {m.settings_auth_unit_hours()}
            </span>
          </div>
        </SettingsRow>

        <SettingsRow
          title={m.settings_auth_warning_title()}
          description={m.settings_auth_warning_desc()}
        >
          <div class="flex items-center gap-2">
            <Input
              type="number"
              min="0"
              max="1800"
              value={String(policy.warning_before_expiry_seconds)}
              oninput={(e) =>
                updatePolicyField(
                  "warning_before_expiry_seconds",
                  toInt((e.currentTarget as HTMLInputElement).value, 120),
                )
              }
              class="h-8 w-24 text-center font-mono text-xs"
            />
            <span class="text-xs text-muted-foreground">
              {m.settings_auth_unit_seconds()}
            </span>
          </div>
        </SettingsRow>

        <SettingsRow
          title={m.settings_auth_trusted_days_title()}
          description={m.settings_auth_trusted_days_desc()}
        >
          <div class="flex items-center gap-2">
            <Input
              type="number"
              min="0"
              max="365"
              value={String(policy.remember_trusted_device_days)}
              oninput={(e) =>
                updatePolicyField(
                  "remember_trusted_device_days",
                  toInt((e.currentTarget as HTMLInputElement).value, 14),
                )
              }
              class="h-8 w-24 text-center font-mono text-xs"
            />
            <span class="text-xs text-muted-foreground">
              {m.settings_auth_unit_days()}
            </span>
          </div>
        </SettingsRow>

        <SettingsRow
          title={m.settings_auth_stay_signed_in_title()}
          description={m.settings_auth_stay_signed_in_desc()}
          last
        >
          <Switch
            checked={policy.allow_stay_signed_in}
            onCheckedChange={(checked) =>
              updatePolicyField("allow_stay_signed_in", checked)
            }
          />
        </SettingsRow>
      </div>
    </CardContent>
  </Card>
</div>

<SettingsBottomBar
  visible={isDirty}
  {isDirty}
  isSaving={updateMutation.isPending}
  message={m.common_unsaved_changes()}
  saveLabel={m.common_save_changes()}
  savingLabel={m.common_state_saving()}
  onreset={handleDiscard}
  onsave={handleSave}
/>
