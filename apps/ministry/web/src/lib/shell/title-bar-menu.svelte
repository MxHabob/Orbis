<script lang="ts">
import { goto } from "$app/navigation";
import * as m from "#lib/paraglide/messages";
import { localizeHref } from "#lib/paraglide/runtime";
import { getLocale, setLocale } from "#lib/i18n/index.svelte";
import { setThemeMode } from "#lib/theme/index.svelte";
import { authStore } from "#lib/stores/auth.svelte";
import { uiStore } from "#lib/stores/ui.svelte";
import { Button } from "@orbis/ui/button";
import { Logo } from "@orbis/icons";
import type {
  Menu,
  MenuItemOptions,
  MenuOptions,
  SubmenuOptions,
} from "@tauri-apps/api/menu";
import { onDestroy } from "svelte";

type SubItem = MenuItemOptions | { item: "Separator" };

let {
  onCloseApp,
}: {
  onCloseApp?: () => void;
} = $props();

let activeMenu: Menu | null = null;
let cachedMenuKey = "";

onDestroy(() => {
  void activeMenu?.close().catch(() => {});
  activeMenu = null;
  cachedMenuKey = "";
});

const SEP: SubItem = { item: "Separator" };

function go(path: string) {
  void goto(localizeHref(path));
}

function buildMenuItems(): NonNullable<MenuOptions["items"]> {
  const authed = authStore.isAuthenticated;

  const fileItems: SubItem[] = [
    ...(authed
      ? [
          {
            text: m.ministry_nav_batches(),
            action: () => go("/batches"),
          },
          {
            text: m.ministry_nav_schools(),
            action: () => go("/schools"),
          },
          {
            text: m.ministry_nav_downloads(),
            action: () => go("/downloads"),
          },
          SEP,
        ]
      : []),
    {
      text: m.settings_connection_settings(),
      action: () => go("/connection"),
    },
    ...(authed
      ? [
          {
            text: m.ministry_auth_logout(),
            action: () => authStore.logout(),
          },
        ]
      : []),
    ...(onCloseApp
      ? [
          SEP,
          {
            text: m.common_titlebar_close(),
            accelerator: "Alt+F4",
            action: onCloseApp,
          },
        ]
      : []),
  ];

  const viewItems: SubItem[] = [
    ...(authed
      ? [
          {
            text: m.common_titlebar_focus_mode(),
            accelerator: "Ctrl+B",
            action: () => uiStore.toggleFocusMode(),
          },
          SEP,
        ]
      : []),
    {
      text: m.titlebar_menu_reload(),
      accelerator: "CmdOrCtrl+R",
      action: () => window.location.reload(),
    },
    SEP,
    {
      text: m.ministry_theme_light(),
      action: () => setThemeMode("light"),
    },
    {
      text: m.ministry_theme_dark(),
      action: () => setThemeMode("dark"),
    },
    {
      text: m.ministry_theme_system(),
      action: () => setThemeMode("system"),
    },
    SEP,
    {
      text: m.ministry_lang_ar(),
      action: () => setLocale("ar"),
    },
    {
      text: m.ministry_lang_en(),
      action: () => setLocale("en"),
    },
  ];

  const historyItems: SubItem[] = [
    {
      text: m.titlebar_menu_back(),
      accelerator: "Alt+Left",
      action: () => window.history.back(),
    },
    {
      text: m.titlebar_menu_forward(),
      accelerator: "Alt+Right",
      action: () => window.history.forward(),
    },
    ...(authed
      ? [SEP, { text: m.ministry_nav_dashboard(), action: () => go("/") }]
      : []),
  ];

  const submenus: SubmenuOptions[] = [
    { text: m.titlebar_menu_file(), items: fileItems },
    { text: m.titlebar_menu_view(), items: viewItems },
    { text: m.titlebar_menu_history(), items: historyItems },
  ];

  if (authed) {
    const goItems: SubItem[] = [
      { text: m.ministry_nav_dashboard(), action: () => go("/") },
      { text: m.ministry_nav_batches(), action: () => go("/batches") },
      { text: m.ministry_nav_schools(), action: () => go("/schools") },
      { text: m.ministry_nav_search(), action: () => go("/search") },
      { text: m.ministry_nav_downloads(), action: () => go("/downloads") },
      ...(authStore.canManageUsers
        ? [{ text: m.ministry_nav_users(), action: () => go("/users") }]
        : []),
      ...(authStore.canViewAudit
        ? [{ text: m.ministry_nav_audit(), action: () => go("/audit") }]
        : []),
      SEP,
      { text: m.ministry_nav_settings(), action: () => go("/settings") },
    ];
    submenus.push({
      text: m.titlebar_menu_go_to(),
      items: goItems,
    });
  }

  return submenus;
}

async function openNativeMenu(event: MouseEvent) {
  const rect = (
    event.currentTarget as HTMLElement | null
  )?.getBoundingClientRect();
  try {
    const [{ Menu }, { LogicalPosition }] = await Promise.all([
      import("@tauri-apps/api/menu"),
      import("@tauri-apps/api/dpi"),
    ]);

    const menuKey = `${getLocale()}:${authStore.isAuthenticated}:${authStore.user?.role ?? ""}:${Boolean(onCloseApp)}`;
    if (!activeMenu || cachedMenuKey !== menuKey) {
      await activeMenu?.close().catch(() => {});
      activeMenu = await Menu.new({ items: buildMenuItems() });
      cachedMenuKey = menuKey;
    }

    await (rect
      ? activeMenu.popup(new LogicalPosition(rect.left, rect.bottom + 2))
      : activeMenu.popup());
  } catch (err) {
    console.warn("Failed to open native titlebar menu:", err);
  }
}
</script>

<Button
  variant="ghost"
  size="icon-sm"
  class="size-7 rounded-md text-foreground hover:bg-accent shrink-0"
  aria-label={m.ministry_app_name()}
  title={m.ministry_app_name()}
  onclick={openNativeMenu}
>
  <Logo class="w-4.5 h-4.5" />
</Button>
