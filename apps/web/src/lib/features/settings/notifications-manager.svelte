<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { onMount } from "svelte";
import { Button } from "@orbis/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
import { Input } from "@orbis/ui/input";
import { Skeleton } from "@orbis/ui/skeleton";
import { Switch } from "@orbis/ui/switch";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { toast } from "@orbis/ui";
import { soundEngine } from "$lib/core/sound/sound-engine.svelte";
import {
  api,
  extractErrorMessage,
  type IntegrationDto,
  type NotificationPreferenceDto,
  type OrganizationSettingsDto,
} from "$lib/api";
import { isDesktopApp } from "$lib/api/runtime";
import { createIntegrationsQuery } from "$lib/features/ai/queries";
import SearchableSelect from "$lib/shared/components/searchable-select.svelte";
import SettingsBottomBar from "$lib/shared/components/settings-bottom-bar.svelte";
import SettingsRow from "$lib/shared/components/settings-row.svelte";
import { AppNotification } from "@orbis/icons";
import {
  createMutation,
  createQuery,
  useQueryClient,
} from "@tanstack/svelte-query";
import {
  createOrgSettingsQuery,
  createUpdateOrgSettingsMutation,
} from "./queries";

let { orgId }: { orgId: string } = $props();

const queryClient = useQueryClient();
const settingsQuery = createOrgSettingsQuery(() => orgId);
const integrationsQuery = createIntegrationsQuery(() => orgId);
const updateSettingsMutation = createUpdateOrgSettingsMutation();

const prefsQuery = createQuery(() => ({
  queryKey: ["notification-preferences"],
  queryFn: () => api.getNotificationPreferences(),
  staleTime: 60 * 1000,
}));

const updatePrefsMutation = createMutation(() => ({
  mutationFn: (preferences: NotificationPreferenceDto[]) =>
    api.updateNotificationPreferences(preferences),
  onSuccess: () => {
    void queryClient.invalidateQueries({
      queryKey: ["notification-preferences"],
    });
  },
}));

const isSaving = $derived(
  updateSettingsMutation.isPending || updatePrefsMutation.isPending,
);
const isLoading = $derived(settingsQuery.isPending || prefsQuery.isPending);
const isLoadingIntegrations = $derived(integrationsQuery.isPending);
const rawSettings = $derived(settingsQuery.data ?? null);
const integrations = $derived(integrationsQuery.data ?? []);

const NOTIFICATION_CHANNELS = ["email", "sms", "whatsapp"] as const;
type NotificationChannel = (typeof NOTIFICATION_CHANNELS)[number];

const CATEGORY_DEFS = [
  {
    key: "enrollment",
    title: () => m.settings_notifications_enrollment(),
    desc: () => m.settings_ui_notification_enrollment_description(),
    defaultInApp: true,
    defaultEmail: false,
    defaultPush: false,
  },
  {
    key: "grades",
    title: () => m.settings_notifications_grades(),
    desc: () => m.settings_ui_notification_grades_description(),
    defaultInApp: true,
    defaultEmail: false,
    defaultPush: false,
  },
  {
    key: "attendance",
    title: () => m.common_promo_attendance(),
    desc: () => m.settings_ui_notification_attendance_description(),
    defaultInApp: true,
    defaultEmail: false,
    defaultPush: false,
  },
  {
    key: "finance",
    title: () => m.settings_notifications_finance(),
    desc: () => m.settings_ui_notification_finance_description(),
    defaultInApp: true,
    defaultEmail: true,
    defaultPush: false,
  },
  {
    key: "behavior",
    title: () => m.common_breadcrumb_behavior(),
    desc: () => m.settings_ui_notification_behavior_description(),
    defaultInApp: true,
    defaultEmail: false,
    defaultPush: false,
  },
  {
    key: "system",
    title: () => m.settings_notifications_system(),
    desc: () => m.settings_ui_notification_system_description(),
    defaultInApp: true,
    defaultEmail: true,
    defaultPush: false,
  },
] as const;

let isSystemNotificationsEnabled = $state(false);
let isUpdatingSystemNotifications = $state(false);

// Backend OrganizationSettings.notifications state
let defaultIntegrationIds = $state<Record<string, string>>({});
let notifyParentsOnAbsence = $state(true);
let notifyParentsOnGradePublish = $state(true);
let financeReminderDaysInput = $state("7, 3, 1");

// Backend UserNotificationPreference[] state
let categoryPrefs = $state<NotificationPreferenceDto[]>(
  CATEGORY_DEFS.map((c) => ({
    category: c.key,
    in_app_enabled: c.defaultInApp,
    email_enabled: c.defaultEmail,
    push_enabled: c.defaultPush,
  })),
);

