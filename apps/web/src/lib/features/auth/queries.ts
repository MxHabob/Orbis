import {
  createMutation,
  createQuery,
  useQueryClient,
} from "@tanstack/svelte-query";
import {
  api,
  queryKeys,
  type MfaChallengeRequest,
  type MfaEnrollRequest,
  type MfaVerifyEnrollmentRequest,
  type UpdateUserRequest,
} from "$lib/api";

export function createSessionsQuery(enabled: () => boolean = () => true) {
  return createQuery(() => ({
    queryKey: queryKeys.auth.sessions(),
    queryFn: () => api.listSessions(),
    enabled: enabled(),
    staleTime: 60 * 1000,
  }));
}

export function createMyIdentitiesQuery(enabled: () => boolean = () => true) {
  return createQuery(() => ({
    queryKey: queryKeys.auth.identities(),
    queryFn: () => api.listMyIdentities(),
    enabled: enabled(),
    staleTime: 2 * 60 * 1000,
  }));
}

export function createPasswordRecoveryRequestMutation() {
  return createMutation(() => ({
    retry: false,
    mutationFn: ({
      identifier,
      orgId,
    }: {
      identifier: string;
      orgId?: string;
    }) => api.requestPasswordRecovery(identifier, orgId),
  }));
}

export function createPublicIdentityProvidersQuery(
  orgId?: () => string | undefined,
) {
  return createQuery(() => ({
    queryKey: [...queryKeys.auth.publicProviders(), orgId?.() ?? "default"],
    queryFn: () => api.listPublicIdentityProviders(orgId?.()),
    staleTime: 5 * 60 * 1000,
  }));
}

export function createChangelogQuery() {
  return createQuery(() => ({
    queryKey: ["system", "changelog"] as const,
    queryFn: () => api.systemGetChangelog(),
    staleTime: 30 * 60 * 1000,
  }));
}

export function createRevokeSessionMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (id: string) => api.revokeSession(id),
    onSuccess: () =>
      queryClient.invalidateQueries({ queryKey: queryKeys.auth.sessions() }),
  }));
}

export function createRevokeOtherSessionsMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: () => api.revokeOtherSessions(),
    onSuccess: () =>
      queryClient.invalidateQueries({ queryKey: queryKeys.auth.sessions() }),
  }));
}

export function createUnlinkIdentityMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (provider: string) => api.unlinkMyIdentity(provider),
    onSuccess: () =>
      queryClient.invalidateQueries({ queryKey: queryKeys.auth.identities() }),
  }));
}

export function createUpdateUserProfileMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: ({
      userId,
      data,
    }: {
      userId: string;
      data: UpdateUserRequest;
    }) => api.updateUser(userId, data),
    onSuccess: (_res, vars) =>
      queryClient.invalidateQueries({
        queryKey: queryKeys.auth.user(vars.userId),
      }),
  }));
}

export function createMfaEnrollMutation() {
  return createMutation(() => ({
    mutationFn: (req?: MfaEnrollRequest) => api.mfaEnroll(req),
  }));
}

export function createMfaVerifyEnrollmentMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (req: MfaVerifyEnrollmentRequest) =>
      api.mfaVerifyEnrollment(req),
    onSuccess: () =>
      queryClient.invalidateQueries({ queryKey: queryKeys.auth.session() }),
  }));
}

export function createMfaChallengeMutation() {
  return createMutation(() => ({
    mutationFn: (req: MfaChallengeRequest) => api.mfaChallenge(req),
  }));
}
