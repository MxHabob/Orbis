<script lang="ts">
import { onDestroy } from "svelte";
import * as m from "$lib/paraglide/messages";
import MainViewport from "$lib/shell/main-viewport.svelte";
import SettingsBottomBar from "$lib/shared/components/settings-bottom-bar.svelte";
import { api, extractErrorMessage, type RoleDto } from "$lib/api";
import { formatDate, l } from "$lib/core/i18n";
import { createQuery } from "@tanstack/svelte-query";
import { getLocale } from "$lib/paraglide/runtime";
import { authStore, effectiveContext, workflowInbox } from "$lib/stores";
import { LoadingIndicator, toast } from "@orbis/ui";
import {
  createApproveOverrideMutation,
  createBulkApproveOverridesMutation,
  createOverrideBulkActionsQuery,
  createOverrideRequestsQuery,
  createRejectOverrideMutation,
} from "$lib/features/workflow/queries";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import CredentialDeliveryModal from "$lib/shared/components/credential-delivery-modal.svelte";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { Skeleton } from "@orbis/ui/skeleton";
import {
  AdjustmentsHorizontal,
  CheckCircle,
  CheckSquare,
  ClockRotateRight,
  Lock,
  Refresh,
  Search,
  Tag,
  User,
  UserBadgeCheck,
} from "@orbis/icons";
import type {
  AccountProvisioningResultDto,
  OverrideRequestDto,
} from "$lib/api/types";
import EmptyState from "$lib/shared/components/empty-state.svelte";
import ApprovalPoliciesSheet from "./components/approval-policies-sheet.svelte";
import OverrideRequestCard from "./components/override-request-card.svelte";

type ApprovalTab = "pending" | "mine" | "history";
type PendingFilter = "all" | "admission" | "override";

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

function formatApproverLabel(step: {
  approver_name?: string | null;
  approver_role: string;
}): string {
  if (step.approver_name) return step.approver_name;
  return roleLabels.get(step.approver_role.toLowerCase()) || step.approver_role;
}

let {
  orgId,
  initialTab = "pending",
}: {
  orgId: string;
  initialTab?: ApprovalTab;
} = $props();

const userId = $derived(authStore.userId);
const canReadAll = $derived(
  effectiveContext.hasPermission("workflow:read") ||
    effectiveContext.hasPermission("workflow:write") ||
    effectiveContext.hasPermission("workflow:approve") ||
    effectiveContext.hasPermission("workflow:execute") ||
    effectiveContext.hasPermission("*"),
);
const canApprove = $derived(
  effectiveContext.hasPermission("workflow:approve") ||
    effectiveContext.hasPermission("workflow:write") ||
    effectiveContext.hasPermission("*"),
);
const canManagePolicies = $derived(
  effectiveContext.hasPermission("workflow:write") ||
    effectiveContext.hasPermission("organization:write") ||
    effectiveContext.hasPermission("*"),
);
let policiesSheetOpen = $state(false);
const requestedTab = $derived(
  !canReadAll && initialTab !== "mine" ? "mine" : initialTab,
);
let activeTab = $derived(requestedTab);
let pendingFilter = $state<PendingFilter>("all");
let searchQuery = $state("");
let deferredSearch = $state("");
let searchDebounceTimer: ReturnType<typeof setTimeout> | undefined;
let processingId = $state<string | null>(null);
let selectedId = $state<string | null>(null);
let actionNotes = $state<Record<string, string>>({});

const requestFilter = $derived({
  status:
    activeTab === "pending"
      ? "pending"
      : activeTab === "history"
        ? "history"
        : undefined,
  mine: activeTab === "mine",
  search: deferredSearch || undefined,
});
const requestsQuery = createOverrideRequestsQuery(
  () => orgId,
  () => requestFilter,
);
const requests = $derived(
  requestsQuery.data?.pages.flatMap((page) => page.items) ?? [],
);
const pendingRequests = $derived(
  requests.filter((request) => request.status === "pending"),
);
const historyRequests = $derived(
  requests.filter((request) => request.status !== "pending"),
);
const hasFilters = $derived(
  Boolean(searchQuery.trim()) ||
    (activeTab === "pending" && pendingFilter !== "all"),
);

