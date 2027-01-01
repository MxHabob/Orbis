<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import { OrbisGrid, type OrbisColumnDef } from "@orbis/svelte-grid";

const columns: OrbisColumnDef[] = [
  {
    id: "role",
    prop: "role",
    header: m.ministry_users_role_label(),
    name: "Role",
    width: 200,
    type: "badge",
    readonly: true,
  },
  {
    id: "users",
    prop: "users",
    header: m.ministry_nav_users(),
    name: "Users",
    width: 130,
    align: "center",
    readonly: true,
  },
  {
    id: "settings",
    prop: "settings",
    header: m.ministry_nav_settings(),
    name: "Settings",
    width: 130,
    align: "center",
    readonly: true,
  },
  {
    id: "schools",
    prop: "schools",
    header: m.ministry_nav_schools(),
    name: "Schools",
    width: 130,
    align: "center",
    readonly: true,
  },
  {
    id: "review",
    prop: "review",
    header: m.ministry_nav_batches(),
    name: "Review",
    width: 130,
    align: "center",
    readonly: true,
  },
  {
    id: "audit",
    prop: "audit",
    header: m.ministry_nav_audit(),
    name: "Audit",
    width: 130,
    align: "center",
    readonly: true,
  },
];

const rows = $derived([
  {
    id: "office_director",
    role: m.ministry_role_office_director(),
    users: "✓",
    settings: "✓",
    schools: "✓",
    review: "✓",
    audit: "✓",
  },
  {
    id: "control_reviewer",
    role: m.ministry_role_control_reviewer(),
    users: "—",
    settings: "—",
    schools: "—",
    review: "✓",
    audit: "—",
  },
  {
    id: "sync_officer",
    role: m.ministry_role_sync_officer(),
    users: "—",
    settings: "—",
    schools: "✓",
    review: "—",
    audit: "—",
  },
  {
    id: "auditor",
    role: m.ministry_role_auditor(),
    users: "—",
    settings: "—",
    schools: "—",
    review: "—",
    audit: "✓",
  },
]);
</script>

<div class="flex h-full w-full flex-col gap-4 overflow-hidden p-4 sm:p-6">
  <h1 class="shrink-0 text-xl font-semibold text-foreground">
    {m.settings_nav_permissions()}
  </h1>

  <div class="min-h-0 flex-1 w-full overflow-hidden">
    <OrbisGrid
      source={rows}
      {columns}
      toolbar={false}
      rtl={getLocale() === "ar"}
      readonly
    />
  </div>
</div>
