<!-- Margins standardized per UI fix (2026-11-30) -->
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
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { Switch } from "@orbis/ui/switch";
import { Tabs, TabsList, TabsTrigger } from "@orbis/ui/tabs";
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
import { createPublicIdentityProvidersQuery } from "$lib/features/auth/queries";
import { createUpdateOrgSettingsMutation } from "../queries";

let { orgId, settings }: { orgId: string; settings: OrganizationSettingsDto } =
  $props();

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
const publicProviders = createPublicIdentityProvidersQuery(() => orgId);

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
  const hasProvider = publicProviders.data?.some(
    (provider) =>
      provider.enabled && (provider.id !== "google" || form.allow_google_sso),
  );
  if (!form.allow_password_login && !form.allow_google_sso && !hasProvider) {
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

<div class="flex flex-col gap-6 pb-6 text-start">
  <!-- Header Summary -->
  <div class="flex flex-wrap items-start justify-between gap-4">
    <div>
      <h2 class="text-lg font-semibold text-foreground">
        {m.settings_auth_title()}
      </h2>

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
    <CardContent class="flex flex-col">
      <SettingsRow title={m.settings_auth_password_login_title()}>
        <Switch bind:checked={form.allow_password_login} />
      </SettingsRow>

      <SettingsRow title={m.settings_auth_google_sso_title()}>
        <Switch bind:checked={form.allow_google_sso} />
      </SettingsRow>

      <SettingsRow title={m.settings_auth_mfa_admins_title()}>
        <Switch bind:checked={form.require_mfa_for_admins} />
      </SettingsRow>

      <SettingsRow title={m.settings_auth_max_failed_title()}>
        <div class="flex w-full sm:w-56 items-center gap-2">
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
            class="h-8 flex-1 min-w-0 text-center font-mono text-xs"
          />
          <span class="w-14 shrink-0 text-xs text-muted-foreground">
            {m.settings_auth_unit_attempts()}
          </span>
        </div>
      </SettingsRow>

      <SettingsRow title={m.settings_auth_lockout_duration_title()}>
        <div class="flex w-full sm:w-56 items-center gap-2">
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
            class="h-8 flex-1 min-w-0 text-center font-mono text-xs"
          />
          <span class="w-14 shrink-0 text-xs text-muted-foreground">
            {m.settings_auth_unit_minutes()}
          </span>
        </div>
      </SettingsRow>

      <SettingsRow title={m.settings_auth_max_sessions_title()}>
        <div class="flex w-full sm:w-56 items-center gap-2">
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
            class="h-8 flex-1 min-w-0 text-center font-mono text-xs"
          />
          <span class="w-14 shrink-0 text-xs text-muted-foreground">
            {m.settings_auth_unit_sessions()}
          </span>
        </div>
      </SettingsRow>

      <SettingsRow title={m.settings_auth_overflow_title()} last>
        <Select
          type="single"
          value={form.concurrency_strategy}
          onValueChange={(value) => {
            if (
              value === "evict_oldest" ||
              value === "reject_new" ||
              value === "unlimited"
            ) {
              form.concurrency_strategy = value;
            }
          }}
        >
          <SelectTrigger class="h-8 w-full sm:w-56 text-xs">
            {#if form.concurrency_strategy === "reject_new"}
              {m.settings_auth_overflow_reject()}
            {:else if form.concurrency_strategy === "unlimited"}
              {m.settings_auth_overflow_unlimited()}
            {:else}
              {m.settings_auth_overflow_evict()}
            {/if}
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="evict_oldest">
              {m.settings_auth_overflow_evict()}
            </SelectItem>
            <SelectItem value="reject_new">
              {m.settings_auth_overflow_reject()}
            </SelectItem>
            <SelectItem value="unlimited">
              {m.settings_auth_overflow_unlimited()}
            </SelectItem>
          </SelectContent>
        </Select>
      </SettingsRow>
    </CardContent>
  </Card>

  <!-- Card 2: Per-Platform Session Policies (Web / Desktop / Mobile) -->
  <Card>
    <CardHeader class="pb-3">
      <CardTitle class="flex items-center gap-2 text-sm font-semibold">
        <ShieldCheck size={16} class="text-primary" />
        <span>
          {m.settings_auth_platform_card_title()}
        </span>
      </CardTitle>
    </CardHeader>
    <CardContent class="flex flex-col gap-4">
      <!-- Platform Selector -->
      <Tabs
        value={activePlatform}
        onValueChange={(value) => {
          if (value === "web" || value === "desktop" || value === "mobile") {
            activePlatform = value;
          }
        }}
      >
        <TabsList class="grid h-auto w-full grid-cols-1 gap-1 rounded-lg border border-border/60 bg-muted/40 p-1 sm:grid-cols-3">
          {#each platformTabs as tab (tab.id)}
            <TabsTrigger
              value={tab.id}
              class="flex h-9 w-full items-center justify-between gap-2 rounded-md px-3 text-xs font-medium"
            >
              <span class="flex min-w-0 items-center gap-1.5">
                {#if tab.id === "web"}
                  <GlobeAlt size={14} class="shrink-0 text-primary" />
                {:else}
                  <Computer size={14} class="shrink-0 text-primary" />
                {/if}
                <span class="truncate">{tab.label()}</span>
              </span>
              <Badge variant="secondary" class="h-4.5 shrink-0 px-1.5 text-[10px]">
                {tab.badge()}
              </Badge>
            </TabsTrigger>
          {/each}
        </TabsList>
      </Tabs>

      {@const policy = currentPolicy()}

      <div class="flex flex-col">
        <SettingsRow title={m.settings_auth_access_ttl_title()}>
          <div class="flex w-full sm:w-56 items-center gap-2">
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
              class="h-8 flex-1 min-w-0 text-center font-mono text-xs"
            />
            <span class="w-14 shrink-0 text-xs text-muted-foreground">
              {m.settings_auth_unit_minutes()}
            </span>
          </div>
        </SettingsRow>

        <SettingsRow title={m.settings_auth_idle_timeout_title()}>
          <div class="flex w-full sm:w-56 items-center gap-2">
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
              class="h-8 flex-1 min-w-0 text-center font-mono text-xs"
            />
            <span class="w-14 shrink-0 text-xs text-muted-foreground">
              {m.settings_auth_unit_minutes()}
            </span>
          </div>
        </SettingsRow>

        <SettingsRow title={m.settings_auth_absolute_title()}>
          <div class="flex w-full sm:w-56 items-center gap-2">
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
              class="h-8 flex-1 min-w-0 text-center font-mono text-xs"
            />
            <span class="w-14 shrink-0 text-xs text-muted-foreground">
              {m.settings_auth_unit_hours()}
            </span>
          </div>
        </SettingsRow>

        <SettingsRow title={m.settings_auth_warning_title()}>
          <div class="flex w-full sm:w-56 items-center gap-2">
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
              class="h-8 flex-1 min-w-0 text-center font-mono text-xs"
            />
            <span class="w-14 shrink-0 text-xs text-muted-foreground">
              {m.settings_auth_unit_seconds()}
            </span>
          </div>
        </SettingsRow>

        <SettingsRow title={m.settings_auth_trusted_days_title()}>
          <div class="flex w-full sm:w-56 items-center gap-2">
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
              class="h-8 flex-1 min-w-0 text-center font-mono text-xs"
            />
            <span class="w-14 shrink-0 text-xs text-muted-foreground">
              {m.settings_auth_unit_days()}
            </span>
          </div>
        </SettingsRow>

        <SettingsRow title={m.settings_auth_stay_signed_in_title()} last>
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