const visibleRequests = $derived.by(() => {
  let list: OverrideRequestDto[] =
    activeTab === "mine"
      ? requests
      : activeTab === "history"
        ? historyRequests
        : pendingRequests;

  if (activeTab === "pending" && pendingFilter === "admission") {
    list = list.filter(
      (request) => request.override_type === "admission_approval",
    );
  } else if (activeTab === "pending" && pendingFilter === "override") {
    list = list.filter(
      (request) => request.override_type !== "admission_approval",
    );
  }

  return [...list].sort((a, b) => b.created_at.localeCompare(a.created_at));
});

const selectedRequest = $derived(
  visibleRequests.find((r) => r.id === selectedId) ??
    visibleRequests[0] ??
    null,
);

const emptyTitle = $derived(
  hasFilters
    ? m.approvals_no_search_results()
    : activeTab === "mine"
      ? m.ui_copy_you_have_not_submitted_any_approval_reques_005f0b0e()
      : activeTab === "history"
        ? m.ui_copy_no_approval_history_recorded_cd3090ac()
        : m.ui_copy_no_pending_approvals_eee02c96(),
);

const emptyDescription = $derived(
  hasFilters ? m.approvals_no_search_results_description() : "",
);

function handleTabChange(value: string) {
  if (value === "pending" || value === "mine" || value === "history") {
    activeTab = value;
    selectedId = null;
  }
}

onDestroy(() => {
  if (searchDebounceTimer) clearTimeout(searchDebounceTimer);
});

function handleSearchInput(event: Event) {
  const target = event.currentTarget as HTMLInputElement;
  searchQuery = target.value;
  if (searchDebounceTimer) clearTimeout(searchDebounceTimer);
  const value = searchQuery.trim();
  if (!value) {
    deferredSearch = "";
    searchDebounceTimer = undefined;
    return;
  }
  searchDebounceTimer = setTimeout(() => {
    deferredSearch = value;
    searchDebounceTimer = undefined;
  }, 250);
}

function fetchNextPage() {
  if (requestsQuery.hasNextPage && !requestsQuery.isFetchingNextPage) {
    void requestsQuery.fetchNextPage();
  }
}

function handleListScroll(event: Event) {
  const element = event.currentTarget;
  if (!(element instanceof HTMLElement)) return;
  if (element.scrollHeight - element.scrollTop - element.clientHeight < 240) {
    fetchNextPage();
  }
}

function handleKeydown(event: KeyboardEvent) {
  if (policiesSheetOpen || visibleRequests.length === 0) return;
  const target = event.target as HTMLElement | null;
  if (
    target &&
    (target.tagName === "INPUT" ||
      target.tagName === "TEXTAREA" ||
      target.tagName === "SELECT" ||
      target.isContentEditable)
  ) {
    return;
  }
  if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
  event.preventDefault();
  const currentIdx = selectedRequest
    ? visibleRequests.findIndex((r) => r.id === selectedRequest.id)
    : -1;
  const nextIdx =
    event.key === "ArrowDown"
      ? Math.min(visibleRequests.length - 1, currentIdx + 1)
      : Math.max(0, currentIdx <= 0 ? 0 : currentIdx - 1);
  const next = visibleRequests[nextIdx];
  if (next) selectedId = next.id;
}

function canDecide(request: OverrideRequestDto): boolean {
  return (
    canApprove &&
    request.status === "pending" &&
    request.requested_by !== userId &&
    (request.override_type !== "password_recovery" ||
      effectiveContext.hasPermission("user:password_write") ||
      effectiveContext.hasPermission("*"))
  );
}

let recoveryProvisioning = $state<AccountProvisioningResultDto | null>(null);

const approveMutation = createApproveOverrideMutation((credentials) => {
  recoveryProvisioning = credentials;
});
const rejectMutation = createRejectOverrideMutation();
const bulkActionsQuery = createOverrideBulkActionsQuery(
  () => orgId,
  () => activeTab === "pending" && canApprove,
);
const bulkActions = $derived(bulkActionsQuery.data ?? []);
const bulkApproveMutation = createBulkApproveOverridesMutation();
let bulkProcessingType = $state<string | null>(null);
const isRtl = $derived(getLocale() === "ar");

async function handleBulkApprove(overrideType: string) {
  if (bulkProcessingType || !canApprove) return;
  bulkProcessingType = overrideType;
  try {
    const res = await bulkApproveMutation.mutateAsync({
      override_type: overrideType,
    });
    if (res.approved_count > 0) {
      toast.success(m.ui_copy_request_approved_successfully_0d97b0bc());
    }
    for (const warning of res.billing_warnings ?? []) {
      toast.warning(warning);
    }
    for (let i = 0; i < res.approved_count; i++) {
      workflowInbox.decrementApprovals();
    }
  } catch (error: unknown) {
    toast.error(extractErrorMessage(error));
  } finally {
    bulkProcessingType = null;
  }
}

