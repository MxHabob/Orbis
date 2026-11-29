<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { api, extractErrorMessage, type ActiveSessionDto } from "$lib/api";
import { authStore, confirmStore } from "$lib/stores";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Skeleton } from "@orbis/ui/skeleton";
import { toast } from "@orbis/ui";
import { Computer, Trash, ShieldCheck } from "@orbis/icons";
import { formatDate, l } from "$lib/core/i18n";
import {
  createMutation,
  createQuery,
  useQueryClient,
} from "@tanstack/svelte-query";
import EmptyState from "$lib/shared/components/empty-state.svelte";

let { orgId, userId }: { orgId: string; userId: string } = $props();

const queryClient = useQueryClient();
const isOwnAccount = $derived(Boolean(userId) && authStore.userId === userId);

const sessionsQuery = createQuery<ActiveSessionDto[]>(() => ({
  queryKey: ["auth", "sessions", orgId, userId],
  queryFn: () =>
    isOwnAccount ? api.listSessions() : api.listUserSessions(userId),
  enabled: Boolean(userId),
  staleTime: 30 * 1000,
}));

const activeSessions = $derived(sessionsQuery.data ?? []);

const revokeMutation = createMutation(() => ({
  mutationFn: (sessionId: string) =>
    isOwnAccount
      ? api.revokeSession(sessionId)
      : api.revokeUserSession(userId, sessionId),
  onSuccess: async () => {
    await queryClient.invalidateQueries({
      queryKey: ["auth", "sessions", orgId, userId],
    });
    toast.success(m.ui_copy_device_session_revoked_1690099f());
  },
  onError: (e: unknown) => {
    toast.error(
      extractErrorMessage(e) || m.ui_copy_failed_to_revoke_device_fa2a67e6(),
    );
  },
}));

const revokeAllUserMutation = createMutation(() => ({
  mutationFn: () => api.revokeUserSessions(userId),
  onSuccess: async (res) => {
    toast.success(
      m.settings_user_revoked_sessions_count({ count: res.revoked_count }),
    );
    await queryClient.invalidateQueries({
      queryKey: ["auth", "sessions", orgId, userId],
    });
  },
  onError: (e: unknown) => {
    toast.error(extractErrorMessage(e));
  },
}));

async function handleRevoke(sessionId: string, label: string) {
  const confirmed = await confirmStore.prompt({
    title: m.ui_copy_revoke_device_session_359e4435(),
    description: l(
      m.settings_ui_session_terminate_confirm({ device: label }),
      `Are you sure you want to revoke the session for ${label}?`,
    ),
    confirmText: m.ui_copy_revoke_session_3a121f98(),
    variant: "destructive",
  });
  if (confirmed) {
    revokeMutation.mutate(sessionId);
  }
}

async function handleRevokeAll() {
  const confirmed = await confirmStore.prompt({
    title: m.settings_user_revoke_all_title(),
    description: m.settings_user_revoke_all_desc(),
    confirmText: m.settings_user_revoke_all_confirm(),
    variant: "destructive",
  });
  if (confirmed) {
    revokeAllUserMutation.mutate();
  }
}
</script>

{#if sessionsQuery.isLoading}
  <div class="flex flex-col gap-4">
    {#each Array(3) as _, index (index)}
      <div class="flex items-center gap-3 py-3">
        <Skeleton class="h-10 w-10 rounded-md" />
        <div class="flex flex-col gap-1">
          <Skeleton class="h-4 w-40" />
          <Skeleton class="h-3 w-60" />
        </div>
      </div>
    {/each}
  </div>
{:else if sessionsQuery.isError}
  <EmptyState
    icon={Computer}
    title={m.common_search_load_failed()}
    description={extractErrorMessage(sessionsQuery.error)}
    actionLabel={m.common_retry()}
    onaction={() => void sessionsQuery.refetch()}
  />
{:else if activeSessions.length === 0}
  <EmptyState
    icon={Computer}
    title={m.settings_user_detail_no_sessions()}
  />
{:else}
  <div class="flex flex-col gap-3 text-start">
    {#if !isOwnAccount && activeSessions.length > 0}
      <div class="flex items-center justify-between rounded-md border border-border bg-muted/30 px-3.5 py-2.5">
        <span class="text-xs text-muted-foreground">
          {m.settings_user_active_sessions_count({ count: activeSessions.length })}
        </span>
        <Button
          variant="destructive"
          size="sm"
          class="h-7 px-3 text-xs"
          disabled={revokeAllUserMutation.isPending}
          onclick={handleRevokeAll}
        >
          {m.settings_user_revoke_all_button()}
        </Button>
      </div>
    {/if}

    {#each activeSessions as session (session.id)}
      {@const deviceTitle =
        session.device_name ||
        [session.device_browser, session.device_os].filter(Boolean).join(" • ") ||
        `${session.platform.toUpperCase()} Session`}
      {@const ipLabel =
        session.client_ip ||
        (session.platform === "desktop"
          ? m.auth_session_local_desktop_ipc()
          : "localhost")}
      {@const platformInfo =
        [session.platform.toUpperCase(), session.device_os, session.device_browser, ipLabel]
          .filter(Boolean)
          .join(" • ")}
      <div
        class="flex items-center justify-between p-3.5 rounded-md border border-border bg-card transition-colors"
      >
        <div class="flex items-center gap-3.5">
          <div
            class="p-2.5 rounded-md bg-primary/10 border border-primary/20 text-primary shrink-0"
          >
            <Computer size={18} />
          </div>
          <div class="flex flex-col gap-1 text-start">
            <div class="flex items-center gap-2 flex-wrap">
              <span class="text-xs font-bold text-foreground">
                {deviceTitle}
              </span>
              {#if session.is_current}
                <Badge variant="default" class="text-[9px] font-semibold py-0 px-1.5 h-4.5 rounded">
                  {m.common_account_sessions_current_device()}
                </Badge>
              {/if}
              {#if session.is_trusted}
                <Badge
                  variant="success"
                  class="text-[9px] font-semibold py-0 px-1.5 h-4.5 rounded gap-1"
                >
                  <ShieldCheck class="w-3 h-3" />
                  <span>{m.ui_copy_trusted_1c40faa5()}</span>
                </Badge>
              {/if}
            </div>
            <span class="text-[11px] text-muted-foreground font-mono">
              {platformInfo} • {session.last_active_at
                ? formatDate(session.last_active_at, "datetime")
                : "—"} • {m.auth_session_expires_label()}: {formatDate(session.absolute_expires_at, "datetime")}
            </span>
          </div>
        </div>

        {#if !session.is_current}
          <Button
            variant="ghost"
            size="sm"
            class="text-xs text-destructive hover:bg-destructive/10 h-8 px-3 gap-1.5 cursor-pointer"
            disabled={revokeMutation.isPending}
            onclick={() => handleRevoke(session.id, deviceTitle)}
          >
            <Trash size={13} />
            <span>{m.common_account_sessions_revoke_btn()}</span>
          </Button>
        {/if}
      </div>
    {/each}
  </div>
{/if}
