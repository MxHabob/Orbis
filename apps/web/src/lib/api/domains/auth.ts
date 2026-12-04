import type { ApiTransport } from "../transport";
import {
  login as sdk_login,
  getSession as sdk_getSession,
  refreshSession as sdk_refreshSession,
  heartbeatSession as sdk_heartbeatSession,
  logoutSession as sdk_logoutSession,
  listSessions as sdk_listSessions,
  revokeSession as sdk_revokeSession,
  revokeOtherSessions as sdk_revokeOtherSessions,
  mfaEnroll as sdk_mfaEnroll,
  mfaVerifyEnrollment as sdk_mfaVerifyEnrollment,
  mfaChallenge as sdk_mfaChallenge,
  googleLink as sdk_googleLink,
  googleLogin as sdk_googleLogin,
  listPublicIdentityProviders as sdk_listPublicIdentityProviders,
  listMyIdentities as sdk_listMyIdentities,
  unlinkMyIdentity as sdk_unlinkMyIdentity,
  authorizeIdentityProvider as sdk_authorizeIdentityProvider,
  linkIdentityProvider as sdk_linkIdentityProvider,
  loginIdentityProvider as sdk_loginIdentityProvider,
  listDevices as sdk_listDevices,
  revokeDevice as sdk_revokeDevice,
  registerUser as sdk_registerUser,
  provisionUser as sdk_provisionUser,
  listUsers as sdk_listUsers,
  getUser as sdk_getUser,
  updateUser as sdk_updateUser,
  resetUserPassword as sdk_resetUserPassword,
  unlockUser as sdk_unlockUser,
  listUserSessions as sdk_listUserSessions,
  revokeUserSession as sdk_revokeUserSession,
  revokeUserSessions as sdk_revokeUserSessions,
  listRoles as sdk_listRoles,
  saveRole as sdk_saveRole,
  deleteRole as sdk_deleteRole,
  listPermissions as sdk_listPermissions,
  savePermissions as sdk_savePermissions,
  createGroup as sdk_createGroup,
  listGroups as sdk_listGroups,
  getGroup as sdk_getGroup,
  updateGroup as sdk_updateGroup,
  deleteGroup as sdk_deleteGroup,
  getGroupMembers as sdk_getGroupMembers,
  addGroupMember as sdk_addGroupMember,
  removeGroupMember as sdk_removeGroupMember,
  bulkAssignGroup as sdk_bulkAssignGroup,
  setGroupPermissions as sdk_setGroupPermissions,
  listNotifications as sdk_listNotifications,
  getUnreadCount as sdk_getUnreadCount,
  markRead as sdk_markRead,
  markAllRead as sdk_markAllRead,
  dismissNotification as sdk_dismissNotification,
  getPreferences as sdk_getPreferences,
  updatePreferences as sdk_updatePreferences,
} from "@orbis/sdk";
import type {
  LoginRequest,
  LoginResponse,
  SessionResponse,
  SessionMetadataDto,
  RefreshTokenResponse,
  ActiveSessionDto,
  RevokeSessionsResponse,
  RegisterUserRequest,
  UpdateUserRequest,
  UserDto,
  RoleDto,
  SaveRoleRequest,
  NotificationDto,
  NotificationPreferenceDto,
  NotificationPreferenceResponseDto,
  PermissionRuleDto,
  GroupDetailDto,
  CreateGroupRequest,
  UpdateGroupRequest,
  GroupMemberInfoDto,
  BulkAssignGroupRequest,
  ProvisionUserRequest,
  AccountProvisioningResultDto,
} from "../types";

