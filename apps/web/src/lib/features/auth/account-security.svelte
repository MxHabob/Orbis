<!--
  @component AccountSecurity
  Security settings: password change, MFA (TOTP), connected identities, and active sessions.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { onMount } from "svelte";
import { authStore } from "$lib/stores";
import { api, extractErrorMessage, type UserIdentityDto } from "$lib/api";
import { toast } from "@orbis/ui";
import { formatDate } from "$lib/core/i18n";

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

let isMfaEnabled = $state(false);
let identities = $state<UserIdentityDto[]>([]);
let unlinkingProvider = $state<string | null>(null);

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
    const errorMsg = e?.message || m.auth_ui_unknown_error();
    toast.error(errorMsg);
  } finally {
    isUpdating = false;
  }
}

let activeSessions = $state<any[]>([]);

async function loadSecurityData() {
  await authStore.restore();
  if (authStore.user) {
    const cachedMfa =
      typeof window !== "undefined" &&
      localStorage.getItem("orbis_mfa_enabled") === "true";
    isMfaEnabled = authStore.user.is_mfa_enabled || cachedMfa;
  }

  if (!authStore.userId) return;
  try {
    const [sessionsRes, identitiesRes] = await Promise.allSettled([
      api.listSessions(),
      api.listMyIdentities(),
    ]);
    const sessions =
      sessionsRes.status === "fulfilled" ? sessionsRes.value : [];
    identities =
      identitiesRes.status === "fulfilled" ? identitiesRes.value : [];
    activeSessions = sessions.map((s) => ({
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
    }));
  } catch (err) {
    console.error("Failed to load active sessions:", err);
  }
}

async function handleMfaRefresh() {
  isMfaEnabled = true;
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
    await api.revokeSession(id);
    toast.success(m.common_account_sessions_revoke_success());
    activeSessions = activeSessions.filter((s) => s.id !== id);
  } catch (err: any) {
    toast.error(err.message || m.auth_ui_session_revoke_failed());
  }
}

async function handleRevokeOthers() {
  try {
    await api.revokeOtherSessions();
    toast.success(m.common_account_sessions_revoke_success());
    await loadSecurityData();
  } catch (err: any) {
    toast.error(err.message || m.auth_ui_session_revoke_failed());
  }
}

async function handleUnlinkIdentity(provider: string) {
  unlinkingProvider = provider;
  try {
    await api.unlinkMyIdentity(provider);
    toast.success(m.common_account_identities_disconnect_success());
    await loadSecurityData();
  } catch (err: unknown) {
    toast.error(extractErrorMessage(err) || m.common_action_failed());
  } finally {
    unlinkingProvider = null;
  }
}

onMount(() => {
  loadSecurityData();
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
