/**
 * Workflow & Approval queries.
 */
import {
  createInfiniteQuery,
  createQuery,
  createMutation,
  useQueryClient,
} from "@tanstack/svelte-query";
import {
  api,
  queryKeys,
  type AccountProvisioningResultDto,
  type OverrideRequestDto,
  type SubmitOverrideRequestInput,
  type ApproveOverrideInput,
  type RejectOverrideInput,
  type OverrideRequestListParams,
} from "$lib/api";

/** Query for listing pending approvals by role or general overrides */
export function createPendingApprovalsQuery(
  orgId: () => string,
  approverRole?: () => string,
) {
  const getFilter = () => ({
    status: "pending",
    role:
      approverRole?.() && approverRole?.() !== "all"
        ? approverRole()
        : undefined,
    page: 1,
    page_size: 50,
  });
  return createQuery<OverrideRequestDto[]>(() => ({
    queryKey: queryKeys.workflow.overrides(orgId(), getFilter()),
    queryFn: async () => (await api.listOverrides(getFilter())).items,
    enabled: !!orgId(),
    staleTime: 30 * 1000,
  }));
}

/** Query for listing all override requests */
export function createOverrideRequestsQuery(
  orgId: () => string,
  filter?: () => OverrideRequestListParams,
) {
  const getFilter = () => filter?.() ?? {};
  return createInfiniteQuery(() => {
    const params = getFilter();
    return {
      queryKey: queryKeys.workflow.overrides(orgId(), params),
      queryFn: ({ pageParam }) =>
        api.listOverrides({
          ...params,
          page: pageParam,
          page_size: 30,
        }),
      initialPageParam: 1,
      getNextPageParam: (lastPage) =>
        lastPage.page < lastPage.total_pages ? lastPage.page + 1 : undefined,
      enabled: !!orgId(),
      staleTime: 30 * 1000,
    };
  });
}

/** Query for getting a single override request detail */
export function createOverrideDetailQuery(requestId: () => string) {
  return createQuery<OverrideRequestDto>(() => ({
    queryKey: queryKeys.workflow.override(requestId()),
    queryFn: () => api.getOverride(requestId()),
    enabled: !!requestId(),
    staleTime: 30 * 1000,
  }));
}

/** Mutation for submitting an override request */
export function createSubmitOverrideMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (req: SubmitOverrideRequestInput) => api.submitOverride(req),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.workflow.all });
    },
  }));
}

function updateOverrideStatusInCache(
  queryClient: ReturnType<typeof useQueryClient>,
  requestId: string,
  nextStatus: string,
) {
  queryClient.setQueriesData<{
    pages: Array<{ items: OverrideRequestDto[] }>;
    pageParams: unknown[];
  }>({ queryKey: [...queryKeys.workflow.all, "overrides"] }, (old) => {
    if (!old?.pages) return old;
    return {
      ...old,
      pages: old.pages.map((page) => ({
        ...page,
        items: page.items.map((item) =>
          item.id === requestId ? { ...item, status: nextStatus } : item,
        ),
      })),
    };
  });
}

/** Mutation for approving an override */
export function createApproveOverrideMutation(
  onCredentials: (credentials: AccountProvisioningResultDto) => void,
) {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    retry: false,
    mutationFn: async (req: ApproveOverrideInput) => {
      const result = await api.approveOverride(req);
      if (result.provisioning?.temporary_password) {
        // Hand off the one-time credential without retaining it in the mutation cache.
        onCredentials(result.provisioning);
      }
      return {
        requestId: req.request_id,
        status: result.status ?? "approved",
        billingWarning:
          "billing_warning" in result &&
          typeof result.billing_warning === "string"
            ? result.billing_warning
            : undefined,
      };
    },
    onSuccess: async (res) => {
      updateOverrideStatusInCache(queryClient, res.requestId, res.status);
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: queryKeys.workflow.all }),
        queryClient.invalidateQueries({ queryKey: queryKeys.student.all }),
        queryClient.invalidateQueries({ queryKey: queryKeys.academic.all }),
      ]);
    },
  }));
}

/** Query for backend-computed smart bulk approval actions */
export function createOverrideBulkActionsQuery(
  getOrgId: () => string,
  enabled: () => boolean = () => true,
) {
  return createQuery(() => {
    const orgId = getOrgId();
    return {
      queryKey: [...queryKeys.workflow.all, "bulk-actions", orgId],
      queryFn: () => api.getOverrideBulkActions(),
      enabled: Boolean(orgId) && enabled(),
      staleTime: 15_000,
    };
  });
}

/** Mutation for bulk approving pending overrides by type */
export function createBulkApproveOverridesMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    retry: false,
    mutationFn: (req: { override_type?: string; notes?: string }) =>
      api.bulkApproveOverrides(req),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: queryKeys.workflow.all }),
        queryClient.invalidateQueries({ queryKey: queryKeys.student.all }),
        queryClient.invalidateQueries({ queryKey: queryKeys.academic.all }),
      ]);
    },
  }));
}

/** Mutation for rejecting an override */
export function createRejectOverrideMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    retry: false,
    mutationFn: async (req: RejectOverrideInput) => {
      const result = await api.rejectOverride(req);
      return {
        requestId: req.request_id,
        status: result.status ?? "rejected",
      };
    },
    onSuccess: async (res) => {
      updateOverrideStatusInCache(queryClient, res.requestId, res.status);
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: queryKeys.workflow.all }),
        queryClient.invalidateQueries({ queryKey: queryKeys.student.all }),
      ]);
    },
  }));
}
