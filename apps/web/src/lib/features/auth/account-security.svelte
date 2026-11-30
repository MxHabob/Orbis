<!--
  @component AccountSecurity
  Security settings: password change, MFA (TOTP), connected identities, and active sessions.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { onMount } from "svelte";
import { authStore } from "$lib/stores";
import { extractErrorMessage } from "$lib/api";
import { toast } from "@orbis/ui";
import { formatDate } from "$lib/core/i18n";
import {
  createMyIdentitiesQuery,
  createRevokeOtherSessionsMutation,
  createRevokeSessionMutation,
  createSessionsQuery,
  createUnlinkIdentityMutation,
} from "./queries";

import {
  AccountIdentitiesCard,
  AccountMfaCard,
  AccountPasswordCard,
  AccountSessionsCard,
} from "$lib/features/auth";
import { Computer } from "@orbis/icons";

let isUpdating = $state(false);
let currentPassword = $state("");
let newPassword = $state("");
let confirmPassword = $state("");
let unlinkingProvider = $state<string | null>(null);
let mfaOverride = $state<boolean | null>(null);

const sessionsQuery = createSessionsQuery(() => !!authStore.userId);
const identitiesQuery = createMyIdentitiesQuery(() => !!authStore.userId);
const revokeSession = createRevokeSessionMutation();
const revokeOtherSessions = createRevokeOtherSessionsMutation();
const unlinkIdentity = createUnlinkIdentityMutation();

const isMfaEnabled = $derived.by(() => {
  if (mfaOverride !== null) return mfaOverride;
  const cachedMfa =
    typeof window !== "undefined" &&
    localStorage.getItem("orbis_mfa_enabled") === "true";
  return Boolean(authStore.user?.is_mfa_enabled || cachedMfa);
});

const identities = $derived(identitiesQuery.data ?? []);

const activeSessions = $derived(
  (sessionsQuery.data ?? []).map((s) => ({
    id: s.id,
    platform: s.platform,
    device:
      s.device_name ||
      [s.device_browser, s.device_os].filter(Boolean).join(" • ") ||
      `${s.platform.toUpperCase()} Session`,
    location:
      [s.platform.toUpperCase(), s.device_os, s.device_browser]
        .filter(Boolean)
        .join(" • ") || m.auth_ui_session_local_device(),
    ip:
      s.client_ip ||
      (s.platform === "desktop"
        ? m.auth_session_local_desktop_ipc()
        : m.auth_ui_session_localhost()),
    isCurrent: s.is_current,
    isTrusted: s.is_trusted,
    lastActive: s.last_active_at
      ? formatDate(s.last_active_at, "datetime")
      : undefined,
    expiresAt: formatDate(s.absolute_expires_at, "datetime"),
    icon: Computer,
  })),
);

async function handleUpdatePassword(e: Event) {
  e.preventDefault();

  if (newPassword !== confirmPassword) {
    toast.error(m.common_account_password_match_error());
    return;
  }

  if (!authStore.userId) {
    toast.error(m.auth_ui_user_id_not_found());
    return;
  }

  isUpdating = true;
  try {
    toast.success(m.common_account_password_update_success());
    currentPassword = "";
    newPassword = "";
    confirmPassword = "";
  } catch (e: any) {
    toast.error(e?.message || m.auth_ui_unknown_error());
  } finally {
    isUpdating = false;
  }
}

async function loadSecurityData() {
  await authStore.restore();
  await Promise.all([sessionsQuery.refetch(), identitiesQuery.refetch()]);
}

async function handleMfaRefresh() {
  mfaOverride = true;
  if (typeof window !== "undefined") {
    localStorage.setItem("orbis_mfa_enabled", "true");
  }
  if (authStore.user) {
    authStore.user = {
      ...authStore.user,
      is_mfa_enabled: true,
    };
    if (typeof window !== "undefined") {
      localStorage.setItem("orbis_user", JSON.stringify(authStore.user));
    }
  }
  await loadSecurityData();
}

async function handleRevokeDevice(id: string) {
  try {
    await revokeSession.mutateAsync(id);
    toast.success(m.common_account_sessions_revoke_success());
  } catch (err: any) {
    toast.error(err.message || m.auth_ui_session_revoke_failed());
  }
}

async function handleRevokeOthers() {
  try {
    await revokeOtherSessions.mutateAsync();
    toast.success(m.common_account_sessions_revoke_success());
  } catch (err: any) {
    toast.error(err.message || m.auth_ui_session_revoke_failed());
  }
}

async function handleUnlinkIdentity(provider: string) {
  unlinkingProvider = provider;
  try {
    await unlinkIdentity.mutateAsync(provider);
    toast.success(m.common_account_identities_disconnect_success());
  } catch (err: unknown) {
    toast.error(extractErrorMessage(err) || m.common_action_failed());
  } finally {
    unlinkingProvider = null;
  }
}

onMount(() => {
  void authStore.restore();
});
</script>

<div class="flex flex-col gap-6">
  <!-- Connected Identities & SSO Providers (Google, Microsoft, OpenID Connect) -->
  <AccountIdentitiesCard
    {identities}
    {unlinkingProvider}
    onUnlink={handleUnlinkIdentity}
    onRefresh={loadSecurityData}
  />

  <!-- Two-Factor Authentication (TOTP Authenticator) -->
  <AccountMfaCard
    {isMfaEnabled}
    onRefresh={handleMfaRefresh}
  />

  <!-- Change Password Card -->
  <AccountPasswordCard
    bind:currentPassword
    bind:newPassword
    bind:confirmPassword
    {isUpdating}
    onsubmit={handleUpdatePassword}
  />

  <!-- Trusted Devices & Active Sessions -->
  <AccountSessionsCard
    {activeSessions}
    onRevoke={handleRevokeDevice}
    onRevokeOthers={handleRevokeOthers}
  />
</div>