function closeRecoveryDialog(open: boolean) {
  if (!open) recoveryProvisioning = null;
}

function getTypeMeta(type: string) {
  switch (type) {
    case "password_recovery":
      return {
        label: m.auth_recovery_approval(),
        icon: Lock,
        variant: "warning" as const,
      };
    case "admission_approval":
      return {
        label: m.settings_ui_approval_admission(),
        icon: UserBadgeCheck,
        variant: "lime" as const,
      };
    case "capacity_override":
      return {
        label: m.settings_ui_approval_capacity_override(),
        icon: User,
        variant: "warning" as const,
      };
    case "grade_change":
      return {
        label: m.settings_ui_approval_locked_grade_change(),
        icon: AdjustmentsHorizontal,
        variant: "default" as const,
      };
    case "prerequisite_bypass":
      return {
        label: m.settings_ui_approval_prerequisite_bypass(),
        icon: Lock,
        variant: "destructive" as const,
      };
    case "late_enrollment":
      return {
        label: m.settings_ui_approval_late_enrollment(),
        icon: ClockRotateRight,
        variant: "outline" as const,
      };
    case "discount_override":
      return {
        label: m.settings_ui_approval_discount_override(),
        icon: Tag,
        variant: "secondary" as const,
      };
    default:
      return {
        label: type.replace(/_/g, " "),
        icon: CheckSquare,
        variant: "outline" as const,
      };
  }
}

function shortRequester(request: OverrideRequestDto): string {
  if (request.requested_by_name) return request.requested_by_name;
  return request.requested_by ? `${request.requested_by.slice(0, 8)}…` : "";
}