let initialOrgSnapshot = $state("");
let initialPrefsSnapshot = $state("");
let hydratedOrg = $state(false);
let hydratedPrefs = $state(false);

function channelsForIntegration(
  integration: IntegrationDto,
): NotificationChannel[] {
  const cat = integration.category?.trim().toLowerCase();
  const provider = integration.provider_name?.trim().toLowerCase() ?? "";
  const settings =
    typeof integration.settings === "object" && integration.settings !== null
      ? (integration.settings as Record<string, unknown>)
      : {};
  const declared = settings.__notification_channels;
  if (Array.isArray(declared)) {
    return declared
      .filter((c): c is string => typeof c === "string")
      .map((c) => c.trim().toLowerCase())
      .filter((c): c is NotificationChannel =>
        (NOTIFICATION_CHANNELS as readonly string[]).includes(c),
      );
  }
  const matched: NotificationChannel[] = [];
  if (
    cat === "email" ||
    ["smtp", "resend", "sendgrid", "mailgun", "postmark", "email"].includes(
      provider,
    )
  ) {
    matched.push("email");
  }
  if (
    cat === "sms" ||
    ["twilio", "unifonic", "yamamah", "sms"].includes(provider)
  ) {
    matched.push("sms");
  }
  if (
    cat === "whatsapp" ||
    ["whatsapp", "meta", "twilio_whatsapp"].includes(provider)
  ) {
    matched.push("whatsapp");
  }
  return matched;
}

function integrationsForChannel(
  channel: NotificationChannel,
): IntegrationDto[] {
  return integrations.filter(
    (integration) =>
      integration.is_enabled &&
      (channelsForIntegration(integration).includes(channel) ||
        defaultIntegrationIds[channel] === integration.id),
  );
}

function channelLabel(channel: NotificationChannel): string {
  if (channel === "email") return m.settings_ui_delivery_email_name();
  if (channel === "sms") return m.settings_ui_delivery_sms_name();
  return m.settings_ui_delivery_whatsapp_name();
}

function setDefaultIntegration(
  channel: NotificationChannel,
  integrationId: string | null,
) {
  const next = { ...defaultIntegrationIds };
  if (!integrationId) {
    delete next[channel];
  } else {
    next[channel] = integrationId;
  }
  defaultIntegrationIds = next;
}

onMount(() => {
  if (isDesktopApp) {
    isSystemNotificationsEnabled =
      localStorage.getItem("orbis_system_notifications_enabled") === "true";
  }
});

$effect(() => {
  if (!hydratedOrg && rawSettings) {
    hydratedOrg = true;
    const notif = rawSettings.notifications;
    if (notif) {
      notifyParentsOnAbsence = notif.notify_parents_on_absence ?? true;
      notifyParentsOnGradePublish =
        notif.notify_parents_on_grade_publish ?? true;
      financeReminderDaysInput = (
        notif.finance_reminder_days ?? [7, 3, 1]
      ).join(", ");

      const nextDefaults: Record<string, string> = {};
      for (const ch of NOTIFICATION_CHANNELS) {
        const direct =
          ch === "email"
            ? notif.email_integration_id
            : ch === "sms"
              ? notif.sms_integration_id
              : notif.whatsapp_integration_id;
        const fromMap = notif.default_integration_ids?.[ch];
        if (direct || fromMap) {
          nextDefaults[ch] = String(direct || fromMap);
        }
      }
      defaultIntegrationIds = nextDefaults;
    }
    initialOrgSnapshot = JSON.stringify({
      defaultIntegrationIds,
      notifyParentsOnAbsence,
      notifyParentsOnGradePublish,
      financeReminderDaysInput,
    });
  }
});

$effect(() => {
  if (!hydratedPrefs && prefsQuery.isSuccess) {
    hydratedPrefs = true;
    const serverPrefs = prefsQuery.data ?? [];
    categoryPrefs = CATEGORY_DEFS.map((def) => {
      const existing = serverPrefs.find((p) => p.category === def.key);
      return {
        category: def.key,
        in_app_enabled: existing ? existing.in_app_enabled : def.defaultInApp,
        email_enabled: existing ? existing.email_enabled : def.defaultEmail,
        push_enabled: existing ? existing.push_enabled : def.defaultPush,
      };
    });
    initialPrefsSnapshot = JSON.stringify(categoryPrefs);
  }
});