export function createAuthApi(transport: ApiTransport) {
  const api = {
    // ── Auth & MFA & Devices ────────────────────────────────────
    async login(req: LoginRequest): Promise<LoginResponse> {
      const res = await transport.call(
        sdk_login({ client: transport.client, body: req }),
      );
      if (res?.token) transport.setToken(res.token);
      return res;
    },

    requestPasswordRecovery(identifier: string, orgId?: string) {
      return transport.requestJson<boolean>(
        "POST",
        "/api/v1/auth/password-recovery/request",
        {
          identifier,
          org_id: orgId,
        },
      );
    },

    async getSession(): Promise<SessionResponse> {
      return transport.call(sdk_getSession({ client: transport.client }));
    },

    async refreshSession(refreshToken: string): Promise<RefreshTokenResponse> {
      const res = await transport.call(
        sdk_refreshSession({
          client: transport.client,
          body: { refresh_token: refreshToken },
        }),
      );
      if (res?.token) transport.setToken(res.token);
      return res;
    },

    async heartbeatSession(): Promise<SessionMetadataDto> {
      return transport.call(sdk_heartbeatSession({ client: transport.client }));
    },

    async logout(allSessions = false): Promise<void> {
      try {
        if (transport.token) {
          await transport.call(
            sdk_logoutSession({
              client: transport.client,
              body: { all_sessions: allSessions },
            }),
          );
        }
      } catch {
        // Ignore network/401 failures during logout cleanup.
      } finally {
        transport.setToken(null);
      }
    },

    async listSessions(): Promise<ActiveSessionDto[]> {
      return (
        transport.call(sdk_listSessions({ client: transport.client })) ?? []
      );
    },

    async revokeSession(id: string): Promise<boolean> {
      await transport.call(
        sdk_revokeSession({ client: transport.client, path: { id } }),
      );
      return true;
    },

    async revokeOtherSessions(): Promise<RevokeSessionsResponse> {
      return transport.call(
        sdk_revokeOtherSessions({ client: transport.client }),
      );
    },

    async mfaEnroll(
      req?: import("../types").MfaEnrollRequest,
    ): Promise<import("../types").MfaEnrollResponse> {
      return transport.call(
        sdk_mfaEnroll({ client: transport.client, body: req ?? {} }),
      );
    },

    async mfaVerifyEnrollment(
      req: import("../types").MfaVerifyEnrollmentRequest,
    ): Promise<string[]> {
      return transport.call(
        sdk_mfaVerifyEnrollment({ client: transport.client, body: req }),
      );
    },

    async mfaChallenge(
      req: import("../types").MfaChallengeRequest,
    ): Promise<LoginResponse> {
      const res = await transport.call(
        sdk_mfaChallenge({ client: transport.client, body: req }),
      );
      if (res?.token) transport.setToken(res.token);
      return res;
    },

    async linkGoogle(
      req: import("../types").GoogleAuthRequest,
    ): Promise<import("../types").UserIdentityDto> {
      return transport.call(
        sdk_googleLink({ client: transport.client, body: req }),
      );
    },

    async loginWithGoogle(
      req: import("../types").GoogleAuthRequest,
    ): Promise<LoginResponse> {
      const res = await transport.call(
        sdk_googleLogin({ client: transport.client, body: req }),
      );
      if (res?.token) transport.setToken(res.token);
      return res;
    },

    async listPublicIdentityProviders(
      orgId?: string,
    ): Promise<import("../types").PublicIdentityProviderDto[]> {
      return (
        (await transport.call(
          sdk_listPublicIdentityProviders({
            client: transport.client,
            query: orgId ? { org_id: orgId } : undefined,
          }),
        )) ?? []
      );
    },

    async listMyIdentities(): Promise<import("../types").UserIdentityDto[]> {
      return (
        (await transport.call(
          sdk_listMyIdentities({ client: transport.client }),
        )) ?? []
      );
    },

    async unlinkMyIdentity(provider: string): Promise<void> {
      await transport.call(
        sdk_unlinkMyIdentity({ client: transport.client, path: { provider } }),
      );
    },

    async authorizeIdentity(
      provider: string,
      req: import("../types").AuthorizeIdentityRequest,
    ): Promise<import("../types").AuthorizeIdentityResponse> {
      return transport.call(
        sdk_authorizeIdentityProvider({
          client: transport.client,
          path: { provider },
          body: req,
        }),
      );
    },

    async linkIdentity(
      provider: string,
      req: import("../types").ExternalIdentityAuthRequest,
    ): Promise<import("../types").UserIdentityDto> {
      return transport.call(
        sdk_linkIdentityProvider({
          client: transport.client,
          path: { provider },
          body: req,
        }),
      );
    },

    async loginWithIdentity(
      provider: string,
      req: import("../types").ExternalIdentityAuthRequest,
    ): Promise<LoginResponse> {
      const res = await transport.call(
        sdk_loginIdentityProvider({
          client: transport.client,
          path: { provider },
          body: req,
        }),
      );
      if (res?.token) transport.setToken(res.token);
      return res;
    },

    async callbackIdentity(
      provider: string,
      req: import("../types").ExternalIdentityAuthRequest,
    ): Promise<LoginResponse> {
      const result = await transport.requestJson<LoginResponse>(
        "POST",
        `/api/v1/auth/identities/${encodeURIComponent(provider)}/callback`,
        req,
      );
      if (result.token) transport.setToken(result.token);
      return result;
    },

    async listDevices(): Promise<import("../types").UserDeviceDto[]> {
      return (
        transport.call(sdk_listDevices({ client: transport.client })) ?? []
      );
    },

    async revokeDevice(id: string): Promise<boolean> {
      await transport.call(
        sdk_revokeDevice({ client: transport.client, path: { id } }),
      );
      return true;
    },

    // ── IAM ─────────────────────────────────────────────────────
    async registerUser(req: RegisterUserRequest): Promise<UserDto> {
      return transport.call(
        sdk_registerUser({ client: transport.client, body: req }),
      );
    },

    async provisionUser(
      req: ProvisionUserRequest,
    ): Promise<AccountProvisioningResultDto> {
      return transport.call(
        sdk_provisionUser({ client: transport.client, body: req as any }),
      ) as any;
    },

    async listUsers(): Promise<UserDto[]> {
      return transport.call(sdk_listUsers({ client: transport.client })) ?? [];
    },

    async getUser(id: string): Promise<UserDto> {
      return transport.call(
        sdk_getUser({ client: transport.client, path: { id } }),
      );
    },

    async updateUser(id: string, req: UpdateUserRequest): Promise<UserDto> {
      return transport.call(
        sdk_updateUser({ client: transport.client, path: { id }, body: req }),
      );
    },

    async deleteUser(id: string): Promise<void> {
      return transport.call(
        transport.client.delete<{ 200: void }>({
          url: `/api/v1/iam/users/${id}`,
        }),
      );
    },

    async resetUserPassword(
      userId: string,
    ): Promise<AccountProvisioningResultDto> {
      return transport.call(
        sdk_resetUserPassword({
          client: transport.client,
          path: { id: userId },
        }),
      );
    },

    async unlockUser(userId: string): Promise<UserDto> {
      return transport.call(
        sdk_unlockUser({ client: transport.client, path: { id: userId } }),
      );
    },

    async listUserSessions(userId: string): Promise<ActiveSessionDto[]> {
      return (
        transport.call(
          sdk_listUserSessions({
            client: transport.client,
            path: { id: userId },
          }),
        ) ?? []
      );
    },

    async revokeUserSession(
      userId: string,
      sessionId: string,
    ): Promise<boolean> {
      await transport.call(
        sdk_revokeUserSession({
          client: transport.client,
          path: { id: userId, session_id: sessionId },
        }),
      );
      return true;
    },

    async revokeUserSessions(userId: string): Promise<RevokeSessionsResponse> {
      return transport.call(
        sdk_revokeUserSessions({
          client: transport.client,
          path: { id: userId },
        }),
      );
    },

    async listRoles(): Promise<RoleDto[]> {
      return transport.call(sdk_listRoles({ client: transport.client })) ?? [];
    },

    async saveRole(req: SaveRoleRequest): Promise<RoleDto> {
      return transport.call(
        sdk_saveRole({ client: transport.client, body: req }),
      );
    },

    async deleteRole(id: string): Promise<boolean> {
      await transport.call(
        sdk_deleteRole({ client: transport.client, path: { id } }),
      );
      return true;
    },

    async listPermissions(): Promise<PermissionRuleDto[]> {
      return (
        transport.call(sdk_listPermissions({ client: transport.client })) ?? []
      );
    },

    async savePermissions(req: PermissionRuleDto[]): Promise<boolean> {
      await transport.call(
        sdk_savePermissions({ client: transport.client, body: req }),
      );
      return true;
    },

    // ── User Groups ─────────────────────────────────────────────
    async createGroup(req: CreateGroupRequest): Promise<GroupDetailDto> {
      return transport.call(
        sdk_createGroup({ client: transport.client, body: req as any }),
      ) as any;
    },

    async listGroups(): Promise<GroupDetailDto[]> {
      return (
        ((await transport.call(
          sdk_listGroups({ client: transport.client }),
        )) as any) ?? []
      );
    },

    async getGroup(id: string): Promise<GroupDetailDto> {
      return transport.call(
        sdk_getGroup({ client: transport.client, path: { id } }),
      ) as any;
    },

    async updateGroup(
      id: string,
      req: UpdateGroupRequest,
    ): Promise<GroupDetailDto> {
      return transport.call(
        sdk_updateGroup({
          client: transport.client,
          path: { id },
          body: req as any,
        }),
      ) as any;
    },

    async deleteGroup(id: string): Promise<boolean> {
      return transport.call(
        sdk_deleteGroup({ client: transport.client, path: { id } }),
      ) as any;
    },

    async getGroupMembers(id: string): Promise<GroupMemberInfoDto[]> {
      return (
        ((await transport.call(
          sdk_getGroupMembers({ client: transport.client, path: { id } }),
        )) as any) ?? []
      );
    },

    async addGroupMember(id: string, userId: string): Promise<boolean> {
      return transport.call(
        sdk_addGroupMember({
          client: transport.client,
          path: { id },
          body: { user_id: userId } as any,
        }),
      ) as any;
    },

    async removeGroupMember(id: string, userId: string): Promise<boolean> {
      return transport.call(
        sdk_removeGroupMember({
          client: transport.client,
          path: { id, user_id: userId },
        }),
      ) as any;
    },

    async bulkAssignGroup(req: BulkAssignGroupRequest): Promise<number> {
      return transport.call(
        sdk_bulkAssignGroup({ client: transport.client, body: req as any }),
      ) as any;
    },

    async setGroupPermissions(
      id: string,
      permissions: string[],
    ): Promise<boolean> {
      return transport.call(
        sdk_setGroupPermissions({
          client: transport.client,
          path: { id },
          body: { permissions } as any,
        }),
      ) as any;
    },

    // ── Notifications ──────────────────────────────────────────
    async listNotifications(params?: {
      category?: string;
      is_read?: boolean;
      is_dismissed?: boolean;
      limit?: number;
      offset?: number;
    }): Promise<NotificationDto[]> {
      return (
        ((await transport.call(
          sdk_listNotifications({
            client: transport.client,
            query: params as any,
          }),
        )) as any) ?? []
      );
    },

    async getUnreadNotificationCount(): Promise<{ count: number }> {
      return (
        ((await transport.call(
          sdk_getUnreadCount({ client: transport.client }),
        )) as any) ?? { count: 0 }
      );
    },

    async markNotificationRead(id: string): Promise<void> {
      await transport.call(
        sdk_markRead({ client: transport.client, path: { id } }),
      );
    },

    async markAllNotificationsRead(): Promise<{ updated: number }> {
      return (
        ((await transport.call(
          sdk_markAllRead({ client: transport.client }),
        )) as any) ?? {
          updated: 0,
        }
      );
    },

    async dismissNotification(id: string): Promise<void> {
      await transport.call(
        sdk_dismissNotification({ client: transport.client, path: { id } }),
      );
    },

    async dismissAllNotifications(): Promise<{ updated: number }> {
      return (
        ((await transport.call(
          transport.client.post<{ 200: { updated: number } }>({
            url: "/api/v1/notifications/dismiss-all",
          }),
        )) as any) ?? { updated: 0 }
      );
    },

    async getNotificationPreferences(): Promise<
      NotificationPreferenceResponseDto[]
    > {
      return (
        ((await transport.call(
          sdk_getPreferences({ client: transport.client }),
        )) as any) ?? []
      );
    },

    async updateNotificationPreferences(
      preferences: NotificationPreferenceDto[],
    ): Promise<NotificationPreferenceResponseDto[]> {
      return (
        ((await transport.call(
          sdk_updatePreferences({
            client: transport.client,
            body: { preferences } as any,
          }),
        )) as any) ?? []
      );
    },
  };
  return api;
}