async function processDecision(
  request: OverrideRequestDto,
  action: "approve" | "reject",
) {
  if (!canDecide(request) || processingId) return;

  processingId = request.id;
  const notes = actionNotes[request.id]?.trim() || "";

  try {
    if (action === "approve") {
      const { billingWarning } = await approveMutation.mutateAsync({
        request_id: request.id,
        notes: notes || undefined,
      });
      toast.success(m.ui_copy_request_approved_successfully_0d97b0bc());
      if (billingWarning) toast.warning(billingWarning);
    } else {
      await rejectMutation.mutateAsync({
        request_id: request.id,
        reason: notes || m.approvals_default_rejection_reason(),
      });
      toast.success(m.ui_copy_request_rejected_789c8c19());
    }

    actionNotes[request.id] = "";
    if (selectedId === request.id) selectedId = null;
    workflowInbox.decrementApprovals();
    void workflowInbox.loadMyOverrideRequests(userId, canReadAll);
  } catch (error: unknown) {
    toast.error(extractErrorMessage(error));
  } finally {
    processingId = null;
  }
}
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="flex h-full w-full flex-col overflow-hidden bg-background font-sans text-start">
  <MainViewport
    name="approvals"
    leftWidth={{ default: 390, min: 300 }}
    leftLabel={m.settings_nav_approvals()}
  >
    {#snippet left()}
      <!-- Sidebar Starts at Top Edge with Filter Bar -->
      <div class="flex h-full min-h-0 flex-col bg-background">
        <div class="shrink-0 flex items-center gap-2 border-b border-border/60 px-3 h-10">
          <Select
            type="single"
            value={activeTab}
            onValueChange={handleTabChange}
          >
            <SelectTrigger class="h-7 flex-1 text-xs font-medium">
              {activeTab === "pending"
                ? m.ui_copy_all_pending_a89e9229()
                : activeTab === "mine"
                  ? m.ui_copy_my_requests_4a1dba46()
                  : m.ui_copy_audit_log_97a36552()}
            </SelectTrigger>
            <SelectContent>
              {#if canReadAll}
                <SelectItem value="pending" class="text-xs">
                  {m.ui_copy_all_pending_a89e9229()}
                </SelectItem>
              {/if}
              <SelectItem value="mine" class="text-xs">
                {m.ui_copy_my_requests_4a1dba46()}
              </SelectItem>
              {#if canReadAll}
                <SelectItem value="history" class="text-xs">
                  {m.ui_copy_audit_log_97a36552()}
                </SelectItem>
              {/if}
            </SelectContent>
          </Select>

          {#if activeTab === "pending" && canReadAll}
            <Select
              type="single"
              value={pendingFilter}
              onValueChange={(v) => {
                if (v) pendingFilter = v as PendingFilter;
              }}
            >
              <SelectTrigger class="h-7 w-auto min-w-28 text-xs font-medium">
                {pendingFilter === "all"
                  ? m.approvals_filter_all()
                  : pendingFilter === "admission"
                    ? m.ui_copy_admissions_6dbbec27()
                    : m.ui_copy_policy_overrides_9ec38c4a()}
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="all" class="text-xs">
                  {m.approvals_filter_all()}
                </SelectItem>
                <SelectItem value="admission" class="text-xs">
                  {m.ui_copy_admissions_6dbbec27()}
                </SelectItem>
                <SelectItem value="override" class="text-xs">
                  {m.ui_copy_policy_overrides_9ec38c4a()}
                </SelectItem>
              </SelectContent>
            </Select>
          {/if}
        </div>

        {#if requestsQuery.isLoading}
          <div class="p-4 space-y-2.5">
            {#each Array(6) as _, index (index)}
              <Skeleton class="h-18 w-full rounded-md" />
            {/each}
          </div>
        {:else if requestsQuery.isError && requests.length === 0}
          <div class="flex flex-1 items-center justify-center p-4">
            <EmptyState
              icon={ClockRotateRight}
              title={m.approvals_load_error_title()}
              description={m.approvals_load_error_description()}
              actionLabel={m.common_retry()}
              onaction={() => void requestsQuery.refetch()}
            />
          </div>
        {:else if visibleRequests.length === 0}
          <div class="flex flex-1 items-center justify-center p-4">
            <EmptyState
              icon={activeTab === "mine" ? User : CheckCircle}
              title={emptyTitle}
              description={emptyDescription}
              actionLabel={requestsQuery.hasNextPage ? m.template_load_more() : undefined}
              onaction={requestsQuery.hasNextPage ? fetchNextPage : undefined}
            />
          </div>
        {:else}
          <div
            class="min-h-0 flex-1 overflow-y-auto scrollbar-hide divide-y divide-border/50"
            onscroll={handleListScroll}
          >
            {#each visibleRequests as request (request.id)}
              {@const isSelected = selectedRequest?.id === request.id}
              {@const isPendingRow = request.status === "pending"}
              {@const meta = getTypeMeta(request.override_type)}
              {@const Icon = meta.icon}
              <button
                type="button"
                onclick={() => (selectedId = request.id)}
                class="group relative w-full text-start px-4 py-3.5 transition-colors flex flex-col gap-1.5 cursor-pointer focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring {isSelected
                  ? 'bg-accent/70 border-s-2 border-s-primary'
                  : 'bg-background hover:bg-accent/40'}"
              >
                <div class="flex items-center justify-between gap-2">
                  <div class="flex items-center gap-2 min-w-0">
                    {#if isPendingRow}
                      <span class="size-2 shrink-0 rounded-full bg-primary" aria-hidden="true"></span>
                    {/if}
                    <Badge variant={meta.variant} class="h-5 gap-1 text-[11px] font-medium">
                      <Icon size={11} />
                      {meta.label}
                    </Badge>
                  </div>
                  <time
                    datetime={request.created_at}
                    class="font-sans tabular-nums text-[11px] shrink-0 {isPendingRow ? 'font-semibold text-foreground' : 'text-muted-foreground'}"
                  >
                    {formatDate(request.created_at)}
                  </time>
                </div>

                <p class="line-clamp-2 text-xs leading-relaxed {isPendingRow ? 'font-semibold text-foreground' : 'font-normal text-muted-foreground'}">
                  {request.reason || meta.label}
                </p>

                <div class="flex items-center justify-between gap-2 text-[11px] text-muted-foreground">
                  {#if activeTab !== "mine"}
                    <span class="inline-flex items-center gap-1 truncate">
                      <User size={11} class="shrink-0" />
                      <span class="truncate">{shortRequester(request)}</span>
                    </span>
                  {:else}
                    <span></span>
                  {/if}
                  {#if request.approval_chain.length > 0}
                    <span class="truncate font-medium">
                      {request.approval_chain.map(formatApproverLabel).join(" › ")}
                    </span>
                  {/if}
                </div>
              </button>
            {/each}

            {#if requestsQuery.isFetchNextPageError}
              <div class="flex justify-center py-3">
                <Button variant="outline" size="sm" onclick={fetchNextPage}>
                  {m.common_retry()}
                </Button>
              </div>
            {/if}
            {#if requestsQuery.isFetchingNextPage}
              <div class="flex justify-center py-3">
                <LoadingIndicator size={16} />
              </div>
            {/if}
          </div>
        {/if}
      </div>
    {/snippet}

    {#snippet middle()}
      <div class="flex h-full min-h-0 flex-col bg-background">
        <!-- Reading Pane Compact Toolbar -->
        <div class="shrink-0 flex items-center justify-end gap-2 border-b border-border/60 px-4 py-1.5 sm:px-6 h-10">
          {#if canManagePolicies}
            <Button
              variant="outline"
              size="sm"
              class="h-7 shrink-0 gap-1.5 text-xs"
              onclick={() => { policiesSheetOpen = true; }}
            >
              <AdjustmentsHorizontal size={13} />
              <span class="hidden sm:inline">{m.approvals_policies_button()}</span>
            </Button>
          {/if}
          <div class="relative flex-1 sm:max-w-72">
            <Search
              size={14}
              class="pointer-events-none absolute inset-s-2.5 top-1/2 -translate-y-1/2 text-muted-foreground"
            />
            <Input
              placeholder={m.ui_copy_search_requests_a2e9521f()}
              value={searchQuery}
              oninput={handleSearchInput}
              class="h-7 ps-8 text-xs"
              aria-label={m.ui_copy_search_requests_a2e9521f()}
            />
          </div>
          <Button
            variant="ghost"
            size="icon-sm"
            class="size-7 shrink-0 text-muted-foreground"
            aria-label={m.common_refresh()}
            title={m.common_refresh()}
            disabled={requestsQuery.isFetching}
            onclick={() => void requestsQuery.refetch()}
          >
            {#if requestsQuery.isFetching}
              <LoadingIndicator size={14} />
            {:else}
              <Refresh size={14} />
            {/if}
          </Button>
        </div>

        <!-- Gmail-Style Reading Pane -->
        <div class="min-h-0 flex-1 overflow-y-auto scrollbar-hide bg-background p-4 sm:p-6">
          {#if requestsQuery.isLoading}
            <Skeleton class="h-64 w-full rounded-md" />
          {:else if selectedRequest}
            {@const isProcessing = processingId === selectedRequest.id}
            {@const canReviewRequest = canDecide(selectedRequest)}
            <OverrideRequestCard
              request={selectedRequest}
              showRequester={activeTab !== "mine"}
              canReview={canReviewRequest}
              processing={isProcessing}
              bind:actionNotes={actionNotes[selectedRequest.id]}
              onapprove={() => void processDecision(selectedRequest, "approve")}
              onreject={() => void processDecision(selectedRequest, "reject")}
            />
          {/if}
        </div>
      </div>
    {/snippet}
  </MainViewport>

  <SettingsBottomBar
    visible={activeTab === "pending" && canApprove && bulkActions.length > 0}
    isDirty={true}
    statusVariant="primary"
    message={m.ui_copy_all_pending_a89e9229()}
  >
    {#snippet actions()}
      {#each bulkActions as action (action.override_type)}
        {@const meta = getTypeMeta(action.override_type)}
        {@const ActionIcon = meta.icon}
        {@const isBusy = bulkProcessingType === action.override_type}
        <Button
          variant="outline"
          size="xs"
          class="h-7 gap-1.5 text-xs font-medium"
          disabled={bulkProcessingType !== null}
          onclick={() => void handleBulkApprove(action.override_type)}
        >
          {#if isBusy}
            <LoadingIndicator size={12} />
          {:else}
            <ActionIcon size={12} />
          {/if}
          <span>{isRtl ? action.label_ar : action.label}</span>
        </Button>
      {/each}
    {/snippet}
  </SettingsBottomBar>
</div>

{#if recoveryProvisioning}
  <CredentialDeliveryModal
    bind:open={() => Boolean(recoveryProvisioning), closeRecoveryDialog}
    provisioning={recoveryProvisioning}
    userName={recoveryProvisioning.username}
  />
{/if}

<ApprovalPoliciesSheet bind:open={policiesSheetOpen} {orgId} />