const currentOrgSnapshot = $derived(
  JSON.stringify({
    defaultIntegrationIds,
    notifyParentsOnAbsence,
    notifyParentsOnGradePublish,
    financeReminderDaysInput,
  }),
);
const currentPrefsSnapshot = $derived(JSON.stringify(categoryPrefs));

const isOrgDirty = $derived(
  Boolean(initialOrgSnapshot && currentOrgSnapshot !== initialOrgSnapshot),
);
const isPrefsDirty = $derived(
  Boolean(
    initialPrefsSnapshot && currentPrefsSnapshot !== initialPrefsSnapshot,
  ),
);
const isDirty = $derived(isOrgDirty || isPrefsDirty);

function handleReset() {
  if (initialOrgSnapshot) {
    try {
      const parsed = JSON.parse(initialOrgSnapshot);
      defaultIntegrationIds = parsed.defaultIntegrationIds;
      notifyParentsOnAbsence = parsed.notifyParentsOnAbsence;
      notifyParentsOnGradePublish = parsed.notifyParentsOnGradePublish;
      financeReminderDaysInput = parsed.financeReminderDaysInput;
    } catch {
      // Ignore invalid snapshot
    }
  }
  if (initialPrefsSnapshot) {
    try {
      categoryPrefs = JSON.parse(initialPrefsSnapshot);
    } catch {
      // Ignore invalid snapshot
    }
  }
}

async function toggleSystemNotifications() {
  if (!isDesktopApp || isUpdatingSystemNotifications) return;

  isUpdatingSystemNotifications = true;
  try {
    if (isSystemNotificationsEnabled) {
      localStorage.setItem("orbis_system_notifications_enabled", "false");
      isSystemNotificationsEnabled = false;
      toast.success(m.settings_notifications_system_disabled());
      return;
    }

    const { isPermissionGranted, requestPermission, sendNotification } =
      await import("@tauri-apps/plugin-notification");
    let permissionGranted = await isPermissionGranted();
    if (!permissionGranted) {
      permissionGranted = (await requestPermission()) === "granted";
    }
    if (!permissionGranted) {
      toast.error(m.settings_notifications_system_permission_denied());
      return;
    }

    localStorage.setItem("orbis_system_notifications_enabled", "true");
    isSystemNotificationsEnabled = true;
    toast.success(m.settings_notifications_system_enabled());
    soundEngine.play("notification", { category: "notifications" });
    await sendNotification({
      title: "Orbis",
      body: m.settings_notifications_system_enabled(),
    });
  } catch (error: unknown) {
    toast.error(extractErrorMessage(error));
  } finally {
    isUpdatingSystemNotifications = false;
  }
}

