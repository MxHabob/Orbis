<script lang="ts">
import * as m from "#lib/paraglide/messages";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
  DropdownMenuPortal,
} from "@orbis/ui/dropdown-menu";
import { Settings, SignOut } from "@orbis/icons";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
  Avatar,
  AvatarFallback,
  AvatarImage,
} from "@orbis/ui";
import { goto } from "$app/navigation";
import { localizeHref } from "#lib/paraglide/runtime";
import { authStore } from "#lib/stores";
import { confirmStore } from "#lib/stores/confirm.svelte";
import { l } from "#lib/core/i18n/locale";
import { resolveEntityDocumentUrl } from "#lib/features/documents/queries";

let {
  orgId,
}: {
  orgId: string;
} = $props();

let resolvedAvatarUrl = $state<string | undefined>();

$effect(() => {
  const avatarUrl = authStore.user?.avatar_url
    ? String(authStore.user.avatar_url)
    : undefined;
  const userId = authStore.user?.id;

  if (!avatarUrl || !userId) {
    resolvedAvatarUrl = avatarUrl;
    return;
  }

  let isCurrent = true;
  resolveEntityDocumentUrl(avatarUrl, "user", userId)
    .then((url) => {
      if (isCurrent) resolvedAvatarUrl = url;
    })
    .catch((error: unknown) => {
      console.error("Failed to load sidebar avatar:", error);
    });

  return () => {
    isCurrent = false;
  };
});

const displayName = $derived(
  l(authStore.user?.full_name_ar, authStore.user?.full_name ?? "") ?? "",
);
const userInitials = $derived(displayName.trim().charAt(0).toUpperCase());

const displayEmail = $derived(authStore.user?.email ?? "");

const userRoleDisplay = $derived(authStore.user?.roles?.[0] ?? "");

function handleNavigate(path: string) {
  goto(localizeHref(path));
}

async function handleLogout() {
  const confirmed = await confirmStore.prompt({
    title: m.common_sign_out_confirm_title(),
    description: m.common_sign_out_confirm_desc(),
    confirmText: m.common_sign_out(),
    cancelText: m.common_action_cancel(),
    variant: "destructive",
    requireHold: false,
  });
  if (!confirmed) return;
  await authStore.logout();
  goto(localizeHref("/login"));
}
</script>

<DropdownMenu>
  <DropdownMenuTrigger class="outline-none">
    <div class="flex">
      <Tooltip>
        <TooltipTrigger>
          <button
            type="button"
            class="w-8 h-8 rounded-[10px] bg-[#b02a87] outline-none select-none cursor-pointer btn-tactile p-0 border-none flex items-center justify-center relative"
            style="--btn-shadow: #4a0438;"
            aria-label={m.common_nav_account()}
          >
            <Avatar class="h-full w-full rounded-[10px] bg-transparent">
              <AvatarImage src={resolvedAvatarUrl} alt={displayName} class="object-cover" />
              <AvatarFallback class="bg-transparent text-white font-bold text-sm">
                {userInitials}
              </AvatarFallback>
            </Avatar>
          </button>
        </TooltipTrigger>
        <TooltipContent side="inline-end" sideOffset={10} class="flex flex-col gap-0.5 text-xs">
          <div class="font-bold">{displayName}</div>
        </TooltipContent>
      </Tooltip>
    </div>
  </DropdownMenuTrigger>
 
  <DropdownMenuPortal>
    <DropdownMenuContent align="end" side="inline-end" sideOffset={12} class="w-72 p-1.5 z-50 bg-popover border border-border shadow-md rounded-md select-none overflow-visible">
      <div class="flex items-start gap-3 px-3 py-2.5 border-b border-border/50">
        <Avatar class="h-9 w-9 rounded-full shrink-0">
          <AvatarImage src={resolvedAvatarUrl} alt={displayName} class="object-cover" />
          <AvatarFallback class="bg-[#b02a87] text-white font-bold text-xs">
            {userInitials}
          </AvatarFallback>
        </Avatar>
        <div class="flex flex-1 flex-col min-w-0 leading-tight gap-1">
          {#if displayName}
            <span class="text-xs font-bold text-foreground break-words leading-snug">{displayName}</span>
          {/if}
          {#if displayEmail}
            <span class="text-[10px] text-muted-foreground truncate">{displayEmail}</span>
          {/if}
          <div class="flex items-center gap-1.5 mt-0.5 flex-wrap">
            {#if userRoleDisplay}
              <span class="text-[9px] px-1.5 py-0.5 bg-primary/10 text-primary rounded font-semibold capitalize">
                {userRoleDisplay}
              </span>
            {/if}
          </div>
        </div>
      </div>

      <!-- Items -->
      <div class="py-1 flex flex-col gap-0.5">
        <DropdownMenuItem
          class="cursor-pointer px-3 py-2 text-xs text-foreground hover:bg-accent rounded flex items-center gap-2"
          onclick={() => handleNavigate(`/${orgId}/account`)}
        >
          <Settings size={14} class="text-muted-foreground shrink-0" />
          <span>{m.common_account_settings_title()}</span>
        </DropdownMenuItem>
        <DropdownMenuSeparator class="my-1 bg-border/60" />
        <DropdownMenuItem
          class="cursor-pointer px-3 py-2 text-xs text-destructive focus:text-destructive hover:bg-destructive/10 focus:bg-destructive/10 rounded flex items-center gap-2"
          onclick={handleLogout}
        >
          <SignOut size={14} class="shrink-0" />
          <span>{m.common_sign_out()}</span>
        </DropdownMenuItem>
      </div>
    </DropdownMenuContent>
  </DropdownMenuPortal>
</DropdownMenu>
