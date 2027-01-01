<!--
@component SettingsLayout
Wraps all Ministry Settings routes inside a resizable double-sidebar layout
using <MainViewport> and <SidebarNav>, matching apps/web.
-->
<script lang="ts">
import * as m from "#lib/paraglide/messages";
import {
  ClockRotateRight,
  Database,
  Settings,
  ShieldCheck,
  Users,
} from "@orbis/icons";
import MainViewport from "#lib/shell/main-viewport.svelte";
import SidebarNav from "#lib/shell/sidebar-nav.svelte";
import { authStore } from "#lib/stores/auth.svelte";
import type { Snippet } from "svelte";

let { children }: { children: Snippet } = $props();

const basePath = "/settings";
const navGroups = $derived([
  {
    title: m.settings_sidebar_general(),
    items: [
      {
        path: "",
        label: m.settings_nav_general(),
        icon: Settings,
      },
    ],
  },
  ...(authStore.canManageUsers
    ? [
        {
          title: m.settings_sidebar_organization(),
          items: [
            {
              path: "users",
              label: m.settings_nav_users(),
              icon: Users,
            },
            {
              path: "permissions",
              label: m.settings_nav_permissions(),
              icon: ShieldCheck,
            },
          ],
        },
      ]
    : []),
  {
    title: m.settings_nav_database(),
    items: [
      {
        path: "database",
        label: m.settings_nav_database(),
        icon: Database,
      },
      ...(authStore.canViewAudit
        ? [
            {
              path: "audit",
              label: m.common_nav_audit(),
              icon: ClockRotateRight,
            },
          ]
        : []),
    ],
  },
]);
</script>

<div class="h-full w-full bg-background overflow-hidden">
  <MainViewport name="ministry-settings-workspace" leftWidth={{ default: 240, min: 200 }}>
    {#snippet left()}
      <SidebarNav
        groups={navGroups}
        {basePath}
        title={m.common_word_settings()}
      />
    {/snippet}

    {#snippet middle()}
      <div class="h-full w-full min-w-0 overflow-hidden">
        {@render children()}
      </div>
    {/snippet}
  </MainViewport>
</div>
