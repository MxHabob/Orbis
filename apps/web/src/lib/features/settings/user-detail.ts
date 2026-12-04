import * as m from "$lib/paraglide/messages";
import { confirmStore } from "$lib/stores/confirm.svelte";
import type { QueryClient } from "@tanstack/svelte-query";
import { queryKeys, type UserDto } from "$lib/api";

export function isUserActive(
  user: Partial<UserDto> | null | undefined,
): boolean {
  if (!user) return true;
  if (user.is_active !== undefined && user.is_active !== null) {
    return Boolean(user.is_active);
  }
  return user.status !== "inactive";
}

export async function invalidateUserQueries(
  queryClient: QueryClient,
  orgId: string,
  userId: string,
): Promise<void> {
  await Promise.all([
    queryClient.invalidateQueries({ queryKey: queryKeys.auth.user(userId) }),
    queryClient.invalidateQueries({ queryKey: queryKeys.auth.users() }),
    queryClient.invalidateQueries({ queryKey: ["users_paginated", orgId] }),
  ]);
}

export function confirmUserAction(
  action: "reset_password" | "delete" | "revoke_sessions",
  name: string,
) {
  switch (action) {
    case "reset_password":
      return confirmStore.prompt({
        title: m.shared_ui_reset_password_confirmation_title(),
        description: m.shared_ui_generate_temp_password_confirmation({
          user: name,
        }),
        confirmText: m.settings_user_detail_btn_reset_pass(),
      });
    case "delete":
      return confirmStore.prompt({
        title: m.shared_ui_delete_user_confirmation_title(),
        description: m.settings_ui_user_delete_confirm({ user: name }),
        confirmText: m.common_action_delete(),
        variant: "destructive",
      });
    case "revoke_sessions":
      return confirmStore.prompt({
        title: m.settings_user_revoke_all_title(),
        description: m.settings_user_revoke_all_desc(),
        confirmText: m.settings_user_revoke_all_confirm(),
        variant: "destructive",
      });
  }
}