async function handleSave(e?: Event) {
  e?.preventDefault();
  try {
    const parsedDays = financeReminderDaysInput
      .split(",")
      .map((s) => Number.parseInt(s.trim(), 10))
      .filter((n) => Number.isFinite(n) && n >= 0);

    const tasks: Promise<unknown>[] = [];

    if (isOrgDirty && rawSettings) {
      const updatedSettings: OrganizationSettingsDto = {
        ...rawSettings,
        notifications: {
          ...rawSettings.notifications,
          default_integration_ids: defaultIntegrationIds,
          email_integration_id: defaultIntegrationIds.email ?? null,
          sms_integration_id: defaultIntegrationIds.sms ?? null,
          whatsapp_integration_id: defaultIntegrationIds.whatsapp ?? null,
          notify_parents_on_absence: notifyParentsOnAbsence,
          notify_parents_on_grade_publish: notifyParentsOnGradePublish,
          finance_reminder_days: parsedDays.length > 0 ? parsedDays : [7, 3, 1],
        },
      };
      tasks.push(updateSettingsMutation.mutateAsync(updatedSettings));
    }

    if (isPrefsDirty) {
      tasks.push(updatePrefsMutation.mutateAsync(categoryPrefs));
    }

    await Promise.all(tasks);
    initialOrgSnapshot = currentOrgSnapshot;
    initialPrefsSnapshot = currentPrefsSnapshot;
    toast.success(m.settings_general_save_success());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}
</script>

<div class="h-full w-full overflow-y-auto p-6 pb-28 flex flex-col gap-6 scrollbar-hide text-start">
  {#if isLoading}
    <div class="flex flex-col gap-5">
      <Skeleton class="h-40 w-full rounded-md" />
      <Skeleton class="h-44 w-full rounded-md" />
      <Skeleton class="h-64 w-full rounded-md" />
    </div>
  {:else}
    <form onsubmit={handleSave} class="flex flex-col gap-6">
      <!-- 1. Organization Automated Notification Settings (Backend: OrganizationSettings.notifications) -->
      <Card>
        <CardHeader class="py-3.5 px-6 border-b border-border/50">
          <CardTitle class="text-sm font-semibold text-foreground">
            {m.settings_notifications_org_title()}
          </CardTitle>
        </CardHeader>
        <CardContent class="p-0">
          <SettingsRow
            title={m.settings_notifications_notify_absence()}
            labelFor="notif-absence"
          >
            <Switch
              id="notif-absence"
              bind:checked={notifyParentsOnAbsence}
              disabled={isSaving}
            />
          </SettingsRow>

          <SettingsRow
            title={m.settings_notifications_notify_grades()}
            labelFor="notif-grades"
          >
            <Switch
              id="notif-grades"
              bind:checked={notifyParentsOnGradePublish}
              disabled={isSaving}
            />
          </SettingsRow>

          <SettingsRow
            title={m.settings_notifications_finance_reminders()}
            labelFor="notif-finance-days"
            last={!isDesktopApp}
          >
            <Input
              id="notif-finance-days"
              type="text"
              dir="ltr"
              bind:value={financeReminderDaysInput}
              disabled={isSaving}
              placeholder="7, 3, 1"
              class="h-9 w-full font-mono text-xs"
            />
          </SettingsRow>

          {#if isDesktopApp}
            <SettingsRow
              title={m.settings_notifications_system_desktop()}
              description={m.settings_notifications_system_desktop_description()}
              last
            >
              <Button
                type="button"
                variant={isSystemNotificationsEnabled ? "outline" : "lime"}
                size="sm"
                disabled={isUpdatingSystemNotifications}
                onclick={toggleSystemNotifications}
              >
                {isSystemNotificationsEnabled
                  ? m.settings_notifications_system_disable()
                  : m.settings_notifications_system_enable()}
              </Button>
            </SettingsRow>
          {/if}
        </CardContent>
      </Card>

      <!-- 2. Default Delivery Providers (email, sms, whatsapp only) -->
      <Card>
        <CardHeader class="py-3.5 px-6 border-b border-border/50">
          <CardTitle class="text-sm font-semibold text-foreground">
            {m.settings_ui_notification_default_providers()}
          </CardTitle>
        </CardHeader>
        <CardContent class="p-0">
          {#if isLoadingIntegrations}
            <div class="p-6">
              <Skeleton class="h-16 w-full rounded-md" />
            </div>
          {:else}
            {#each NOTIFICATION_CHANNELS as channel, idx (channel)}
              {@const channelItems = integrationsForChannel(channel)}
              <SettingsRow
                title={channelLabel(channel)}
                labelFor={`channel-${channel}`}
                last={idx === NOTIFICATION_CHANNELS.length - 1}
              >
                <SearchableSelect
                  id={`channel-${channel}`}
                  value={defaultIntegrationIds[channel] ?? null}
                  items={channelItems}
                  placeholder={m.settings_ui_notification_no_default()}
                  emptyText={m.settings_ui_delivery_channel_integrations_hint()}
                  allowClear
                  quickClear
                  disabled={isSaving}
                  getItemValue={(item) => item.id}
                  getItemLabel={(item) => item.provider_name}
                  onchange={(val) => setDefaultIntegration(channel, val)}
                />
              </SettingsRow>
            {/each}
          {/if}
        </CardContent>
      </Card>

      <!-- 3. User Notification Preferences (Backend: GET/PUT /api/v1/notifications/preferences) -->
      <Card>
        <CardHeader class="py-3.5 px-6 border-b border-border/50 flex flex-row items-center justify-between gap-4">
          <div class="flex items-center gap-2">
            <AppNotification size={16} class="text-primary" />
            <CardTitle class="text-sm font-semibold text-foreground">
              {m.settings_notifications_in_app()}
            </CardTitle>
          </div>
          <div class="hidden sm:grid grid-cols-3 gap-6 text-[11px] font-semibold text-muted-foreground w-60 text-center shrink-0">
            <span>{m.settings_notifications_in_app()}</span>
            <span>{m.settings_notifications_email()}</span>
            <span>{m.settings_notifications_push()}</span>
          </div>
        </CardHeader>
        <CardContent class="p-0 divide-y divide-border/50">
          {#each categoryPrefs as pref, idx (pref.category)}
            {@const def = CATEGORY_DEFS[idx]}
            <div class="px-6 py-3.5 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
              <div class="flex flex-col gap-0.5 text-start min-w-0">
                <span class="text-xs font-semibold text-foreground">{def.title()}</span>
                <span class="text-[11px] text-muted-foreground">{def.desc()}</span>
              </div>
              <div class="grid grid-cols-3 gap-6 w-full sm:w-60 shrink-0 place-items-center">
                <Switch
                  bind:checked={pref.in_app_enabled}
                  disabled={isSaving}
                  aria-label={`${def.title()} - ${m.settings_notifications_in_app()}`}
                />
                <Switch
                  bind:checked={pref.email_enabled}
                  disabled={isSaving}
                  aria-label={`${def.title()} - ${m.settings_notifications_email()}`}
                />
                <Switch
                  bind:checked={pref.push_enabled}
                  disabled={isSaving}
                  aria-label={`${def.title()} - ${m.settings_notifications_push()}`}
                />
              </div>
            </div>
          {/each}
        </CardContent>
      </Card>

      <!-- 4. Sound & Audio Alerts (Device-scoped PreferencesService) -->
      <Card>
        <CardHeader class="py-3.5 px-6 border-b border-border/50 flex flex-row items-center justify-between gap-3">
          <CardTitle class="text-sm font-semibold text-foreground">
            {m.settings_sounds_title()}
          </CardTitle>
          <Button
            type="button"
            variant="outline"
            size="sm"
            class="h-8 text-xs"
            disabled={!soundEngine.isSupported}
            onclick={() => soundEngine.play("notification", { force: true })}
          >
            {m.settings_sounds_test()}
          </Button>
        </CardHeader>
        <CardContent class="p-0">
          <SettingsRow
            title={m.settings_sounds_enabled()}
            labelFor="sound-enabled"
          >
            <Switch
              id="sound-enabled"
              checked={soundEngine.enabled}
              disabled={!soundEngine.isSupported}
              onCheckedChange={(v) => soundEngine.setEnabled(v)}
            />
          </SettingsRow>
          <SettingsRow
            title={m.settings_sounds_volume()}
            labelFor="sound-volume"
          >
            <Select
              type="single"
              value={String(soundEngine.volume)}
              onValueChange={(val) => soundEngine.setVolume(Number(val))}
              disabled={!soundEngine.isSupported || !soundEngine.enabled}
            >
              <SelectTrigger id="sound-volume" class="h-8 w-44 text-xs">
                <span>
                  {soundEngine.volume <= 0.3
                    ? m.settings_sounds_volume_low()
                    : soundEngine.volume >= 0.75
                      ? m.settings_sounds_volume_high()
                      : m.settings_sounds_volume_medium()}
                </span>
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="0.25" label={m.settings_sounds_volume_low()} />
                <SelectItem value="0.5" label={m.settings_sounds_volume_medium()} />
                <SelectItem value="0.9" label={m.settings_sounds_volume_high()} />
              </SelectContent>
            </Select>
          </SettingsRow>
          <SettingsRow
            title={m.settings_sounds_toasts()}
            labelFor="sound-toasts"
          >
            <Switch
              id="sound-toasts"
              checked={soundEngine.toastsEnabled}
              disabled={!soundEngine.isSupported || !soundEngine.enabled}
              onCheckedChange={(v) => soundEngine.setCategoryEnabled("toasts", v)}
            />
          </SettingsRow>
          <SettingsRow
            title={m.settings_sounds_tasks()}
            labelFor="sound-tasks"
          >
            <Switch
              id="sound-tasks"
              checked={soundEngine.tasksEnabled}
              disabled={!soundEngine.isSupported || !soundEngine.enabled}
              onCheckedChange={(v) => soundEngine.setCategoryEnabled("tasks", v)}
            />
          </SettingsRow>
          <SettingsRow
            title={m.settings_sounds_notifications()}
            labelFor="sound-notifications"
          >
            <Switch
              id="sound-notifications"
              checked={soundEngine.notificationsEnabled}
              disabled={!soundEngine.isSupported || !soundEngine.enabled}
              onCheckedChange={(v) =>
                soundEngine.setCategoryEnabled("notifications", v)}
            />
          </SettingsRow>
          <SettingsRow
            title={m.settings_sounds_updates()}
            labelFor="sound-updates"
            last
          >
            <Switch
              id="sound-updates"
              checked={soundEngine.updatesEnabled}
              disabled={!soundEngine.isSupported || !soundEngine.enabled}
              onCheckedChange={(v) =>
                soundEngine.setCategoryEnabled("updates", v)}
            />
          </SettingsRow>
        </CardContent>
      </Card>
    </form>
  {/if}

  <SettingsBottomBar
    visible={isDirty}
    {isDirty}
    {isSaving}
    onsave={handleSave}
    onreset={handleReset}
  />
</div>
